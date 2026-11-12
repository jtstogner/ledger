use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    CheckPrintQueueItem, DocumentAttachment, FormTemplateConfig, LedgerError, LedgerResult,
    MarkChecksPrintedInput, NewDocumentAttachmentInput, QueueCheckPrintInput,
};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

impl LedgerStorage {
    pub fn list_check_print_queue(&self) -> LedgerResult<Vec<CheckPrintQueueItem>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, source_type, source_id, bank_account_id, payee_name, payment_date,
                        amount_cents, memo, check_number, status, created_at
                 FROM check_print_queue
                 ORDER BY status ASC, payment_date ASC, created_at ASC",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok(CheckPrintQueueItem {
                    id: r.get(0)?,
                    source_type: r.get(1)?,
                    source_id: r.get(2)?,
                    bank_account_id: r.get(3)?,
                    payee_name: r.get(4)?,
                    payment_date: r.get(5)?,
                    amount_cents: r.get(6)?,
                    memo: r.get(7)?,
                    check_number: r.get(8)?,
                    status: r.get(9)?,
                    created_at: r.get(10)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn queue_check_for_print(
        &mut self,
        input: QueueCheckPrintInput,
    ) -> LedgerResult<CheckPrintQueueItem> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO check_print_queue
                 (id, source_type, source_id, bank_account_id, payee_name, payment_date, amount_cents, memo, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'QUEUED', ?9)",
                params![
                    id,
                    input.source_type,
                    input.source_id,
                    input.bank_account_id,
                    input.payee_name,
                    input.payment_date,
                    input.amount_cents,
                    input.memo,
                    now
                ],
            )
            .map_err(db_err)?;

        Ok(CheckPrintQueueItem {
            id,
            source_type: input.source_type,
            source_id: input.source_id,
            bank_account_id: input.bank_account_id,
            payee_name: input.payee_name,
            payment_date: input.payment_date,
            amount_cents: input.amount_cents,
            memo: input.memo,
            check_number: None,
            status: "QUEUED".into(),
            created_at: now,
        })
    }

    pub fn mark_checks_printed(
        &mut self,
        input: MarkChecksPrintedInput,
    ) -> LedgerResult<Vec<CheckPrintQueueItem>> {
        let mut next_num = input.starting_check_number;
        for id in &input.ids {
            let chk = next_num.to_string();
            self.sqlite
                .execute(
                    "UPDATE check_print_queue SET status = 'PRINTED', check_number = ?1 WHERE id = ?2",
                    params![chk, id],
                )
                .map_err(db_err)?;
            next_num += 1;
        }
        self.list_check_print_queue()
    }

    pub fn list_document_attachments(
        &self,
        entity_type: &str,
        entity_id: &str,
    ) -> LedgerResult<Vec<DocumentAttachment>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, entity_type, entity_id, file_name, mime_type, size_bytes, content_base64, notes, created_at
                 FROM document_attachments
                 WHERE entity_type = ?1 AND entity_id = ?2
                 ORDER BY created_at DESC",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map(params![entity_type, entity_id], |r| {
                Ok(DocumentAttachment {
                    id: r.get(0)?,
                    entity_type: r.get(1)?,
                    entity_id: r.get(2)?,
                    file_name: r.get(3)?,
                    mime_type: r.get(4)?,
                    size_bytes: r.get(5)?,
                    content_base64: r.get(6)?,
                    notes: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn add_document_attachment(
        &mut self,
        input: NewDocumentAttachmentInput,
    ) -> LedgerResult<DocumentAttachment> {
        if input.file_name.trim().is_empty() {
            return Err(LedgerError::Validation("File name is required".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let size_bytes = ((input.content_base64.len() * 3) / 4) as i64;
        self.sqlite
            .execute(
                "INSERT INTO document_attachments
                 (id, entity_type, entity_id, file_name, mime_type, size_bytes, content_base64, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    input.entity_type,
                    input.entity_id,
                    input.file_name,
                    input.mime_type,
                    size_bytes,
                    input.content_base64,
                    input.notes,
                    now
                ],
            )
            .map_err(db_err)?;

        Ok(DocumentAttachment {
            id,
            entity_type: input.entity_type,
            entity_id: input.entity_id,
            file_name: input.file_name,
            mime_type: input.mime_type,
            size_bytes,
            content_base64: input.content_base64,
            notes: input.notes,
            created_at: now,
        })
    }

    pub fn delete_document_attachment(&mut self, id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM document_attachments WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(())
    }

    pub fn get_form_template(&self, form_type: &str) -> LedgerResult<FormTemplateConfig> {
        let existing: Option<FormTemplateConfig> = self
            .sqlite
            .query_row(
                "SELECT form_type, company_display_name, header_note, footer_note, accent_color,
                        show_class_col, show_tax_col, show_balance_due, logo_data_url, updated_at
                 FROM form_templates WHERE form_type = ?1",
                params![form_type],
                |r| {
                    Ok(FormTemplateConfig {
                        form_type: r.get(0)?,
                        company_display_name: r.get(1)?,
                        header_note: r.get(2)?,
                        footer_note: r.get(3)?,
                        accent_color: r.get(4)?,
                        show_class_col: r.get::<_, i64>(5)? != 0,
                        show_tax_col: r.get::<_, i64>(6)? != 0,
                        show_balance_due: r.get::<_, i64>(7)? != 0,
                        logo_data_url: r.get(8)?,
                        updated_at: r.get(9)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;

        Ok(existing.unwrap_or_else(|| FormTemplateConfig {
            form_type: form_type.to_string(),
            company_display_name: String::new(),
            header_note: String::new(),
            footer_note: "Thank you for your business!".into(),
            accent_color: "#10b981".into(),
            show_class_col: true,
            show_tax_col: true,
            show_balance_due: true,
            logo_data_url: String::new(),
            updated_at: Utc::now().to_rfc3339(),
        }))
    }

    pub fn save_form_template(
        &mut self,
        input: FormTemplateConfig,
    ) -> LedgerResult<FormTemplateConfig> {
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO form_templates
                 (form_type, company_display_name, header_note, footer_note, accent_color,
                  show_class_col, show_tax_col, show_balance_due, logo_data_url, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(form_type) DO UPDATE SET
                   company_display_name = excluded.company_display_name,
                   header_note = excluded.header_note,
                   footer_note = excluded.footer_note,
                   accent_color = excluded.accent_color,
                   show_class_col = excluded.show_class_col,
                   show_tax_col = excluded.show_tax_col,
                   show_balance_due = excluded.show_balance_due,
                   logo_data_url = excluded.logo_data_url,
                   updated_at = excluded.updated_at",
                params![
                    input.form_type,
                    input.company_display_name,
                    input.header_note,
                    input.footer_note,
                    input.accent_color,
                    if input.show_class_col { 1 } else { 0 },
                    if input.show_tax_col { 1 } else { 0 },
                    if input.show_balance_due { 1 } else { 0 },
                    input.logo_data_url,
                    now
                ],
            )
            .map_err(db_err)?;
        self.get_form_template(&input.form_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{AccountSubtype, ChartTemplate};

    #[test]
    fn test_check_queue_attachments_and_templates() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Forms Co".into(),
                legal_name: "Forms Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let accounts = storage.list_accounts_with_balances(false, None).unwrap();
        let bank_id = accounts
            .iter()
            .find(|a| a.account.account_subtype == AccountSubtype::Bank)
            .unwrap()
            .account
            .id
            .clone();

        let q = storage
            .queue_check_for_print(QueueCheckPrintInput {
                source_type: "CHECK".into(),
                source_id: "chk-1".into(),
                bank_account_id: bank_id,
                payee_name: "Cloud Vendor".into(),
                payment_date: "2026-05-01".into(),
                amount_cents: 45000,
                memo: "May hosting".into(),
            })
            .unwrap();
        assert_eq!(q.status, "QUEUED");

        let printed = storage
            .mark_checks_printed(MarkChecksPrintedInput {
                ids: vec![q.id.clone()],
                starting_check_number: 1050,
            })
            .unwrap();
        assert_eq!(printed[0].status, "PRINTED");
        assert_eq!(printed[0].check_number.as_deref(), Some("1050"));

        let att = storage
            .add_document_attachment(NewDocumentAttachmentInput {
                entity_type: "INVOICE".into(),
                entity_id: "inv-1".into(),
                file_name: "receipt.pdf".into(),
                mime_type: "application/pdf".into(),
                content_base64: "JVBERi0xLjQK".into(),
                notes: "Signed".into(),
            })
            .unwrap();
        assert_eq!(
            storage.list_document_attachments("INVOICE", "inv-1").unwrap().len(),
            1
        );
        storage.delete_document_attachment(&att.id).unwrap();
        assert!(storage
            .list_document_attachments("INVOICE", "inv-1")
            .unwrap()
            .is_empty());

        let tpl = storage
            .save_form_template(FormTemplateConfig {
                form_type: "INVOICE".into(),
                company_display_name: "Forms Co Studio".into(),
                header_note: "Net 30".into(),
                footer_note: "Thanks!".into(),
                accent_color: "#0ea5e9".into(),
                show_class_col: true,
                show_tax_col: false,
                show_balance_due: true,
                logo_data_url: String::new(),
                updated_at: String::new(),
            })
            .unwrap();
        assert_eq!(tpl.company_display_name, "Forms Co Studio");
        assert!(!tpl.show_tax_col);
    }
}

