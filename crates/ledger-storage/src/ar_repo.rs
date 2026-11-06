use crate::LedgerStorage;
use chrono::{NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, ArAgingCustomerRow, ArAgingInvoiceRow, ArAgingReport,
    BankDeposit, CatalogItem, Customer, CustomerPayment, Invoice, InvoiceLine, InvoiceStatus,
    LedgerError, LedgerResult, NewAccountInput, NewBankDepositInput, NewCatalogItemInput,
    NewCustomerInput, NewCustomerPaymentInput, NewInvoiceInput, NewJournalEntryInput,
    NewJournalLineInput, PaymentAllocation, ReportEngine,
};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::str::FromStr;
use std::time::Instant;
use uuid::Uuid;

impl LedgerStorage {
    pub fn create_customer(&mut self, input: NewCustomerInput) -> LedgerResult<Customer> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Customer / Job name cannot be empty".to_string(),
            ));
        }

        let parent_id = input
            .parent_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let full_name = if let Some(ref pid) = parent_id {
            let parent_name: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT name FROM customers WHERE id = ?1",
                    params![pid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            match parent_name {
                Some(pn) if !name.contains(':') => format!("{}:{}", pn, name),
                _ => name.to_string(),
            }
        } else {
            name.to_string()
        };

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let terms = if input.terms.trim().is_empty() {
            "Net 30"
        } else {
            input.terms.trim()
        };

        self.sqlite
            .execute(
                "INSERT INTO customers (
                    id, name, company_name, parent_id, email, phone, billing_address,
                    terms, credit_limit_cents, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10)
                ON CONFLICT(name) DO UPDATE SET
                    company_name = excluded.company_name,
                    parent_id = excluded.parent_id,
                    email = excluded.email,
                    phone = excluded.phone,
                    billing_address = excluded.billing_address,
                    terms = excluded.terms,
                    credit_limit_cents = excluded.credit_limit_cents",
                params![
                    id,
                    full_name,
                    input.company_name.trim(),
                    parent_id,
                    input.email.trim(),
                    input.phone.trim(),
                    input.billing_address.trim(),
                    terms,
                    input.credit_limit_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to save customer: {}", e)))?;

        self.list_customers()?
            .into_iter()
            .find(|c| c.name == full_name)
            .ok_or_else(|| LedgerError::NotFound("Customer missing after save".to_string()))
    }

    pub fn create_catalog_item(&mut self, input: NewCatalogItemInput) -> LedgerResult<CatalogItem> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Item name cannot be empty".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339();
        let item_type = if input.item_type.trim().is_empty() {
            "SERVICE"
        } else {
            input.item_type.trim()
        };
        let income_account_id = input
            .income_account_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let expense_account_id = input
            .expense_account_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let asset_account_id = input
            .asset_account_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let existing_id = input
            .id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let resolved_id = if let Some(ref target_id) = existing_id {
            let updated = self
                .sqlite
                .execute(
                    "UPDATE items SET
                        name = ?1,
                        item_type = ?2,
                        description = ?3,
                        sales_price_cents = ?4,
                        purchase_cost_cents = ?5,
                        income_account_id = ?6,
                        expense_account_id = ?7,
                        asset_account_id = ?8,
                        is_taxable = ?9
                     WHERE id = ?10",
                    params![
                        name,
                        item_type,
                        input.description.trim(),
                        input.sales_price_cents,
                        input.purchase_cost_cents,
                        income_account_id,
                        expense_account_id,
                        asset_account_id,
                        if input.is_taxable { 1 } else { 0 },
                        target_id
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to update item: {}", e)))?;

            if updated > 0 {
                // Keep sub-ledger line item labels in sync when an item is renamed
                for tbl in &[
                    "invoice_lines",
                    "vendor_bill_lines",
                    "purchase_order_lines",
                    "estimate_lines",
                    "sales_receipt_lines",
                    "credit_memo_lines",
                ] {
                    let sql = format!("UPDATE {} SET item_name = ?1 WHERE item_id = ?2", tbl);
                    let _ = self.sqlite.execute(&sql, params![name, target_id]);
                }
                target_id.clone()
            } else {
                let id = Uuid::new_v4().to_string();
                self.sqlite
                    .execute(
                        "INSERT INTO items (
                            id, name, item_type, description, sales_price_cents, purchase_cost_cents,
                            income_account_id, expense_account_id, asset_account_id, is_taxable, is_active, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11)",
                        params![
                            id,
                            name,
                            item_type,
                            input.description.trim(),
                            input.sales_price_cents,
                            input.purchase_cost_cents,
                            income_account_id,
                            expense_account_id,
                            asset_account_id,
                            if input.is_taxable { 1 } else { 0 },
                            now
                        ],
                    )
                    .map_err(|e| LedgerError::Storage(format!("Failed to save item: {}", e)))?;
                id
            }
        } else {
            let id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO items (
                        id, name, item_type, description, sales_price_cents, purchase_cost_cents,
                        income_account_id, expense_account_id, asset_account_id, is_taxable, is_active, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11)
                    ON CONFLICT(name) DO UPDATE SET
                        item_type = excluded.item_type,
                        description = excluded.description,
                        sales_price_cents = excluded.sales_price_cents,
                        purchase_cost_cents = excluded.purchase_cost_cents,
                        income_account_id = excluded.income_account_id,
                        expense_account_id = excluded.expense_account_id,
                        asset_account_id = COALESCE(excluded.asset_account_id, items.asset_account_id),
                        is_taxable = excluded.is_taxable",
                    params![
                        id,
                        name,
                        item_type,
                        input.description.trim(),
                        input.sales_price_cents,
                        input.purchase_cost_cents,
                        income_account_id,
                        expense_account_id,
                        asset_account_id,
                        if input.is_taxable { 1 } else { 0 },
                        now
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to save item: {}", e)))?;

            self.sqlite
                .query_row("SELECT id FROM items WHERE name = ?1", params![name], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap_or(id)
        };

        if item_type.to_uppercase().contains("INVENTORY")
            || input.quantity_on_hand.is_some()
            || input.reorder_point.is_some()
        {
            let existing_stock: Option<(i64, i64, i64)> = self
                .sqlite
                .query_row(
                    "SELECT quantity_on_hand, reorder_point, average_cost_cents FROM inventory_item_stock WHERE item_id = ?1",
                    params![resolved_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let qty = input
                .quantity_on_hand
                .unwrap_or_else(|| existing_stock.map(|s| s.0).unwrap_or(0));
            let reorder_pt = input
                .reorder_point
                .unwrap_or_else(|| existing_stock.map(|s| s.1).unwrap_or(5));
            let avg_cost = if input.purchase_cost_cents > 0 {
                input.purchase_cost_cents
            } else {
                existing_stock
                    .map(|s| s.2)
                    .unwrap_or(input.purchase_cost_cents)
            };

            let _ = self.sqlite.execute(
                "INSERT OR REPLACE INTO inventory_item_stock (
                    item_id, quantity_on_hand, reorder_point, average_cost_cents, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![resolved_id, qty, reorder_pt, avg_cost, now],
            );
        }

        self.list_items()?
            .into_iter()
            .find(|i| i.id == resolved_id || i.name == name)
            .ok_or_else(|| LedgerError::NotFound("Item missing after save".to_string()))
    }

    pub fn next_invoice_number(&self) -> LedgerResult<String> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut candidate_num = 1001 + count;
        loop {
            let candidate = format!("INV-{}", candidate_num);
            let exists: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM invoices WHERE invoice_number = ?1",
                    params![candidate],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            if exists.is_none() {
                return Ok(candidate);
            }
            candidate_num += 1;
        }
    }

    pub(crate) fn resolve_or_create_system_account(
        &mut self,
        preferred_code: &str,
        fallback_name: &str,
        subtype: AccountSubtype,
    ) -> LedgerResult<String> {
        if let Some(id) = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE code = ?1 LIMIT 1",
                params![preferred_code],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
        {
            return Ok(id);
        }

        if let Some(id) = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE account_subtype = ?1 LIMIT 1",
                params![subtype.as_str()],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
        {
            return Ok(id);
        }

        let created = self.create_account(NewAccountInput {
            code: preferred_code.to_string(),
            name: fallback_name.to_string(),
            account_subtype: subtype,
            parent_id: None,
            description: format!("Auto-created {}", fallback_name),
            opening_balance_cents: 0,
            opening_balance_date: None,
        })?;
        Ok(created.account.id)
    }

    /// Creates a QuickBooks-style Customer Invoice and (if `post_immediately`) posts a balanced
    /// double-entry `INVOICE` journal entry (Debit A/R, Credit Revenue & Sales Tax Payable).
    pub fn create_invoice(&mut self, input: NewInvoiceInput) -> LedgerResult<Invoice> {
        validate_iso_date(&input.invoice_date)?;
        validate_iso_date(&input.due_date)?;

        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Invoice must contain at least one line item".to_string(),
            ));
        }

        let customer: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![input.customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", input.customer_id))
            })?;

        let invoice_number = match input.invoice_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_invoice_number()?,
        };

        let ar_account_id = match input.ar_account_id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => self.resolve_or_create_system_account(
                "1100",
                "Accounts Receivable (A/R)",
                AccountSubtype::AccountsReceivable,
            )?,
        };

        let default_income_id = self.resolve_or_create_system_account(
            "4000",
            "Service & Consulting Revenue",
            AccountSubtype::Income,
        )?;

        let mut subtotal_cents = 0i64;
        let mut taxable_subtotal_cents = 0i64;
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for line in &input.lines {
            let amt = if line.amount_cents != 0 {
                line.amount_cents
            } else {
                (line.quantity_hundredths * line.unit_price_cents) / 100
            };
            if amt <= 0 {
                return Err(LedgerError::Validation(
                    "Invoice line amount must be greater than $0.00".to_string(),
                ));
            }
            subtotal_cents += amt;
            if line.is_taxable {
                taxable_subtotal_cents += amt;
            }
            let inc_acc_id = line
                .income_account_id
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_income_id.clone());

            resolved_lines.push((line.clone(), amt, inc_acc_id));
        }

        let tax_rate_bps = input.tax_rate_bps.max(0);
        let tax_cents = (taxable_subtotal_cents * tax_rate_bps + 5000) / 10_000;
        let total_cents = subtotal_cents + tax_cents;

        let mut journal_entry_id: Option<String> = None;
        if input.post_immediately {
            let mut je_lines = Vec::with_capacity(resolved_lines.len() + 2);
            je_lines.push(NewJournalLineInput {
                account_id: ar_account_id.clone(),
                description: format!("Invoice {} — {}", invoice_number, customer.1),
                debit_cents: total_cents,
                credit_cents: 0,
            });

            for (line, amt, inc_acc_id) in &resolved_lines {
                let desc = if !line.description.trim().is_empty() {
                    format!("{} — {}", line.item_name.trim(), line.description.trim())
                } else {
                    line.item_name.trim().to_string()
                };
                je_lines.push(NewJournalLineInput {
                    account_id: inc_acc_id.clone(),
                    description: desc,
                    debit_cents: 0,
                    credit_cents: *amt,
                });
            }

            if tax_cents > 0 {
                let sales_tax_acc_id = self.resolve_or_create_system_account(
                    "2200",
                    "Sales Tax Payable",
                    AccountSubtype::OtherCurrentLiability,
                )?;
                je_lines.push(NewJournalLineInput {
                    account_id: sales_tax_acc_id,
                    description: format!("Sales tax on {}", invoice_number),
                    debit_cents: 0,
                    credit_cents: tax_cents,
                });
            }

            let memo = if input.memo.trim().is_empty() {
                format!("Invoice {} — {}", invoice_number, customer.1)
            } else {
                format!(
                    "Invoice {} — {} ({})",
                    invoice_number,
                    customer.1,
                    input.memo.trim()
                )
            };

            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: input.invoice_date.trim().to_string(),
                memo,
                post_immediately: true,
                source_type: Some("INVOICE".to_string()),
                lines: je_lines,
            })?;
            journal_entry_id = Some(je.id);
        }

        let invoice_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let status = if input.post_immediately {
            InvoiceStatus::Open
        } else {
            InvoiceStatus::Draft
        };
        let terms = if input.terms.trim().is_empty() {
            "Net 30"
        } else {
            input.terms.trim()
        };

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO invoices (
                    id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                    terms, status, ar_account_id, memo, customer_message,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    amount_paid_cents, balance_due_cents, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, ?15, ?16, ?17)",
                params![
                    invoice_id,
                    invoice_number,
                    customer.0,
                    customer.1,
                    input.invoice_date.trim(),
                    input.due_date.trim(),
                    terms,
                    status.as_str(),
                    ar_account_id,
                    input.memo.trim(),
                    input.customer_message.trim(),
                    subtotal_cents,
                    tax_rate_bps,
                    tax_cents,
                    total_cents,
                    journal_entry_id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to insert invoice: {}", e)))?;

            for (idx, (line, amt, inc_acc_id)) in resolved_lines.iter().enumerate() {
                tx.execute(
                    "INSERT INTO invoice_lines (
                        id, invoice_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        invoice_id,
                        (idx + 1) as i64,
                        line.item_id,
                        line.item_name.trim(),
                        line.description.trim(),
                        line.quantity_hundredths.max(1),
                        line.unit_price_cents,
                        amt,
                        inc_acc_id,
                        line.class_name,
                        if line.is_taxable { 1 } else { 0 }
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to insert invoice line: {}", e)))?;
            }

            Self::record_audit(
                &tx,
                "INVOICE_CREATED",
                "INVOICE",
                &invoice_id,
                &format!(
                    "Created {} {} for {} (Total: ${:.2})",
                    status.as_str(),
                    invoice_number,
                    customer.1,
                    (total_cents as f64) / 100.0
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.get_invoice(&invoice_id)
    }

    pub fn get_invoice(&self, invoice_id: &str) -> LedgerResult<Invoice> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                        terms, status, ar_account_id, memo, customer_message,
                        subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                        amount_paid_cents, balance_due_cents, journal_entry_id, created_at
                 FROM invoices WHERE id = ?1",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut inv = stmt
            .query_row(params![invoice_id], |row| {
                let status_str: String = row.get(7)?;
                Ok(Invoice {
                    id: row.get(0)?,
                    invoice_number: row.get(1)?,
                    customer_id: row.get(2)?,
                    customer_name: row.get(3)?,
                    invoice_date: row.get(4)?,
                    due_date: row.get(5)?,
                    terms: row.get(6)?,
                    status: InvoiceStatus::from_str(&status_str).unwrap_or(InvoiceStatus::Open),
                    ar_account_id: row.get(8)?,
                    memo: row.get(9)?,
                    customer_message: row.get(10)?,
                    subtotal_cents: row.get(11)?,
                    tax_rate_bps: row.get(12)?,
                    tax_cents: row.get(13)?,
                    total_cents: row.get(14)?,
                    amount_paid_cents: row.get(15)?,
                    balance_due_cents: row.get(16)?,
                    journal_entry_id: row.get(17)?,
                    created_at: row.get(18)?,
                    lines: Vec::new(),
                })
            })
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| LedgerError::NotFound(format!("Invoice '{}' not found", invoice_id)))?;

        let mut l_stmt = self
            .sqlite
            .prepare(
                "SELECT il.id, il.invoice_id, il.line_number, il.item_id, il.item_name,
                        il.description, il.quantity_hundredths, il.unit_price_cents,
                        il.amount_cents, il.income_account_id, a.code, a.name,
                        il.class_name, il.is_taxable
                 FROM invoice_lines il
                 JOIN accounts a ON a.id = il.income_account_id
                 WHERE il.invoice_id = ?1
                 ORDER BY il.line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = l_stmt
            .query_map(params![invoice_id], |row| {
                Ok(InvoiceLine {
                    id: row.get(0)?,
                    invoice_id: row.get(1)?,
                    line_number: row.get::<_, i64>(2)? as usize,
                    item_id: row.get(3)?,
                    item_name: row.get(4)?,
                    description: row.get(5)?,
                    quantity_hundredths: row.get(6)?,
                    unit_price_cents: row.get(7)?,
                    amount_cents: row.get(8)?,
                    income_account_id: row.get(9)?,
                    income_account_code: row.get(10)?,
                    income_account_name: row.get(11)?,
                    class_name: row.get(12)?,
                    is_taxable: row.get::<_, i64>(13)? != 0,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for r in rows {
            inv.lines
                .push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        Ok(inv)
    }

    pub fn list_invoices(
        &self,
        customer_id: Option<&str>,
        status_filter: Option<&str>,
    ) -> LedgerResult<Vec<Invoice>> {
        let cust_param = customer_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let status_param = status_filter
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty() && s != "ALL");

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id FROM invoices
                 WHERE (?1 IS NULL OR customer_id = ?1)
                   AND (?2 IS NULL OR status = ?2 OR (?2 = 'UNPAID' AND status IN ('OPEN', 'PARTIAL')))
                 ORDER BY invoice_date DESC, invoice_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let ids: Vec<String> = stmt
            .query_map(params![cust_param, status_param], |row| row.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.get_invoice(&id)?);
        }
        Ok(out)
    }

    /// Records a Customer Payment ("Receive Payments"), posts a balanced `PAYMENT` Journal Entry
    /// (Debit `Undeposited Funds` or Bank, Credit `Accounts Receivable`), and updates each allocated Invoice's open balance.
    pub fn receive_customer_payment(
        &mut self,
        input: NewCustomerPaymentInput,
    ) -> LedgerResult<CustomerPayment> {
        validate_iso_date(&input.payment_date)?;

        if input.allocations.is_empty() {
            return Err(LedgerError::Validation(
                "Select at least one open invoice to apply this customer payment".to_string(),
            ));
        }

        let customer: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![input.customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", input.customer_id))
            })?;

        let deposit_to_account_id = match input.deposit_to_account_id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => self.resolve_or_create_system_account(
                "1200",
                "Undeposited Funds",
                AccountSubtype::OtherCurrentAsset,
            )?,
        };

        let ar_account_id = self.resolve_or_create_system_account(
            "1100",
            "Accounts Receivable (A/R)",
            AccountSubtype::AccountsReceivable,
        )?;

        let mut total_amount_cents = 0i64;
        let mut resolved_allocs = Vec::with_capacity(input.allocations.len());

        for alloc in &input.allocations {
            if alloc.amount_cents <= 0 {
                continue;
            }
            let inv = self.get_invoice(&alloc.invoice_id)?;
            if inv.customer_id != customer.0 {
                return Err(LedgerError::Validation(format!(
                    "Invoice {} belongs to {}, not {}",
                    inv.invoice_number, inv.customer_name, customer.1
                )));
            }
            if alloc.amount_cents > inv.balance_due_cents {
                return Err(LedgerError::Validation(format!(
                    "Payment allocation (${:.2}) exceeds open balance (${:.2}) on {}",
                    (alloc.amount_cents as f64) / 100.0,
                    (inv.balance_due_cents as f64) / 100.0,
                    inv.invoice_number
                )));
            }
            total_amount_cents += alloc.amount_cents;
            resolved_allocs.push((inv, alloc.amount_cents));
        }

        if total_amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Total customer payment amount must be greater than $0.00".to_string(),
            ));
        }

        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM customer_payments", [], |r| r.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let payment_number = format!("PMT-{:04}", count + 1);

        let inv_list_str = resolved_allocs
            .iter()
            .map(|(inv, _)| inv.invoice_number.as_str())
            .collect::<Vec<_>>()
            .join(", ");

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Customer Payment {} from {} ({})",
                payment_number, customer.1, inv_list_str
            )
        } else {
            input.memo.trim().to_string()
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.payment_date.trim().to_string(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("PAYMENT".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: deposit_to_account_id.clone(),
                    description: format!(
                        "{} Ref #{} from {}",
                        input.payment_method.trim(),
                        input.reference_number.trim(),
                        customer.1
                    ),
                    debit_cents: total_amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: ar_account_id,
                    description: format!("Applied to {}", inv_list_str),
                    debit_cents: 0,
                    credit_cents: total_amount_cents,
                },
            ],
        })?;

        let payment_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO customer_payments (
                    id, payment_number, customer_id, customer_name, payment_date,
                    payment_method, reference_number, deposit_to_account_id,
                    total_amount_cents, memo, journal_entry_id, bank_deposit_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, ?12)",
                params![
                    payment_id,
                    payment_number,
                    customer.0,
                    customer.1,
                    input.payment_date.trim(),
                    input.payment_method.trim(),
                    input.reference_number.trim(),
                    deposit_to_account_id,
                    total_amount_cents,
                    memo,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for (inv, alloc_cents) in &resolved_allocs {
                tx.execute(
                    "INSERT INTO payment_allocations (
                        id, payment_id, invoice_id, invoice_number, amount_cents
                    ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        Uuid::new_v4().to_string(),
                        payment_id,
                        inv.id,
                        inv.invoice_number,
                        alloc_cents
                    ],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

                let new_paid = inv.amount_paid_cents + alloc_cents;
                let new_balance = (inv.total_cents - new_paid).max(0);
                let new_status = if new_balance == 0 {
                    InvoiceStatus::Paid
                } else {
                    InvoiceStatus::Partial
                };

                tx.execute(
                    "UPDATE invoices
                     SET amount_paid_cents = ?1, balance_due_cents = ?2, status = ?3
                     WHERE id = ?4",
                    params![new_paid, new_balance, new_status.as_str(), inv.id],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            }

            Self::record_audit(
                &tx,
                "CUSTOMER_PAYMENT_RECEIVED",
                "CUSTOMER_PAYMENT",
                &payment_id,
                &format!(
                    "Received {} (${:.2}) from {} for {}",
                    payment_number,
                    (total_amount_cents as f64) / 100.0,
                    customer.1,
                    inv_list_str
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_customer_payments(false)?
            .into_iter()
            .find(|p| p.id == payment_id)
            .ok_or_else(|| LedgerError::NotFound("Payment missing after save".to_string()))
    }

    pub fn list_customer_payments(
        &self,
        undeposited_only: bool,
    ) -> LedgerResult<Vec<CustomerPayment>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT cp.id, cp.payment_number, cp.customer_id, cp.customer_name,
                        cp.payment_date, cp.payment_method, cp.reference_number,
                        cp.deposit_to_account_id, a.name, cp.total_amount_cents,
                        cp.memo, cp.journal_entry_id, cp.bank_deposit_id, cp.created_at,
                        a.code
                 FROM customer_payments cp
                 JOIN accounts a ON a.id = cp.deposit_to_account_id
                 ORDER BY cp.payment_date DESC, cp.payment_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                let acc_code: String = row.get(14)?;
                let acc_name: String = row.get(8)?;
                Ok((
                    CustomerPayment {
                        id: row.get(0)?,
                        payment_number: row.get(1)?,
                        customer_id: row.get(2)?,
                        customer_name: row.get(3)?,
                        payment_date: row.get(4)?,
                        payment_method: row.get(5)?,
                        reference_number: row.get(6)?,
                        deposit_to_account_id: row.get(7)?,
                        deposit_to_account_name: format!("{} · {}", acc_code, acc_name),
                        total_amount_cents: row.get(9)?,
                        memo: row.get(10)?,
                        journal_entry_id: row.get(11)?,
                        bank_deposit_id: row.get(12)?,
                        created_at: row.get(13)?,
                        allocations: Vec::new(),
                    },
                    acc_code,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            let (mut pmt, acc_code) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
            let is_undeposited = pmt.bank_deposit_id.is_none()
                && (acc_code == "1200"
                    || pmt
                        .deposit_to_account_name
                        .to_lowercase()
                        .contains("undeposited"));

            if undeposited_only && !is_undeposited {
                continue;
            }

            let mut alloc_stmt = self
                .sqlite
                .prepare(
                    "SELECT id, payment_id, invoice_id, invoice_number, amount_cents
                     FROM payment_allocations WHERE payment_id = ?1",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let allocs = alloc_stmt
                .query_map(params![pmt.id], |arow| {
                    Ok(PaymentAllocation {
                        id: arow.get(0)?,
                        payment_id: arow.get(1)?,
                        invoice_id: arow.get(2)?,
                        invoice_number: arow.get(3)?,
                        amount_cents: arow.get(4)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for a in allocs {
                pmt.allocations
                    .push(a.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
            out.push(pmt);
        }

        Ok(out)
    }

    /// Groups one or more Customer Payments sitting in `1200 · Undeposited Funds` into a single
    /// Bank Deposit ("Make Deposits") and posts a balanced `DEPOSIT` Journal Entry.
    pub fn create_bank_deposit(&mut self, input: NewBankDepositInput) -> LedgerResult<BankDeposit> {
        validate_iso_date(&input.deposit_date)?;

        if input.payment_ids.is_empty() {
            return Err(LedgerError::Validation(
                "Select at least one Undeposited Funds payment to include in the deposit"
                    .to_string(),
            ));
        }

        let all_pmts = self.list_customer_payments(false)?;
        let mut selected_pmts = Vec::with_capacity(input.payment_ids.len());
        let mut gross_deposit_cents = 0i64;

        for pid in &input.payment_ids {
            let pmt = all_pmts
                .iter()
                .find(|p| &p.id == pid)
                .ok_or_else(|| LedgerError::NotFound(format!("Payment '{}' not found", pid)))?;
            if pmt.bank_deposit_id.is_some() {
                return Err(LedgerError::Validation(format!(
                    "Payment {} has already been deposited",
                    pmt.payment_number
                )));
            }
            gross_deposit_cents += pmt.total_amount_cents;
            selected_pmts.push(pmt.clone());
        }

        let fee_cents = input.fee_cents.max(0);
        if fee_cents >= gross_deposit_cents {
            return Err(LedgerError::Validation(
                "Processing fee cannot exceed gross deposit amount".to_string(),
            ));
        }
        let net_deposit_cents = gross_deposit_cents - fee_cents;

        let undeposited_account_id = selected_pmts[0].deposit_to_account_id.clone();

        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM bank_deposits", [], |r| r.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let deposit_number = format!("DEP-{:04}", count + 1);

        let mut je_lines = vec![NewJournalLineInput {
            account_id: input.bank_account_id.trim().to_string(),
            description: format!(
                "Batch bank deposit {} ({} payments)",
                deposit_number,
                selected_pmts.len()
            ),
            debit_cents: net_deposit_cents,
            credit_cents: 0,
        }];

        let resolved_fee_acc = if fee_cents > 0 {
            let f_id = match input.fee_account_id {
                Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => self.resolve_or_create_system_account(
                    "6050",
                    "Bank Charges & Processing Fees",
                    AccountSubtype::Expense,
                )?,
            };
            je_lines.push(NewJournalLineInput {
                account_id: f_id.clone(),
                description: format!("Merchant / deposit fee on {}", deposit_number),
                debit_cents: fee_cents,
                credit_cents: 0,
            });
            Some(f_id)
        } else {
            None
        };

        je_lines.push(NewJournalLineInput {
            account_id: undeposited_account_id,
            description: format!(
                "Clear {} payments from Undeposited Funds",
                selected_pmts.len()
            ),
            debit_cents: 0,
            credit_cents: gross_deposit_cents,
        });

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Bank Deposit {} ({} customer payments)",
                deposit_number,
                selected_pmts.len()
            )
        } else {
            input.memo.trim().to_string()
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.deposit_date.trim().to_string(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("DEPOSIT".to_string()),
            lines: je_lines,
        })?;

        let deposit_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO bank_deposits (
                    id, deposit_number, deposit_date, bank_account_id, memo,
                    gross_deposit_cents, fee_account_id, fee_cents, net_deposit_cents,
                    journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    deposit_id,
                    deposit_number,
                    input.deposit_date.trim(),
                    input.bank_account_id.trim(),
                    memo,
                    gross_deposit_cents,
                    resolved_fee_acc,
                    fee_cents,
                    net_deposit_cents,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for pmt in &selected_pmts {
                tx.execute(
                    "UPDATE customer_payments SET bank_deposit_id = ?1 WHERE id = ?2",
                    params![deposit_id, pmt.id],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            }

            Self::record_audit(
                &tx,
                "BANK_DEPOSIT_RECORDED",
                "BANK_DEPOSIT",
                &deposit_id,
                &format!(
                    "Recorded {} (${:.2} net across {} payments)",
                    deposit_number,
                    (net_deposit_cents as f64) / 100.0,
                    selected_pmts.len()
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_bank_deposits()?
            .into_iter()
            .find(|d| d.id == deposit_id)
            .ok_or_else(|| LedgerError::NotFound("Bank deposit missing after save".to_string()))
    }

    pub fn list_bank_deposits(&self) -> LedgerResult<Vec<BankDeposit>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT bd.id, bd.deposit_number, bd.deposit_date, bd.bank_account_id,
                        a.code, a.name, bd.memo, bd.gross_deposit_cents,
                        bd.fee_account_id, bd.fee_cents, bd.net_deposit_cents,
                        bd.journal_entry_id, bd.created_at
                 FROM bank_deposits bd
                 JOIN accounts a ON a.id = bd.bank_account_id
                 ORDER BY bd.deposit_date DESC, bd.deposit_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                let code: String = row.get(4)?;
                let name: String = row.get(5)?;
                Ok(BankDeposit {
                    id: row.get(0)?,
                    deposit_number: row.get(1)?,
                    deposit_date: row.get(2)?,
                    bank_account_id: row.get(3)?,
                    bank_account_name: format!("{} · {}", code, name),
                    memo: row.get(6)?,
                    gross_deposit_cents: row.get(7)?,
                    fee_account_id: row.get(8)?,
                    fee_cents: row.get(9)?,
                    net_deposit_cents: row.get(10)?,
                    journal_entry_id: row.get(11)?,
                    payment_ids: Vec::new(),
                    created_at: row.get(12)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            let mut dep = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
            let mut p_stmt = self
                .sqlite
                .prepare("SELECT id FROM customer_payments WHERE bank_deposit_id = ?1")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let pids: Vec<String> = p_stmt
                .query_map(params![dep.id], |prow| prow.get(0))
                .map_err(|e| LedgerError::Storage(e.to_string()))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            dep.payment_ids = pids;
            out.push(dep);
        }

        Ok(out)
    }

    /// Generates the Accounts Receivable (A/R) Aging Summary & Detail report as of `as_of_date`
    /// using either `ReportEngine::Sqlite` or `ReportEngine::DuckDb`.
    pub fn get_ar_aging_report(
        &self,
        as_of_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<ArAgingReport> {
        let target_date = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date)?;
            as_of_date.trim().to_string()
        };

        let raw_invoices = match engine {
            ReportEngine::Sqlite => self.query_open_invoices_sqlite(&target_date)?,
            ReportEngine::DuckDb => self.query_open_invoices_duckdb(&target_date)?,
        };

        let (raw_rows, execution_time_us) = raw_invoices;
        let parsed_as_of = NaiveDate::parse_from_str(&target_date, "%Y-%m-%d").unwrap_or_else(|_| {
            NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
        });

        let mut invoice_rows = Vec::with_capacity(raw_rows.len());
        let mut by_customer: HashMap<String, ArAgingCustomerRow> = HashMap::new();

        let mut total_current_cents = 0i64;
        let mut total_1_30_cents = 0i64;
        let mut total_31_60_cents = 0i64;
        let mut total_61_90_cents = 0i64;
        let mut total_over_90_cents = 0i64;

        for (id, inv_num, cust_id, cust_name, inv_date, due_date, total_cents, balance_due_cents) in
            raw_rows
        {
            let parsed_due = NaiveDate::parse_from_str(&due_date, "%Y-%m-%d")
                .unwrap_or(parsed_as_of);
            let days_past_due = (parsed_as_of - parsed_due).num_days();

            let bucket = if days_past_due <= 0 {
                total_current_cents += balance_due_cents;
                "CURRENT"
            } else if days_past_due <= 30 {
                total_1_30_cents += balance_due_cents;
                "1_30"
            } else if days_past_due <= 60 {
                total_31_60_cents += balance_due_cents;
                "31_60"
            } else if days_past_due <= 90 {
                total_61_90_cents += balance_due_cents;
                "61_90"
            } else {
                total_over_90_cents += balance_due_cents;
                "OVER_90"
            };

            let cust_entry = by_customer
                .entry(cust_id.clone())
                .or_insert_with(|| ArAgingCustomerRow {
                    customer_id: cust_id.clone(),
                    customer_name: cust_name.clone(),
                    current_cents: 0,
                    days_1_30_cents: 0,
                    days_31_60_cents: 0,
                    days_61_90_cents: 0,
                    over_90_cents: 0,
                    total_balance_cents: 0,
                });

            match bucket {
                "CURRENT" => cust_entry.current_cents += balance_due_cents,
                "1_30" => cust_entry.days_1_30_cents += balance_due_cents,
                "31_60" => cust_entry.days_31_60_cents += balance_due_cents,
                "61_90" => cust_entry.days_61_90_cents += balance_due_cents,
                _ => cust_entry.over_90_cents += balance_due_cents,
            }
            cust_entry.total_balance_cents += balance_due_cents;

            invoice_rows.push(ArAgingInvoiceRow {
                invoice_id: id,
                invoice_number: inv_num,
                customer_id: cust_id,
                customer_name: cust_name,
                invoice_date: inv_date,
                due_date,
                days_past_due,
                bucket: bucket.to_string(),
                total_cents,
                balance_due_cents,
            });
        }

        let mut customer_rows: Vec<ArAgingCustomerRow> = by_customer.into_values().collect();
        customer_rows.sort_by(|a, b| a.customer_name.cmp(&b.customer_name));

        let grand_total_cents = total_current_cents
            + total_1_30_cents
            + total_31_60_cents
            + total_61_90_cents
            + total_over_90_cents;

        Ok(ArAgingReport {
            engine,
            as_of_date: target_date,
            execution_time_us,
            customer_rows,
            invoice_rows,
            total_current_cents,
            total_1_30_cents,
            total_31_60_cents,
            total_61_90_cents,
            total_over_90_cents,
            grand_total_cents,
        })
    }

    #[allow(clippy::type_complexity)]
    fn query_open_invoices_sqlite(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<(
        Vec<(String, String, String, String, String, String, i64, i64)>,
        u64,
    )> {
        let timer = Instant::now();
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                        total_cents, balance_due_cents
                 FROM invoices
                 WHERE status IN ('OPEN', 'PARTIAL')
                   AND balance_due_cents > 0
                   AND invoice_date <= ?1
                 ORDER BY due_date ASC, invoice_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![as_of_date], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok((out, timer.elapsed().as_micros() as u64))
    }

    #[allow(clippy::type_complexity)]
    fn query_open_invoices_duckdb(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<(
        Vec<(String, String, String, String, String, String, i64, i64)>,
        u64,
    )> {
        self.sync_sqlite_to_duckdb()?;
        let timer = Instant::now();

        let mut stmt = self
            .duckdb
            .prepare(
                "SELECT id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                        total_cents, balance_due_cents
                 FROM invoices
                 WHERE status IN ('OPEN', 'PARTIAL')
                   AND balance_due_cents > 0
                   AND invoice_date <= ?
                 ORDER BY due_date ASC, invoice_number ASC",
            )
            .map_err(|e| LedgerError::Storage(format!("DuckDB AR aging prepare: {}", e)))?;

        let rows = stmt
            .query_map(duckdb::params![as_of_date], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(format!("DuckDB AR aging query: {}", e)))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok((out, timer.elapsed().as_micros() as u64))
    }
}

