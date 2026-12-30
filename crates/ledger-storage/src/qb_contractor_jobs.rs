use crate::LedgerStorage;
use chrono::{NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, Invoice, LedgerError, LedgerResult, NewAccountInput,
    NewInvoiceInput, NewInvoiceLineInput, NewJournalEntryInput, NewJournalLineInput,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[inline]
fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

const CONTRACTOR_JOBS_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS customer_retainers (
    id TEXT PRIMARY KEY,
    retainer_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    customer_name TEXT NOT NULL,
    received_date TEXT NOT NULL,
    bank_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    liability_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    original_amount_cents INTEGER NOT NULL CHECK (original_amount_cents > 0),
    drawn_amount_cents INTEGER NOT NULL DEFAULT 0 CHECK (drawn_amount_cents >= 0),
    remaining_cents INTEGER NOT NULL CHECK (remaining_cents >= 0),
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'EXHAUSTED')),
    reference_number TEXT NOT NULL DEFAULT '',
    memo TEXT NOT NULL DEFAULT '',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_customer_retainers_customer ON customer_retainers(customer_id);

CREATE TABLE IF NOT EXISTS retainer_drawdowns (
    id TEXT PRIMARY KEY,
    retainer_id TEXT NOT NULL REFERENCES customer_retainers(id) ON DELETE CASCADE,
    drawdown_date TEXT NOT NULL,
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    offset_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    invoice_number TEXT,
    memo TEXT NOT NULL DEFAULT '',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_retainer_drawdowns_retainer ON retainer_drawdowns(retainer_id);

CREATE TABLE IF NOT EXISTS job_cost_budgets (
    customer_job_id TEXT PRIMARY KEY REFERENCES customers(id) ON DELETE CASCADE,
    estimated_revenue_cents INTEGER NOT NULL DEFAULT 0,
    estimated_cost_cents INTEGER NOT NULL DEFAULT 0,
    estimated_labor_cents INTEGER NOT NULL DEFAULT 0,
    estimated_materials_cents INTEGER NOT NULL DEFAULT 0,
    estimated_subcontractor_cents INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS job_change_orders (
    id TEXT PRIMARY KEY,
    co_number TEXT NOT NULL,
    customer_job_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    order_date TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    revenue_delta_cents INTEGER NOT NULL DEFAULT 0,
    cost_delta_cents INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('APPROVED', 'PENDING', 'REJECTED')),
    approved_by TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_job_change_orders_job ON job_change_orders(customer_job_id);

CREATE TABLE IF NOT EXISTS billable_expense_items (
    id TEXT PRIMARY KEY,
    customer_job_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    customer_job_name TEXT NOT NULL,
    vendor_id TEXT REFERENCES vendors(id) ON DELETE SET NULL,
    vendor_name TEXT,
    expense_date TEXT NOT NULL,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    income_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    description TEXT NOT NULL DEFAULT '',
    cost_cents INTEGER NOT NULL CHECK (cost_cents >= 0),
    markup_pct REAL NOT NULL DEFAULT 0.0 CHECK (markup_pct >= 0.0),
    billable_amount_cents INTEGER NOT NULL CHECK (billable_amount_cents >= 0),
    billing_status TEXT NOT NULL DEFAULT 'UNBILLED' CHECK (billing_status IN ('UNBILLED', 'BILLED')),
    invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    source_ref TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_billable_expense_job ON billable_expense_items(customer_job_id);
CREATE INDEX IF NOT EXISTS idx_billable_expense_status ON billable_expense_items(billing_status);

CREATE TABLE IF NOT EXISTS vendor_compliance_certs (
    id TEXT PRIMARY KEY,
    vendor_id TEXT NOT NULL REFERENCES vendors(id) ON DELETE CASCADE,
    cert_type TEXT NOT NULL,
    policy_or_license_number TEXT NOT NULL DEFAULT '',
    carrier_or_issuer TEXT NOT NULL DEFAULT '',
    coverage_limit_cents INTEGER NOT NULL DEFAULT 0,
    effective_date TEXT NOT NULL,
    expiration_date TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_vendor_certs_vendor ON vendor_compliance_certs(vendor_id);
CREATE INDEX IF NOT EXISTS idx_vendor_certs_expiry ON vendor_compliance_certs(expiration_date);
"#;

const DEFAULT_COI_WARNING_WINDOW_DAYS: i64 = 30;

// =========================================================================
// Public Data Structures — Customer Retainers & Trust Accounting
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCustomerRetainerInput {
    pub customer_id: String,
    pub received_date: String,
    pub amount_cents: i64,
    pub bank_account_id: Option<String>,
    pub liability_account_id: Option<String>,
    pub reference_number: String,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomerRetainerRecord {
    pub id: String,
    pub retainer_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub received_date: String,
    pub bank_account_id: String,
    pub liability_account_id: String,
    pub original_amount_cents: i64,
    pub drawn_amount_cents: i64,
    pub remaining_cents: i64,
    pub status: String,
    pub reference_number: String,
    pub memo: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetainerDrawdownInput {
    pub retainer_id: String,
    pub drawdown_date: String,
    pub amount_cents: i64,
    pub offset_account_id: Option<String>,
    pub invoice_id: Option<String>,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetainerDrawdownRecord {
    pub id: String,
    pub retainer_id: String,
    pub drawdown_date: String,
    pub amount_cents: i64,
    pub offset_account_id: String,
    pub invoice_id: Option<String>,
    pub invoice_number: Option<String>,
    pub memo: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetainerStatementLine {
    pub entry_date: String,
    pub entry_type: String,
    pub reference: String,
    pub description: String,
    pub deposit_cents: i64,
    pub drawdown_cents: i64,
    pub running_balance_cents: i64,
    pub journal_entry_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetainerActivityStatement {
    pub retainer: CustomerRetainerRecord,
    pub drawdowns: Vec<RetainerDrawdownRecord>,
    pub total_deposited_cents: i64,
    pub total_drawn_cents: i64,
    pub ending_balance_cents: i64,
    pub lines: Vec<RetainerStatementLine>,
}

// =========================================================================
// Public Data Structures — Job Costing, Change Orders & WIP
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertJobCostBudgetInput {
    pub customer_job_id: String,
    pub estimated_revenue_cents: i64,
    pub estimated_cost_cents: i64,
    pub estimated_labor_cents: i64,
    pub estimated_materials_cents: i64,
    pub estimated_subcontractor_cents: i64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobCostBudgetRow {
    pub customer_job_id: String,
    pub customer_job_name: String,
    pub estimated_revenue_cents: i64,
    pub estimated_cost_cents: i64,
    pub estimated_labor_cents: i64,
    pub estimated_materials_cents: i64,
    pub estimated_subcontractor_cents: i64,
    pub notes: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewJobChangeOrderInput {
    pub customer_job_id: String,
    pub co_number: Option<String>,
    pub order_date: String,
    pub description: String,
    pub revenue_delta_cents: i64,
    pub cost_delta_cents: i64,
    pub status: String,
    pub approved_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobChangeOrderRecord {
    pub id: String,
    pub co_number: String,
    pub customer_job_id: String,
    pub customer_job_name: String,
    pub order_date: String,
    pub description: String,
    pub revenue_delta_cents: i64,
    pub cost_delta_cents: i64,
    pub status: String,
    pub approved_by: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobWipReport {
    pub customer_job_id: String,
    pub customer_job_name: String,
    pub as_of_date: String,
    pub original_estimated_revenue_cents: i64,
    pub original_estimated_cost_cents: i64,
    pub approved_co_revenue_cents: i64,
    pub approved_co_cost_cents: i64,
    pub approved_co_count: usize,
    pub pending_co_count: usize,
    pub revised_estimated_revenue_cents: i64,
    pub revised_estimated_cost_cents: i64,
    pub actual_bill_cost_cents: i64,
    pub actual_disbursement_cost_cents: i64,
    pub actual_billable_expense_cost_cents: i64,
    pub actual_je_cost_cents: i64,
    pub actual_total_cost_cents: i64,
    pub actual_billed_revenue_cents: i64,
    pub unbilled_billable_expense_cents: i64,
    pub percent_complete: f64,
    pub earned_revenue_wip_cents: i64,
    pub over_under_billing_cents: i64,
    pub billing_status: String,
    pub estimated_gross_margin_cents: i64,
    pub actual_gross_margin_cents: i64,
    pub earned_gross_margin_cents: i64,
    pub cost_variance_cents: i64,
    pub margin_variance_cents: i64,
    pub estimated_remaining_cost_cents: i64,
}

// =========================================================================
// Public Data Structures — Billable Expenses with Markup %
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewBillableExpenseInput {
    pub customer_job_id: String,
    pub vendor_id: Option<String>,
    pub expense_date: String,
    pub expense_account_id: Option<String>,
    pub income_account_id: Option<String>,
    pub description: String,
    pub cost_cents: i64,
    pub markup_pct: f64,
    pub source_ref: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillableExpenseItem {
    pub id: String,
    pub customer_job_id: String,
    pub customer_job_name: String,
    pub vendor_id: Option<String>,
    pub vendor_name: Option<String>,
    pub expense_date: String,
    pub expense_account_id: String,
    pub income_account_id: String,
    pub description: String,
    pub cost_cents: i64,
    pub markup_pct: f64,
    pub billable_amount_cents: i64,
    pub billing_status: String,
    pub invoice_id: Option<String>,
    pub source_ref: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceBillableExpensesInput {
    pub customer_job_id: String,
    pub item_ids: Vec<String>,
    pub invoice_date: String,
    pub due_date: String,
    pub terms: String,
    pub tax_rate_bps: i64,
    pub memo: String,
    pub customer_message: String,
    pub post_immediately: bool,
}

// =========================================================================
// Public Data Structures — Subcontractor Compliance (COI & Licenses)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertVendorCertInput {
    pub id: Option<String>,
    pub vendor_id: String,
    pub cert_type: String,
    pub policy_or_license_number: String,
    pub carrier_or_issuer: String,
    pub coverage_limit_cents: i64,
    pub effective_date: String,
    pub expiration_date: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VendorComplianceCert {
    pub id: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub cert_type: String,
    pub policy_or_license_number: String,
    pub carrier_or_issuer: String,
    pub coverage_limit_cents: i64,
    pub effective_date: String,
    pub expiration_date: String,
    pub status: String,
    pub days_until_expiry: i64,
    pub notes: String,
    pub updated_at: String,
}

// =========================================================================
// Internal Helpers
// =========================================================================

fn compute_cert_status(
    as_of: NaiveDate,
    expiration_date: &str,
    expiring_within_days: i64,
) -> (String, i64) {
    let window = expiring_within_days.max(0);
    let expiry = match NaiveDate::parse_from_str(expiration_date.trim(), "%Y-%m-%d") {
        Ok(d) => d,
        Err(_) => return ("EXPIRED".to_string(), -9999),
    };
    let days = (expiry - as_of).num_days();
    let status = if days < 0 {
        "EXPIRED"
    } else if days <= window {
        "EXPIRING_SOON"
    } else {
        "VALID"
    };
    (status.to_string(), days)
}

fn map_retainer_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<CustomerRetainerRecord> {
    Ok(CustomerRetainerRecord {
        id: r.get(0)?,
        retainer_number: r.get(1)?,
        customer_id: r.get(2)?,
        customer_name: r.get(3)?,
        received_date: r.get(4)?,
        bank_account_id: r.get(5)?,
        liability_account_id: r.get(6)?,
        original_amount_cents: r.get(7)?,
        drawn_amount_cents: r.get(8)?,
        remaining_cents: r.get(9)?,
        status: r.get(10)?,
        reference_number: r.get(11)?,
        memo: r.get(12)?,
        journal_entry_id: r.get(13)?,
        created_at: r.get(14)?,
    })
}

fn map_drawdown_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RetainerDrawdownRecord> {
    Ok(RetainerDrawdownRecord {
        id: r.get(0)?,
        retainer_id: r.get(1)?,
        drawdown_date: r.get(2)?,
        amount_cents: r.get(3)?,
        offset_account_id: r.get(4)?,
        invoice_id: r.get(5)?,
        invoice_number: r.get(6)?,
        memo: r.get(7)?,
        journal_entry_id: r.get(8)?,
        created_at: r.get(9)?,
    })
}

fn map_billable_expense_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<BillableExpenseItem> {
    Ok(BillableExpenseItem {
        id: r.get(0)?,
        customer_job_id: r.get(1)?,
        customer_job_name: r.get(2)?,
        vendor_id: r.get(3)?,
        vendor_name: r.get(4)?,
        expense_date: r.get(5)?,
        expense_account_id: r.get(6)?,
        income_account_id: r.get(7)?,
        description: r.get(8)?,
        cost_cents: r.get(9)?,
        markup_pct: r.get(10)?,
        billable_amount_cents: r.get(11)?,
        billing_status: r.get(12)?,
        invoice_id: r.get(13)?,
        source_ref: r.get(14)?,
        created_at: r.get(15)?,
    })
}

// =========================================================================
// Storage Implementation
// =========================================================================

impl LedgerStorage {
    fn ensure_contractor_jobs_schema(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(CONTRACTOR_JOBS_DDL)
            .map_err(db_err)
    }

    fn resolve_or_create_account_by_code(
        &mut self,
        code: &str,
        name: &str,
        subtype: AccountSubtype,
        description: &str,
    ) -> LedgerResult<String> {
        if let Some(id) = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE code = ?1 LIMIT 1",
                params![code],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(db_err)?
        {
            return Ok(id);
        }

        let created = self.create_account(NewAccountInput {
            code: code.to_string(),
            name: name.to_string(),
            account_subtype: subtype,
            parent_id: None,
            description: description.to_string(),
            opening_balance_cents: 0,
            opening_balance_date: None,
        })?;
        Ok(created.account.id)
    }

    fn fetch_customer_name(&self, customer_id: &str) -> LedgerResult<(String, String)> {
        self.sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer/Job '{}' not found", customer_id))
            })
    }

    fn fetch_vendor_name(&self, vendor_id: &str) -> LedgerResult<(String, String)> {
        self.sqlite
            .query_row(
                "SELECT id, name FROM vendors WHERE id = ?1",
                params![vendor_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Vendor '{}' not found", vendor_id)))
    }

    fn ensure_account_exists(&self, account_id: &str) -> LedgerResult<()> {
        let found: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE id = ?1",
                params![account_id.trim()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if found.is_none() {
            return Err(LedgerError::NotFound(format!(
                "Account '{}' not found",
                account_id
            )));
        }
        Ok(())
    }

    fn next_retainer_number(&self) -> LedgerResult<String> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM customer_retainers", [], |r| r.get(0))
            .map_err(db_err)?;
        Ok(format!("RET-{:04}", count + 1))
    }

    fn next_change_order_number(&self, customer_job_id: &str) -> LedgerResult<String> {
        let count: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM job_change_orders WHERE customer_job_id = ?1",
                params![customer_job_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        Ok(format!("CO-{:03}", count + 1))
    }

    // ---------------------------------------------------------------------
    // 1. Customer Retainers / Trust Accounting
    // ---------------------------------------------------------------------

    pub fn record_customer_retainer(
        &mut self,
        input: NewCustomerRetainerInput,
    ) -> LedgerResult<CustomerRetainerRecord> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(&input.received_date)?;
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Retainer amount must be greater than $0.00".to_string(),
            ));
        }

        let (customer_id, customer_name) = self.fetch_customer_name(&input.customer_id)?;

        let bank_account_id = match input.bank_account_id {
            Some(ref id) if !id.trim().is_empty() => {
                self.ensure_account_exists(id)?;
                id.trim().to_string()
            }
            _ => self.resolve_or_create_system_account(
                "1000",
                "Operating Checking",
                AccountSubtype::Bank,
            )?,
        };

        let liability_account_id = match input.liability_account_id {
            Some(ref id) if !id.trim().is_empty() => {
                self.ensure_account_exists(id)?;
                id.trim().to_string()
            }
            _ => self.resolve_or_create_account_by_code(
                "2350",
                "Customer Retainers & Trust Liability",
                AccountSubtype::OtherCurrentLiability,
                "Unearned customer retainer deposits held in trust",
            )?,
        };

        let retainer_number = self.next_retainer_number()?;
        let memo_clean = input.memo.trim().to_string();
        let ref_clean = input.reference_number.trim().to_string();
        let je_memo = if memo_clean.is_empty() {
            format!("Customer retainer {} — {}", retainer_number, customer_name)
        } else {
            format!(
                "Customer retainer {} — {} ({})",
                retainer_number, customer_name, memo_clean
            )
        };

        // Balanced trust deposit entry: DR Bank/Trust Asset, CR Retainer Liability
        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.received_date.trim().to_string(),
            memo: je_memo.clone(),
            post_immediately: true,
            source_type: Some("RETAINER".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: bank_account_id.clone(),
                    description: format!("Retainer deposit {} from {}", retainer_number, customer_name),
                    debit_cents: input.amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: liability_account_id.clone(),
                    description: format!("Trust liability {} — {}", retainer_number, customer_name),
                    debit_cents: 0,
                    credit_cents: input.amount_cents,
                },
            ],
        })?;

        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO customer_retainers (
                    id, retainer_number, customer_id, customer_name, received_date,
                    bank_account_id, liability_account_id, original_amount_cents,
                    drawn_amount_cents, remaining_cents, status, reference_number,
                    memo, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?8, 'OPEN', ?9, ?10, ?11, ?12)",
                params![
                    id,
                    retainer_number,
                    customer_id,
                    customer_name,
                    input.received_date.trim(),
                    bank_account_id,
                    liability_account_id,
                    input.amount_cents,
                    ref_clean,
                    memo_clean,
                    je.id,
                    created_at,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "RETAINER_RECORDED",
            "CUSTOMER_RETAINER",
            &id,
            &format!(
                "Recorded retainer {} for {} ({} cents)",
                retainer_number, customer_name, input.amount_cents
            ),
        )?;

        Ok(CustomerRetainerRecord {
            id,
            retainer_number,
            customer_id,
            customer_name,
            received_date: input.received_date.trim().to_string(),
            bank_account_id,
            liability_account_id,
            original_amount_cents: input.amount_cents,
            drawn_amount_cents: 0,
            remaining_cents: input.amount_cents,
            status: "OPEN".to_string(),
            reference_number: ref_clean,
            memo: memo_clean,
            journal_entry_id: je.id,
            created_at,
        })
    }

    pub fn apply_retainer_drawdown(
        &mut self,
        input: RetainerDrawdownInput,
    ) -> LedgerResult<RetainerDrawdownRecord> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(&input.drawdown_date)?;
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Drawdown amount must be greater than $0.00".to_string(),
            ));
        }

        let retainer: CustomerRetainerRecord = self
            .sqlite
            .query_row(
                "SELECT id, retainer_number, customer_id, customer_name, received_date,
                        bank_account_id, liability_account_id, original_amount_cents,
                        drawn_amount_cents, remaining_cents, status, reference_number,
                        memo, journal_entry_id, created_at
                 FROM customer_retainers WHERE id = ?1",
                params![input.retainer_id.trim()],
                map_retainer_row,
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Retainer '{}' not found", input.retainer_id))
            })?;

        if input.amount_cents > retainer.remaining_cents {
            return Err(LedgerError::Validation(format!(
                "Drawdown amount ({} cents) exceeds remaining retainer balance ({} cents)",
                input.amount_cents, retainer.remaining_cents
            )));
        }

        // Validate optional linked invoice before posting JE
        let linked_invoice: Option<(String, String, String, String, String, i64, i64, i64)> =
            match input.invoice_id.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                Some(inv_id) => {
                    let row: Option<(String, String, String, String, String, i64, i64, i64)> = self
                        .sqlite
                        .query_row(
                            "SELECT id, invoice_number, customer_id, status, ar_account_id,
                                    total_cents, amount_paid_cents, balance_due_cents
                             FROM invoices WHERE id = ?1",
                            params![inv_id],
                            |r| {
                                Ok((
                                    r.get(0)?,
                                    r.get(1)?,
                                    r.get(2)?,
                                    r.get(3)?,
                                    r.get(4)?,
                                    r.get(5)?,
                                    r.get(6)?,
                                    r.get(7)?,
                                ))
                            },
                        )
                        .optional()
                        .map_err(db_err)?;

                    let inv = row.ok_or_else(|| {
                        LedgerError::NotFound(format!("Invoice '{}' not found", inv_id))
                    })?;
                    if inv.2 != retainer.customer_id {
                        return Err(LedgerError::Validation(format!(
                            "Invoice '{}' does not belong to customer '{}'",
                            inv.1, retainer.customer_name
                        )));
                    }
                    if inv.3 == "VOIDED" {
                        return Err(LedgerError::Validation(format!(
                            "Cannot apply retainer drawdown to voided invoice '{}'",
                            inv.1
                        )));
                    }
                    if input.amount_cents > inv.7 {
                        return Err(LedgerError::Validation(format!(
                            "Drawdown amount ({} cents) exceeds invoice '{}' balance due ({} cents)",
                            input.amount_cents, inv.1, inv.7
                        )));
                    }
                    Some(inv)
                }
                None => None,
            };

        let offset_account_id = match input.offset_account_id {
            Some(ref id) if !id.trim().is_empty() => {
                self.ensure_account_exists(id)?;
                id.trim().to_string()
            }
            _ => match &linked_invoice {
                Some(inv) => inv.4.clone(), // Credit A/R when applying to an invoice
                None => self.resolve_or_create_system_account(
                    "4000",
                    "Service & Consulting Revenue",
                    AccountSubtype::Income,
                )?,
            },
        };

        let memo_clean = input.memo.trim().to_string();
        let inv_number = linked_invoice.as_ref().map(|inv| inv.1.clone());
        let inv_id_opt = linked_invoice.as_ref().map(|inv| inv.0.clone());

        let je_memo = match (&inv_number, memo_clean.is_empty()) {
            (Some(num), true) => format!(
                "Retainer {} drawdown applied to Invoice {}",
                retainer.retainer_number, num
            ),
            (Some(num), false) => format!(
                "Retainer {} drawdown to {} — {}",
                retainer.retainer_number, num, memo_clean
            ),
            (None, true) => format!(
                "Retainer {} drawdown — {}",
                retainer.retainer_number, retainer.customer_name
            ),
            (None, false) => format!(
                "Retainer {} drawdown — {}",
                retainer.retainer_number, memo_clean
            ),
        };

        // Balanced drawdown JE: DR Retainer Liability, CR AR or Revenue
        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.drawdown_date.trim().to_string(),
            memo: je_memo.clone(),
            post_immediately: true,
            source_type: Some("RETAINER_DRAWDOWN".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: retainer.liability_account_id.clone(),
                    description: je_memo.clone(),
                    debit_cents: input.amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: offset_account_id.clone(),
                    description: je_memo.clone(),
                    debit_cents: 0,
                    credit_cents: input.amount_cents,
                },
            ],
        })?;

        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        let new_drawn = retainer.drawn_amount_cents + input.amount_cents;
        let new_remaining = retainer.remaining_cents - input.amount_cents;
        let new_status = if new_remaining == 0 {
            "EXHAUSTED"
        } else {
            "OPEN"
        };

        let tx = self.sqlite.transaction().map_err(db_err)?;

        tx.execute(
            "INSERT INTO retainer_drawdowns (
                id, retainer_id, drawdown_date, amount_cents, offset_account_id,
                invoice_id, invoice_number, memo, journal_entry_id, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                retainer.id,
                input.drawdown_date.trim(),
                input.amount_cents,
                offset_account_id,
                inv_id_opt,
                inv_number,
                memo_clean,
                je.id,
                created_at,
            ],
        )
        .map_err(db_err)?;

        tx.execute(
            "UPDATE customer_retainers
             SET drawn_amount_cents = ?1, remaining_cents = ?2, status = ?3
             WHERE id = ?4",
            params![new_drawn, new_remaining, new_status, retainer.id],
        )
        .map_err(db_err)?;

        if let Some((ref inv_id, _, _, _, _, total_cents, paid_cents, _)) = linked_invoice {
            let new_paid = paid_cents + input.amount_cents;
            let new_bal = (total_cents - new_paid).max(0);
            let new_inv_status = if new_bal == 0 { "PAID" } else { "PARTIAL" };
            tx.execute(
                "UPDATE invoices
                 SET amount_paid_cents = ?1, balance_due_cents = ?2, status = ?3
                 WHERE id = ?4",
                params![new_paid, new_bal, new_inv_status, inv_id],
            )
            .map_err(db_err)?;
        }

        Self::record_audit(
            &tx,
            "RETAINER_DRAWDOWN",
            "CUSTOMER_RETAINER",
            &retainer.id,
            &format!(
                "Applied {} cents drawdown on retainer {} (remaining: {} cents)",
                input.amount_cents, retainer.retainer_number, new_remaining
            ),
        )?;

        tx.commit().map_err(db_err)?;

        Ok(RetainerDrawdownRecord {
            id,
            retainer_id: retainer.id,
            drawdown_date: input.drawdown_date.trim().to_string(),
            amount_cents: input.amount_cents,
            offset_account_id,
            invoice_id: inv_id_opt,
            invoice_number: inv_number,
            memo: memo_clean,
            journal_entry_id: je.id,
            created_at,
        })
    }

    pub fn list_customer_retainers(
        &self,
        customer_id: Option<&str>,
    ) -> LedgerResult<Vec<CustomerRetainerRecord>> {
        self.ensure_contractor_jobs_schema()?;
        let cid = customer_id.map(|s| s.trim()).filter(|s| !s.is_empty());
        let rows = if let Some(cid) = cid {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, retainer_number, customer_id, customer_name, received_date,
                            bank_account_id, liability_account_id, original_amount_cents,
                            drawn_amount_cents, remaining_cents, status, reference_number,
                            memo, journal_entry_id, created_at
                     FROM customer_retainers
                     WHERE customer_id = ?1
                     ORDER BY received_date DESC, created_at DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![cid], map_retainer_row)
                .map_err(db_err)?;
            mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
        } else {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, retainer_number, customer_id, customer_name, received_date,
                            bank_account_id, liability_account_id, original_amount_cents,
                            drawn_amount_cents, remaining_cents, status, reference_number,
                            memo, journal_entry_id, created_at
                     FROM customer_retainers
                     ORDER BY received_date DESC, created_at DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt.query_map([], map_retainer_row).map_err(db_err)?;
            mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
        };
        Ok(rows)
    }

    pub fn get_retainer_activity_statement(
        &self,
        retainer_id: &str,
    ) -> LedgerResult<RetainerActivityStatement> {
        self.ensure_contractor_jobs_schema()?;
        let retainer: CustomerRetainerRecord = self
            .sqlite
            .query_row(
                "SELECT id, retainer_number, customer_id, customer_name, received_date,
                        bank_account_id, liability_account_id, original_amount_cents,
                        drawn_amount_cents, remaining_cents, status, reference_number,
                        memo, journal_entry_id, created_at
                 FROM customer_retainers WHERE id = ?1",
                params![retainer_id.trim()],
                map_retainer_row,
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Retainer '{}' not found", retainer_id))
            })?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, retainer_id, drawdown_date, amount_cents, offset_account_id,
                        invoice_id, invoice_number, memo, journal_entry_id, created_at
                 FROM retainer_drawdowns
                 WHERE retainer_id = ?1
                 ORDER BY drawdown_date ASC, created_at ASC",
            )
            .map_err(db_err)?;
        let drawdowns = stmt
            .query_map(params![retainer.id], map_drawdown_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut running = retainer.original_amount_cents;
        let mut lines = Vec::with_capacity(drawdowns.len() + 1);
        lines.push(RetainerStatementLine {
            entry_date: retainer.received_date.clone(),
            entry_type: "DEPOSIT".to_string(),
            reference: if retainer.reference_number.is_empty() {
                retainer.retainer_number.clone()
            } else {
                retainer.reference_number.clone()
            },
            description: if retainer.memo.is_empty() {
                format!("Initial trust retainer deposit — {}", retainer.customer_name)
            } else {
                retainer.memo.clone()
            },
            deposit_cents: retainer.original_amount_cents,
            drawdown_cents: 0,
            running_balance_cents: running,
            journal_entry_id: retainer.journal_entry_id.clone(),
        });

        let mut total_drawn_cents = 0i64;
        for dd in &drawdowns {
            running -= dd.amount_cents;
            total_drawn_cents += dd.amount_cents;
            let reference = dd
                .invoice_number
                .clone()
                .unwrap_or_else(|| retainer.retainer_number.clone());
            let description = if !dd.memo.is_empty() {
                dd.memo.clone()
            } else if let Some(ref inv_num) = dd.invoice_number {
                format!("Applied to Invoice {}", inv_num)
            } else {
                "Retainer drawdown".to_string()
            };
            lines.push(RetainerStatementLine {
                entry_date: dd.drawdown_date.clone(),
                entry_type: "DRAWDOWN".to_string(),
                reference,
                description,
                deposit_cents: 0,
                drawdown_cents: dd.amount_cents,
                running_balance_cents: running,
                journal_entry_id: dd.journal_entry_id.clone(),
            });
        }

        Ok(RetainerActivityStatement {
            total_deposited_cents: retainer.original_amount_cents,
            total_drawn_cents,
            ending_balance_cents: running,
            retainer,
            drawdowns,
            lines,
        })
    }

    // ---------------------------------------------------------------------
    // 2. Job Estimates vs. Actuals, Change Orders & WIP % of Completion
    // ---------------------------------------------------------------------

    pub fn upsert_job_cost_budget(
        &mut self,
        input: UpsertJobCostBudgetInput,
    ) -> LedgerResult<JobCostBudgetRow> {
        self.ensure_contractor_jobs_schema()?;
        let (customer_job_id, customer_job_name) =
            self.fetch_customer_name(&input.customer_job_id)?;

        if input.estimated_revenue_cents < 0
            || input.estimated_cost_cents < 0
            || input.estimated_labor_cents < 0
            || input.estimated_materials_cents < 0
            || input.estimated_subcontractor_cents < 0
        {
            return Err(LedgerError::Validation(
                "Job cost budget estimates cannot be negative".to_string(),
            ));
        }

        let breakdown_sum = input.estimated_labor_cents
            + input.estimated_materials_cents
            + input.estimated_subcontractor_cents;
        let estimated_cost_cents = if input.estimated_cost_cents == 0 && breakdown_sum > 0 {
            breakdown_sum
        } else {
            input.estimated_cost_cents
        };

        let updated_at = Utc::now().to_rfc3339();
        let notes = input.notes.trim().to_string();

        self.sqlite
            .execute(
                "INSERT INTO job_cost_budgets (
                    customer_job_id, estimated_revenue_cents, estimated_cost_cents,
                    estimated_labor_cents, estimated_materials_cents,
                    estimated_subcontractor_cents, notes, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(customer_job_id) DO UPDATE SET
                    estimated_revenue_cents = excluded.estimated_revenue_cents,
                    estimated_cost_cents = excluded.estimated_cost_cents,
                    estimated_labor_cents = excluded.estimated_labor_cents,
                    estimated_materials_cents = excluded.estimated_materials_cents,
                    estimated_subcontractor_cents = excluded.estimated_subcontractor_cents,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at",
                params![
                    customer_job_id,
                    input.estimated_revenue_cents,
                    estimated_cost_cents,
                    input.estimated_labor_cents,
                    input.estimated_materials_cents,
                    input.estimated_subcontractor_cents,
                    notes,
                    updated_at,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "JOB_BUDGET_UPSERTED",
            "JOB_COST_BUDGET",
            &customer_job_id,
            &format!(
                "Updated budget for {} (rev: {} cents, cost: {} cents)",
                customer_job_name, input.estimated_revenue_cents, estimated_cost_cents
            ),
        )?;

        Ok(JobCostBudgetRow {
            customer_job_id,
            customer_job_name,
            estimated_revenue_cents: input.estimated_revenue_cents,
            estimated_cost_cents,
            estimated_labor_cents: input.estimated_labor_cents,
            estimated_materials_cents: input.estimated_materials_cents,
            estimated_subcontractor_cents: input.estimated_subcontractor_cents,
            notes,
            updated_at,
        })
    }

    pub fn create_job_change_order(
        &mut self,
        input: NewJobChangeOrderInput,
    ) -> LedgerResult<JobChangeOrderRecord> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(&input.order_date)?;
        let (customer_job_id, customer_job_name) =
            self.fetch_customer_name(&input.customer_job_id)?;

        let status = input.status.trim().to_uppercase();
        if !matches!(status.as_str(), "APPROVED" | "PENDING" | "REJECTED") {
            return Err(LedgerError::Validation(format!(
                "Invalid change order status '{}' (expected APPROVED, PENDING, or REJECTED)",
                input.status
            )));
        }

        let co_number = match input.co_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_change_order_number(&customer_job_id)?,
        };

        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        let description = input.description.trim().to_string();
        let approved_by = input.approved_by.trim().to_string();

        self.sqlite
            .execute(
                "INSERT INTO job_change_orders (
                    id, co_number, customer_job_id, order_date, description,
                    revenue_delta_cents, cost_delta_cents, status, approved_by, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    co_number,
                    customer_job_id,
                    input.order_date.trim(),
                    description,
                    input.revenue_delta_cents,
                    input.cost_delta_cents,
                    status,
                    approved_by,
                    created_at,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "JOB_CHANGE_ORDER_CREATED",
            "JOB_CHANGE_ORDER",
            &id,
            &format!(
                "Created change order {} for {} [{}] (rev {:+} / cost {:+} cents)",
                co_number,
                customer_job_name,
                status,
                input.revenue_delta_cents,
                input.cost_delta_cents
            ),
        )?;

        Ok(JobChangeOrderRecord {
            id,
            co_number,
            customer_job_id,
            customer_job_name,
            order_date: input.order_date.trim().to_string(),
            description,
            revenue_delta_cents: input.revenue_delta_cents,
            cost_delta_cents: input.cost_delta_cents,
            status,
            approved_by,
            created_at,
        })
    }

    pub fn list_job_change_orders(
        &self,
        customer_job_id: Option<&str>,
    ) -> LedgerResult<Vec<JobChangeOrderRecord>> {
        self.ensure_contractor_jobs_schema()?;
        let cid = customer_job_id.map(|s| s.trim()).filter(|s| !s.is_empty());
        let mapper = |r: &rusqlite::Row<'_>| {
            Ok(JobChangeOrderRecord {
                id: r.get(0)?,
                co_number: r.get(1)?,
                customer_job_id: r.get(2)?,
                customer_job_name: r.get(3)?,
                order_date: r.get(4)?,
                description: r.get(5)?,
                revenue_delta_cents: r.get(6)?,
                cost_delta_cents: r.get(7)?,
                status: r.get(8)?,
                approved_by: r.get(9)?,
                created_at: r.get(10)?,
            })
        };

        let rows = if let Some(cid) = cid {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT co.id, co.co_number, co.customer_job_id, c.name, co.order_date,
                            co.description, co.revenue_delta_cents, co.cost_delta_cents,
                            co.status, co.approved_by, co.created_at
                     FROM job_change_orders co
                     JOIN customers c ON c.id = co.customer_job_id
                     WHERE co.customer_job_id = ?1
                     ORDER BY co.order_date DESC, co.created_at DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt.query_map(params![cid], mapper).map_err(db_err)?;
            mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
        } else {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT co.id, co.co_number, co.customer_job_id, c.name, co.order_date,
                            co.description, co.revenue_delta_cents, co.cost_delta_cents,
                            co.status, co.approved_by, co.created_at
                     FROM job_change_orders co
                     JOIN customers c ON c.id = co.customer_job_id
                     ORDER BY co.order_date DESC, co.created_at DESC",
                )
                .map_err(db_err)?;
            let mapped = stmt.query_map([], mapper).map_err(db_err)?;
            mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
        };

        Ok(rows)
    }

    pub fn get_job_estimates_vs_actuals_wip(
        &self,
        customer_job_id: &str,
        as_of_date: &str,
    ) -> LedgerResult<JobWipReport> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(as_of_date)?;
        let as_of = as_of_date.trim();
        let (job_id, job_name) = self.fetch_customer_name(customer_job_id)?;

        // Original budget
        let (orig_rev, orig_cost): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT estimated_revenue_cents, estimated_cost_cents
                 FROM job_cost_budgets WHERE customer_job_id = ?1",
                params![job_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?
            .unwrap_or((0, 0));

        // Change orders up to as_of_date
        let (approved_co_rev, approved_co_cost, approved_co_count): (i64, i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(revenue_delta_cents), 0),
                        COALESCE(SUM(cost_delta_cents), 0),
                        COUNT(*)
                 FROM job_change_orders
                 WHERE customer_job_id = ?1 AND status = 'APPROVED' AND order_date <= ?2",
                params![job_id, as_of],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(db_err)?;

        let pending_co_count: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM job_change_orders
                 WHERE customer_job_id = ?1 AND status = 'PENDING' AND order_date <= ?2",
                params![job_id, as_of],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let revised_rev = orig_rev + approved_co_rev;
        let revised_cost = orig_cost + approved_co_cost;

        // Actual costs from vendor bills tagged to this job
        let actual_bill_cost: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(vbl.amount_cents), 0)
                 FROM vendor_bill_lines vbl
                 JOIN vendor_bills vb ON vb.id = vbl.bill_id
                 WHERE vbl.customer_job_id = ?1
                   AND vb.bill_date <= ?2
                   AND vb.status != 'VOIDED'",
                params![job_id, as_of],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        // Actual costs from direct disbursements (checks / credit cards) tagged to this job
        let actual_disb_cost: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(ddl.amount_cents), 0)
                 FROM direct_disbursement_lines ddl
                 JOIN direct_disbursements dd ON dd.id = ddl.disbursement_id
                 WHERE ddl.customer_job_id = ?1
                   AND dd.disbursement_date <= ?2",
                params![job_id, as_of],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        // Actual costs from standalone billable expense entries for this job
        let actual_billable_exp_cost: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(cost_cents), 0)
                 FROM billable_expense_items
                 WHERE customer_job_id = ?1 AND expense_date <= ?2",
                params![job_id, as_of],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        // Actual costs from manual general journal entries referencing the job id or name
        // (excludes BILL/CHECK/CREDIT_CARD/INVOICE/etc. to avoid double-counting)
        let id_pattern = format!("%{}%", job_id.to_lowercase());
        let name_pattern = format!("%{}%", job_name.to_lowercase());
        let match_name = if job_name.trim().len() >= 4 { 1i64 } else { 0i64 };
        let actual_je_cost: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(jl.debit_cents - jl.credit_cents), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED'
                   AND je.entry_date <= ?1
                   AND a.account_type = 'EXPENSE'
                   AND je.source_type NOT IN (
                       'BILL', 'CHECK', 'CREDIT_CARD', 'INVOICE', 'RETAINER',
                       'RETAINER_DRAWDOWN', 'SALES_RECEIPT', 'CREDIT_MEMO', 'VENDOR_CREDIT'
                   )
                   AND (
                       LOWER(jl.description) LIKE ?2
                       OR LOWER(je.memo) LIKE ?2
                       OR (?3 = 1 AND (LOWER(jl.description) LIKE ?4 OR LOWER(je.memo) LIKE ?4))
                   )",
                params![as_of, id_pattern, match_name, name_pattern],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let actual_total_cost =
            actual_bill_cost + actual_disb_cost + actual_billable_exp_cost + actual_je_cost;

        // Actual billings from posted invoices (subtotal excludes sales tax)
        let actual_billed_revenue: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(subtotal_cents), 0)
                 FROM invoices
                 WHERE customer_id = ?1
                   AND invoice_date <= ?2
                   AND status NOT IN ('DRAFT', 'VOIDED')",
                params![job_id, as_of],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let unbilled_billable_expense: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(billable_amount_cents), 0)
                 FROM billable_expense_items
                 WHERE customer_job_id = ?1
                   AND billing_status = 'UNBILLED'
                   AND expense_date <= ?2",
                params![job_id, as_of],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let percent_complete = if revised_cost > 0 {
            ((actual_total_cost as f64 / revised_cost as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let earned_revenue_wip =
            ((revised_rev as f64) * (percent_complete / 100.0)).round() as i64;
        let over_under_billing = actual_billed_revenue - earned_revenue_wip;
        let billing_status = if over_under_billing > 0 {
            "OVERBILLED"
        } else if over_under_billing < 0 {
            "UNDERBILLED"
        } else {
            "ON_TRACK"
        }
        .to_string();

        let est_gross_margin = revised_rev - revised_cost;
        let actual_gross_margin = actual_billed_revenue - actual_total_cost;
        let earned_gross_margin = earned_revenue_wip - actual_total_cost;
        let cost_variance = revised_cost - actual_total_cost;
        let margin_variance = actual_gross_margin - est_gross_margin;
        let estimated_remaining_cost = (revised_cost - actual_total_cost).max(0);

        Ok(JobWipReport {
            customer_job_id: job_id,
            customer_job_name: job_name,
            as_of_date: as_of.to_string(),
            original_estimated_revenue_cents: orig_rev,
            original_estimated_cost_cents: orig_cost,
            approved_co_revenue_cents: approved_co_rev,
            approved_co_cost_cents: approved_co_cost,
            approved_co_count: approved_co_count as usize,
            pending_co_count: pending_co_count as usize,
            revised_estimated_revenue_cents: revised_rev,
            revised_estimated_cost_cents: revised_cost,
            actual_bill_cost_cents: actual_bill_cost,
            actual_disbursement_cost_cents: actual_disb_cost,
            actual_billable_expense_cost_cents: actual_billable_exp_cost,
            actual_je_cost_cents: actual_je_cost,
            actual_total_cost_cents: actual_total_cost,
            actual_billed_revenue_cents: actual_billed_revenue,
            unbilled_billable_expense_cents: unbilled_billable_expense,
            percent_complete,
            earned_revenue_wip_cents: earned_revenue_wip,
            over_under_billing_cents: over_under_billing,
            billing_status,
            estimated_gross_margin_cents: est_gross_margin,
            actual_gross_margin_cents: actual_gross_margin,
            earned_gross_margin_cents: earned_gross_margin,
            cost_variance_cents: cost_variance,
            margin_variance_cents: margin_variance,
            estimated_remaining_cost_cents: estimated_remaining_cost,
        })
    }

    // ---------------------------------------------------------------------
    // 3. Billable Expenses with Markup %
    // ---------------------------------------------------------------------

    pub fn record_billable_expense(
        &mut self,
        input: NewBillableExpenseInput,
    ) -> LedgerResult<BillableExpenseItem> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(&input.expense_date)?;

        if input.cost_cents < 0 {
            return Err(LedgerError::Validation(
                "Billable expense cost cannot be negative".to_string(),
            ));
        }
        if !input.markup_pct.is_finite() || input.markup_pct < 0.0 {
            return Err(LedgerError::Validation(
                "Billable expense markup % cannot be negative".to_string(),
            ));
        }

        let (customer_job_id, customer_job_name) =
            self.fetch_customer_name(&input.customer_job_id)?;

        let (vendor_id, vendor_name) = match input
            .vendor_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(vid) => {
                let (id, name) = self.fetch_vendor_name(vid)?;
                (Some(id), Some(name))
            }
            None => (None, None),
        };

        let expense_account_id = match input.expense_account_id {
            Some(ref id) if !id.trim().is_empty() => {
                self.ensure_account_exists(id)?;
                id.trim().to_string()
            }
            _ => self.resolve_or_create_system_account(
                "5000",
                "Cost of Goods Sold",
                AccountSubtype::CostOfGoodsSold,
            )?,
        };

        let income_account_id = match input.income_account_id {
            Some(ref id) if !id.trim().is_empty() => {
                self.ensure_account_exists(id)?;
                id.trim().to_string()
            }
            _ => self.resolve_or_create_system_account(
                "4000",
                "Service & Consulting Revenue",
                AccountSubtype::Income,
            )?,
        };

        let billable_amount_cents =
            (input.cost_cents as f64 * (1.0 + input.markup_pct / 100.0)).round() as i64;
        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        let description = input.description.trim().to_string();
        let source_ref = input.source_ref.trim().to_string();

        self.sqlite
            .execute(
                "INSERT INTO billable_expense_items (
                    id, customer_job_id, customer_job_name, vendor_id, vendor_name,
                    expense_date, expense_account_id, income_account_id, description,
                    cost_cents, markup_pct, billable_amount_cents, billing_status,
                    invoice_id, source_ref, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'UNBILLED', NULL, ?13, ?14)",
                params![
                    id,
                    customer_job_id,
                    customer_job_name,
                    vendor_id,
                    vendor_name,
                    input.expense_date.trim(),
                    expense_account_id,
                    income_account_id,
                    description,
                    input.cost_cents,
                    input.markup_pct,
                    billable_amount_cents,
                    source_ref,
                    created_at,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "BILLABLE_EXPENSE_RECORDED",
            "BILLABLE_EXPENSE",
            &id,
            &format!(
                "Recorded billable expense for {} (cost: {} cents, markup: {:.2}%, billable: {} cents)",
                customer_job_name, input.cost_cents, input.markup_pct, billable_amount_cents
            ),
        )?;

        Ok(BillableExpenseItem {
            id,
            customer_job_id,
            customer_job_name,
            vendor_id,
            vendor_name,
            expense_date: input.expense_date.trim().to_string(),
            expense_account_id,
            income_account_id,
            description,
            cost_cents: input.cost_cents,
            markup_pct: input.markup_pct,
            billable_amount_cents,
            billing_status: "UNBILLED".to_string(),
            invoice_id: None,
            source_ref,
            created_at,
        })
    }

    pub fn list_billable_expenses(
        &self,
        customer_job_id: Option<&str>,
        only_unbilled: bool,
    ) -> LedgerResult<Vec<BillableExpenseItem>> {
        self.ensure_contractor_jobs_schema()?;
        let cid = customer_job_id.map(|s| s.trim()).filter(|s| !s.is_empty());

        let rows = match (cid, only_unbilled) {
            (Some(cid), true) => {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, customer_job_id, customer_job_name, vendor_id, vendor_name,
                                expense_date, expense_account_id, income_account_id, description,
                                cost_cents, markup_pct, billable_amount_cents, billing_status,
                                invoice_id, source_ref, created_at
                         FROM billable_expense_items
                         WHERE customer_job_id = ?1 AND billing_status = 'UNBILLED'
                         ORDER BY expense_date DESC, created_at DESC",
                    )
                    .map_err(db_err)?;
                let mapped = stmt
                    .query_map(params![cid], map_billable_expense_row)
                    .map_err(db_err)?;
                mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
            }
            (Some(cid), false) => {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, customer_job_id, customer_job_name, vendor_id, vendor_name,
                                expense_date, expense_account_id, income_account_id, description,
                                cost_cents, markup_pct, billable_amount_cents, billing_status,
                                invoice_id, source_ref, created_at
                         FROM billable_expense_items
                         WHERE customer_job_id = ?1
                         ORDER BY expense_date DESC, created_at DESC",
                    )
                    .map_err(db_err)?;
                let mapped = stmt
                    .query_map(params![cid], map_billable_expense_row)
                    .map_err(db_err)?;
                mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
            }
            (None, true) => {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, customer_job_id, customer_job_name, vendor_id, vendor_name,
                                expense_date, expense_account_id, income_account_id, description,
                                cost_cents, markup_pct, billable_amount_cents, billing_status,
                                invoice_id, source_ref, created_at
                         FROM billable_expense_items
                         WHERE billing_status = 'UNBILLED'
                         ORDER BY expense_date DESC, created_at DESC",
                    )
                    .map_err(db_err)?;
                let mapped = stmt
                    .query_map([], map_billable_expense_row)
                    .map_err(db_err)?;
                mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
            }
            (None, false) => {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, customer_job_id, customer_job_name, vendor_id, vendor_name,
                                expense_date, expense_account_id, income_account_id, description,
                                cost_cents, markup_pct, billable_amount_cents, billing_status,
                                invoice_id, source_ref, created_at
                         FROM billable_expense_items
                         ORDER BY expense_date DESC, created_at DESC",
                    )
                    .map_err(db_err)?;
                let mapped = stmt
                    .query_map([], map_billable_expense_row)
                    .map_err(db_err)?;
                mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)?
            }
        };

        Ok(rows)
    }

    pub fn invoice_billable_expenses(
        &mut self,
        input: InvoiceBillableExpensesInput,
    ) -> LedgerResult<Invoice> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(&input.invoice_date)?;
        validate_iso_date(&input.due_date)?;

        if input.item_ids.is_empty() {
            return Err(LedgerError::Validation(
                "Select at least one billable expense item to invoice".to_string(),
            ));
        }

        let (customer_job_id, customer_job_name) =
            self.fetch_customer_name(&input.customer_job_id)?;

        let mut selected = Vec::with_capacity(input.item_ids.len());
        let mut seen = std::collections::HashSet::new();
        for raw_id in &input.item_ids {
            let item_id = raw_id.trim();
            if item_id.is_empty() || !seen.insert(item_id.to_string()) {
                continue;
            }
            let item: BillableExpenseItem = self
                .sqlite
                .query_row(
                    "SELECT id, customer_job_id, customer_job_name, vendor_id, vendor_name,
                            expense_date, expense_account_id, income_account_id, description,
                            cost_cents, markup_pct, billable_amount_cents, billing_status,
                            invoice_id, source_ref, created_at
                     FROM billable_expense_items WHERE id = ?1",
                    params![item_id],
                    map_billable_expense_row,
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| {
                    LedgerError::NotFound(format!("Billable expense '{}' not found", item_id))
                })?;

            if item.customer_job_id != customer_job_id {
                return Err(LedgerError::Validation(format!(
                    "Billable expense '{}' does not belong to customer/job '{}'",
                    item.id, customer_job_name
                )));
            }
            if item.billing_status != "UNBILLED" {
                return Err(LedgerError::Conflict(format!(
                    "Billable expense '{}' has already been billed",
                    item.id
                )));
            }
            if item.billable_amount_cents <= 0 {
                return Err(LedgerError::Validation(format!(
                    "Billable expense '{}' has a zero billable amount and cannot be invoiced",
                    item.id
                )));
            }
            selected.push(item);
        }

        if selected.is_empty() {
            return Err(LedgerError::Validation(
                "No valid billable expense items selected".to_string(),
            ));
        }

        let lines: Vec<NewInvoiceLineInput> = selected
            .iter()
            .map(|item| {
                let desc = if item.markup_pct > 0.0 {
                    format!(
                        "{} (markup {:.2}%)",
                        item.description, item.markup_pct
                    )
                } else {
                    item.description.clone()
                };
                NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Billable Expense".to_string(),
                    description: desc,
                    quantity_hundredths: 100,
                    unit_price_cents: item.billable_amount_cents,
                    amount_cents: item.billable_amount_cents,
                    income_account_id: Some(item.income_account_id.clone()),
                    class_name: None,
                    is_taxable: false,
                }
            })
            .collect();

        let invoice = self.create_invoice(NewInvoiceInput {
            invoice_number: None,
            customer_id: customer_job_id.clone(),
            invoice_date: input.invoice_date.trim().to_string(),
            due_date: input.due_date.trim().to_string(),
            terms: if input.terms.trim().is_empty() {
                "Net 30".to_string()
            } else {
                input.terms.trim().to_string()
            },
            ar_account_id: None,
            memo: if input.memo.trim().is_empty() {
                format!("Billable expenses for {}", customer_job_name)
            } else {
                input.memo.trim().to_string()
            },
            customer_message: input.customer_message.trim().to_string(),
            tax_rate_bps: input.tax_rate_bps.max(0),
            post_immediately: input.post_immediately,
            lines,
        })?;

        let tx = self.sqlite.transaction().map_err(db_err)?;
        for item in &selected {
            tx.execute(
                "UPDATE billable_expense_items
                 SET billing_status = 'BILLED', invoice_id = ?1
                 WHERE id = ?2",
                params![invoice.id, item.id],
            )
            .map_err(db_err)?;
        }

        Self::record_audit(
            &tx,
            "BILLABLE_EXPENSES_INVOICED",
            "INVOICE",
            &invoice.id,
            &format!(
                "Invoiced {} billable expense(s) on {} for {} ({} cents)",
                selected.len(),
                invoice.invoice_number,
                customer_job_name,
                invoice.total_cents
            ),
        )?;
        tx.commit().map_err(db_err)?;

        Ok(invoice)
    }

    // ---------------------------------------------------------------------
    // 4. Subcontractor Insurance (COI) & License Expiration Tracking
    // ---------------------------------------------------------------------

    pub fn upsert_vendor_compliance_cert(
        &mut self,
        input: UpsertVendorCertInput,
    ) -> LedgerResult<VendorComplianceCert> {
        self.ensure_contractor_jobs_schema()?;
        validate_iso_date(&input.effective_date)?;
        validate_iso_date(&input.expiration_date)?;

        let eff = validate_iso_date(&input.effective_date)?;
        let exp = validate_iso_date(&input.expiration_date)?;
        if exp < eff {
            return Err(LedgerError::Validation(
                "Expiration date cannot be earlier than effective date".to_string(),
            ));
        }
        if input.coverage_limit_cents < 0 {
            return Err(LedgerError::Validation(
                "Coverage limit cannot be negative".to_string(),
            ));
        }

        let cert_type = input.cert_type.trim().to_uppercase();
        if cert_type.is_empty() {
            return Err(LedgerError::Validation(
                "Certificate or license type cannot be empty".to_string(),
            ));
        }

        let (vendor_id, vendor_name) = self.fetch_vendor_name(&input.vendor_id)?;
        let id = input
            .id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let policy_no = input.policy_or_license_number.trim().to_string();
        let carrier = input.carrier_or_issuer.trim().to_string();
        let notes = input.notes.trim().to_string();
        let updated_at = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO vendor_compliance_certs (
                    id, vendor_id, cert_type, policy_or_license_number,
                    carrier_or_issuer, coverage_limit_cents, effective_date,
                    expiration_date, notes, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(id) DO UPDATE SET
                    vendor_id = excluded.vendor_id,
                    cert_type = excluded.cert_type,
                    policy_or_license_number = excluded.policy_or_license_number,
                    carrier_or_issuer = excluded.carrier_or_issuer,
                    coverage_limit_cents = excluded.coverage_limit_cents,
                    effective_date = excluded.effective_date,
                    expiration_date = excluded.expiration_date,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at",
                params![
                    id,
                    vendor_id,
                    cert_type,
                    policy_no,
                    carrier,
                    input.coverage_limit_cents,
                    input.effective_date.trim(),
                    input.expiration_date.trim(),
                    notes,
                    updated_at,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "VENDOR_CERT_UPSERTED",
            "VENDOR_COMPLIANCE_CERT",
            &id,
            &format!(
                "Saved {} cert ({}) for {} expiring {}",
                cert_type,
                policy_no,
                vendor_name,
                input.expiration_date.trim()
            ),
        )?;

        let today = Utc::now().date_naive();
        let (status, days_until_expiry) = compute_cert_status(
            today,
            input.expiration_date.trim(),
            DEFAULT_COI_WARNING_WINDOW_DAYS,
        );

        Ok(VendorComplianceCert {
            id,
            vendor_id,
            vendor_name,
            cert_type,
            policy_or_license_number: policy_no,
            carrier_or_issuer: carrier,
            coverage_limit_cents: input.coverage_limit_cents,
            effective_date: input.effective_date.trim().to_string(),
            expiration_date: input.expiration_date.trim().to_string(),
            status,
            days_until_expiry,
            notes,
            updated_at,
        })
    }

    pub fn delete_vendor_compliance_cert(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_contractor_jobs_schema()?;
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM vendor_compliance_certs WHERE id = ?1",
                params![id.trim()],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "Vendor compliance certificate '{}' not found",
                id
            )));
        }
        Self::record_audit(
            &self.sqlite,
            "VENDOR_CERT_DELETED",
            "VENDOR_COMPLIANCE_CERT",
            id.trim(),
            &format!("Deleted vendor compliance certificate {}", id.trim()),
        )?;
        Ok(())
    }

    pub fn list_vendor_compliance_certs(
        &self,
        as_of_date: &str,
        expiring_within_days: i64,
    ) -> LedgerResult<Vec<VendorComplianceCert>> {
        self.ensure_contractor_jobs_schema()?;
        let as_of = validate_iso_date(as_of_date)?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT c.id, c.vendor_id, v.name, c.cert_type,
                        c.policy_or_license_number, c.carrier_or_issuer,
                        c.coverage_limit_cents, c.effective_date,
                        c.expiration_date, c.notes, c.updated_at
                 FROM vendor_compliance_certs c
                 JOIN vendors v ON v.id = c.vendor_id
                 ORDER BY c.expiration_date ASC, v.name ASC",
            )
            .map_err(db_err)?;

        let mapped = stmt
            .query_map([], |r| {
                let expiration_date: String = r.get(8)?;
                let (status, days_until_expiry) =
                    compute_cert_status(as_of, &expiration_date, expiring_within_days);
                Ok(VendorComplianceCert {
                    id: r.get(0)?,
                    vendor_id: r.get(1)?,
                    vendor_name: r.get(2)?,
                    cert_type: r.get(3)?,
                    policy_or_license_number: r.get(4)?,
                    carrier_or_issuer: r.get(5)?,
                    coverage_limit_cents: r.get(6)?,
                    effective_date: r.get(7)?,
                    expiration_date,
                    status,
                    days_until_expiry,
                    notes: r.get(9)?,
                    updated_at: r.get(10)?,
                })
            })
            .map_err(db_err)?;

        mapped.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn check_vendor_coi_warnings(
        &self,
        vendor_id: &str,
        as_of_date: &str,
    ) -> LedgerResult<Vec<String>> {
        self.ensure_contractor_jobs_schema()?;
        let as_of = validate_iso_date(as_of_date)?;
        let (vid, vendor_name) = self.fetch_vendor_name(vendor_id)?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT cert_type, policy_or_license_number, expiration_date
                 FROM vendor_compliance_certs
                 WHERE vendor_id = ?1
                 ORDER BY expiration_date ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![vid], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut warnings = Vec::new();
        for (cert_type, policy_no, exp_date) in rows {
            let (status, days) =
                compute_cert_status(as_of, &exp_date, DEFAULT_COI_WARNING_WINDOW_DAYS);
            let policy_label = if policy_no.is_empty() {
                String::new()
            } else {
                format!(" (#{})", policy_no)
            };
            match status.as_str() {
                "EXPIRED" => warnings.push(format!(
                    "{}: {}{} EXPIRED on {} ({} day(s) overdue)",
                    vendor_name,
                    cert_type,
                    policy_label,
                    exp_date,
                    days.abs()
                )),
                "EXPIRING_SOON" => warnings.push(format!(
                    "{}: {}{} EXPIRING SOON on {} ({} day(s) remaining)",
                    vendor_name, cert_type, policy_label, exp_date, days
                )),
                _ => {}
            }
        }

        Ok(warnings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        ChartTemplate, InvoiceStatus, NewCustomerInput, NewVendorBillInput,
        NewVendorBillLineInput, NewVendorInput,
    };

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Contractor Jobs Test Co".to_string(),
                legal_name: "Contractor Jobs Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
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
                email: "pm@example.com".to_string(),
                phone: "555-0100".to_string(),
                billing_address: "100 Main St".to_string(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 0,
            })
            .unwrap()
            .id
    }

    fn create_test_vendor(storage: &mut LedgerStorage, name: &str) -> String {
        storage
            .create_vendor(NewVendorInput {
                name: name.to_string(),
                company_name: name.to_string(),
                email: "sub@example.com".to_string(),
                phone: "555-0200".to_string(),
                address: "200 Oak Ave".to_string(),
                terms: "Net 30".to_string(),
                tax_id: "12-3456789".to_string(),
                is_1099_eligible: true,
            })
            .unwrap()
            .id
    }

    #[test]
    fn test_retainers_drawdowns_bounds_and_invoice_link() {
        let mut storage = setup_storage();
        let cust_id = create_test_customer(&mut storage, "Retainer Client LLC");

        // Reject zero/negative retainer
        assert!(storage
            .record_customer_retainer(NewCustomerRetainerInput {
                customer_id: cust_id.clone(),
                received_date: "2026-06-01".to_string(),
                amount_cents: 0,
                bank_account_id: None,
                liability_account_id: None,
                reference_number: "CHK-0".to_string(),
                memo: "Bad".to_string(),
            })
            .is_err());

        // Record $5,000 retainer
        let ret = storage
            .record_customer_retainer(NewCustomerRetainerInput {
                customer_id: cust_id.clone(),
                received_date: "2026-06-01".to_string(),
                amount_cents: 500_000,
                bank_account_id: None,
                liability_account_id: None,
                reference_number: "WIRE-101".to_string(),
                memo: "Initial trust deposit".to_string(),
            })
            .unwrap();
        assert_eq!(ret.status, "OPEN");
        assert_eq!(ret.remaining_cents, 500_000);
        assert_eq!(ret.drawn_amount_cents, 0);

        // Verify balanced JE for retainer deposit
        let je_sum: (i64, i64) = storage
            .sqlite
            .query_row(
                "SELECT SUM(debit_cents), SUM(credit_cents) FROM journal_lines WHERE journal_entry_id = ?1",
                params![ret.journal_entry_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(je_sum, (500_000, 500_000));

        // Create an open invoice for $3,000
        let inv = storage
            .create_invoice(NewInvoiceInput {
                invoice_number: None,
                customer_id: cust_id.clone(),
                invoice_date: "2026-06-10".to_string(),
                due_date: "2026-07-10".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "Milestone 1".to_string(),
                customer_message: "".to_string(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Build".to_string(),
                    description: "Phase 1".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 300_000,
                    amount_cents: 300_000,
                    income_account_id: None,
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        // Reject drawdown > remaining balance
        assert!(storage
            .apply_retainer_drawdown(RetainerDrawdownInput {
                retainer_id: ret.id.clone(),
                drawdown_date: "2026-06-15".to_string(),
                amount_cents: 600_000,
                offset_account_id: None,
                invoice_id: None,
                memo: "Too much".to_string(),
            })
            .is_err());

        // Reject drawdown <= 0
        assert!(storage
            .apply_retainer_drawdown(RetainerDrawdownInput {
                retainer_id: ret.id.clone(),
                drawdown_date: "2026-06-15".to_string(),
                amount_cents: 0,
                offset_account_id: None,
                invoice_id: None,
                memo: "Zero".to_string(),
            })
            .is_err());

        // Apply $3,000 drawdown against the invoice
        let dd1 = storage
            .apply_retainer_drawdown(RetainerDrawdownInput {
                retainer_id: ret.id.clone(),
                drawdown_date: "2026-06-15".to_string(),
                amount_cents: 300_000,
                offset_account_id: None,
                invoice_id: Some(inv.id.clone()),
                memo: "Apply trust to Milestone 1".to_string(),
            })
            .unwrap();
        assert_eq!(dd1.invoice_number.as_deref(), Some(inv.invoice_number.as_str()));

        let inv_after = storage.get_invoice(&inv.id).unwrap();
        assert_eq!(inv_after.status, InvoiceStatus::Paid);
        assert_eq!(inv_after.amount_paid_cents, 300_000);
        assert_eq!(inv_after.balance_due_cents, 0);

        // Apply remaining $2,000 directly to revenue -> EXHAUSTED
        storage
            .apply_retainer_drawdown(RetainerDrawdownInput {
                retainer_id: ret.id.clone(),
                drawdown_date: "2026-06-25".to_string(),
                amount_cents: 200_000,
                offset_account_id: None,
                invoice_id: None,
                memo: "Final earned retainer".to_string(),
            })
            .unwrap();

        let listed = storage.list_customer_retainers(Some(&cust_id)).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].status, "EXHAUSTED");
        assert_eq!(listed[0].remaining_cents, 0);
        assert_eq!(listed[0].drawn_amount_cents, 500_000);

        // Further drawdowns rejected
        assert!(storage
            .apply_retainer_drawdown(RetainerDrawdownInput {
                retainer_id: ret.id.clone(),
                drawdown_date: "2026-06-26".to_string(),
                amount_cents: 1,
                offset_account_id: None,
                invoice_id: None,
                memo: "Overdraw".to_string(),
            })
            .is_err());

        // Activity statement check
        let stmt = storage.get_retainer_activity_statement(&ret.id).unwrap();
        assert_eq!(stmt.total_deposited_cents, 500_000);
        assert_eq!(stmt.total_drawn_cents, 500_000);
        assert_eq!(stmt.ending_balance_cents, 0);
        assert_eq!(stmt.lines.len(), 3);
        assert_eq!(stmt.lines[0].running_balance_cents, 500_000);
        assert_eq!(stmt.lines[1].running_balance_cents, 200_000);
        assert_eq!(stmt.lines[2].running_balance_cents, 0);
    }

    #[test]
    fn test_job_budget_change_orders_and_wip_report() {
        let mut storage = setup_storage();
        let job_id = create_test_customer(&mut storage, "Remodel Job #42");
        let vendor_id = create_test_vendor(&mut storage, "Apex Framing");
        let exp_acc = storage
            .resolve_or_create_system_account("5000", "COGS", AccountSubtype::CostOfGoodsSold)
            .unwrap();

        // Budget: $100,000 revenue, $60,000 cost
        let budget = storage
            .upsert_job_cost_budget(UpsertJobCostBudgetInput {
                customer_job_id: job_id.clone(),
                estimated_revenue_cents: 10_000_000,
                estimated_cost_cents: 0, // auto-sum breakdown
                estimated_labor_cents: 2_500_000,
                estimated_materials_cents: 2_000_000,
                estimated_subcontractor_cents: 1_500_000,
                notes: "Kitchen remodel".to_string(),
            })
            .unwrap();
        assert_eq!(budget.estimated_cost_cents, 6_000_000);

        // Approved CO: +$20,000 rev, +$20,000 cost => revised $120,000 rev / $80,000 cost
        storage
            .create_job_change_order(NewJobChangeOrderInput {
                customer_job_id: job_id.clone(),
                co_number: None,
                order_date: "2026-07-05".to_string(),
                description: "Add pantry cabinetry".to_string(),
                revenue_delta_cents: 2_000_000,
                cost_delta_cents: 2_000_000,
                status: "APPROVED".to_string(),
                approved_by: "Owner".to_string(),
            })
            .unwrap();

        // Pending CO (must NOT affect revised budget)
        storage
            .create_job_change_order(NewJobChangeOrderInput {
                customer_job_id: job_id.clone(),
                co_number: None,
                order_date: "2026-07-08".to_string(),
                description: "Optional skylight".to_string(),
                revenue_delta_cents: 500_000,
                cost_delta_cents: 300_000,
                status: "PENDING".to_string(),
                approved_by: "".to_string(),
            })
            .unwrap();

        // Rejected CO (must NOT affect revised budget)
        storage
            .create_job_change_order(NewJobChangeOrderInput {
                customer_job_id: job_id.clone(),
                co_number: None,
                order_date: "2026-07-09".to_string(),
                description: "Marble floor upgrade".to_string(),
                revenue_delta_cents: 1_500_000,
                cost_delta_cents: 1_200_000,
                status: "REJECTED".to_string(),
                approved_by: "Client".to_string(),
            })
            .unwrap();

        assert_eq!(storage.list_job_change_orders(Some(&job_id)).unwrap().len(), 3);

        // Actual cost via Vendor Bill: $30,000
        storage
            .create_vendor_bill(NewVendorBillInput {
                bill_number: None,
                vendor_id: vendor_id.clone(),
                ref_no: "INV-SUB-1".to_string(),
                bill_date: "2026-07-10".to_string(),
                due_date: "2026-08-10".to_string(),
                terms: "Net 30".to_string(),
                ap_account_id: None,
                memo: "Framing draw".to_string(),
                lines: vec![NewVendorBillLineInput {
                    expense_account_id: exp_acc.clone(),
                    item_id: None,
                    item_name: None,
                    description: "Framing labor & lumber".to_string(),
                    amount_cents: 3_000_000,
                    customer_job_id: Some(job_id.clone()),
                    is_billable: false,
                    class_name: None,
                }],
            })
            .unwrap();

        // Actual cost via billable expense: $10,000 (total cost = $40,000 = 50% of $80,000)
        storage
            .record_billable_expense(NewBillableExpenseInput {
                customer_job_id: job_id.clone(),
                vendor_id: Some(vendor_id),
                expense_date: "2026-07-12".to_string(),
                expense_account_id: Some(exp_acc),
                income_account_id: None,
                description: "Permit & engineering fees".to_string(),
                cost_cents: 1_000_000,
                markup_pct: 15.0,
                source_ref: "REC-42".to_string(),
            })
            .unwrap();

        // Actual billing via Invoice: $75,000 subtotal (earned WIP is 50% of $120,000 = $60,000 => $15,000 overbilled)
        storage
            .create_invoice(NewInvoiceInput {
                invoice_number: None,
                customer_id: job_id.clone(),
                invoice_date: "2026-07-15".to_string(),
                due_date: "2026-08-15".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "Progress billing #1".to_string(),
                customer_message: "".to_string(),
                tax_rate_bps: 800, // tax excluded from earned/billed revenue
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Progress Billing".to_string(),
                    description: "Draw #1".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 7_500_000,
                    amount_cents: 7_500_000,
                    income_account_id: None,
                    class_name: None,
                    is_taxable: true,
                }],
            })
            .unwrap();

        let wip = storage
            .get_job_estimates_vs_actuals_wip(&job_id, "2026-07-31")
            .unwrap();
        assert_eq!(wip.original_estimated_revenue_cents, 10_000_000);
        assert_eq!(wip.original_estimated_cost_cents, 6_000_000);
        assert_eq!(wip.approved_co_count, 1);
        assert_eq!(wip.pending_co_count, 1);
        assert_eq!(wip.revised_estimated_revenue_cents, 12_000_000);
        assert_eq!(wip.revised_estimated_cost_cents, 8_000_000);
        assert_eq!(wip.actual_bill_cost_cents, 3_000_000);
        assert_eq!(wip.actual_billable_expense_cost_cents, 1_000_000);
        assert_eq!(wip.actual_total_cost_cents, 4_000_000);
        assert_eq!(wip.actual_billed_revenue_cents, 7_500_000);
        assert!((wip.percent_complete - 50.0).abs() < 1e-6);
        assert_eq!(wip.earned_revenue_wip_cents, 6_000_000);
        assert_eq!(wip.over_under_billing_cents, 1_500_000);
        assert_eq!(wip.billing_status, "OVERBILLED");
        assert_eq!(wip.estimated_remaining_cost_cents, 4_000_000);
    }

    #[test]
    fn test_billable_expense_markup_and_invoicing() {
        let mut storage = setup_storage();
        let job_id = create_test_customer(&mut storage, "Markup Client");
        let vendor_id = create_test_vendor(&mut storage, "Material Supply");

        // Reject negative cost / negative markup
        assert!(storage
            .record_billable_expense(NewBillableExpenseInput {
                customer_job_id: job_id.clone(),
                vendor_id: None,
                expense_date: "2026-08-01".to_string(),
                expense_account_id: None,
                income_account_id: None,
                description: "Bad cost".to_string(),
                cost_cents: -100,
                markup_pct: 10.0,
                source_ref: "".to_string(),
            })
            .is_err());

        assert!(storage
            .record_billable_expense(NewBillableExpenseInput {
                customer_job_id: job_id.clone(),
                vendor_id: None,
                expense_date: "2026-08-01".to_string(),
                expense_account_id: None,
                income_account_id: None,
                description: "Bad markup".to_string(),
                cost_cents: 10_000,
                markup_pct: -5.0,
                source_ref: "".to_string(),
            })
            .is_err());

        let item1 = storage
            .record_billable_expense(NewBillableExpenseInput {
                customer_job_id: job_id.clone(),
                vendor_id: Some(vendor_id),
                expense_date: "2026-08-01".to_string(),
                expense_account_id: None,
                income_account_id: None,
                description: "Custom tile".to_string(),
                cost_cents: 100_000,
                markup_pct: 20.0,
                source_ref: "PO-77".to_string(),
            })
            .unwrap();
        assert_eq!(item1.billable_amount_cents, 120_000);

        let item2 = storage
            .record_billable_expense(NewBillableExpenseInput {
                customer_job_id: job_id.clone(),
                vendor_id: None,
                expense_date: "2026-08-02".to_string(),
                expense_account_id: None,
                income_account_id: None,
                description: "Delivery fee".to_string(),
                cost_cents: 25_000,
                markup_pct: 0.0,
                source_ref: "".to_string(),
            })
            .unwrap();
        assert_eq!(item2.billable_amount_cents, 25_000);

        assert_eq!(
            storage
                .list_billable_expenses(Some(&job_id), true)
                .unwrap()
                .len(),
            2
        );

        let inv = storage
            .invoice_billable_expenses(InvoiceBillableExpensesInput {
                customer_job_id: job_id.clone(),
                item_ids: vec![item1.id.clone(), item2.id.clone()],
                invoice_date: "2026-08-10".to_string(),
                due_date: "2026-09-09".to_string(),
                terms: "Net 30".to_string(),
                tax_rate_bps: 0,
                memo: "Reimbursable expenses".to_string(),
                customer_message: "".to_string(),
                post_immediately: true,
            })
            .unwrap();
        assert_eq!(inv.total_cents, 145_000);
        assert_eq!(inv.lines.len(), 2);

        // No more unbilled items
        assert_eq!(
            storage
                .list_billable_expenses(Some(&job_id), true)
                .unwrap()
                .len(),
            0
        );
        let all_items = storage.list_billable_expenses(Some(&job_id), false).unwrap();
        assert_eq!(all_items.len(), 2);
        assert!(all_items
            .iter()
            .all(|i| i.billing_status == "BILLED" && i.invoice_id.as_deref() == Some(inv.id.as_str())));

        // Re-invoicing already billed item is rejected
        assert!(storage
            .invoice_billable_expenses(InvoiceBillableExpensesInput {
                customer_job_id: job_id,
                item_ids: vec![item1.id],
                invoice_date: "2026-08-11".to_string(),
                due_date: "2026-09-10".to_string(),
                terms: "Net 30".to_string(),
                tax_rate_bps: 0,
                memo: "Duplicate".to_string(),
                customer_message: "".to_string(),
                post_immediately: true,
            })
            .is_err());
    }

    #[test]
    fn test_vendor_coi_expiration_tracking_and_warnings() {
        let mut storage = setup_storage();
        let vendor_id = create_test_vendor(&mut storage, "Summit Roofing Sub");

        // Expired cert
        let expired = storage
            .upsert_vendor_compliance_cert(UpsertVendorCertInput {
                id: None,
                vendor_id: vendor_id.clone(),
                cert_type: "general_liability".to_string(),
                policy_or_license_number: "GL-1001".to_string(),
                carrier_or_issuer: "Acme Insurance".to_string(),
                coverage_limit_cents: 100_000_000,
                effective_date: "2025-01-01".to_string(),
                expiration_date: "2026-01-01".to_string(),
                notes: "".to_string(),
            })
            .unwrap();
        assert_eq!(expired.cert_type, "GENERAL_LIABILITY");

        // Expiring soon (in 10 days relative to 2026-06-01)
        let soon = storage
            .upsert_vendor_compliance_cert(UpsertVendorCertInput {
                id: None,
                vendor_id: vendor_id.clone(),
                cert_type: "WORKERS_COMP".to_string(),
                policy_or_license_number: "WC-2002".to_string(),
                carrier_or_issuer: "State Fund".to_string(),
                coverage_limit_cents: 50_000_000,
                effective_date: "2025-06-11".to_string(),
                expiration_date: "2026-06-11".to_string(),
                notes: "Renewal pending".to_string(),
            })
            .unwrap();

        // Valid cert (expires in 120 days)
        let valid = storage
            .upsert_vendor_compliance_cert(UpsertVendorCertInput {
                id: None,
                vendor_id: vendor_id.clone(),
                cert_type: "STATE_LICENSE".to_string(),
                policy_or_license_number: "LIC-9988".to_string(),
                carrier_or_issuer: "State Board".to_string(),
                coverage_limit_cents: 0,
                effective_date: "2025-09-29".to_string(),
                expiration_date: "2026-09-29".to_string(),
                notes: "".to_string(),
            })
            .unwrap();

        let certs = storage
            .list_vendor_compliance_certs("2026-06-01", 30)
            .unwrap();
        assert_eq!(certs.len(), 3);
        assert_eq!(certs[0].id, expired.id);
        assert_eq!(certs[0].status, "EXPIRED");
        assert!(certs[0].days_until_expiry < 0);
        assert_eq!(certs[1].id, soon.id);
        assert_eq!(certs[1].status, "EXPIRING_SOON");
        assert_eq!(certs[1].days_until_expiry, 10);
        assert_eq!(certs[2].id, valid.id);
        assert_eq!(certs[2].status, "VALID");
        assert_eq!(certs[2].days_until_expiry, 120);

        let warnings = storage
            .check_vendor_coi_warnings(&vendor_id, "2026-06-01")
            .unwrap();
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].contains("EXPIRED"));
        assert!(warnings[1].contains("EXPIRING SOON"));

        // Delete expired cert and re-check
        storage.delete_vendor_compliance_cert(&expired.id).unwrap();
        assert!(storage.delete_vendor_compliance_cert(&expired.id).is_err());
        let warnings_after = storage
            .check_vendor_coi_warnings(&vendor_id, "2026-06-01")
            .unwrap();
        assert_eq!(warnings_after.len(), 1);
        assert!(warnings_after[0].contains("WORKERS_COMP"));
    }
}
