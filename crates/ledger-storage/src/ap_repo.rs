use crate::LedgerStorage;
use chrono::{NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, ApAgingBillRow, ApAgingReport, ApAgingVendorRow, BillPaymentAllocation,
    BillStatus, DirectDisbursement, DirectDisbursementLine, LedgerError, LedgerResult,
    NewDirectDisbursementInput, NewJournalEntryInput, NewJournalLineInput, NewVendorBillInput,
    NewVendorBillPaymentInput, NewVendorInput, ReportEngine, Vendor, Vendor1099Report,
    Vendor1099Row, VendorBill, VendorBillLine, VendorBillPayment,
};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::str::FromStr;
use std::time::Instant;
use uuid::Uuid;

#[inline]
fn sql_err(e: rusqlite::Error) -> LedgerError {
    LedgerError::Storage(e.to_string())
}

impl LedgerStorage {
    pub fn create_vendor(&mut self, input: NewVendorInput) -> LedgerResult<Vendor> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Vendor name cannot be empty".to_string(),
            ));
        }
        let terms = if input.terms.trim().is_empty() {
            "Net 30".to_string()
        } else {
            input.terms.trim().to_string()
        };

        self.upsert_vendor(
            &name,
            input.company_name.trim(),
            input.email.trim(),
            input.phone.trim(),
            input.address.trim(),
            &terms,
            input.tax_id.trim(),
            input.is_1099_eligible,
        )
    }

    pub fn next_bill_number(&self) -> LedgerResult<String> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM vendor_bills", [], |r| r.get(0))
            .map_err(sql_err)?;
        Ok(format!("BILL-{:04}", count + 1001))
    }

    pub fn next_check_number(&self) -> LedgerResult<String> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM direct_disbursements", [], |r| r.get(0))
            .map_err(sql_err)?;
        Ok(format!("CHK-{:04}", count + 5001))
    }

    /// Records a QuickBooks-style Vendor Bill ("Enter Bills") and automatically posts
    /// a balanced double-entry Journal Entry (`Dr Expense/COGS/Asset lines`, `Cr Accounts Payable`).
    pub fn create_vendor_bill(&mut self, input: NewVendorBillInput) -> LedgerResult<VendorBill> {
        validate_iso_date(&input.bill_date)?;
        validate_iso_date(&input.due_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Vendor bill must contain at least one expense or item line.".to_string(),
            ));
        }

        let (vendor_id, vendor_name): (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM vendors WHERE id = ?1",
                params![input.vendor_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(sql_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Vendor '{}' not found", input.vendor_id))
            })?;

        let ap_account_id = match input.ap_account_id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => self
                .sqlite
                .query_row(
                    "SELECT id FROM accounts WHERE account_subtype = 'AccountsPayable' OR code = '2000' ORDER BY code LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| {
                    LedgerError::NotFound(
                        "Accounts Payable (2000) account not found in Chart of Accounts".to_string(),
                    )
                })?,
        };

        let bill_number = match input.bill_number {
            Some(ref b) if !b.trim().is_empty() => b.trim().to_string(),
            _ => self.next_bill_number()?,
        };

        let mut total_cents = 0i64;
        struct ResolvedBillLine {
            expense_account_id: String,
            item_id: Option<String>,
            item_name: Option<String>,
            description: String,
            amount_cents: i64,
            customer_job_id: Option<String>,
            customer_job_name: Option<String>,
            is_billable: bool,
            class_name: Option<String>,
        }
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for (idx, line) in input.lines.iter().enumerate() {
            if line.amount_cents <= 0 {
                return Err(LedgerError::Validation(format!(
                    "Bill line #{} amount must be positive.",
                    idx + 1
                )));
            }
            let customer_job_name: Option<String> = match line.customer_job_id {
                Some(ref cid) if !cid.trim().is_empty() => self
                    .sqlite
                    .query_row(
                        "SELECT name FROM customers WHERE id = ?1",
                        params![cid.trim()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(sql_err)?,
                _ => None,
            };

            total_cents += line.amount_cents;
            resolved_lines.push(ResolvedBillLine {
                expense_account_id: line.expense_account_id.clone(),
                item_id: line.item_id.clone().filter(|s| !s.trim().is_empty()),
                item_name: line.item_name.clone().filter(|s| !s.trim().is_empty()),
                description: if line.description.trim().is_empty() {
                    format!("Bill {} — {}", bill_number, vendor_name)
                } else {
                    line.description.trim().to_string()
                },
                amount_cents: line.amount_cents,
                customer_job_id: line.customer_job_id.clone().filter(|s| !s.trim().is_empty()),
                customer_job_name,
                is_billable: line.is_billable,
                class_name: line.class_name.clone().filter(|s| !s.trim().is_empty()),
            });
        }

        let mut je_lines = Vec::with_capacity(resolved_lines.len() + 1);
        for rl in &resolved_lines {
            je_lines.push(NewJournalLineInput {
                account_id: rl.expense_account_id.clone(),
                description: format!("{} · {}", vendor_name, rl.description),
                debit_cents: rl.amount_cents,
                credit_cents: 0,
            });
        }
        let memo_str = if input.memo.trim().is_empty() {
            format!("Vendor Bill {} — {}", bill_number, vendor_name)
        } else {
            format!(
                "Bill {} ({}) — {}",
                bill_number,
                vendor_name,
                input.memo.trim()
            )
        };
        je_lines.push(NewJournalLineInput {
            account_id: ap_account_id.clone(),
            description: memo_str.clone(),
            debit_cents: 0,
            credit_cents: total_cents,
        });

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.bill_date.clone(),
            memo: memo_str.clone(),
            post_immediately: true,
            source_type: Some("BILL".to_string()),
            lines: je_lines,
        })?;

        let bill_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let terms = if input.terms.trim().is_empty() {
            "Net 30".to_string()
        } else {
            input.terms.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO vendor_bills (
                    id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date, terms,
                    status, ap_account_id, memo, total_cents, amount_paid_cents, balance_due_cents,
                    journal_entry_id, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'OPEN', ?9, ?10, ?11, 0, ?11, ?12, ?13)",
                params![
                    bill_id,
                    bill_number,
                    vendor_id,
                    vendor_name,
                    input.ref_no.trim(),
                    input.bill_date,
                    input.due_date,
                    terms,
                    ap_account_id,
                    input.memo.trim(),
                    total_cents,
                    je.id,
                    now,
                ],
            )
            .map_err(sql_err)?;

        for (i, rl) in resolved_lines.iter().enumerate() {
            let line_id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO vendor_bill_lines (
                        id, bill_id, line_number, expense_account_id, item_id, item_name,
                        description, amount_cents, customer_job_id, customer_job_name,
                        is_billable, class_name
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        line_id,
                        bill_id,
                        (i + 1) as i64,
                        rl.expense_account_id,
                        rl.item_id,
                        rl.item_name,
                        rl.description,
                        rl.amount_cents,
                        rl.customer_job_id,
                        rl.customer_job_name,
                        if rl.is_billable { 1 } else { 0 },
                        rl.class_name,
                    ],
                )
                .map_err(sql_err)?;
        }

        let _ = self.duckdb.execute(
            "INSERT INTO vendor_bills VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'OPEN', ?, 0, ?)",
            duckdb::params![
                bill_id,
                bill_number,
                vendor_id,
                vendor_name,
                input.ref_no.trim(),
                input.bill_date,
                input.due_date,
                terms,
                total_cents,
                total_cents,
            ],
        );

        Self::record_audit(
            &self.sqlite,
            "CREATE_VENDOR_BILL",
            "VENDOR_BILL",
            &bill_id,
            &format!(
                "Entered Bill {} from {} for ${:.2}",
                bill_number,
                vendor_name,
                (total_cents as f64) / 100.0
            ),
        )?;

        self.get_vendor_bill(&bill_id)
    }

    pub fn get_vendor_bill(&self, bill_id: &str) -> LedgerResult<VendorBill> {
        let mut bill = self
            .sqlite
            .query_row(
                "SELECT id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date,
                        terms, status, ap_account_id, memo, total_cents, amount_paid_cents,
                        balance_due_cents, journal_entry_id, created_at
                 FROM vendor_bills
                 WHERE id = ?1",
                params![bill_id],
                |r| {
                    let status_str: String = r.get(8)?;
                    Ok(VendorBill {
                        id: r.get(0)?,
                        bill_number: r.get(1)?,
                        vendor_id: r.get(2)?,
                        vendor_name: r.get(3)?,
                        ref_no: r.get(4)?,
                        bill_date: r.get(5)?,
                        due_date: r.get(6)?,
                        terms: r.get(7)?,
                        status: BillStatus::from_str(&status_str).unwrap_or(BillStatus::Open),
                        ap_account_id: r.get(9)?,
                        memo: r.get(10)?,
                        total_cents: r.get(11)?,
                        amount_paid_cents: r.get(12)?,
                        balance_due_cents: r.get(13)?,
                        journal_entry_id: r.get(14)?,
                        created_at: r.get(15)?,
                        lines: Vec::new(),
                    })
                },
            )
            .optional()
            .map_err(sql_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Vendor bill '{}' not found", bill_id)))?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT l.id, l.bill_id, l.line_number, l.expense_account_id, a.code, a.name,
                        l.item_id, l.item_name, l.description, l.amount_cents,
                        l.customer_job_id, l.customer_job_name, l.is_billable, l.class_name
                 FROM vendor_bill_lines l
                 JOIN accounts a ON a.id = l.expense_account_id
                 WHERE l.bill_id = ?1
                 ORDER BY l.line_number ASC",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map(params![bill_id], |r| {
                let billable: i64 = r.get(12)?;
                Ok(VendorBillLine {
                    id: r.get(0)?,
                    bill_id: r.get(1)?,
                    line_number: r.get::<_, i64>(2)? as usize,
                    expense_account_id: r.get(3)?,
                    expense_account_code: r.get(4)?,
                    expense_account_name: r.get(5)?,
                    item_id: r.get(6)?,
                    item_name: r.get(7)?,
                    description: r.get(8)?,
                    amount_cents: r.get(9)?,
                    customer_job_id: r.get(10)?,
                    customer_job_name: r.get(11)?,
                    is_billable: billable != 0,
                    class_name: r.get(13)?,
                })
            })
            .map_err(sql_err)?;
        for row in rows {
            bill.lines.push(row.map_err(sql_err)?);
        }

        Ok(bill)
    }

    pub fn list_vendor_bills(
        &self,
        vendor_id: Option<&str>,
        status_filter: Option<&str>,
    ) -> LedgerResult<Vec<VendorBill>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, vendor_id, status FROM vendor_bills ORDER BY bill_date DESC, bill_number DESC",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(sql_err)?;

        let mut out = Vec::new();
        for row in rows {
            let (id, vid, st) = row.map_err(sql_err)?;
            if let Some(vf) = vendor_id {
                if !vf.trim().is_empty() && vf != vid {
                    continue;
                }
            }
            if let Some(sf) = status_filter {
                let sf_upper = sf.trim().to_uppercase();
                if !sf_upper.is_empty() && sf_upper != "ALL" {
                    if sf_upper == "UNPAID" {
                        if st != "OPEN" && st != "PARTIAL" {
                            continue;
                        }
                    } else if st != sf_upper {
                        continue;
                    }
                }
            }
            out.push(self.get_vendor_bill(&id)?);
        }
        Ok(out)
    }

    /// Pays one or more open Vendor Bills ("Pay Bills") from a Bank or Credit Card account,
    /// posting a balanced `BILL_PAYMENT` Journal Entry (`Dr Accounts Payable`, `Cr Bank/Credit Card`)
    /// and updating `amount_paid_cents`, `balance_due_cents`, and `status` on each bill.
    pub fn pay_vendor_bills(
        &mut self,
        input: NewVendorBillPaymentInput,
    ) -> LedgerResult<VendorBillPayment> {
        validate_iso_date(&input.payment_date)?;
        let active_allocs: Vec<_> = input
            .allocations
            .iter()
            .filter(|a| a.applied_cents > 0)
            .collect();
        if active_allocs.is_empty() {
            return Err(LedgerError::Validation(
                "Select at least one open vendor bill with a positive payment amount.".to_string(),
            ));
        }

        let payment_account_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM accounts WHERE id = ?1",
                params![input.payment_account_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!(
                    "Payment account '{}' not found",
                    input.payment_account_id
                ))
            })?;

        struct BillTarget {
            bill: VendorBill,
            applied_cents: i64,
        }
        let mut targets = Vec::with_capacity(active_allocs.len());
        let mut total_amount_cents = 0i64;

        for alloc in active_allocs {
            let bill = self.get_vendor_bill(&alloc.bill_id)?;
            if alloc.applied_cents > bill.balance_due_cents {
                return Err(LedgerError::Validation(format!(
                    "Payment applied (${:.2}) exceeds open balance (${:.2}) on Bill {}",
                    (alloc.applied_cents as f64) / 100.0,
                    (bill.balance_due_cents as f64) / 100.0,
                    bill.bill_number
                )));
            }
            total_amount_cents += alloc.applied_cents;
            targets.push(BillTarget {
                bill,
                applied_cents: alloc.applied_cents,
            });
        }

        let pmt_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM vendor_bill_payments", [], |r| {
                r.get(0)
            })
            .map_err(sql_err)?;
        let payment_number = format!("BPMT-{:04}", pmt_count + 1);

        let mut je_lines = Vec::with_capacity(targets.len() + 1);
        for t in &targets {
            je_lines.push(NewJournalLineInput {
                account_id: t.bill.ap_account_id.clone(),
                description: format!(
                    "Bill Payment {} applied to {} ({})",
                    payment_number, t.bill.bill_number, t.bill.vendor_name
                ),
                debit_cents: t.applied_cents,
                credit_cents: 0,
            });
        }
        let memo_str = if input.memo.trim().is_empty() {
            format!(
                "Vendor Bill Payment {} via {}",
                payment_number, payment_account_name
            )
        } else {
            input.memo.trim().to_string()
        };
        je_lines.push(NewJournalLineInput {
            account_id: input.payment_account_id.clone(),
            description: memo_str.clone(),
            debit_cents: 0,
            credit_cents: total_amount_cents,
        });

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.payment_date.clone(),
            memo: memo_str.clone(),
            post_immediately: true,
            source_type: Some("BILL_PAYMENT".to_string()),
            lines: je_lines,
        })?;

        let payment_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let method = if input.payment_method.trim().is_empty() {
            "Check".to_string()
        } else {
            input.payment_method.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO vendor_bill_payments (
                    id, payment_number, payment_date, payment_account_id, payment_method,
                    reference_number, memo, total_amount_cents, journal_entry_id, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    payment_id,
                    payment_number,
                    input.payment_date,
                    input.payment_account_id,
                    method,
                    input.reference_number.trim(),
                    memo_str,
                    total_amount_cents,
                    je.id,
                    now,
                ],
            )
            .map_err(sql_err)?;

        let mut allocations = Vec::with_capacity(targets.len());
        for t in targets {
            let alloc_id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO bill_payment_allocations (
                        id, bill_payment_id, bill_id, bill_number, vendor_name, applied_cents
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        alloc_id,
                        payment_id,
                        t.bill.id,
                        t.bill.bill_number,
                        t.bill.vendor_name,
                        t.applied_cents,
                    ],
                )
                .map_err(sql_err)?;

            let new_paid = t.bill.amount_paid_cents + t.applied_cents;
            let new_balance = (t.bill.total_cents - new_paid).max(0);
            let new_status = if new_balance == 0 { "PAID" } else { "PARTIAL" };

            self.sqlite
                .execute(
                    "UPDATE vendor_bills SET amount_paid_cents = ?1, balance_due_cents = ?2, status = ?3 WHERE id = ?4",
                    params![new_paid, new_balance, new_status, t.bill.id],
                )
                .map_err(sql_err)?;

            let _ = self.duckdb.execute(
                "UPDATE vendor_bills SET amount_paid_cents = ?, balance_due_cents = ?, status = ? WHERE id = ?",
                duckdb::params![new_paid, new_balance, new_status, t.bill.id],
            );

            allocations.push(BillPaymentAllocation {
                id: alloc_id,
                bill_payment_id: payment_id.clone(),
                bill_id: t.bill.id,
                bill_number: t.bill.bill_number,
                vendor_name: t.bill.vendor_name,
                applied_cents: t.applied_cents,
            });
        }

        Self::record_audit(
            &self.sqlite,
            "PAY_VENDOR_BILLS",
            "VENDOR_BILL_PAYMENT",
            &payment_id,
            &format!(
                "Paid ${:.2} across {} vendor bill(s) via {}",
                (total_amount_cents as f64) / 100.0,
                allocations.len(),
                payment_account_name
            ),
        )?;

        Ok(VendorBillPayment {
            id: payment_id,
            payment_number,
            payment_date: input.payment_date,
            payment_account_id: input.payment_account_id,
            payment_account_name,
            payment_method: method,
            reference_number: input.reference_number.trim().to_string(),
            memo: memo_str,
            total_amount_cents,
            journal_entry_id: je.id,
            created_at: now,
            allocations,
        })
    }

    pub fn list_vendor_bill_payments(&self) -> LedgerResult<Vec<VendorBillPayment>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT p.id, p.payment_number, p.payment_date, p.payment_account_id, a.name,
                        p.payment_method, p.reference_number, p.memo, p.total_amount_cents,
                        p.journal_entry_id, p.created_at
                 FROM vendor_bill_payments p
                 JOIN accounts a ON a.id = p.payment_account_id
                 ORDER BY p.payment_date DESC, p.payment_number DESC",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(VendorBillPayment {
                    id: r.get(0)?,
                    payment_number: r.get(1)?,
                    payment_date: r.get(2)?,
                    payment_account_id: r.get(3)?,
                    payment_account_name: r.get(4)?,
                    payment_method: r.get(5)?,
                    reference_number: r.get(6)?,
                    memo: r.get(7)?,
                    total_amount_cents: r.get(8)?,
                    journal_entry_id: r.get(9)?,
                    created_at: r.get(10)?,
                    allocations: Vec::new(),
                })
            })
            .map_err(sql_err)?;

        let mut payments = Vec::new();
        for row in rows {
            let mut p = row.map_err(sql_err)?;
            let mut alloc_stmt = self
                .sqlite
                .prepare(
                    "SELECT id, bill_payment_id, bill_id, bill_number, vendor_name, applied_cents
                     FROM bill_payment_allocations
                     WHERE bill_payment_id = ?1",
                )
                .map_err(sql_err)?;
            let allocs = alloc_stmt
                .query_map(params![p.id], |ar| {
                    Ok(BillPaymentAllocation {
                        id: ar.get(0)?,
                        bill_payment_id: ar.get(1)?,
                        bill_id: ar.get(2)?,
                        bill_number: ar.get(3)?,
                        vendor_name: ar.get(4)?,
                        applied_cents: ar.get(5)?,
                    })
                })
                .map_err(sql_err)?;
            for a in allocs {
                p.allocations.push(a.map_err(sql_err)?);
            }
            payments.push(p);
        }
        Ok(payments)
    }

    /// Records a QuickBooks "Write Checks" (`CHECK`) or "Enter Credit Card Charges" (`CREDIT_CARD`)
    /// immediate disbursement and posts a balanced Journal Entry.
    pub fn create_direct_disbursement(
        &mut self,
        input: NewDirectDisbursementInput,
    ) -> LedgerResult<DirectDisbursement> {
        validate_iso_date(&input.disbursement_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Disbursement must contain at least one expense split line.".to_string(),
            ));
        }

        let dis_type = match input.disbursement_type.trim().to_uppercase().as_str() {
            "CREDIT_CARD" | "CC" | "CREDIT_CARD_CHARGE" => "CREDIT_CARD".to_string(),
            _ => "CHECK".to_string(),
        };

        let (pay_code, pay_name): (String, String) = self
            .sqlite
            .query_row(
                "SELECT code, name FROM accounts WHERE id = ?1",
                params![input.payment_account_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(sql_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!(
                    "Payment account '{}' not found",
                    input.payment_account_id
                ))
            })?;

        let payee_name = if !input.payee_name.trim().is_empty() {
            input.payee_name.trim().to_string()
        } else if let Some(ref vid) = input.vendor_id {
            self.sqlite
                .query_row("SELECT name FROM vendors WHERE id = ?1", params![vid], |r| {
                    r.get(0)
                })
                .unwrap_or_else(|_| "Vendor Payee".to_string())
        } else {
            "Direct Expense Payee".to_string()
        };

        let doc_number = match input.doc_number {
            Some(ref d) if !d.trim().is_empty() => d.trim().to_string(),
            _ => self.next_check_number()?,
        };

        let mut total_cents = 0i64;
        let mut je_lines = Vec::with_capacity(input.lines.len() + 1);
        for (idx, line) in input.lines.iter().enumerate() {
            if line.amount_cents <= 0 {
                return Err(LedgerError::Validation(format!(
                    "Line #{} amount must be positive.",
                    idx + 1
                )));
            }
            total_cents += line.amount_cents;
            let desc = if line.description.trim().is_empty() {
                format!("{} — {}", doc_number, payee_name)
            } else {
                line.description.trim().to_string()
            };
            je_lines.push(NewJournalLineInput {
                account_id: line.expense_account_id.clone(),
                description: desc,
                debit_cents: line.amount_cents,
                credit_cents: 0,
            });
        }

        let memo_str = if input.memo.trim().is_empty() {
            format!("{} {} — {}", dis_type, doc_number, payee_name)
        } else {
            format!(
                "{} {} ({}) — {}",
                dis_type,
                doc_number,
                payee_name,
                input.memo.trim()
            )
        };
        je_lines.push(NewJournalLineInput {
            account_id: input.payment_account_id.clone(),
            description: memo_str.clone(),
            debit_cents: 0,
            credit_cents: total_cents,
        });

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.disbursement_date.clone(),
            memo: memo_str.clone(),
            post_immediately: true,
            source_type: Some(dis_type.clone()),
            lines: je_lines,
        })?;

        let dis_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let vendor_id_clean = input.vendor_id.clone().filter(|s| !s.trim().is_empty());

        self.sqlite
            .execute(
                "INSERT INTO direct_disbursements (
                    id, disbursement_type, doc_number, disbursement_date, payment_account_id,
                    vendor_id, payee_name, memo, total_cents, journal_entry_id, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    dis_id,
                    dis_type,
                    doc_number,
                    input.disbursement_date,
                    input.payment_account_id,
                    vendor_id_clean,
                    payee_name,
                    input.memo.trim(),
                    total_cents,
                    je.id,
                    now,
                ],
            )
            .map_err(sql_err)?;

        let mut lines_out = Vec::with_capacity(input.lines.len());
        for (i, line) in input.lines.iter().enumerate() {
            let line_id = Uuid::new_v4().to_string();
            let (exp_code, exp_name): (String, String) = self
                .sqlite
                .query_row(
                    "SELECT code, name FROM accounts WHERE id = ?1",
                    params![line.expense_account_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(sql_err)?;
            let cust_name: Option<String> = match line.customer_job_id {
                Some(ref cid) if !cid.trim().is_empty() => self
                    .sqlite
                    .query_row(
                        "SELECT name FROM customers WHERE id = ?1",
                        params![cid.trim()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(sql_err)?,
                _ => None,
            };
            let cust_id = line.customer_job_id.clone().filter(|s| !s.trim().is_empty());
            let class_name = line.class_name.clone().filter(|s| !s.trim().is_empty());

            self.sqlite
                .execute(
                    "INSERT INTO direct_disbursement_lines (
                        id, disbursement_id, line_number, expense_account_id, description,
                        amount_cents, customer_job_id, customer_job_name, is_billable, class_name
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        line_id,
                        dis_id,
                        (i + 1) as i64,
                        line.expense_account_id,
                        line.description.trim(),
                        line.amount_cents,
                        cust_id,
                        cust_name,
                        if line.is_billable { 1 } else { 0 },
                        class_name,
                    ],
                )
                .map_err(sql_err)?;

            lines_out.push(DirectDisbursementLine {
                id: line_id,
                disbursement_id: dis_id.clone(),
                line_number: i + 1,
                expense_account_id: line.expense_account_id.clone(),
                expense_account_code: exp_code,
                expense_account_name: exp_name,
                description: line.description.trim().to_string(),
                amount_cents: line.amount_cents,
                customer_job_id: cust_id,
                customer_job_name: cust_name,
                is_billable: line.is_billable,
                class_name,
            });
        }

        Ok(DirectDisbursement {
            id: dis_id,
            disbursement_type: dis_type,
            doc_number,
            disbursement_date: input.disbursement_date,
            payment_account_id: input.payment_account_id,
            payment_account_code: pay_code,
            payment_account_name: pay_name,
            vendor_id: vendor_id_clean,
            payee_name,
            memo: input.memo.trim().to_string(),
            total_cents,
            journal_entry_id: je.id,
            created_at: now,
            lines: lines_out,
        })
    }

    pub fn list_direct_disbursements(&self) -> LedgerResult<Vec<DirectDisbursement>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT d.id, d.disbursement_type, d.doc_number, d.disbursement_date,
                        d.payment_account_id, a.code, a.name, d.vendor_id, d.payee_name,
                        d.memo, d.total_cents, d.journal_entry_id, d.created_at
                 FROM direct_disbursements d
                 JOIN accounts a ON a.id = d.payment_account_id
                 ORDER BY d.disbursement_date DESC, d.doc_number DESC",
            )
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DirectDisbursement {
                    id: r.get(0)?,
                    disbursement_type: r.get(1)?,
                    doc_number: r.get(2)?,
                    disbursement_date: r.get(3)?,
                    payment_account_id: r.get(4)?,
                    payment_account_code: r.get(5)?,
                    payment_account_name: r.get(6)?,
                    vendor_id: r.get(7)?,
                    payee_name: r.get(8)?,
                    memo: r.get(9)?,
                    total_cents: r.get(10)?,
                    journal_entry_id: r.get(11)?,
                    created_at: r.get(12)?,
                    lines: Vec::new(),
                })
            })
            .map_err(sql_err)?;

        let mut list = Vec::new();
        for row in rows {
            let mut d = row.map_err(sql_err)?;
            let mut l_stmt = self
                .sqlite
                .prepare(
                    "SELECT l.id, l.disbursement_id, l.line_number, l.expense_account_id,
                            a.code, a.name, l.description, l.amount_cents, l.customer_job_id,
                            l.customer_job_name, l.is_billable, l.class_name
                     FROM direct_disbursement_lines l
                     JOIN accounts a ON a.id = l.expense_account_id
                     WHERE l.disbursement_id = ?1
                     ORDER BY l.line_number ASC",
                )
                .map_err(sql_err)?;
            let l_rows = l_stmt
                .query_map(params![d.id], |lr| {
                    let billable: i64 = lr.get(10)?;
                    Ok(DirectDisbursementLine {
                        id: lr.get(0)?,
                        disbursement_id: lr.get(1)?,
                        line_number: lr.get::<_, i64>(2)? as usize,
                        expense_account_id: lr.get(3)?,
                        expense_account_code: lr.get(4)?,
                        expense_account_name: lr.get(5)?,
                        description: lr.get(6)?,
                        amount_cents: lr.get(7)?,
                        customer_job_id: lr.get(8)?,
                        customer_job_name: lr.get(9)?,
                        is_billable: billable != 0,
                        class_name: lr.get(11)?,
                    })
                })
                .map_err(sql_err)?;
            for lr in l_rows {
                d.lines.push(lr.map_err(sql_err)?);
            }
            list.push(d);
        }
        Ok(list)
    }

    /// Computes the Accounts Payable (A/P) Aging Summary & Detail report as of `as_of_date`
    /// across either the **SQLite** OLTP engine or the **DuckDB** OLAP engine.
    pub fn get_ap_aging_report(
        &self,
        as_of_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<ApAgingReport> {
        validate_iso_date(as_of_date)?;
        let as_of = NaiveDate::parse_from_str(as_of_date, "%Y-%m-%d")
            .unwrap_or_else(|_| NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
        let started = Instant::now();

        let raw_bills: Vec<(String, String, String, String, String, String, String, i64, i64)> =
            match engine {
                ReportEngine::Sqlite => {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date, total_cents, balance_due_cents
                             FROM vendor_bills
                             WHERE status IN ('OPEN', 'PARTIAL')
                               AND balance_due_cents > 0
                               AND bill_date <= ?1
                             ORDER BY due_date ASC, bill_number ASC",
                        )
                        .map_err(sql_err)?;
                    let mapped = stmt
                        .query_map(params![as_of_date], |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                                r.get(6)?,
                                r.get(7)?,
                                r.get(8)?,
                            ))
                        })
                        .map_err(sql_err)?;
                    let mut v = Vec::new();
                    for item in mapped {
                        v.push(item.map_err(sql_err)?);
                    }
                    v
                }
                ReportEngine::DuckDb => {
                    self.sync_sqlite_to_duckdb()?;
                    let mut stmt = self
                        .duckdb
                        .prepare(
                            "SELECT id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date, total_cents, balance_due_cents
                             FROM vendor_bills
                             WHERE status IN ('OPEN', 'PARTIAL')
                               AND balance_due_cents > 0
                               AND bill_date <= ?
                             ORDER BY due_date ASC, bill_number ASC",
                        )
                        .map_err(|e| LedgerError::Storage(e.to_string()))?;
                    let mapped = stmt
                        .query_map(duckdb::params![as_of_date], |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                                r.get(6)?,
                                r.get(7)?,
                                r.get(8)?,
                            ))
                        })
                        .map_err(|e| LedgerError::Storage(e.to_string()))?;
                    let mut v = Vec::new();
                    for item in mapped {
                        v.push(item.map_err(|e| LedgerError::Storage(e.to_string()))?);
                    }
                    v
                }
            };

        let mut bill_rows = Vec::with_capacity(raw_bills.len());
        let mut by_vendor: HashMap<String, ApAgingVendorRow> = HashMap::new();

        let mut total_current_cents = 0i64;
        let mut total_1_30_cents = 0i64;
        let mut total_31_60_cents = 0i64;
        let mut total_61_90_cents = 0i64;
        let mut total_over_90_cents = 0i64;
        let mut grand_total_cents = 0i64;

        for (
            bill_id,
            bill_number,
            vendor_id,
            vendor_name,
            ref_no,
            bill_date,
            due_date,
            total_cents,
            balance_due_cents,
        ) in raw_bills
        {
            let due = NaiveDate::parse_from_str(&due_date, "%Y-%m-%d").unwrap_or(as_of);
            let days_past_due = (as_of - due).num_days();

            let vrow = by_vendor
                .entry(vendor_id.clone())
                .or_insert_with(|| ApAgingVendorRow {
                    vendor_id: vendor_id.clone(),
                    vendor_name: vendor_name.clone(),
                    current_cents: 0,
                    days_1_30_cents: 0,
                    days_31_60_cents: 0,
                    days_61_90_cents: 0,
                    over_90_cents: 0,
                    total_balance_cents: 0,
                });

            let bucket = if days_past_due <= 0 {
                vrow.current_cents += balance_due_cents;
                total_current_cents += balance_due_cents;
                "Current"
            } else if days_past_due <= 30 {
                vrow.days_1_30_cents += balance_due_cents;
                total_1_30_cents += balance_due_cents;
                "1 - 30 Days"
            } else if days_past_due <= 60 {
                vrow.days_31_60_cents += balance_due_cents;
                total_31_60_cents += balance_due_cents;
                "31 - 60 Days"
            } else if days_past_due <= 90 {
                vrow.days_61_90_cents += balance_due_cents;
                total_61_90_cents += balance_due_cents;
                "61 - 90 Days"
            } else {
                vrow.over_90_cents += balance_due_cents;
                total_over_90_cents += balance_due_cents;
                "> 90 Days"
            };

            vrow.total_balance_cents += balance_due_cents;
            grand_total_cents += balance_due_cents;

            bill_rows.push(ApAgingBillRow {
                bill_id,
                bill_number,
                vendor_id,
                vendor_name,
                ref_no,
                bill_date,
                due_date,
                days_past_due,
                bucket: bucket.to_string(),
                total_cents,
                balance_due_cents,
            });
        }

        let mut vendor_rows: Vec<ApAgingVendorRow> = by_vendor.into_values().collect();
        vendor_rows.sort_by(|a, b| a.vendor_name.cmp(&b.vendor_name));

        Ok(ApAgingReport {
            engine,
            as_of_date: as_of_date.to_string(),
            execution_time_us: started.elapsed().as_micros() as u64,
            vendor_rows,
            bill_rows,
            total_current_cents,
            total_1_30_cents,
            total_31_60_cents,
            total_61_90_cents,
            total_over_90_cents,
            grand_total_cents,
        })
    }

    /// Generates the QuickBooks 1099-NEC Summary Report for a date range,
    /// aggregating all bill payments and direct check disbursements to 1099-eligible vendors
    /// and flagging contractors meeting the IRS $600.00 (`60_000` cents) reporting threshold.
    pub fn get_vendor_1099_report(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<Vendor1099Report> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;

        let vendors = self.list_vendors()?;
        let threshold_cents = 60_000i64; // $600.00 IRS 1099-NEC threshold
        let mut rows = Vec::new();
        let mut total_1099_disbursed_cents = 0i64;
        let mut reportable_vendor_count = 0usize;

        for v in vendors {
            if !v.is_1099_eligible {
                continue;
            }

            let bill_payments_cents: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(a.applied_cents), 0)
                     FROM bill_payment_allocations a
                     JOIN vendor_bill_payments p ON p.id = a.bill_payment_id
                     JOIN vendor_bills b ON b.id = a.bill_id
                     WHERE b.vendor_id = ?1
                       AND p.payment_date >= ?2
                       AND p.payment_date <= ?3",
                    params![v.id, start_date, end_date],
                    |r| r.get(0),
                )
                .map_err(sql_err)?;

            let direct_checks_cents: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(total_cents), 0)
                     FROM direct_disbursements
                     WHERE vendor_id = ?1
                       AND disbursement_type = 'CHECK'
                       AND disbursement_date >= ?2
                       AND disbursement_date <= ?3",
                    params![v.id, start_date, end_date],
                    |r| r.get(0),
                )
                .map_err(sql_err)?;

            let total_1099 = bill_payments_cents + direct_checks_cents;
            let meets_threshold = total_1099 >= threshold_cents;
            total_1099_disbursed_cents += total_1099;
            if meets_threshold {
                reportable_vendor_count += 1;
            }

            rows.push(Vendor1099Row {
                vendor_id: v.id,
                vendor_name: v.name,
                company_name: v.company_name,
                tax_id: v.tax_id,
                is_1099_eligible: v.is_1099_eligible,
                bill_payments_cents,
                direct_checks_cents,
                total_1099_payments_cents: total_1099,
                meets_threshold,
            });
        }

        Ok(Vendor1099Report {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            threshold_cents,
            rows,
            total_1099_disbursed_cents,
            reportable_vendor_count,
        })
    }
}
