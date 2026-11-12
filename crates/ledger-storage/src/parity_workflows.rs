use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, AccountSubtype, BillableCostCandidate, CustomerRefund, ItemReceipt,
    ItemReceiptLine, LedgerError, LedgerResult, NewAccountInput, NewCustomerRefundInput,
    NewItemReceiptInput, NewJournalEntryInput, NewJournalLineInput, NewVendorBillInput,
    NewVendorBillLineInput, VendorBill,
};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

impl LedgerStorage {
    fn resolve_or_create_accrued_ap_account(&mut self) -> LedgerResult<String> {
        let existing: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE code = '2150' AND is_active = 1 LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if let Some(id) = existing {
            return Ok(id);
        }

        let created = self.create_account(NewAccountInput {
            code: "2150".into(),
            name: "Accrued Accounts Payable (Item Receipts)".into(),
            account_subtype: AccountSubtype::OtherCurrentLiability,
            parent_id: None,
            description: "Unbilled inventory receipts awaiting vendor bill".into(),
            opening_balance_cents: 0,
            opening_balance_date: None,
        })?;
        Ok(created.account.id)
    }

    pub fn list_item_receipts(&self) -> LedgerResult<Vec<ItemReceipt>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, receipt_number, vendor_id, vendor_name, po_id, receipt_date, ref_no,
                        memo, status, total_cents, converted_bill_id, journal_entry_id, created_at
                 FROM item_receipts
                 ORDER BY receipt_date DESC, receipt_number DESC",
            )
            .map_err(db_err)?;

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT id, receipt_id, line_number, po_line_id, item_id, item_name,
                        expense_account_id, description, quantity, unit_cost_cents, amount_cents
                 FROM item_receipt_lines
                 WHERE receipt_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(db_err)?;

        let mapped = stmt
            .query_map([], |r| {
                Ok(ItemReceipt {
                    id: r.get(0)?,
                    receipt_number: r.get(1)?,
                    vendor_id: r.get(2)?,
                    vendor_name: r.get(3)?,
                    po_id: r.get(4)?,
                    receipt_date: r.get(5)?,
                    ref_no: r.get(6)?,
                    memo: r.get(7)?,
                    status: r.get(8)?,
                    total_cents: r.get(9)?,
                    converted_bill_id: r.get(10)?,
                    journal_entry_id: r.get(11)?,
                    created_at: r.get(12)?,
                    lines: Vec::new(),
                })
            })
            .map_err(db_err)?;

        let mut receipts = Vec::new();
        for item in mapped {
            let mut rec = item.map_err(db_err)?;
            let line_rows = line_stmt
                .query_map(params![rec.id], |lr| {
                    Ok(ItemReceiptLine {
                        id: lr.get(0)?,
                        receipt_id: lr.get(1)?,
                        line_number: lr.get::<_, i64>(2)? as usize,
                        po_line_id: lr.get(3)?,
                        item_id: lr.get(4)?,
                        item_name: lr.get(5)?,
                        expense_account_id: lr.get(6)?,
                        description: lr.get(7)?,
                        quantity: lr.get(8)?,
                        unit_cost_cents: lr.get(9)?,
                        amount_cents: lr.get(10)?,
                    })
                })
                .map_err(db_err)?;
            for l in line_rows {
                rec.lines.push(l.map_err(db_err)?);
            }
            receipts.push(rec);
        }
        Ok(receipts)
    }

    pub fn create_item_receipt(&mut self, input: NewItemReceiptInput) -> LedgerResult<ItemReceipt> {
        validate_iso_date(&input.receipt_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Item Receipt requires at least one line".into(),
            ));
        }

        let vendor_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM vendors WHERE id = ?1",
                params![input.vendor_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound("Vendor not found".into()))?;

        let accrued_ap_id = self.resolve_or_create_accrued_ap_account()?;
        let receipt_number = match input.receipt_number {
            Some(ref n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => {
                let count: i64 = self
                    .sqlite
                    .query_row("SELECT COUNT(*) FROM item_receipts", [], |r| r.get(0))
                    .map_err(db_err)?;
                format!("IR-{:04}", count + 1)
            }
        };

        let mut total_cents = 0i64;
        let mut je_lines = Vec::new();
        let mut resolved_lines = Vec::new();
        let now = Utc::now().to_rfc3339();
        let receipt_id = Uuid::new_v4().to_string();

        for (idx, line) in input.lines.iter().enumerate() {
            let amt = line.quantity * line.unit_cost_cents;
            if amt <= 0 {
                return Err(LedgerError::Validation(
                    "Each Item Receipt line must have positive quantity and cost".into(),
                ));
            }
            total_cents += amt;

            let mut target_account_id = line.expense_account_id.clone();
            let mut item_name: Option<String> = None;

            if let Some(ref item_id) = line.item_id {
                let row: Option<(String, String, Option<String>)> = self
                    .sqlite
                    .query_row(
                        "SELECT name, item_type, asset_account_id FROM items WHERE id = ?1",
                        params![item_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(db_err)?;
                if let Some((iname, itype, asset_acct)) = row {
                    item_name = Some(iname);
                    if (itype == "INVENTORY_PART" || itype == "INVENTORY_ASSEMBLY")
                        && asset_acct.is_some()
                    {
                        target_account_id = asset_acct.unwrap();
                    }
                }
            }

            je_lines.push(NewJournalLineInput {
                account_id: target_account_id.clone(),
                description: format!("Item Receipt {} - {}", receipt_number, line.description),
                debit_cents: amt,
                credit_cents: 0,
            });

            resolved_lines.push(ItemReceiptLine {
                id: Uuid::new_v4().to_string(),
                receipt_id: receipt_id.clone(),
                line_number: idx + 1,
                po_line_id: line.po_line_id.clone(),
                item_id: line.item_id.clone(),
                item_name,
                expense_account_id: target_account_id,
                description: line.description.clone(),
                quantity: line.quantity,
                unit_cost_cents: line.unit_cost_cents,
                amount_cents: amt,
            });
        }

        je_lines.push(NewJournalLineInput {
            account_id: accrued_ap_id,
            description: format!("Accrued A/P for Item Receipt {}", receipt_number),
            debit_cents: 0,
            credit_cents: total_cents,
        });

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: Some(format!("JE-{}", receipt_number)),
            entry_date: input.receipt_date.clone(),
            memo: format!("Item Receipt {} ({})", receipt_number, vendor_name),
            post_immediately: true,
            source_type: Some("ITEM_RECEIPT".into()),
            lines: je_lines,
        })?;

        self.sqlite
            .execute(
                "INSERT INTO item_receipts
                 (id, receipt_number, vendor_id, vendor_name, po_id, receipt_date, ref_no, memo, status, total_cents, journal_entry_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'OPEN', ?9, ?10, ?11)",
                params![
                    receipt_id,
                    receipt_number,
                    input.vendor_id,
                    vendor_name,
                    input.po_id,
                    input.receipt_date,
                    input.ref_no,
                    input.memo,
                    total_cents,
                    je.id,
                    now
                ],
            )
            .map_err(db_err)?;

        for line in &resolved_lines {
            self.sqlite
                .execute(
                    "INSERT INTO item_receipt_lines
                     (id, receipt_id, line_number, po_line_id, item_id, item_name, expense_account_id, description, quantity, unit_cost_cents, amount_cents)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        line.id,
                        line.receipt_id,
                        line.line_number as i64,
                        line.po_line_id,
                        line.item_id,
                        line.item_name,
                        line.expense_account_id,
                        line.description,
                        line.quantity,
                        line.unit_cost_cents,
                        line.amount_cents
                    ],
                )
                .map_err(db_err)?;

            // Update inventory stock average cost and qty on hand
            if let Some(ref item_id) = line.item_id {
                let existing_stock: Option<(i64, i64)> = self
                    .sqlite
                    .query_row(
                        "SELECT quantity_on_hand, average_cost_cents FROM inventory_item_stock WHERE item_id = ?1",
                        params![item_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(db_err)?;
                if let Some((old_qty, old_cost)) = existing_stock {
                    let new_qty = old_qty + line.quantity;
                    let new_avg = if new_qty > 0 {
                        ((old_qty * old_cost) + (line.quantity * line.unit_cost_cents)) / new_qty
                    } else {
                        line.unit_cost_cents
                    };
                    self.sqlite
                        .execute(
                            "UPDATE inventory_item_stock SET quantity_on_hand = ?1, average_cost_cents = ?2, updated_at = ?3 WHERE item_id = ?4",
                            params![new_qty, new_avg, now, item_id],
                        )
                        .map_err(db_err)?;
                } else {
                    self.sqlite
                        .execute(
                            "INSERT INTO inventory_item_stock (item_id, quantity_on_hand, reorder_point, average_cost_cents, updated_at)
                             VALUES (?1, ?2, 5, ?3, ?4)",
                            params![item_id, line.quantity, line.unit_cost_cents, now],
                        )
                        .map_err(db_err)?;
                }
            }

            if let Some(ref po_line_id) = line.po_line_id {
                self.sqlite
                    .execute(
                        "UPDATE purchase_order_lines SET quantity_received = quantity_received + ?1 WHERE id = ?2",
                        params![line.quantity, po_line_id],
                    )
                    .map_err(db_err)?;
            }
        }

        if let Some(ref po_id) = input.po_id {
            let (ordered, received): (i64, i64) = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(quantity), 0), COALESCE(SUM(quantity_received), 0) FROM purchase_order_lines WHERE po_id = ?1",
                    params![po_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(db_err)?;
            let new_status = if received >= ordered && ordered > 0 {
                "RECEIVED"
            } else if received > 0 {
                "PARTIAL"
            } else {
                "OPEN"
            };
            self.sqlite
                .execute(
                    "UPDATE purchase_orders SET status = ?1 WHERE id = ?2",
                    params![new_status, po_id],
                )
                .map_err(db_err)?;
        }

        Self::record_audit(
            &self.sqlite,
            "CREATE",
            "ITEM_RECEIPT",
            &receipt_id,
            &format!("Created Item Receipt {} for {}", receipt_number, vendor_name),
        )?;

        Ok(ItemReceipt {
            id: receipt_id,
            receipt_number,
            vendor_id: input.vendor_id,
            vendor_name,
            po_id: input.po_id,
            receipt_date: input.receipt_date,
            ref_no: input.ref_no,
            memo: input.memo,
            status: "OPEN".into(),
            total_cents,
            converted_bill_id: None,
            journal_entry_id: je.id,
            created_at: now,
            lines: resolved_lines,
        })
    }

    pub fn convert_item_receipt_to_bill(
        &mut self,
        receipt_id: &str,
        bill_date: &str,
        due_date: &str,
    ) -> LedgerResult<VendorBill> {
        validate_iso_date(bill_date)?;
        validate_iso_date(due_date)?;

        let receipts = self.list_item_receipts()?;
        let receipt = receipts
            .into_iter()
            .find(|r| r.id == receipt_id)
            .ok_or_else(|| LedgerError::NotFound("Item Receipt not found".into()))?;

        if receipt.status == "BILLED" {
            return Err(LedgerError::Conflict(
                "Item Receipt has already been converted to a Bill".into(),
            ));
        }

        let accrued_ap_id = self.resolve_or_create_accrued_ap_account()?;
        let bill = self.create_vendor_bill(NewVendorBillInput {
            bill_number: None,
            vendor_id: receipt.vendor_id.clone(),
            ref_no: if receipt.ref_no.is_empty() {
                receipt.receipt_number.clone()
            } else {
                receipt.ref_no.clone()
            },
            bill_date: bill_date.to_string(),
            due_date: due_date.to_string(),
            terms: "Net 30".into(),
            ap_account_id: None,
            memo: format!("Converted from Item Receipt {}", receipt.receipt_number),
            lines: vec![NewVendorBillLineInput {
                expense_account_id: accrued_ap_id,
                item_id: None,
                item_name: None,
                description: format!(
                    "Clear Accrued A/P for Item Receipt {}",
                    receipt.receipt_number
                ),
                amount_cents: receipt.total_cents,
                customer_job_id: None,
                is_billable: false,
                class_name: None,
            }],
        })?;

        self.sqlite
            .execute(
                "UPDATE item_receipts SET status = 'BILLED', converted_bill_id = ?1 WHERE id = ?2",
                params![bill.id, receipt_id],
            )
            .map_err(db_err)?;

        Ok(bill)
    }

    pub fn list_customer_refunds(&self) -> LedgerResult<Vec<CustomerRefund>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, refund_number, customer_id, customer_name, refund_date, payment_account_id,
                        payment_method, credit_memo_id, memo, amount_cents, journal_entry_id, created_at
                 FROM customer_refunds
                 ORDER BY refund_date DESC, refund_number DESC",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok(CustomerRefund {
                    id: r.get(0)?,
                    refund_number: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    refund_date: r.get(4)?,
                    payment_account_id: r.get(5)?,
                    payment_method: r.get(6)?,
                    credit_memo_id: r.get(7)?,
                    memo: r.get(8)?,
                    amount_cents: r.get(9)?,
                    journal_entry_id: r.get(10)?,
                    created_at: r.get(11)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn create_customer_refund(
        &mut self,
        input: NewCustomerRefundInput,
    ) -> LedgerResult<CustomerRefund> {
        validate_iso_date(&input.refund_date)?;
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Refund amount must be positive".into(),
            ));
        }

        let customer_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM customers WHERE id = ?1",
                params![input.customer_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound("Customer not found".into()))?;

        let ar_account_id: String = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE account_subtype = ?1 AND is_active = 1 ORDER BY code ASC LIMIT 1",
                params![AccountSubtype::AccountsReceivable.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound("Accounts Receivable account not found".into()))?;

        let refund_number = match input.refund_number {
            Some(ref n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => {
                let count: i64 = self
                    .sqlite
                    .query_row("SELECT COUNT(*) FROM customer_refunds", [], |r| r.get(0))
                    .map_err(db_err)?;
                format!("REF-{:04}", count + 1)
            }
        };

        let refund_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: Some(format!("JE-{}", refund_number)),
            entry_date: input.refund_date.clone(),
            memo: format!("Customer Refund {} ({})", refund_number, customer_name),
            post_immediately: true,
            source_type: Some("CUSTOMER_REFUND".into()),
            lines: vec![
                NewJournalLineInput {
                    account_id: ar_account_id,
                    description: format!("Refund {} to {}", refund_number, customer_name),
                    debit_cents: input.amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.payment_account_id.clone(),
                    description: format!("Refund {} payout", refund_number),
                    debit_cents: 0,
                    credit_cents: input.amount_cents,
                },
            ],
        })?;

        self.sqlite
            .execute(
                "INSERT INTO customer_refunds
                 (id, refund_number, customer_id, customer_name, refund_date, payment_account_id, payment_method, credit_memo_id, memo, amount_cents, journal_entry_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    refund_id,
                    refund_number,
                    input.customer_id,
                    customer_name,
                    input.refund_date,
                    input.payment_account_id,
                    input.payment_method,
                    input.credit_memo_id,
                    input.memo,
                    input.amount_cents,
                    je.id,
                    now
                ],
            )
            .map_err(db_err)?;

        if let Some(ref cm_id) = input.credit_memo_id {
            let rem: Option<i64> = self
                .sqlite
                .query_row(
                    "SELECT remaining_credit_cents FROM credit_memos WHERE id = ?1",
                    params![cm_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if let Some(cur_rem) = rem {
                let next_rem = (cur_rem - input.amount_cents).max(0);
                let next_status = if next_rem == 0 { "APPLIED" } else { "OPEN" };
                self.sqlite
                    .execute(
                        "UPDATE credit_memos SET remaining_credit_cents = ?1, status = ?2 WHERE id = ?3",
                        params![next_rem, next_status, cm_id],
                    )
                    .map_err(db_err)?;
            }
        }

        Self::record_audit(
            &self.sqlite,
            "CREATE",
            "CUSTOMER_REFUND",
            &refund_id,
            &format!("Issued Customer Refund {} to {}", refund_number, customer_name),
        )?;

        Ok(CustomerRefund {
            id: refund_id,
            refund_number,
            customer_id: input.customer_id,
            customer_name,
            refund_date: input.refund_date,
            payment_account_id: input.payment_account_id,
            payment_method: input.payment_method,
            credit_memo_id: input.credit_memo_id,
            memo: input.memo,
            amount_cents: input.amount_cents,
            journal_entry_id: je.id,
            created_at: now,
        })
    }

    pub fn list_billable_costs_for_customer(
        &self,
        customer_id: &str,
    ) -> LedgerResult<Vec<BillableCostCandidate>> {
        let mut out = Vec::new();

        // Unbilled billable vendor bill lines
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT vb.id, vbl.id, vb.bill_number, vb.bill_date, vb.vendor_name, vbl.description, vbl.amount_cents
                     FROM vendor_bill_lines vbl
                     JOIN vendor_bills vb ON vb.id = vbl.bill_id
                     WHERE vbl.customer_job_id = ?1 AND vbl.is_billable = 1 AND vb.status != 'VOIDED'
                     ORDER BY vb.bill_date DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![customer_id], |r| {
                    Ok(BillableCostCandidate {
                        source_type: "VENDOR_BILL".into(),
                        source_id: r.get(0)?,
                        line_id: r.get(1)?,
                        doc_number: r.get(2)?,
                        tx_date: r.get(3)?,
                        vendor_or_worker: r.get(4)?,
                        description: r.get(5)?,
                        amount_cents: r.get(6)?,
                    })
                })
                .map_err(db_err)?;
            for item in mapped {
                out.push(item.map_err(db_err)?);
            }
        }

        // Unbilled billable check / CC lines
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT dd.id, ddl.id, dd.doc_number, dd.disbursement_date, dd.payee_name, ddl.description, ddl.amount_cents
                     FROM direct_disbursement_lines ddl
                     JOIN direct_disbursements dd ON dd.id = ddl.disbursement_id
                     WHERE ddl.customer_job_id = ?1 AND ddl.is_billable = 1
                     ORDER BY dd.disbursement_date DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![customer_id], |r| {
                    Ok(BillableCostCandidate {
                        source_type: "CHECK_OR_CC".into(),
                        source_id: r.get(0)?,
                        line_id: r.get(1)?,
                        doc_number: r.get(2)?,
                        tx_date: r.get(3)?,
                        vendor_or_worker: r.get(4)?,
                        description: r.get(5)?,
                        amount_cents: r.get(6)?,
                    })
                })
                .map_err(db_err)?;
            for item in mapped {
                out.push(item.map_err(db_err)?);
            }
        }

        // Unbilled time entries
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, activity_date, worker_name, description, (duration_minutes * hourly_rate_cents) / 60
                     FROM time_entries
                     WHERE customer_id = ?1 AND is_billable = 1 AND billing_status = 'UNBILLED'
                     ORDER BY activity_date DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![customer_id], |r| {
                    let id: String = r.get(0)?;
                    Ok(BillableCostCandidate {
                        source_type: "TIME_ACTIVITY".into(),
                        source_id: id.clone(),
                        line_id: id,
                        doc_number: "TIME".into(),
                        tx_date: r.get(1)?,
                        vendor_or_worker: r.get(2)?,
                        description: r.get(3)?,
                        amount_cents: r.get(4)?,
                    })
                })
                .map_err(db_err)?;
            for item in mapped {
                out.push(item.map_err(db_err)?);
            }
        }

        Ok(out)
    }

    pub fn process_due_memorized_transactions(&mut self, as_of_date: &str) -> LedgerResult<i64> {
        validate_iso_date(as_of_date)?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id FROM memorized_transactions
                 WHERE is_active = 1 AND auto_post = 1 AND next_due_date <= ?1
                 ORDER BY next_due_date ASC",
            )
            .map_err(db_err)?;
        let ids: Vec<String> = stmt
            .query_map(params![as_of_date], |r| r.get(0))
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut posted_count = 0i64;
        for id in ids {
            if self
                .post_memorized_transaction(&id, Some(as_of_date.to_string()))
                .is_ok()
            {
                posted_count += 1;
            }
        }
        Ok(posted_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{ChartTemplate, NewItemReceiptLineInput};

    #[test]
    fn test_item_receipt_to_bill_and_customer_refund() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Parity Workflows Co".into(),
                legal_name: "Parity Workflows Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::RetailBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let vendors = storage.list_vendors().unwrap();
        let customers = storage.list_customers().unwrap();
        let accounts = storage.list_accounts_with_balances(false, None).unwrap();
        let bank_id = accounts
            .iter()
            .find(|a| a.account.account_subtype == AccountSubtype::Bank)
            .unwrap()
            .account
            .id
            .clone();
        let exp_id = accounts
            .iter()
            .find(|a| a.account.account_subtype == AccountSubtype::CostOfGoodsSold)
            .unwrap()
            .account
            .id
            .clone();

        let receipt = storage
            .create_item_receipt(NewItemReceiptInput {
                receipt_number: None,
                vendor_id: vendors[0].id.clone(),
                po_id: None,
                receipt_date: "2026-04-10".into(),
                ref_no: "PACK-991".into(),
                memo: "Unbilled shipment".into(),
                lines: vec![NewItemReceiptLineInput {
                    po_line_id: None,
                    item_id: None,
                    expense_account_id: exp_id,
                    description: "Trail Tents".into(),
                    quantity: 2,
                    unit_cost_cents: 15000,
                }],
            })
            .unwrap();
        assert_eq!(receipt.total_cents, 30000);
        assert_eq!(receipt.status, "OPEN");

        let bill = storage
            .convert_item_receipt_to_bill(&receipt.id, "2026-04-12", "2026-05-12")
            .unwrap();
        assert_eq!(bill.total_cents, 30000);

        let updated_receipts = storage.list_item_receipts().unwrap();
        assert_eq!(updated_receipts[0].status, "BILLED");

        let refund = storage
            .create_customer_refund(NewCustomerRefundInput {
                refund_number: None,
                customer_id: customers[0].id.clone(),
                refund_date: "2026-04-15".into(),
                payment_account_id: bank_id,
                payment_method: "Check".into(),
                credit_memo_id: None,
                memo: "Overpayment refund".into(),
                amount_cents: 5000,
            })
            .unwrap();
        assert_eq!(refund.amount_cents, 5000);

        let due = storage.process_due_memorized_transactions("2026-12-31").unwrap();
        assert!(due >= 0);
    }
}
