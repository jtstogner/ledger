use crate::LedgerStorage;
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, LedgerError, LedgerResult,
    NewInvoiceInput, NewInvoiceLineInput, NewJournalEntryInput, NewJournalLineInput,
    NewVendorBillInput, NewVendorBillLineInput, NormalBalance, RecordDepreciationInput,
};
use rusqlite::{params, Connection as SqliteConnection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::str::FromStr;
use uuid::Uuid;

fn wf_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

const QB_ACCT_WORKFLOWS_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS credit_card_transactions (
    id TEXT PRIMARY KEY,
    card_account_id TEXT NOT NULL,
    txn_type TEXT NOT NULL,
    txn_date TEXT NOT NULL,
    vendor_id TEXT,
    payee_name TEXT NOT NULL DEFAULT '',
    ref_no TEXT NOT NULL DEFAULT '',
    expense_account_id TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    memo TEXT NOT NULL DEFAULT '',
    customer_job_id TEXT,
    is_billable INTEGER NOT NULL DEFAULT 0,
    markup_pct REAL NOT NULL DEFAULT 0.0,
    journal_entry_id TEXT,
    reconciled INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cc_txns_card_date
    ON credit_card_transactions(card_account_id, txn_date DESC);

CREATE TABLE IF NOT EXISTS nsf_bounced_checks (
    id TEXT PRIMARY KEY,
    customer_payment_id TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    invoice_id TEXT,
    check_amount_cents INTEGER NOT NULL,
    bank_nsf_fee_cents INTEGER NOT NULL DEFAULT 0,
    customer_nsf_fee_cents INTEGER NOT NULL DEFAULT 0,
    nsf_date TEXT NOT NULL,
    reversal_je_id TEXT,
    fee_invoice_id TEXT,
    memo TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_nsf_bounced_checks_date
    ON nsf_bounced_checks(nsf_date DESC);

CREATE TABLE IF NOT EXISTS amortization_schedules (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    schedule_type TEXT NOT NULL,
    source_account_id TEXT NOT NULL,
    target_account_id TEXT NOT NULL,
    total_amount_cents INTEGER NOT NULL,
    start_date TEXT NOT NULL,
    months INTEGER NOT NULL,
    posted_months INTEGER NOT NULL DEFAULT 0,
    posted_amount_cents INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'ACTIVE',
    memo TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS amortization_postings (
    id TEXT PRIMARY KEY,
    schedule_id TEXT NOT NULL,
    period_number INTEGER NOT NULL,
    period_date TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    journal_entry_id TEXT NOT NULL,
    posted_at TEXT NOT NULL,
    UNIQUE(schedule_id, period_number)
);

CREATE INDEX IF NOT EXISTS idx_amort_postings_schedule
    ON amortization_postings(schedule_id, period_number);
"#;

// =============================================================================
// 1. Dedicated Credit Card Register & Reconcile-to-Pay
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditCardTxnRecord {
    pub id: String,
    pub card_account_id: String,
    pub card_account_name: String,
    pub txn_type: String, // "CHARGE" | "CREDIT"
    pub txn_date: String,
    pub vendor_id: Option<String>,
    pub payee_name: String,
    pub ref_no: String,
    pub expense_account_id: String,
    pub expense_account_name: String,
    pub amount_cents: i64,
    pub memo: String,
    pub customer_job_id: Option<String>,
    pub is_billable: bool,
    pub markup_pct: f64,
    pub journal_entry_id: Option<String>,
    pub reconciled: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCreditCardTxnInput {
    pub card_account_id: String,
    pub txn_type: String, // "CHARGE" | "CREDIT"
    pub txn_date: String,
    pub vendor_id: Option<String>,
    pub payee_name: String,
    pub ref_no: String,
    pub expense_account_id: String,
    pub amount_cents: i64,
    pub memo: String,
    pub customer_job_id: Option<String>,
    pub is_billable: bool,
    pub markup_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileCreditCardPayInput {
    pub card_account_id: String,
    pub statement_date: String,
    pub statement_ending_balance_cents: i64,
    pub txn_ids: Vec<String>,
    pub payment_action: String, // "WRITE_CHECK" | "ENTER_BILL" | "NONE"
    pub payment_amount_cents: i64,
    pub bank_account_id: Option<String>,
    pub vendor_id: Option<String>,
    pub payment_date: Option<String>,
    pub due_date: Option<String>,
    pub ref_no: String,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileCreditCardResult {
    pub card_account_id: String,
    pub statement_date: String,
    pub reconciled_txn_count: usize,
    pub net_reconciled_cents: i64,
    pub payment_action: String,
    pub payment_amount_cents: i64,
    pub payment_je_id: Option<String>,
    pub vendor_bill_id: Option<String>,
    pub vendor_bill_number: Option<String>,
}

// =============================================================================
// 2. Record Bounced Check (NSF) Wizard
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BouncedCheckNsfRecord {
    pub id: String,
    pub customer_payment_id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub invoice_id: Option<String>,
    pub check_amount_cents: i64,
    pub bank_nsf_fee_cents: i64,
    pub customer_nsf_fee_cents: i64,
    pub nsf_date: String,
    pub reversal_je_id: Option<String>,
    pub fee_invoice_id: Option<String>,
    pub memo: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordBouncedCheckNsfInput {
    pub customer_payment_id: String,
    pub nsf_date: String,
    pub bank_account_id: Option<String>,
    pub ar_account_id: Option<String>,
    pub bank_fee_expense_account_id: Option<String>,
    pub fee_income_account_id: Option<String>,
    pub bank_nsf_fee_cents: i64,
    pub customer_nsf_fee_cents: i64,
    pub memo: String,
}

// =============================================================================
// 3. Prepaid Expense & Deferred Revenue Amortization + Batch Monthly Depreciation
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAmortizationScheduleInput {
    pub name: String,
    pub schedule_type: String, // "PREPAID_EXPENSE" | "DEFERRED_REVENUE"
    pub source_account_id: String,
    pub target_account_id: String,
    pub total_amount_cents: i64,
    pub start_date: String,
    pub months: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmortizationScheduleRecord {
    pub id: String,
    pub name: String,
    pub schedule_type: String,
    pub source_account_id: String,
    pub source_account_name: String,
    pub target_account_id: String,
    pub target_account_name: String,
    pub total_amount_cents: i64,
    pub start_date: String,
    pub months: i64,
    pub posted_months: i64,
    pub posted_amount_cents: i64,
    pub remaining_amount_cents: i64,
    pub status: String, // "ACTIVE" | "COMPLETED"
    pub memo: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmortizationPeriodPreview {
    pub period_number: i64,
    pub period_date: String,
    pub amount_cents: i64,
    pub cumulative_cents: i64,
    pub remaining_cents: i64,
    pub posted: bool,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmortizationBatchPostedItem {
    pub kind: String, // "AMORTIZATION" | "DEPRECIATION"
    pub reference_id: String,
    pub name: String,
    pub period_date: String,
    pub amount_cents: i64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmortizationBatchPostResult {
    pub as_of_date: String,
    pub dry_run: bool,
    pub amortization_posted_count: usize,
    pub amortization_total_cents: i64,
    pub depreciation_posted_count: usize,
    pub depreciation_total_cents: i64,
    pub items: Vec<AmortizationBatchPostedItem>,
}

// =============================================================================
// 4. Batch Invoicing
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchInvoiceTemplateLine {
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    pub quantity_hundredths: i64,
    pub unit_price_cents: i64,
    pub income_account_id: Option<String>,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchInvoicingInput {
    pub mode: String, // "SHARED_TEMPLATE" | "UNBILLED_TIME"
    pub invoice_date: String,
    pub due_date: String,
    pub terms: String,
    pub ar_account_id: Option<String>,
    pub tax_rate_bps: i64,
    pub memo: String,
    pub customer_message: String,
    pub post_immediately: bool,
    pub dry_run: bool,
    pub customer_ids: Vec<String>,
    pub template_lines: Vec<BatchInvoiceTemplateLine>,
    pub default_income_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchInvoiceCreatedRow {
    pub customer_id: String,
    pub customer_name: String,
    pub invoice_id: Option<String>,
    pub invoice_number: Option<String>,
    pub line_count: usize,
    pub subtotal_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub time_entry_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchInvoicingResult {
    pub mode: String,
    pub dry_run: bool,
    pub invoice_count: usize,
    pub total_billed_cents: i64,
    pub invoices: Vec<BatchInvoiceCreatedRow>,
}

// =============================================================================
// 5. Multi-Company Consolidated Financials (with Eliminations)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsolidatedEliminationInput {
    pub account_code: String,
    pub description: String,
    /// Positive amount eliminates (subtracts) from the combined balance;
    /// e.g. `50000` applies elimination adjustment `-50000` cents.
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsolidatedReportInput {
    /// Additional company SQLite `.db` files opened strictly read-only.
    /// The currently active `LedgerStorage` company is always included first.
    pub company_db_paths: Vec<String>,
    pub start_date: String,
    pub end_date: String,
    pub as_of_date: String,
    pub basis: String, // "ACCRUAL" | "CASH"
    pub eliminations: Vec<ConsolidatedEliminationInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsolidatedCompanyColumn {
    pub company_id: String,
    pub company_name: String,
    pub source_path: Option<String>,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsolidatedLineRow {
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub account_subtype: String,
    pub company_amounts_cents: Vec<i64>,
    pub combined_cents: i64,
    pub elimination_cents: i64,
    pub consolidated_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsolidatedEliminationApplied {
    pub account_code: String,
    pub description: String,
    pub elimination_cents: i64,
    pub section: String, // "PL" | "BS" | "UNMATCHED"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsolidatedFinancialReport {
    pub start_date: String,
    pub end_date: String,
    pub as_of_date: String,
    pub basis: String,
    pub companies: Vec<ConsolidatedCompanyColumn>,
    pub pl_rows: Vec<ConsolidatedLineRow>,
    pub pl_total_income_cents: i64,
    pub pl_total_expense_cents: i64,
    pub pl_net_income_cents: i64,
    pub bs_rows: Vec<ConsolidatedLineRow>,
    pub bs_total_assets_cents: i64,
    pub bs_total_liabilities_cents: i64,
    pub bs_total_equity_cents: i64,
    pub bs_total_liabilities_and_equity_cents: i64,
    pub bs_balanced: bool,
    pub total_eliminations_count: usize,
    pub eliminations_applied: Vec<ConsolidatedEliminationApplied>,
}

// =============================================================================
// Internal Helpers
// =============================================================================

fn compute_largest_remainder_schedule(total_cents: i64, months: i64) -> Vec<i64> {
    if months <= 0 {
        return Vec::new();
    }
    let base = total_cents / months;
    let rem = total_cents % months;
    (0..months)
        .map(|i| {
            if rem > 0 && i < rem {
                base + 1
            } else if rem < 0 && i < -rem {
                base - 1
            } else {
                base
            }
        })
        .collect()
}

fn add_months_clamped(date: NaiveDate, months: i32) -> NaiveDate {
    let total_months = date.year() * 12 + (date.month() as i32 - 1) + months;
    let new_year = total_months.div_euclid(12);
    let new_month = (total_months.rem_euclid(12) + 1) as u32;
    let max_day = match new_month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (new_year % 4 == 0 && new_year % 100 != 0) || (new_year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 28,
    };
    let new_day = date.day().min(max_day);
    NaiveDate::from_ymd_opt(new_year, new_month, new_day).unwrap_or(date)
}

#[derive(Debug, Clone)]
struct CompanyAccountBalanceRow {
    code: String,
    name: String,
    account_type: AccountType,
    account_subtype: AccountSubtype,
    amount_cents: i64,
}

fn query_company_activity_raw(
    conn: &SqliteConnection,
    start_date: &str,
    end_date: &str,
    cash_only: bool,
) -> LedgerResult<Vec<CompanyAccountBalanceRow>> {
    let sql = "
        SELECT
            a.code,
            a.name,
            a.account_type,
            a.account_subtype,
            a.normal_balance,
            COALESCE(SUM(CASE
                WHEN je.status = 'POSTED'
                 AND je.entry_date >= ?1
                 AND je.entry_date <= ?2
                 AND (?3 = 0 OR je.source_type NOT IN ('INVOICE', 'BILL'))
                THEN jl.debit_cents ELSE 0 END), 0) AS debits,
            COALESCE(SUM(CASE
                WHEN je.status = 'POSTED'
                 AND je.entry_date >= ?1
                 AND je.entry_date <= ?2
                 AND (?3 = 0 OR je.source_type NOT IN ('INVOICE', 'BILL'))
                THEN jl.credit_cents ELSE 0 END), 0) AS credits
        FROM accounts a
        LEFT JOIN journal_lines jl ON jl.account_id = a.id
        LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
        GROUP BY a.id
        ORDER BY a.code ASC
    ";

    let mut stmt = conn.prepare(sql).map_err(wf_err)?;
    let rows = stmt
        .query_map(
            params![start_date, end_date, if cash_only { 1 } else { 0 }],
            |r| {
                let code: String = r.get(0)?;
                let name: String = r.get(1)?;
                let type_str: String = r.get(2)?;
                let subtype_str: String = r.get(3)?;
                let normal_str: String = r.get(4)?;
                let debits: i64 = r.get(5)?;
                let credits: i64 = r.get(6)?;

                let account_type =
                    AccountType::from_str(&type_str).unwrap_or(AccountType::Asset);
                let account_subtype =
                    AccountSubtype::from_str(&subtype_str).unwrap_or(AccountSubtype::Bank);
                let normal_balance = NormalBalance::from_str(&normal_str)
                    .unwrap_or_else(|_| account_type.normal_balance());
                let amount_cents = normal_balance.compute_balance(debits, credits);

                Ok(CompanyAccountBalanceRow {
                    code,
                    name,
                    account_type,
                    account_subtype,
                    amount_cents,
                })
            },
        )
        .map_err(wf_err)?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(wf_err)?);
    }
    Ok(out)
}

fn read_company_meta_readonly(
    conn: &SqliteConnection,
    fallback_name: &str,
) -> (String, String) {
    conn.query_row(
        "SELECT id, name FROM company_metadata LIMIT 1",
        [],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    )
    .optional()
    .ok()
    .flatten()
    .unwrap_or_else(|| (Uuid::new_v4().to_string(), fallback_name.to_string()))
}

// =============================================================================
// LedgerStorage Implementation
// =============================================================================

impl LedgerStorage {
    fn ensure_qb_acct_workflow_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(QB_ACCT_WORKFLOWS_DDL)
            .map_err(wf_err)
    }

    fn verify_account_name(&self, account_id: &str, label: &str) -> LedgerResult<String> {
        self.sqlite
            .query_row(
                "SELECT name FROM accounts WHERE id = ?1",
                params![account_id.trim()],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(wf_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("{} account '{}' not found", label, account_id))
            })
    }

    // -------------------------------------------------------------------------
    // 1. Dedicated Credit Card Register & Reconcile-to-Pay
    // -------------------------------------------------------------------------

    pub fn record_credit_card_txn(
        &mut self,
        input: NewCreditCardTxnInput,
    ) -> LedgerResult<CreditCardTxnRecord> {
        self.ensure_qb_acct_workflow_tables()?;
        validate_iso_date(&input.txn_date)?;

        let txn_type = input.txn_type.trim().to_uppercase();
        if txn_type != "CHARGE" && txn_type != "CREDIT" {
            return Err(LedgerError::Validation(format!(
                "Invalid credit card txn_type '{}' (expected 'CHARGE' or 'CREDIT')",
                input.txn_type
            )));
        }
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Credit card transaction amount must be greater than $0.00".to_string(),
            ));
        }

        let card_account_id = input.card_account_id.trim().to_string();
        let expense_account_id = input.expense_account_id.trim().to_string();
        let card_account_name = self.verify_account_name(&card_account_id, "Credit Card")?;
        let expense_account_name = self.verify_account_name(&expense_account_id, "Expense")?;

        let vendor_id = input
            .vendor_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let mut payee_name = input.payee_name.trim().to_string();
        if payee_name.is_empty() {
            if let Some(ref vid) = vendor_id {
                if let Some(vname) = self
                    .sqlite
                    .query_row(
                        "SELECT name FROM vendors WHERE id = ?1",
                        params![vid],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(wf_err)?
                {
                    payee_name = vname;
                }
            }
        }
        if payee_name.is_empty() {
            payee_name = if txn_type == "CREDIT" {
                "Card Credit / Refund".to_string()
            } else {
                "Card Merchant".to_string()
            };
        }

        let memo = input.memo.trim().to_string();
        let je_memo = if memo.is_empty() {
            format!("CC {} — {}", txn_type, payee_name)
        } else {
            format!("CC {} — {} ({})", txn_type, payee_name, memo)
        };

        let (je_lines, source_type) = if txn_type == "CHARGE" {
            (
                vec![
                    NewJournalLineInput {
                        account_id: expense_account_id.clone(),
                        description: format!("CC Charge — {}", payee_name),
                        debit_cents: input.amount_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: card_account_id.clone(),
                        description: format!("CC Liability — {}", payee_name),
                        debit_cents: 0,
                        credit_cents: input.amount_cents,
                    },
                ],
                "CREDIT_CARD_CHARGE",
            )
        } else {
            (
                vec![
                    NewJournalLineInput {
                        account_id: card_account_id.clone(),
                        description: format!("CC Credit — {}", payee_name),
                        debit_cents: input.amount_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: expense_account_id.clone(),
                        description: format!("CC Refund/Credit — {}", payee_name),
                        debit_cents: 0,
                        credit_cents: input.amount_cents,
                    },
                ],
                "CREDIT_CARD_CREDIT",
            )
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.txn_date.trim().to_string(),
            memo: je_memo,
            post_immediately: true,
            source_type: Some(source_type.to_string()),
            lines: je_lines,
        })?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let customer_job_id = input
            .customer_job_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let ref_no = input.ref_no.trim().to_string();
        let markup_pct = if input.markup_pct.is_finite() {
            input.markup_pct.max(0.0)
        } else {
            0.0
        };

        self.sqlite
            .execute(
                "INSERT INTO credit_card_transactions (
                    id, card_account_id, txn_type, txn_date, vendor_id, payee_name,
                    ref_no, expense_account_id, amount_cents, memo, customer_job_id,
                    is_billable, markup_pct, journal_entry_id, reconciled, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, ?15)",
                params![
                    id,
                    card_account_id,
                    txn_type,
                    input.txn_date.trim(),
                    vendor_id,
                    payee_name,
                    ref_no,
                    expense_account_id,
                    input.amount_cents,
                    memo,
                    customer_job_id,
                    if input.is_billable { 1 } else { 0 },
                    markup_pct,
                    je.id,
                    now
                ],
            )
            .map_err(wf_err)?;

        Self::record_audit(
            &self.sqlite,
            "CREDIT_CARD_TXN_RECORDED",
            "credit_card_transaction",
            &id,
            &format!(
                "Recorded {} for ${:.2} on {} ({})",
                txn_type,
                input.amount_cents as f64 / 100.0,
                card_account_name,
                payee_name
            ),
        )?;

        Ok(CreditCardTxnRecord {
            id,
            card_account_id,
            card_account_name,
            txn_type,
            txn_date: input.txn_date.trim().to_string(),
            vendor_id,
            payee_name,
            ref_no,
            expense_account_id,
            expense_account_name,
            amount_cents: input.amount_cents,
            memo,
            customer_job_id,
            is_billable: input.is_billable,
            markup_pct,
            journal_entry_id: Some(je.id),
            reconciled: false,
            created_at: now,
        })
    }

    pub fn list_credit_card_txns(
        &self,
        card_account_id: Option<&str>,
        limit: usize,
    ) -> LedgerResult<Vec<CreditCardTxnRecord>> {
        self.ensure_qb_acct_workflow_tables()?;
        let filter_id = card_account_id
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let capped = if limit == 0 { 200 } else { limit.min(2000) } as i64;

        let sql = "
            SELECT
                t.id, t.card_account_id, COALESCE(ca.name, ''), t.txn_type, t.txn_date,
                t.vendor_id, t.payee_name, t.ref_no, t.expense_account_id,
                COALESCE(ea.name, ''), t.amount_cents, t.memo, t.customer_job_id,
                t.is_billable, t.markup_pct, t.journal_entry_id, t.reconciled, t.created_at
            FROM credit_card_transactions t
            LEFT JOIN accounts ca ON ca.id = t.card_account_id
            LEFT JOIN accounts ea ON ea.id = t.expense_account_id
            WHERE (?1 IS NULL OR t.card_account_id = ?1)
            ORDER BY t.txn_date DESC, t.created_at DESC
            LIMIT ?2
        ";

        let mut stmt = self.sqlite.prepare(sql).map_err(wf_err)?;
        let rows = stmt
            .query_map(params![filter_id, capped], |r| {
                Ok(CreditCardTxnRecord {
                    id: r.get(0)?,
                    card_account_id: r.get(1)?,
                    card_account_name: r.get(2)?,
                    txn_type: r.get(3)?,
                    txn_date: r.get(4)?,
                    vendor_id: r.get(5)?,
                    payee_name: r.get(6)?,
                    ref_no: r.get(7)?,
                    expense_account_id: r.get(8)?,
                    expense_account_name: r.get(9)?,
                    amount_cents: r.get(10)?,
                    memo: r.get(11)?,
                    customer_job_id: r.get(12)?,
                    is_billable: r.get::<_, i64>(13)? != 0,
                    markup_pct: r.get(14)?,
                    journal_entry_id: r.get(15)?,
                    reconciled: r.get::<_, i64>(16)? != 0,
                    created_at: r.get(17)?,
                })
            })
            .map_err(wf_err)?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(wf_err)?);
        }
        Ok(out)
    }

    pub fn reconcile_credit_card_and_pay(
        &mut self,
        input: ReconcileCreditCardPayInput,
    ) -> LedgerResult<ReconcileCreditCardResult> {
        self.ensure_qb_acct_workflow_tables()?;
        validate_iso_date(&input.statement_date)?;

        let card_account_id = input.card_account_id.trim().to_string();
        let card_account_name = self.verify_account_name(&card_account_id, "Credit Card")?;

        let payment_action = input.payment_action.trim().to_uppercase();
        if payment_action != "WRITE_CHECK"
            && payment_action != "ENTER_BILL"
            && payment_action != "NONE"
        {
            return Err(LedgerError::Validation(format!(
                "Invalid payment_action '{}' (expected 'WRITE_CHECK', 'ENTER_BILL', or 'NONE')",
                input.payment_action
            )));
        }

        let pay_date = input
            .payment_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| input.statement_date.trim())
            .to_string();
        validate_iso_date(&pay_date)?;

        let due_date = input
            .due_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&pay_date)
            .to_string();
        validate_iso_date(&due_date)?;

        // Validate payment fields BEFORE mutating reconciled flags
        if payment_action == "WRITE_CHECK" {
            if input.payment_amount_cents <= 0 {
                return Err(LedgerError::Validation(
                    "payment_amount_cents must be > 0 for WRITE_CHECK".to_string(),
                ));
            }
            let bank_id = input
                .bank_account_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    LedgerError::Validation(
                        "bank_account_id is required for WRITE_CHECK".to_string(),
                    )
                })?;
            self.verify_account_name(bank_id, "Bank")?;
        } else if payment_action == "ENTER_BILL" {
            if input.payment_amount_cents <= 0 {
                return Err(LedgerError::Validation(
                    "payment_amount_cents must be > 0 for ENTER_BILL".to_string(),
                ));
            }
            let vendor_id = input
                .vendor_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    LedgerError::Validation("vendor_id is required for ENTER_BILL".to_string())
                })?;
            let exists: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM vendors WHERE id = ?1",
                    params![vendor_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(wf_err)?;
            if exists.is_none() {
                return Err(LedgerError::NotFound(format!(
                    "Vendor '{}' not found",
                    vendor_id
                )));
            }
        }

        // Deduplicate requested txn_ids
        let mut seen = HashSet::new();
        let mut unique_ids = Vec::new();
        for tid in &input.txn_ids {
            let trimmed = tid.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
                unique_ids.push(trimmed.to_string());
            }
        }

        let mut reconciled_txn_count = 0usize;
        let mut net_reconciled_cents = 0i64;
        for tid in &unique_ids {
            let row: Option<(String, i64)> = self
                .sqlite
                .query_row(
                    "SELECT txn_type, amount_cents FROM credit_card_transactions
                     WHERE id = ?1 AND card_account_id = ?2",
                    params![tid, card_account_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(wf_err)?;

            if let Some((txn_type, amount_cents)) = row {
                self.sqlite
                    .execute(
                        "UPDATE credit_card_transactions SET reconciled = 1 WHERE id = ?1",
                        params![tid],
                    )
                    .map_err(wf_err)?;
                reconciled_txn_count += 1;
                if txn_type == "CREDIT" {
                    net_reconciled_cents -= amount_cents;
                } else {
                    net_reconciled_cents += amount_cents;
                }
            }
        }

        let mut payment_je_id: Option<String> = None;
        let mut vendor_bill_id: Option<String> = None;
        let mut vendor_bill_number: Option<String> = None;
        let effective_pay_cents = if payment_action == "NONE" {
            0
        } else {
            input.payment_amount_cents
        };

        let memo_base = if input.memo.trim().is_empty() {
            format!(
                "Credit card reconciliation payment — {} ({})",
                card_account_name,
                input.statement_date.trim()
            )
        } else {
            input.memo.trim().to_string()
        };

        if payment_action == "WRITE_CHECK" {
            let bank_id = input.bank_account_id.as_deref().unwrap().trim().to_string();
            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: pay_date,
                memo: memo_base.clone(),
                post_immediately: true,
                source_type: Some("CREDIT_CARD_PAYMENT".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: card_account_id.clone(),
                        description: format!("Pay down {} balance", card_account_name),
                        debit_cents: effective_pay_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: bank_id,
                        description: format!("Payment to {}", card_account_name),
                        debit_cents: 0,
                        credit_cents: effective_pay_cents,
                    },
                ],
            })?;
            payment_je_id = Some(je.id);
        } else if payment_action == "ENTER_BILL" {
            let vendor_id = input.vendor_id.as_deref().unwrap().trim().to_string();
            let bill = self.create_vendor_bill(NewVendorBillInput {
                bill_number: None,
                vendor_id,
                ref_no: input.ref_no.trim().to_string(),
                bill_date: pay_date,
                due_date,
                terms: "Net 30".to_string(),
                ap_account_id: None,
                memo: memo_base.clone(),
                lines: vec![NewVendorBillLineInput {
                    expense_account_id: card_account_id.clone(),
                    item_id: None,
                    item_name: None,
                    description: format!(
                        "Credit card statement {} ({})",
                        card_account_name,
                        input.statement_date.trim()
                    ),
                    amount_cents: effective_pay_cents,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: None,
                }],
            })?;
            payment_je_id = bill.journal_entry_id.clone();
            vendor_bill_id = Some(bill.id);
            vendor_bill_number = Some(bill.bill_number);
        }

        Self::record_audit(
            &self.sqlite,
            "CREDIT_CARD_RECONCILED",
            "account",
            &card_account_id,
            &format!(
                "Reconciled {} txns (net ${:.2}, action={}, pay=${:.2}) stmt={}",
                reconciled_txn_count,
                net_reconciled_cents as f64 / 100.0,
                payment_action,
                effective_pay_cents as f64 / 100.0,
                input.statement_date.trim()
            ),
        )?;

        Ok(ReconcileCreditCardResult {
            card_account_id,
            statement_date: input.statement_date.trim().to_string(),
            reconciled_txn_count,
            net_reconciled_cents,
            payment_action,
            payment_amount_cents: effective_pay_cents,
            payment_je_id,
            vendor_bill_id,
            vendor_bill_number,
        })
    }

    // -------------------------------------------------------------------------
    // 2. Record Bounced Check (NSF) Wizard
    // -------------------------------------------------------------------------

    pub fn record_bounced_check_nsf(
        &mut self,
        input: RecordBouncedCheckNsfInput,
    ) -> LedgerResult<BouncedCheckNsfRecord> {
        self.ensure_qb_acct_workflow_tables()?;
        validate_iso_date(&input.nsf_date)?;

        if input.bank_nsf_fee_cents < 0 {
            return Err(LedgerError::Validation(
                "bank_nsf_fee_cents cannot be negative".to_string(),
            ));
        }
        if input.customer_nsf_fee_cents < 0 {
            return Err(LedgerError::Validation(
                "customer_nsf_fee_cents cannot be negative".to_string(),
            ));
        }

        let payment_id = input.customer_payment_id.trim().to_string();
        let already: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM nsf_bounced_checks WHERE customer_payment_id = ?1 LIMIT 1",
                params![payment_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(wf_err)?;
        if already.is_some() {
            return Err(LedgerError::Conflict(format!(
                "Customer payment '{}' has already been recorded as NSF",
                payment_id
            )));
        }

        let (
            customer_id,
            customer_name,
            payment_number,
            deposit_to_account_id,
            total_amount_cents,
            bank_deposit_id,
        ): (String, String, String, String, i64, Option<String>) = self
            .sqlite
            .query_row(
                "SELECT customer_id, customer_name, payment_number, deposit_to_account_id,
                        total_amount_cents, bank_deposit_id
                 FROM customer_payments
                 WHERE id = ?1",
                params![payment_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(wf_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer payment '{}' not found", payment_id))
            })?;

        if total_amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Customer payment amount must be greater than $0.00".to_string(),
            ));
        }

        // Gather linked invoice allocations
        let allocations: Vec<(String, i64)> = {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT invoice_id, amount_cents FROM payment_allocations WHERE payment_id = ?1",
                )
                .map_err(wf_err)?;
            let mapped = stmt
                .query_map(params![payment_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(wf_err)?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(row.map_err(wf_err)?);
            }
            out
        };

        let primary_invoice_id = allocations.first().map(|(id, _)| id.clone());

        // Resolve bank account to credit
        let bank_account_id = match input
            .bank_account_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => {
                if let Some(ref dep_id) = bank_deposit_id {
                    self.sqlite
                        .query_row(
                            "SELECT bank_account_id FROM bank_deposits WHERE id = ?1",
                            params![dep_id],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(wf_err)?
                        .unwrap_or(deposit_to_account_id)
                } else {
                    deposit_to_account_id
                }
            }
        };
        self.verify_account_name(&bank_account_id, "Bank")?;

        // Resolve AR account to debit
        let ar_account_id = match input
            .ar_account_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => {
                if let Some(ref inv_id) = primary_invoice_id {
                    self.sqlite
                        .query_row(
                            "SELECT ar_account_id FROM invoices WHERE id = ?1",
                            params![inv_id],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(wf_err)?
                        .unwrap_or(String::new())
                } else {
                    String::new()
                }
            }
        };
        let ar_account_id = if ar_account_id.is_empty() {
            self.resolve_or_create_system_account(
                "1100",
                "Accounts Receivable",
                AccountSubtype::AccountsReceivable,
            )?
        } else {
            ar_account_id
        };

        let memo = input.memo.trim().to_string();
        let rev_memo = if memo.is_empty() {
            format!("NSF bounced check reversal — {} ({})", customer_name, payment_number)
        } else {
            format!(
                "NSF bounced check reversal — {} ({}): {}",
                customer_name, payment_number, memo
            )
        };

        // 1. Reversal JE: DR AR / CR Bank
        let reversal_je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.nsf_date.trim().to_string(),
            memo: rev_memo,
            post_immediately: true,
            source_type: Some("NSF_REVERSAL".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: ar_account_id.clone(),
                    description: format!("NSF reversal AR — {}", customer_name),
                    debit_cents: total_amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: bank_account_id.clone(),
                    description: format!("NSF returned check — {}", payment_number),
                    debit_cents: 0,
                    credit_cents: total_amount_cents,
                },
            ],
        })?;

        // 2. Re-open allocated invoices
        for (inv_id, alloc_amt) in &allocations {
            let inv_row: Option<(i64, i64, String)> = self
                .sqlite
                .query_row(
                    "SELECT total_cents, amount_paid_cents, status FROM invoices WHERE id = ?1",
                    params![inv_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(wf_err)?;

            if let Some((total_cents, old_paid, old_status)) = inv_row {
                if old_status != "VOIDED" {
                    let new_paid = (old_paid - *alloc_amt).max(0);
                    let new_balance = (total_cents - new_paid).max(0);
                    let new_status = if new_paid == 0 {
                        "OPEN"
                    } else if new_balance == 0 {
                        "PAID"
                    } else {
                        "PARTIAL"
                    };
                    self.sqlite
                        .execute(
                            "UPDATE invoices
                             SET amount_paid_cents = ?1, balance_due_cents = ?2, status = ?3
                             WHERE id = ?4",
                            params![new_paid, new_balance, new_status, inv_id],
                        )
                        .map_err(wf_err)?;
                }
            }
        }

        // 3. Bank NSF fee expense JE: DR Bank Fee Expense / CR Bank
        if input.bank_nsf_fee_cents > 0 {
            let fee_exp_id = match input
                .bank_fee_expense_account_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(id) => id.to_string(),
                None => self.resolve_or_create_system_account(
                    "6050",
                    "Bank Charges & Processing Fees",
                    AccountSubtype::Expense,
                )?,
            };
            self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: input.nsf_date.trim().to_string(),
                memo: format!("Bank NSF fee — {} ({})", customer_name, payment_number),
                post_immediately: true,
                source_type: Some("NSF_BANK_FEE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: fee_exp_id,
                        description: format!("Bank NSF charge — {}", payment_number),
                        debit_cents: input.bank_nsf_fee_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: bank_account_id,
                        description: format!("Bank NSF fee withdrawal — {}", payment_number),
                        debit_cents: 0,
                        credit_cents: input.bank_nsf_fee_cents,
                    },
                ],
            })?;
        }

        // 4. Customer NSF fee invoice
        let fee_invoice_id = if input.customer_nsf_fee_cents > 0 {
            let fee_income_id = match input
                .fee_income_account_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(id) => id.to_string(),
                None => self.resolve_or_create_system_account(
                    "4900",
                    "Interest & Other Income",
                    AccountSubtype::OtherIncome,
                )?,
            };
            let inv = self.create_invoice(NewInvoiceInput {
                invoice_number: None,
                customer_id: customer_id.clone(),
                invoice_date: input.nsf_date.trim().to_string(),
                due_date: input.nsf_date.trim().to_string(),
                terms: "Due on Receipt".to_string(),
                ar_account_id: Some(ar_account_id),
                memo: format!("NSF returned check fee ({})", payment_number),
                customer_message: "Fee assessed for returned / non-sufficient funds check."
                    .to_string(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "NSF Returned Check Fee".to_string(),
                    description: format!("Returned check fee for payment {}", payment_number),
                    quantity_hundredths: 100,
                    unit_price_cents: input.customer_nsf_fee_cents,
                    amount_cents: input.customer_nsf_fee_cents,
                    income_account_id: Some(fee_income_id),
                    class_name: None,
                    is_taxable: false,
                }],
            })?;
            Some(inv.id)
        } else {
            None
        };

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO nsf_bounced_checks (
                    id, customer_payment_id, customer_id, invoice_id,
                    check_amount_cents, bank_nsf_fee_cents, customer_nsf_fee_cents,
                    nsf_date, reversal_je_id, fee_invoice_id, memo, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    id,
                    payment_id,
                    customer_id,
                    primary_invoice_id,
                    total_amount_cents,
                    input.bank_nsf_fee_cents,
                    input.customer_nsf_fee_cents,
                    input.nsf_date.trim(),
                    reversal_je.id,
                    fee_invoice_id,
                    memo,
                    now
                ],
            )
            .map_err(wf_err)?;

        Self::record_audit(
            &self.sqlite,
            "BOUNCED_CHECK_NSF_RECORDED",
            "nsf_bounced_check",
            &id,
            &format!(
                "Recorded NSF for {} payment {} (${:.2}, bank_fee=${:.2}, cust_fee=${:.2})",
                customer_name,
                payment_number,
                total_amount_cents as f64 / 100.0,
                input.bank_nsf_fee_cents as f64 / 100.0,
                input.customer_nsf_fee_cents as f64 / 100.0
            ),
        )?;

        Ok(BouncedCheckNsfRecord {
            id,
            customer_payment_id: payment_id,
            customer_id,
            customer_name,
            invoice_id: primary_invoice_id,
            check_amount_cents: total_amount_cents,
            bank_nsf_fee_cents: input.bank_nsf_fee_cents,
            customer_nsf_fee_cents: input.customer_nsf_fee_cents,
            nsf_date: input.nsf_date.trim().to_string(),
            reversal_je_id: Some(reversal_je.id),
            fee_invoice_id,
            memo,
            created_at: now,
        })
    }

    pub fn list_bounced_checks(&self, limit: usize) -> LedgerResult<Vec<BouncedCheckNsfRecord>> {
        self.ensure_qb_acct_workflow_tables()?;
        let capped = if limit == 0 { 200 } else { limit.min(2000) } as i64;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT n.id, n.customer_payment_id, n.customer_id, COALESCE(c.name, ''),
                        n.invoice_id, n.check_amount_cents, n.bank_nsf_fee_cents,
                        n.customer_nsf_fee_cents, n.nsf_date, n.reversal_je_id,
                        n.fee_invoice_id, n.memo, n.created_at
                 FROM nsf_bounced_checks n
                 LEFT JOIN customers c ON c.id = n.customer_id
                 ORDER BY n.nsf_date DESC, n.created_at DESC
                 LIMIT ?1",
            )
            .map_err(wf_err)?;

        let rows = stmt
            .query_map(params![capped], |r| {
                Ok(BouncedCheckNsfRecord {
                    id: r.get(0)?,
                    customer_payment_id: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    invoice_id: r.get(4)?,
                    check_amount_cents: r.get(5)?,
                    bank_nsf_fee_cents: r.get(6)?,
                    customer_nsf_fee_cents: r.get(7)?,
                    nsf_date: r.get(8)?,
                    reversal_je_id: r.get(9)?,
                    fee_invoice_id: r.get(10)?,
                    memo: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })
            .map_err(wf_err)?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(wf_err)?);
        }
        Ok(out)
    }

    // -------------------------------------------------------------------------
    // 3. Prepaid Expense & Deferred Revenue Amortization + Batch Monthly Depreciation
    // -------------------------------------------------------------------------

    pub fn create_amortization_schedule(
        &mut self,
        input: CreateAmortizationScheduleInput,
    ) -> LedgerResult<AmortizationScheduleRecord> {
        self.ensure_qb_acct_workflow_tables()?;
        validate_iso_date(&input.start_date)?;

        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Amortization schedule name cannot be empty".to_string(),
            ));
        }

        let schedule_type = input.schedule_type.trim().to_uppercase();
        if schedule_type != "PREPAID_EXPENSE" && schedule_type != "DEFERRED_REVENUE" {
            return Err(LedgerError::Validation(format!(
                "Invalid schedule_type '{}' (expected 'PREPAID_EXPENSE' or 'DEFERRED_REVENUE')",
                input.schedule_type
            )));
        }

        if input.total_amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "total_amount_cents must be greater than $0.00".to_string(),
            ));
        }
        if input.months < 1 || input.months > 600 {
            return Err(LedgerError::Validation(
                "months must be between 1 and 600".to_string(),
            ));
        }

        let source_account_id = input.source_account_id.trim().to_string();
        let target_account_id = input.target_account_id.trim().to_string();
        let source_account_name = self.verify_account_name(&source_account_id, "Source")?;
        let target_account_name = self.verify_account_name(&target_account_id, "Target")?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let memo = input.memo.trim().to_string();

        self.sqlite
            .execute(
                "INSERT INTO amortization_schedules (
                    id, name, schedule_type, source_account_id, target_account_id,
                    total_amount_cents, start_date, months, posted_months,
                    posted_amount_cents, status, memo, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0, 'ACTIVE', ?9, ?10)",
                params![
                    id,
                    name,
                    schedule_type,
                    source_account_id,
                    target_account_id,
                    input.total_amount_cents,
                    input.start_date.trim(),
                    input.months,
                    memo,
                    now
                ],
            )
            .map_err(wf_err)?;

        Self::record_audit(
            &self.sqlite,
            "AMORTIZATION_SCHEDULE_CREATED",
            "amortization_schedule",
            &id,
            &format!(
                "Created {} schedule '{}' for ${:.2} over {} months",
                schedule_type,
                name,
                input.total_amount_cents as f64 / 100.0,
                input.months
            ),
        )?;

        Ok(AmortizationScheduleRecord {
            id,
            name,
            schedule_type,
            source_account_id,
            source_account_name,
            target_account_id,
            target_account_name,
            total_amount_cents: input.total_amount_cents,
            start_date: input.start_date.trim().to_string(),
            months: input.months,
            posted_months: 0,
            posted_amount_cents: 0,
            remaining_amount_cents: input.total_amount_cents,
            status: "ACTIVE".to_string(),
            memo,
            created_at: now,
        })
    }

    pub fn list_amortization_schedules(&self) -> LedgerResult<Vec<AmortizationScheduleRecord>> {
        self.ensure_qb_acct_workflow_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT s.id, s.name, s.schedule_type, s.source_account_id, COALESCE(sa.name, ''),
                        s.target_account_id, COALESCE(ta.name, ''), s.total_amount_cents,
                        s.start_date, s.months, s.posted_months, s.posted_amount_cents,
                        s.status, s.memo, s.created_at
                 FROM amortization_schedules s
                 LEFT JOIN accounts sa ON sa.id = s.source_account_id
                 LEFT JOIN accounts ta ON ta.id = s.target_account_id
                 ORDER BY s.created_at DESC, s.name ASC",
            )
            .map_err(wf_err)?;

        let rows = stmt
            .query_map([], |r| {
                let total: i64 = r.get(7)?;
                let posted: i64 = r.get(11)?;
                Ok(AmortizationScheduleRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    schedule_type: r.get(2)?,
                    source_account_id: r.get(3)?,
                    source_account_name: r.get(4)?,
                    target_account_id: r.get(5)?,
                    target_account_name: r.get(6)?,
                    total_amount_cents: total,
                    start_date: r.get(8)?,
                    months: r.get(9)?,
                    posted_months: r.get(10)?,
                    posted_amount_cents: posted,
                    remaining_amount_cents: (total - posted).max(0),
                    status: r.get(12)?,
                    memo: r.get(13)?,
                    created_at: r.get(14)?,
                })
            })
            .map_err(wf_err)?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(wf_err)?);
        }
        Ok(out)
    }

    pub fn preview_amortization_schedule(
        &self,
        schedule_id: &str,
    ) -> LedgerResult<Vec<AmortizationPeriodPreview>> {
        self.ensure_qb_acct_workflow_tables()?;
        let (total_cents, start_date_str, months): (i64, String, i64) = self
            .sqlite
            .query_row(
                "SELECT total_amount_cents, start_date, months
                 FROM amortization_schedules WHERE id = ?1",
                params![schedule_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(wf_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Amortization schedule '{}' not found", schedule_id))
            })?;

        let start_date = validate_iso_date(&start_date_str)?;
        let amounts = compute_largest_remainder_schedule(total_cents, months);

        let mut posted_map: HashMap<i64, String> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT period_number, journal_entry_id
                     FROM amortization_postings WHERE schedule_id = ?1",
                )
                .map_err(wf_err)?;
            let rows = stmt
                .query_map(params![schedule_id.trim()], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(wf_err)?;
            for row in rows {
                let (p, je_id) = row.map_err(wf_err)?;
                posted_map.insert(p, je_id);
            }
        }

        let mut cumulative = 0i64;
        let mut out = Vec::with_capacity(amounts.len());
        for (idx, amt) in amounts.into_iter().enumerate() {
            let period_number = (idx + 1) as i64;
            let period_date = add_months_clamped(start_date, idx as i32)
                .format("%Y-%m-%d")
                .to_string();
            cumulative += amt;
            let je_id = posted_map.get(&period_number).cloned();
            out.push(AmortizationPeriodPreview {
                period_number,
                period_date,
                amount_cents: amt,
                cumulative_cents: cumulative,
                remaining_cents: (total_cents - cumulative).max(0),
                posted: je_id.is_some(),
                journal_entry_id: je_id,
            });
        }
        Ok(out)
    }

    pub fn post_due_amortization_and_depreciation(
        &mut self,
        as_of_date: &str,
        include_fixed_assets: bool,
        dry_run: bool,
    ) -> LedgerResult<AmortizationBatchPostResult> {
        self.ensure_qb_acct_workflow_tables()?;
        let as_of = as_of_date.trim().to_string();
        validate_iso_date(&as_of)?;
        let as_of_ym = &as_of[..7];

        let mut items = Vec::new();
        let mut amort_count = 0usize;
        let mut amort_total = 0i64;
        let mut depr_count = 0usize;
        let mut depr_total = 0i64;

        let schedules = self.list_amortization_schedules()?;
        for sched in schedules {
            if sched.status != "ACTIVE" {
                continue;
            }
            let periods = self.preview_amortization_schedule(&sched.id)?;
            let mut new_posted_months = sched.posted_months;
            let mut new_posted_amount = sched.posted_amount_cents;

            for p in periods {
                if p.posted || p.period_date.as_str() > as_of.as_str() {
                    continue;
                }
                let je_id = if !dry_run {
                    let (dr_acc, cr_acc) = if sched.schedule_type == "PREPAID_EXPENSE" {
                        (
                            sched.target_account_id.clone(),
                            sched.source_account_id.clone(),
                        )
                    } else {
                        (
                            sched.source_account_id.clone(),
                            sched.target_account_id.clone(),
                        )
                    };
                    let je = self.create_journal_entry(NewJournalEntryInput {
                        entry_number: None,
                        entry_date: p.period_date.clone(),
                        memo: format!(
                            "Amortization ({}/{}) — {}",
                            p.period_number, sched.months, sched.name
                        ),
                        post_immediately: true,
                        source_type: Some("AMORTIZATION".to_string()),
                        lines: vec![
                            NewJournalLineInput {
                                account_id: dr_acc,
                                description: format!(
                                    "{} period {}/{}",
                                    sched.name, p.period_number, sched.months
                                ),
                                debit_cents: p.amount_cents,
                                credit_cents: 0,
                            },
                            NewJournalLineInput {
                                account_id: cr_acc,
                                description: format!(
                                    "{} period {}/{}",
                                    sched.name, p.period_number, sched.months
                                ),
                                debit_cents: 0,
                                credit_cents: p.amount_cents,
                            },
                        ],
                    })?;

                    let posting_id = Uuid::new_v4().to_string();
                    let now = Utc::now().to_rfc3339();
                    self.sqlite
                        .execute(
                            "INSERT INTO amortization_postings (
                                id, schedule_id, period_number, period_date,
                                amount_cents, journal_entry_id, posted_at
                            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                            params![
                                posting_id,
                                sched.id,
                                p.period_number,
                                p.period_date,
                                p.amount_cents,
                                je.id,
                                now
                            ],
                        )
                        .map_err(wf_err)?;

                    new_posted_months += 1;
                    new_posted_amount += p.amount_cents;
                    Some(je.id)
                } else {
                    None
                };

                amort_count += 1;
                amort_total += p.amount_cents;
                items.push(AmortizationBatchPostedItem {
                    kind: "AMORTIZATION".to_string(),
                    reference_id: sched.id.clone(),
                    name: format!("{} ({}/{})", sched.name, p.period_number, sched.months),
                    period_date: p.period_date,
                    amount_cents: p.amount_cents,
                    journal_entry_id: je_id,
                });
            }

            if !dry_run && new_posted_months != sched.posted_months {
                let status = if new_posted_months >= sched.months {
                    "COMPLETED"
                } else {
                    "ACTIVE"
                };
                self.sqlite
                    .execute(
                        "UPDATE amortization_schedules
                         SET posted_months = ?1, posted_amount_cents = ?2, status = ?3
                         WHERE id = ?4",
                        params![new_posted_months, new_posted_amount, status, sched.id],
                    )
                    .map_err(wf_err)?;
            }
        }

        if include_fixed_assets {
            let assets = self.list_fixed_assets()?;
            for asset in assets {
                if asset.purchase_date.as_str() > as_of.as_str() {
                    continue;
                }
                if let Some(ref last_dt) = asset.last_depreciation_date {
                    if last_dt.starts_with(as_of_ym) || last_dt.as_str() >= as_of.as_str() {
                        continue;
                    }
                }
                let depreciable_base =
                    (asset.purchase_cost_cents - asset.salvage_value_cents).max(0);
                let remaining = (depreciable_base - asset.accumulated_depreciation_cents).max(0);
                if remaining <= 0 {
                    continue;
                }
                let monthly_depr = if asset
                    .depreciation_method
                    .eq_ignore_ascii_case("DOUBLE_DECLINING")
                {
                    ((asset.net_book_value_cents * 2) / asset.useful_life_months.max(12)).max(100)
                } else {
                    (depreciable_base / asset.useful_life_months.max(12)).max(100)
                };
                let depr_amount = monthly_depr.min(remaining);

                let je_id = if !dry_run {
                    let _updated = self.record_fixed_asset_depreciation(RecordDepreciationInput {
                        asset_id: asset.id.clone(),
                        depreciation_date: as_of.clone(),
                        months_to_depreciate: 1,
                        memo: format!(
                            "Batch monthly depreciation ({}) — {} ({})",
                            as_of_ym, asset.name, asset.asset_number
                        ),
                    })?;
                    self.sqlite
                        .query_row(
                            "SELECT id FROM journal_entries
                             WHERE source_type = 'FIXED_ASSET_DEPRECIATION'
                             ORDER BY created_at DESC LIMIT 1",
                            [],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(wf_err)?
                } else {
                    None
                };

                depr_count += 1;
                depr_total += depr_amount;
                items.push(AmortizationBatchPostedItem {
                    kind: "DEPRECIATION".to_string(),
                    reference_id: asset.id,
                    name: format!("{} ({})", asset.name, asset.asset_number),
                    period_date: as_of.clone(),
                    amount_cents: depr_amount,
                    journal_entry_id: je_id,
                });
            }
        }

        if !dry_run && (amort_count > 0 || depr_count > 0) {
            Self::record_audit(
                &self.sqlite,
                "AMORTIZATION_DEPR_BATCH_POSTED",
                "batch_posting",
                &as_of,
                &format!(
                    "Posted {} amortization (${:.2}) and {} depreciation (${:.2}) as of {}",
                    amort_count,
                    amort_total as f64 / 100.0,
                    depr_count,
                    depr_total as f64 / 100.0,
                    as_of
                ),
            )?;
        }

        Ok(AmortizationBatchPostResult {
            as_of_date: as_of,
            dry_run,
            amortization_posted_count: amort_count,
            amortization_total_cents: amort_total,
            depreciation_posted_count: depr_count,
            depreciation_total_cents: depr_total,
            items,
        })
    }

    // -------------------------------------------------------------------------
    // 4. Batch Invoicing
    // -------------------------------------------------------------------------

    pub fn run_batch_invoicing(
        &mut self,
        input: BatchInvoicingInput,
    ) -> LedgerResult<BatchInvoicingResult> {
        validate_iso_date(&input.invoice_date)?;
        validate_iso_date(&input.due_date)?;

        let mode = input.mode.trim().to_uppercase();
        if mode != "SHARED_TEMPLATE" && mode != "UNBILLED_TIME" {
            return Err(LedgerError::Validation(format!(
                "Invalid batch invoicing mode '{}' (expected 'SHARED_TEMPLATE' or 'UNBILLED_TIME')",
                input.mode
            )));
        }

        let terms = if input.terms.trim().is_empty() {
            "Net 30".to_string()
        } else {
            input.terms.trim().to_string()
        };
        let tax_rate_bps = input.tax_rate_bps.max(0);
        let mut created_rows = Vec::new();
        let mut total_billed_cents = 0i64;

        if mode == "SHARED_TEMPLATE" {
            if input.customer_ids.is_empty() {
                return Err(LedgerError::Validation(
                    "customer_ids cannot be empty for SHARED_TEMPLATE batch invoicing".to_string(),
                ));
            }
            if input.template_lines.is_empty() {
                return Err(LedgerError::Validation(
                    "template_lines cannot be empty for SHARED_TEMPLATE batch invoicing"
                        .to_string(),
                ));
            }

            let mut invoice_lines = Vec::with_capacity(input.template_lines.len());
            let mut subtotal_cents = 0i64;
            let mut taxable_subtotal_cents = 0i64;

            for line in &input.template_lines {
                let qty = if line.quantity_hundredths <= 0 {
                    100
                } else {
                    line.quantity_hundredths
                };
                let amt = (qty * line.unit_price_cents) / 100;
                if amt <= 0 {
                    return Err(LedgerError::Validation(
                        "Batch invoice template line amount must be greater than $0.00".to_string(),
                    ));
                }
                subtotal_cents += amt;
                if line.is_taxable {
                    taxable_subtotal_cents += amt;
                }
                invoice_lines.push(NewInvoiceLineInput {
                    item_id: line.item_id.clone(),
                    item_name: line.item_name.clone(),
                    description: line.description.clone(),
                    quantity_hundredths: qty,
                    unit_price_cents: line.unit_price_cents,
                    amount_cents: amt,
                    income_account_id: line
                        .income_account_id
                        .clone()
                        .or_else(|| input.default_income_account_id.clone()),
                    class_name: line.class_name.clone(),
                    is_taxable: line.is_taxable,
                });
            }

            let tax_cents = (taxable_subtotal_cents * tax_rate_bps + 5000) / 10_000;
            let total_cents = subtotal_cents + tax_cents;

            let mut seen = HashSet::new();
            for raw_cid in &input.customer_ids {
                let cid = raw_cid.trim();
                if cid.is_empty() || !seen.insert(cid.to_string()) {
                    continue;
                }
                let customer_name: String = self
                    .sqlite
                    .query_row(
                        "SELECT name FROM customers WHERE id = ?1",
                        params![cid],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(wf_err)?
                    .ok_or_else(|| {
                        LedgerError::NotFound(format!("Customer '{}' not found", cid))
                    })?;

                let (invoice_id, invoice_number) = if !input.dry_run {
                    let inv = self.create_invoice(NewInvoiceInput {
                        invoice_number: None,
                        customer_id: cid.to_string(),
                        invoice_date: input.invoice_date.trim().to_string(),
                        due_date: input.due_date.trim().to_string(),
                        terms: terms.clone(),
                        ar_account_id: input.ar_account_id.clone(),
                        memo: input.memo.trim().to_string(),
                        customer_message: input.customer_message.trim().to_string(),
                        tax_rate_bps,
                        post_immediately: input.post_immediately,
                        lines: invoice_lines.clone(),
                    })?;
                    (Some(inv.id), Some(inv.invoice_number))
                } else {
                    (None, None)
                };

                total_billed_cents += total_cents;
                created_rows.push(BatchInvoiceCreatedRow {
                    customer_id: cid.to_string(),
                    customer_name,
                    invoice_id,
                    invoice_number,
                    line_count: invoice_lines.len(),
                    subtotal_cents,
                    tax_cents,
                    total_cents,
                    time_entry_ids: Vec::new(),
                });
            }
        } else {
            // UNBILLED_TIME mode
            let customer_filter: HashSet<String> = input
                .customer_ids
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();

            let default_income_id = match input
                .default_income_account_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(id) => id.to_string(),
                None => self.resolve_or_create_system_account(
                    "4000",
                    "Service Revenue",
                    AccountSubtype::Income,
                )?,
            };

            struct RawTimeRow {
                id: String,
                customer_id: String,
                customer_name: String,
                service_item_id: Option<String>,
                item_name: String,
                item_income_account_id: Option<String>,
                description: String,
                duration_minutes: i64,
                hourly_rate_cents: i64,
            }

            let raw_rows: Vec<RawTimeRow> = {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT t.id, t.customer_id, c.name, t.service_item_id,
                                COALESCE(i.name, 'Professional Services'), i.income_account_id,
                                t.description, t.duration_minutes, t.hourly_rate_cents
                         FROM time_entries t
                         JOIN customers c ON c.id = t.customer_id
                         LEFT JOIN items i ON i.id = t.service_item_id
                         WHERE t.is_billable = 1
                           AND t.billing_status = 'UNBILLED'
                           AND t.invoice_id IS NULL
                         ORDER BY c.name ASC, t.activity_date ASC, t.created_at ASC",
                    )
                    .map_err(wf_err)?;
                let mapped = stmt
                    .query_map([], |r| {
                        Ok(RawTimeRow {
                            id: r.get(0)?,
                            customer_id: r.get(1)?,
                            customer_name: r.get(2)?,
                            service_item_id: r.get(3)?,
                            item_name: r.get(4)?,
                            item_income_account_id: r.get(5)?,
                            description: r.get(6)?,
                            duration_minutes: r.get(7)?,
                            hourly_rate_cents: r.get(8)?,
                        })
                    })
                    .map_err(wf_err)?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(wf_err)?);
                }
                out
            };

            let mut grouped: BTreeMap<(String, String), Vec<RawTimeRow>> = BTreeMap::new();
            for row in raw_rows {
                if !customer_filter.is_empty() && !customer_filter.contains(&row.customer_id) {
                    continue;
                }
                grouped
                    .entry((row.customer_name.clone(), row.customer_id.clone()))
                    .or_default()
                    .push(row);
            }

            for ((customer_name, customer_id), entries) in grouped {
                let mut lines = Vec::new();
                let mut time_entry_ids = Vec::new();
                let mut subtotal_cents = 0i64;

                for e in entries {
                    let amt = (e.duration_minutes * e.hourly_rate_cents) / 60;
                    if amt <= 0 {
                        continue;
                    }
                    let qty_hundredths = ((e.duration_minutes * 100) + 30) / 60;
                    subtotal_cents += amt;
                    time_entry_ids.push(e.id);
                    lines.push(NewInvoiceLineInput {
                        item_id: e.service_item_id,
                        item_name: e.item_name,
                        description: e.description,
                        quantity_hundredths: qty_hundredths.max(1),
                        unit_price_cents: e.hourly_rate_cents,
                        amount_cents: amt,
                        income_account_id: e
                            .item_income_account_id
                            .or_else(|| Some(default_income_id.clone())),
                        class_name: None,
                        is_taxable: false,
                    });
                }

                if lines.is_empty() {
                    continue;
                }

                let tax_cents = 0i64;
                let total_cents = subtotal_cents;

                let (invoice_id, invoice_number) = if !input.dry_run {
                    let inv = self.create_invoice(NewInvoiceInput {
                        invoice_number: None,
                        customer_id: customer_id.clone(),
                        invoice_date: input.invoice_date.trim().to_string(),
                        due_date: input.due_date.trim().to_string(),
                        terms: terms.clone(),
                        ar_account_id: input.ar_account_id.clone(),
                        memo: if input.memo.trim().is_empty() {
                            "Batch invoice from unbilled time entries".to_string()
                        } else {
                            input.memo.trim().to_string()
                        },
                        customer_message: input.customer_message.trim().to_string(),
                        tax_rate_bps: 0,
                        post_immediately: input.post_immediately,
                        lines: lines.clone(),
                    })?;

                    for tid in &time_entry_ids {
                        self.sqlite
                            .execute(
                                "UPDATE time_entries
                                 SET billing_status = 'BILLED', invoice_id = ?1
                                 WHERE id = ?2",
                                params![inv.id, tid],
                            )
                            .map_err(wf_err)?;
                    }
                    (Some(inv.id), Some(inv.invoice_number))
                } else {
                    (None, None)
                };

                total_billed_cents += total_cents;
                created_rows.push(BatchInvoiceCreatedRow {
                    customer_id,
                    customer_name,
                    invoice_id,
                    invoice_number,
                    line_count: lines.len(),
                    subtotal_cents,
                    tax_cents,
                    total_cents,
                    time_entry_ids,
                });
            }
        }

        if !input.dry_run && !created_rows.is_empty() {
            Self::record_audit(
                &self.sqlite,
                "BATCH_INVOICING_COMPLETED",
                "batch_invoicing",
                &mode,
                &format!(
                    "Created {} invoices totaling ${:.2} via {}",
                    created_rows.len(),
                    total_billed_cents as f64 / 100.0,
                    mode
                ),
            )?;
        }

        Ok(BatchInvoicingResult {
            mode,
            dry_run: input.dry_run,
            invoice_count: created_rows.len(),
            total_billed_cents,
            invoices: created_rows,
        })
    }

    // -------------------------------------------------------------------------
    // 5. Multi-Company Consolidated Financials (with Eliminations)
    // -------------------------------------------------------------------------

    pub fn generate_consolidated_financials(
        &self,
        input: ConsolidatedReportInput,
    ) -> LedgerResult<ConsolidatedFinancialReport> {
        let start_date = if input.start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(&input.start_date)?;
            input.start_date.trim().to_string()
        };
        let end_date = if input.end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(&input.end_date)?;
            input.end_date.trim().to_string()
        };
        let as_of_date = if input.as_of_date.trim().is_empty() {
            end_date.clone()
        } else {
            validate_iso_date(&input.as_of_date)?;
            input.as_of_date.trim().to_string()
        };

        let basis_norm = input.basis.trim().to_uppercase();
        let cash_only = match basis_norm.as_str() {
            "" | "ACCRUAL" => false,
            "CASH" => true,
            other => {
                return Err(LedgerError::Validation(format!(
                    "Invalid accounting basis '{}' (expected 'ACCRUAL' or 'CASH')",
                    other
                )));
            }
        };
        let basis_label = if cash_only { "CASH" } else { "ACCRUAL" }.to_string();

        // Validate and open additional company DBs strictly read-only
        let mut extra_conns: Vec<(String, SqliteConnection)> = Vec::new();
        for raw_path in &input.company_db_paths {
            let trimmed = raw_path.trim();
            if trimmed.is_empty() {
                return Err(LedgerError::Validation(
                    "Additional company DB path cannot be empty".to_string(),
                ));
            }
            let path = Path::new(trimmed);
            let is_db = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("db"))
                .unwrap_or(false);
            if !is_db {
                return Err(LedgerError::Validation(format!(
                    "Invalid company DB path '{}': only .db files are permitted",
                    trimmed
                )));
            }
            if !path.is_file() {
                return Err(LedgerError::NotFound(format!(
                    "Company database file '{}' does not exist",
                    trimmed
                )));
            }
            let conn = SqliteConnection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| {
                    LedgerError::Storage(format!(
                        "Failed to open company DB '{}' read-only: {}",
                        trimmed, e
                    ))
                })?;
            extra_conns.push((trimmed.to_string(), conn));
        }

        // Gather metadata & raw P&L + BS activities for primary + each secondary DB
        let (primary_id, primary_name) = read_company_meta_readonly(&self.sqlite, "Primary Company");
        let mut companies = vec![ConsolidatedCompanyColumn {
            company_id: primary_id,
            company_name: primary_name,
            source_path: self.sqlite_path().map(|p| p.display().to_string()),
            is_primary: true,
        }];

        let mut all_pl: Vec<Vec<CompanyAccountBalanceRow>> = Vec::new();
        let mut all_bs: Vec<Vec<CompanyAccountBalanceRow>> = Vec::new();

        all_pl.push(query_company_activity_raw(
            &self.sqlite,
            &start_date,
            &end_date,
            cash_only,
        )?);
        all_bs.push(query_company_activity_raw(
            &self.sqlite,
            "0000-01-01",
            &as_of_date,
            cash_only,
        )?);

        for (path_str, conn) in &extra_conns {
            let fallback = Path::new(path_str)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Company");
            let (cid, cname) = read_company_meta_readonly(conn, fallback);
            companies.push(ConsolidatedCompanyColumn {
                company_id: cid,
                company_name: cname,
                source_path: Some(path_str.clone()),
                is_primary: false,
            });
            all_pl.push(query_company_activity_raw(
                conn,
                &start_date,
                &end_date,
                cash_only,
            )?);
            all_bs.push(query_company_activity_raw(
                conn,
                "0000-01-01",
                &as_of_date,
                cash_only,
            )?);
        }

        let num_companies = companies.len();

        // Build elimination lookup by account_code (summed if multiple entries target same code)
        let mut elim_by_code: BTreeMap<String, i64> = BTreeMap::new();
        for elim in &input.eliminations {
            let code = elim.account_code.trim().to_string();
            if code.is_empty() || elim.amount_cents == 0 {
                continue;
            }
            *elim_by_code.entry(code).or_insert(0) += -elim.amount_cents;
        }

        // Merge P&L rows keyed by account_code
        struct AccBucket {
            name: String,
            account_type: AccountType,
            account_subtype: AccountSubtype,
            amounts: Vec<i64>,
        }

        let mut pl_map: BTreeMap<String, AccBucket> = BTreeMap::new();
        for (idx, comp_rows) in all_pl.iter().enumerate() {
            for r in comp_rows {
                if r.account_type != AccountType::Revenue && r.account_type != AccountType::Expense {
                    continue;
                }
                if r.amount_cents == 0 {
                    continue;
                }
                let entry = pl_map.entry(r.code.clone()).or_insert_with(|| AccBucket {
                    name: r.name.clone(),
                    account_type: r.account_type,
                    account_subtype: r.account_subtype,
                    amounts: vec![0; num_companies],
                });
                entry.amounts[idx] += r.amount_cents;
            }
        }

        // Merge BS rows keyed by account_code + compute synthetic Retained Earnings / Current NI per company
        let mut bs_map: BTreeMap<String, AccBucket> = BTreeMap::new();
        let mut ni_through_as_of = vec![0i64; num_companies];
        for (idx, comp_rows) in all_bs.iter().enumerate() {
            for r in comp_rows {
                match r.account_type {
                    AccountType::Revenue => ni_through_as_of[idx] += r.amount_cents,
                    AccountType::Expense => ni_through_as_of[idx] -= r.amount_cents,
                    AccountType::Asset | AccountType::Liability | AccountType::Equity => {
                        if r.amount_cents == 0 {
                            continue;
                        }
                        let entry = bs_map.entry(r.code.clone()).or_insert_with(|| AccBucket {
                            name: r.name.clone(),
                            account_type: r.account_type,
                            account_subtype: r.account_subtype,
                            amounts: vec![0; num_companies],
                        });
                        entry.amounts[idx] += r.amount_cents;
                    }
                }
            }
        }

        if ni_through_as_of.iter().any(|&v| v != 0) {
            bs_map.insert(
                "3999-NI".to_string(),
                AccBucket {
                    name: "Retained Earnings & Current Net Income".to_string(),
                    account_type: AccountType::Equity,
                    account_subtype: AccountSubtype::RetainedEarnings,
                    amounts: ni_through_as_of,
                },
            );
        }

        let mut pl_rows = Vec::new();
        let mut pl_total_income_cents = 0i64;
        let mut pl_total_expense_cents = 0i64;

        for (code, bucket) in pl_map {
            let combined: i64 = bucket.amounts.iter().sum();
            let elimination = elim_by_code.get(&code).copied().unwrap_or(0);
            let consolidated = combined + elimination;
            if bucket.account_type == AccountType::Revenue {
                pl_total_income_cents += consolidated;
            } else {
                pl_total_expense_cents += consolidated;
            }
            pl_rows.push(ConsolidatedLineRow {
                account_code: code,
                account_name: bucket.name,
                account_type: bucket.account_type.as_str().to_string(),
                account_subtype: bucket.account_subtype.as_str().to_string(),
                company_amounts_cents: bucket.amounts,
                combined_cents: combined,
                elimination_cents: elimination,
                consolidated_cents: consolidated,
            });
        }
        let pl_net_income_cents = pl_total_income_cents - pl_total_expense_cents;

        let mut bs_rows = Vec::new();
        let mut bs_total_assets_cents = 0i64;
        let mut bs_total_liabilities_cents = 0i64;
        let mut bs_total_equity_cents = 0i64;

        for (code, bucket) in bs_map {
            let combined: i64 = bucket.amounts.iter().sum();
            let elimination = elim_by_code.get(&code).copied().unwrap_or(0);
            let consolidated = combined + elimination;
            match bucket.account_type {
                AccountType::Asset => bs_total_assets_cents += consolidated,
                AccountType::Liability => bs_total_liabilities_cents += consolidated,
                AccountType::Equity => bs_total_equity_cents += consolidated,
                _ => {}
            }
            bs_rows.push(ConsolidatedLineRow {
                account_code: code,
                account_name: bucket.name,
                account_type: bucket.account_type.as_str().to_string(),
                account_subtype: bucket.account_subtype.as_str().to_string(),
                company_amounts_cents: bucket.amounts,
                combined_cents: combined,
                elimination_cents: elimination,
                consolidated_cents: consolidated,
            });
        }

        let bs_total_liabilities_and_equity_cents =
            bs_total_liabilities_cents + bs_total_equity_cents;
        let bs_balanced = bs_total_assets_cents == bs_total_liabilities_and_equity_cents;

        let mut eliminations_applied = Vec::new();
        for elim in &input.eliminations {
            let code = elim.account_code.trim().to_string();
            if code.is_empty() || elim.amount_cents == 0 {
                continue;
            }
            let section = if pl_rows.iter().any(|r| r.account_code == code) {
                "PL"
            } else if bs_rows.iter().any(|r| r.account_code == code) {
                "BS"
            } else {
                "UNMATCHED"
            };
            eliminations_applied.push(ConsolidatedEliminationApplied {
                account_code: code,
                description: elim.description.trim().to_string(),
                elimination_cents: -elim.amount_cents,
                section: section.to_string(),
            });
        }
        let total_eliminations_count = eliminations_applied.len();

        Ok(ConsolidatedFinancialReport {
            start_date,
            end_date,
            as_of_date,
            basis: basis_label,
            companies,
            pl_rows,
            pl_total_income_cents,
            pl_total_expense_cents,
            pl_net_income_cents,
            bs_rows,
            bs_total_assets_cents,
            bs_total_liabilities_cents,
            bs_total_equity_cents,
            bs_total_liabilities_and_equity_cents,
            bs_balanced,
            total_eliminations_count,
            eliminations_applied,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        ChartTemplate, NewCustomerInput, NewCustomerPaymentInput, NewFixedAssetInput,
        NewPaymentAllocationInput, NewTimeActivityInput, NewVendorInput,
    };

    fn setup_storage(name: &str) -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: name.to_string(),
                legal_name: format!("{} LLC", name),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        storage
    }

    fn setup_file_storage(path: &Path, name: &str) -> LedgerStorage {
        let mut storage = LedgerStorage::open(path).unwrap();
        storage
            .init_company(InitCompanyInput {
                name: name.to_string(),
                legal_name: format!("{} LLC", name),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        storage
    }

    fn create_test_customer(storage: &mut LedgerStorage, name: &str) -> String {
        storage
            .create_customer(NewCustomerInput {
                name: name.to_string(),
                company_name: name.to_string(),
                parent_id: None,
                email: format!("{}@example.com", name.to_lowercase().replace(' ', "")),
                phone: "555-0100".to_string(),
                billing_address: "100 Main St".to_string(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 1_000_000,
            })
            .unwrap()
            .id
    }

    fn create_test_vendor(storage: &mut LedgerStorage, name: &str) -> String {
        storage
            .create_vendor(NewVendorInput {
                name: name.to_string(),
                company_name: name.to_string(),
                email: "ap@example.com".to_string(),
                phone: "555-0200".to_string(),
                address: "200 Oak Ave".to_string(),
                terms: "Net 30".to_string(),
                tax_id: "12-3456789".to_string(),
                is_1099_eligible: false,
            })
            .unwrap()
            .id
    }

    fn je_total_dr_cr(storage: &LedgerStorage, je_id: &str) -> (i64, i64) {
        storage
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(debit_cents), 0), COALESCE(SUM(credit_cents), 0)
                 FROM journal_lines WHERE journal_entry_id = ?1",
                params![je_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    #[test]
    fn test_credit_card_register_and_reconcile_to_pay() {
        let mut storage = setup_storage("CC Test Co");
        let card_id = storage
            .resolve_or_create_system_account("2100", "Corporate Visa", AccountSubtype::CreditCard)
            .unwrap();
        let exp_id = storage
            .resolve_or_create_system_account("6100", "Office Supplies", AccountSubtype::Expense)
            .unwrap();
        let bank_id = storage
            .resolve_or_create_system_account("1000", "Checking", AccountSubtype::Bank)
            .unwrap();
        let vendor_id = create_test_vendor(&mut storage, "Chase Card Services");

        let charge = storage
            .record_credit_card_txn(NewCreditCardTxnInput {
                card_account_id: card_id.clone(),
                txn_type: "CHARGE".to_string(),
                txn_date: "2026-03-01".to_string(),
                vendor_id: None,
                payee_name: "Staples".to_string(),
                ref_no: "CH-1".to_string(),
                expense_account_id: exp_id.clone(),
                amount_cents: 25_000,
                memo: "Paper and toner".to_string(),
                customer_job_id: None,
                is_billable: false,
                markup_pct: 0.0,
            })
            .unwrap();
        assert_eq!(je_total_dr_cr(&storage, charge.journal_entry_id.as_deref().unwrap()), (25_000, 25_000));

        let credit = storage
            .record_credit_card_txn(NewCreditCardTxnInput {
                card_account_id: card_id.clone(),
                txn_type: "CREDIT".to_string(),
                txn_date: "2026-03-05".to_string(),
                vendor_id: None,
                payee_name: "Staples".to_string(),
                ref_no: "CR-1".to_string(),
                expense_account_id: exp_id.clone(),
                amount_cents: 5_000,
                memo: "Returned toner".to_string(),
                customer_job_id: None,
                is_billable: false,
                markup_pct: 0.0,
            })
            .unwrap();
        assert_eq!(je_total_dr_cr(&storage, credit.journal_entry_id.as_deref().unwrap()), (5_000, 5_000));

        let listed = storage.list_credit_card_txns(Some(&card_id), 50).unwrap();
        assert_eq!(listed.len(), 2);

        // Reconcile & WRITE_CHECK
        let res_chk = storage
            .reconcile_credit_card_and_pay(ReconcileCreditCardPayInput {
                card_account_id: card_id.clone(),
                statement_date: "2026-03-31".to_string(),
                statement_ending_balance_cents: 20_000,
                txn_ids: vec![charge.id.clone()],
                payment_action: "WRITE_CHECK".to_string(),
                payment_amount_cents: 10_000,
                bank_account_id: Some(bank_id),
                vendor_id: None,
                payment_date: Some("2026-03-31".to_string()),
                due_date: None,
                ref_no: "CHK-CC-1".to_string(),
                memo: "Partial payment".to_string(),
            })
            .unwrap();
        assert_eq!(res_chk.reconciled_txn_count, 1);
        assert_eq!(res_chk.net_reconciled_cents, 25_000);
        assert_eq!(je_total_dr_cr(&storage, res_chk.payment_je_id.as_deref().unwrap()), (10_000, 10_000));

        // Reconcile & ENTER_BILL
        let res_bill = storage
            .reconcile_credit_card_and_pay(ReconcileCreditCardPayInput {
                card_account_id: card_id.clone(),
                statement_date: "2026-03-31".to_string(),
                statement_ending_balance_cents: 10_000,
                txn_ids: vec![credit.id.clone()],
                payment_action: "ENTER_BILL".to_string(),
                payment_amount_cents: 10_000,
                bank_account_id: None,
                vendor_id: Some(vendor_id),
                payment_date: Some("2026-03-31".to_string()),
                due_date: Some("2026-04-30".to_string()),
                ref_no: "STMT-2026-03".to_string(),
                memo: "Pay remainder via AP".to_string(),
            })
            .unwrap();
        assert_eq!(res_bill.reconciled_txn_count, 1);
        assert_eq!(res_bill.net_reconciled_cents, -5_000);
        assert!(res_bill.vendor_bill_id.is_some());
        assert!(res_bill.vendor_bill_number.is_some());

        let after = storage.list_credit_card_txns(Some(&card_id), 50).unwrap();
        assert!(after.iter().all(|t| t.reconciled));
    }

    #[test]
    fn test_record_bounced_check_nsf_reopens_invoice_and_posts_fees() {
        let mut storage = setup_storage("NSF Test Co");
        let cust_id = create_test_customer(&mut storage, "Acme Corp");
        let bank_id = storage
            .resolve_or_create_system_account("1000", "Checking", AccountSubtype::Bank)
            .unwrap();
        let income_id = storage
            .resolve_or_create_system_account("4000", "Consulting Income", AccountSubtype::Income)
            .unwrap();

        let inv = storage
            .create_invoice(NewInvoiceInput {
                invoice_number: Some("INV-NSF-1".to_string()),
                customer_id: cust_id.clone(),
                invoice_date: "2026-04-01".to_string(),
                due_date: "2026-05-01".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "Monthly retainer".to_string(),
                customer_message: String::new(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Retainer".to_string(),
                    description: "April consulting".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 100_000,
                    amount_cents: 100_000,
                    income_account_id: Some(income_id),
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        let pmt = storage
            .receive_customer_payment(NewCustomerPaymentInput {
                customer_id: cust_id.clone(),
                payment_date: "2026-04-05".to_string(),
                payment_method: "CHECK".to_string(),
                reference_number: "1042".to_string(),
                deposit_to_account_id: Some(bank_id.clone()),
                memo: "Check 1042".to_string(),
                allocations: vec![NewPaymentAllocationInput {
                    invoice_id: inv.id.clone(),
                    amount_cents: 100_000,
                }],
            })
            .unwrap();

        let paid_inv = storage.get_invoice(&inv.id).unwrap();
        assert_eq!(paid_inv.balance_due_cents, 0);

        let nsf = storage
            .record_bounced_check_nsf(RecordBouncedCheckNsfInput {
                customer_payment_id: pmt.id.clone(),
                nsf_date: "2026-04-10".to_string(),
                bank_account_id: Some(bank_id),
                ar_account_id: None,
                bank_fee_expense_account_id: None,
                fee_income_account_id: None,
                bank_nsf_fee_cents: 2_500,
                customer_nsf_fee_cents: 3_500,
                memo: "Returned NSF".to_string(),
            })
            .unwrap();

        assert_eq!(nsf.check_amount_cents, 100_000);
        assert_eq!(nsf.bank_nsf_fee_cents, 2_500);
        assert_eq!(nsf.customer_nsf_fee_cents, 3_500);
        assert!(nsf.reversal_je_id.is_some());
        assert!(nsf.fee_invoice_id.is_some());

        let reopened = storage.get_invoice(&inv.id).unwrap();
        assert_eq!(reopened.amount_paid_cents, 0);
        assert_eq!(reopened.balance_due_cents, 100_000);

        let fee_inv = storage
            .get_invoice(nsf.fee_invoice_id.as_deref().unwrap())
            .unwrap();
        assert_eq!(fee_inv.total_cents, 3_500);

        let list = storage.list_bounced_checks(50).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].customer_name, "Acme Corp");

        // Duplicate NSF rejected
        let dup = storage.record_bounced_check_nsf(RecordBouncedCheckNsfInput {
            customer_payment_id: pmt.id,
            nsf_date: "2026-04-11".to_string(),
            bank_account_id: None,
            ar_account_id: None,
            bank_fee_expense_account_id: None,
            fee_income_account_id: None,
            bank_nsf_fee_cents: 0,
            customer_nsf_fee_cents: 0,
            memo: "Duplicate".to_string(),
        });
        assert!(dup.is_err());
    }

    #[test]
    fn test_amortization_largest_remainder_and_batch_depreciation() {
        let mut storage = setup_storage("Amort Test Co");
        let prepaid_id = storage
            .resolve_or_create_system_account(
                "1300",
                "Prepaid Expenses",
                AccountSubtype::OtherCurrentAsset,
            )
            .unwrap();
        let ins_exp_id = storage
            .resolve_or_create_system_account("6200", "Insurance Expense", AccountSubtype::Expense)
            .unwrap();
        let def_rev_id = storage
            .resolve_or_create_system_account(
                "2400",
                "Unearned / Deferred Revenue",
                AccountSubtype::OtherCurrentLiability,
            )
            .unwrap();
        let rev_id = storage
            .resolve_or_create_system_account("4000", "Subscription Income", AccountSubtype::Income)
            .unwrap();

        // $100.00 over 3 months => 3334, 3333, 3333 (exact sum = 10000)
        let sched = storage
            .create_amortization_schedule(CreateAmortizationScheduleInput {
                name: "Q1 Insurance".to_string(),
                schedule_type: "PREPAID_EXPENSE".to_string(),
                source_account_id: prepaid_id,
                target_account_id: ins_exp_id,
                total_amount_cents: 10_000,
                start_date: "2026-01-15".to_string(),
                months: 3,
                memo: "Exact penny test".to_string(),
            })
            .unwrap();

        let _def_sched = storage
            .create_amortization_schedule(CreateAmortizationScheduleInput {
                name: "Annual SaaS".to_string(),
                schedule_type: "DEFERRED_REVENUE".to_string(),
                source_account_id: def_rev_id,
                target_account_id: rev_id,
                total_amount_cents: 12_000,
                start_date: "2026-01-15".to_string(),
                months: 12,
                memo: "Annual contract".to_string(),
            })
            .unwrap();

        let preview = storage.preview_amortization_schedule(&sched.id).unwrap();
        assert_eq!(preview.len(), 3);
        assert_eq!(preview[0].amount_cents, 3_334);
        assert_eq!(preview[1].amount_cents, 3_333);
        assert_eq!(preview[2].amount_cents, 3_333);
        assert_eq!(preview.iter().map(|p| p.amount_cents).sum::<i64>(), 10_000);

        storage
            .upsert_fixed_asset(NewFixedAssetInput {
                id: None,
                asset_number: Some("FA-TEST-1".to_string()),
                name: "CNC Mill".to_string(),
                category: "Equipment".to_string(),
                purchase_date: "2026-01-01".to_string(),
                purchase_cost_cents: 600_000,
                salvage_value_cents: 0,
                useful_life_months: 60,
                depreciation_method: "STRAIGHT_LINE".to_string(),
                asset_account_id: None,
                accum_depr_account_id: None,
                depr_expense_account_id: None,
            })
            .unwrap();

        // Dry run should NOT post anything
        let dry = storage
            .post_due_amortization_and_depreciation("2026-02-28", true, true)
            .unwrap();
        assert!(dry.dry_run);
        assert_eq!(dry.amortization_posted_count, 4); // 2 periods each
        assert_eq!(dry.amortization_total_cents, 6_667 + 2_000);
        assert_eq!(dry.depreciation_posted_count, 1);
        assert_eq!(dry.depreciation_total_cents, 10_000);

        // Real run
        let real = storage
            .post_due_amortization_and_depreciation("2026-02-28", true, false)
            .unwrap();
        assert!(!real.dry_run);
        assert_eq!(real.amortization_posted_count, 4);
        assert_eq!(real.depreciation_posted_count, 1);

        // Idempotent second run in same month posts 0
        let again = storage
            .post_due_amortization_and_depreciation("2026-02-28", true, false)
            .unwrap();
        assert_eq!(again.amortization_posted_count, 0);
        assert_eq!(again.depreciation_posted_count, 0);

        // Post final month of prepaid schedule => COMPLETED
        let final_run = storage
            .post_due_amortization_and_depreciation("2026-03-31", false, false)
            .unwrap();
        assert_eq!(final_run.amortization_posted_count, 2);
        let scheds = storage.list_amortization_schedules().unwrap();
        let prepaid_after = scheds.iter().find(|s| s.id == sched.id).unwrap();
        assert_eq!(prepaid_after.status, "COMPLETED");
        assert_eq!(prepaid_after.remaining_amount_cents, 0);
    }

    #[test]
    fn test_batch_invoicing_shared_template_and_unbilled_time() {
        let mut storage = setup_storage("Batch Inv Co");
        let c1 = create_test_customer(&mut storage, "Alpha Co");
        let c2 = create_test_customer(&mut storage, "Beta Co");
        let inc_id = storage
            .resolve_or_create_system_account("4000", "Service Revenue", AccountSubtype::Income)
            .unwrap();

        // SHARED_TEMPLATE dry run
        let dry_tmpl = storage
            .run_batch_invoicing(BatchInvoicingInput {
                mode: "SHARED_TEMPLATE".to_string(),
                invoice_date: "2026-05-01".to_string(),
                due_date: "2026-05-31".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                tax_rate_bps: 800,
                memo: "Monthly retainer".to_string(),
                customer_message: "Thank you!".to_string(),
                post_immediately: true,
                dry_run: true,
                customer_ids: vec![c1.clone(), c2.clone()],
                template_lines: vec![BatchInvoiceTemplateLine {
                    item_id: None,
                    item_name: "Support".to_string(),
                    description: "Monthly support".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 50_000,
                    income_account_id: Some(inc_id.clone()),
                    class_name: None,
                    is_taxable: true,
                }],
                default_income_account_id: Some(inc_id.clone()),
            })
            .unwrap();
        assert_eq!(dry_tmpl.invoice_count, 2);
        assert_eq!(dry_tmpl.total_billed_cents, 108_000);
        assert!(dry_tmpl.invoices.iter().all(|r| r.invoice_id.is_none()));

        // Real SHARED_TEMPLATE run
        let real_tmpl = storage
            .run_batch_invoicing(BatchInvoicingInput {
                mode: "SHARED_TEMPLATE".to_string(),
                invoice_date: "2026-05-01".to_string(),
                due_date: "2026-05-31".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                tax_rate_bps: 800,
                memo: "Monthly retainer".to_string(),
                customer_message: "Thank you!".to_string(),
                post_immediately: true,
                dry_run: false,
                customer_ids: vec![c1.clone(), c2.clone()],
                template_lines: vec![BatchInvoiceTemplateLine {
                    item_id: None,
                    item_name: "Support".to_string(),
                    description: "Monthly support".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 50_000,
                    income_account_id: Some(inc_id.clone()),
                    class_name: None,
                    is_taxable: true,
                }],
                default_income_account_id: Some(inc_id.clone()),
            })
            .unwrap();
        assert_eq!(real_tmpl.invoice_count, 2);
        assert!(real_tmpl.invoices.iter().all(|r| r.invoice_id.is_some()));

        // Add unbilled time entries
        storage
            .create_time_entry(NewTimeActivityInput {
                activity_date: "2026-05-02".to_string(),
                worker_name: "Alice".to_string(),
                customer_id: c1.clone(),
                service_item_id: None,
                description: "Design work".to_string(),
                duration_minutes: 120,
                hourly_rate_cents: 15_000,
                is_billable: true,
            })
            .unwrap();
        storage
            .create_time_entry(NewTimeActivityInput {
                activity_date: "2026-05-03".to_string(),
                worker_name: "Bob".to_string(),
                customer_id: c2.clone(),
                service_item_id: None,
                description: "QA testing".to_string(),
                duration_minutes: 90,
                hourly_rate_cents: 10_000,
                is_billable: true,
            })
            .unwrap();

        let time_res = storage
            .run_batch_invoicing(BatchInvoicingInput {
                mode: "UNBILLED_TIME".to_string(),
                invoice_date: "2026-05-15".to_string(),
                due_date: "2026-06-14".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                tax_rate_bps: 0,
                memo: String::new(),
                customer_message: String::new(),
                post_immediately: true,
                dry_run: false,
                customer_ids: vec![],
                template_lines: vec![],
                default_income_account_id: Some(inc_id),
            })
            .unwrap();
        assert_eq!(time_res.invoice_count, 2);
        assert_eq!(time_res.total_billed_cents, 30_000 + 15_000);

        // Running again finds 0 unbilled time entries
        let second = storage
            .run_batch_invoicing(BatchInvoicingInput {
                mode: "UNBILLED_TIME".to_string(),
                invoice_date: "2026-05-16".to_string(),
                due_date: "2026-06-15".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                tax_rate_bps: 0,
                memo: String::new(),
                customer_message: String::new(),
                post_immediately: true,
                dry_run: false,
                customer_ids: vec![],
                template_lines: vec![],
                default_income_account_id: None,
            })
            .unwrap();
        assert_eq!(second.invoice_count, 0);
    }

    #[test]
    fn test_multi_company_consolidated_financials_with_eliminations() {
        let tmp_dir = std::env::temp_dir().join(format!("ledger_consol_test_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let parent_path = tmp_dir.join("parent.db");
        let sub_path = tmp_dir.join("subsidiary.db");
        let bad_ext_path = tmp_dir.join("notadb.txt");
        std::fs::write(&bad_ext_path, "nope").unwrap();

        let mut parent = setup_file_storage(&parent_path, "Parent Holdings");
        let p_cash = parent
            .resolve_or_create_system_account("1000", "Cash", AccountSubtype::Bank)
            .unwrap();
        let p_rev = parent
            .resolve_or_create_system_account("4000", "Revenue", AccountSubtype::Income)
            .unwrap();
        parent
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-02-01".to_string(),
                memo: "Parent sales (incl 20k intercompany)".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: p_cash,
                        description: "Cash received".to_string(),
                        debit_cents: 100_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: p_rev,
                        description: "Revenue".to_string(),
                        debit_cents: 0,
                        credit_cents: 100_000,
                    },
                ],
            })
            .unwrap();

        {
            let mut sub = setup_file_storage(&sub_path, "Sub Operating Co");
            let s_cash = sub
                .resolve_or_create_system_account("1000", "Cash", AccountSubtype::Bank)
                .unwrap();
            let s_rev = sub
                .resolve_or_create_system_account("4000", "Revenue", AccountSubtype::Income)
                .unwrap();
            let s_exp = sub
                .resolve_or_create_system_account("6100", "Management Fee", AccountSubtype::Expense)
                .unwrap();
            sub.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-02-15".to_string(),
                memo: "Sub revenue".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: s_cash.clone(),
                        description: "Cash received".to_string(),
                        debit_cents: 60_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: s_rev,
                        description: "Revenue".to_string(),
                        debit_cents: 0,
                        credit_cents: 60_000,
                    },
                ],
            })
            .unwrap();
            sub.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-02-20".to_string(),
                memo: "Intercompany fee paid to parent".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: s_exp,
                        description: "Mgmt fee".to_string(),
                        debit_cents: 20_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: s_cash,
                        description: "Cash paid".to_string(),
                        debit_cents: 0,
                        credit_cents: 20_000,
                    },
                ],
            })
            .unwrap();
        }

        // Reject non-.db path
        let err_ext = parent.generate_consolidated_financials(ConsolidatedReportInput {
            company_db_paths: vec![bad_ext_path.display().to_string()],
            start_date: "2026-01-01".to_string(),
            end_date: "2026-12-31".to_string(),
            as_of_date: "2026-12-31".to_string(),
            basis: "ACCRUAL".to_string(),
            eliminations: vec![],
        });
        assert!(err_ext.is_err());

        // Reject missing path
        let err_missing = parent.generate_consolidated_financials(ConsolidatedReportInput {
            company_db_paths: vec![tmp_dir.join("missing.db").display().to_string()],
            start_date: "2026-01-01".to_string(),
            end_date: "2026-12-31".to_string(),
            as_of_date: "2026-12-31".to_string(),
            basis: "ACCRUAL".to_string(),
            eliminations: vec![],
        });
        assert!(err_missing.is_err());

        // Valid consolidation with intercompany revenue + expense eliminations
        let report = parent
            .generate_consolidated_financials(ConsolidatedReportInput {
                company_db_paths: vec![sub_path.display().to_string()],
                start_date: "2026-01-01".to_string(),
                end_date: "2026-12-31".to_string(),
                as_of_date: "2026-12-31".to_string(),
                basis: "ACCRUAL".to_string(),
                eliminations: vec![
                    ConsolidatedEliminationInput {
                        account_code: "4000".to_string(),
                        description: "Eliminate intercompany mgmt fee revenue".to_string(),
                        amount_cents: 20_000,
                    },
                    ConsolidatedEliminationInput {
                        account_code: "6100".to_string(),
                        description: "Eliminate intercompany mgmt fee expense".to_string(),
                        amount_cents: 20_000,
                    },
                ],
            })
            .unwrap();

        assert_eq!(report.companies.len(), 2);
        assert_eq!(report.companies[0].company_name, "Parent Holdings");
        assert_eq!(report.companies[1].company_name, "Sub Operating Co");
        assert_eq!(report.pl_total_income_cents, 140_000); // 100k + 60k - 20k elim
        assert_eq!(report.pl_total_expense_cents, 0); // 20k - 20k elim
        assert_eq!(report.pl_net_income_cents, 140_000);
        assert_eq!(report.bs_total_assets_cents, 140_000); // 100k + 40k
        assert_eq!(report.bs_total_equity_cents, 140_000);
        assert!(report.bs_balanced);
        assert_eq!(report.total_eliminations_count, 2);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
