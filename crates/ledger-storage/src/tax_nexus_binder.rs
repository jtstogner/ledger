use crate::{
    qb_export::{build_zip_archive, escape_csv, iso_to_qb_date},
    LedgerStorage,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, LedgerError, LedgerResult, ReportEngine,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

// ============================================================================
// Constants & Static Reference Data
// ============================================================================

const TXF_HEADER_APP: &str = "ALedger";

const SEED_NEXUS_STATES: &[(&str, &str, i64, i64, &str)] = &[
    ("CA", "California", 50_000_000, 0, "CURRENT_OR_PRIOR_YEAR"),
    ("TX", "Texas", 50_000_000, 0, "CURRENT_OR_PRIOR_YEAR"),
    ("NY", "New York", 50_000_000, 100, "PRIOR_4_QUARTERS"),
    ("FL", "Florida", 10_000_000, 0, "PRIOR_CALENDAR_YEAR"),
    ("WA", "Washington", 10_000_000, 0, "CURRENT_OR_PRIOR_YEAR"),
    ("IL", "Illinois", 10_000_000, 200, "PRIOR_12_MONTHS"),
    ("PA", "Pennsylvania", 10_000_000, 0, "PRIOR_CALENDAR_YEAR"),
    ("OH", "Ohio", 10_000_000, 200, "CURRENT_OR_PRIOR_YEAR"),
    ("GA", "Georgia", 10_000_000, 200, "CURRENT_OR_PRIOR_YEAR"),
    ("NC", "North Carolina", 10_000_000, 0, "CURRENT_OR_PRIOR_YEAR"),
    ("NJ", "New Jersey", 10_000_000, 200, "CURRENT_OR_PRIOR_YEAR"),
    ("VA", "Virginia", 10_000_000, 200, "CURRENT_OR_PRIOR_YEAR"),
    ("MA", "Massachusetts", 10_000_000, 0, "PRIOR_CALENDAR_YEAR"),
    ("CO", "Colorado", 10_000_000, 0, "CURRENT_OR_PRIOR_YEAR"),
    ("AZ", "Arizona", 10_000_000, 0, "CURRENT_OR_PRIOR_YEAR"),
];

const US_STATE_CODES: &[(&str, &str)] = &[
    ("AL", "alabama"),
    ("AK", "alaska"),
    ("AZ", "arizona"),
    ("AR", "arkansas"),
    ("CA", "california"),
    ("CO", "colorado"),
    ("CT", "connecticut"),
    ("DE", "delaware"),
    ("FL", "florida"),
    ("GA", "georgia"),
    ("HI", "hawaii"),
    ("ID", "idaho"),
    ("IL", "illinois"),
    ("IN", "indiana"),
    ("IA", "iowa"),
    ("KS", "kansas"),
    ("KY", "kentucky"),
    ("LA", "louisiana"),
    ("ME", "maine"),
    ("MD", "maryland"),
    ("MA", "massachusetts"),
    ("MI", "michigan"),
    ("MN", "minnesota"),
    ("MS", "mississippi"),
    ("MO", "missouri"),
    ("MT", "montana"),
    ("NE", "nebraska"),
    ("NV", "nevada"),
    ("NH", "new hampshire"),
    ("NJ", "new jersey"),
    ("NM", "new mexico"),
    ("NY", "new york"),
    ("NC", "north carolina"),
    ("ND", "north dakota"),
    ("OH", "ohio"),
    ("OK", "oklahoma"),
    ("OR", "oregon"),
    ("PA", "pennsylvania"),
    ("RI", "rhode island"),
    ("SC", "south carolina"),
    ("SD", "south dakota"),
    ("TN", "tennessee"),
    ("TX", "texas"),
    ("UT", "utah"),
    ("VT", "vermont"),
    ("VA", "virginia"),
    ("WA", "washington"),
    ("WV", "west virginia"),
    ("WI", "wisconsin"),
    ("WY", "wyoming"),
    ("DC", "district of columbia"),
];

// ============================================================================
// Public DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpaCloseBinderResult {
    pub file_name: String,
    pub zip_base64: String,
    pub size_bytes: usize,
    pub sha256: String,
    pub included_files: Vec<String>,
    pub generated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesTaxJurisdiction {
    pub id: String,
    pub state_code: String,
    pub county: String,
    pub city: String,
    pub jurisdiction_name: String,
    pub state_rate_bps: i64,
    pub county_rate_bps: i64,
    pub city_rate_bps: i64,
    pub special_rate_bps: i64,
    pub combined_rate_bps: i64,
    pub filing_frequency: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertSalesTaxJurisdictionInput {
    pub id: Option<String>,
    pub state_code: String,
    pub county: Option<String>,
    pub city: Option<String>,
    pub jurisdiction_name: String,
    pub state_rate_bps: i64,
    pub county_rate_bps: i64,
    pub city_rate_bps: i64,
    pub special_rate_bps: i64,
    pub filing_frequency: Option<String>,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesTaxNexusStateRow {
    pub state_code: String,
    pub state_name: String,
    pub sales_threshold_cents: i64,
    pub txn_threshold: i64,
    pub period_rule: String,
    pub registered: bool,
    pub registration_id: String,
    pub sales_cents: i64,
    pub txn_count: i64,
    pub pct_sales_threshold: f64,
    pub pct_txn_threshold: f64,
    pub status: String, // "REGISTERED" | "EXCEEDED" | "APPROACHING" | "BELOW"
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesTaxNexusReport {
    pub start_date: String,
    pub end_date: String,
    pub total_sales_cents: i64,
    pub total_txn_count: i64,
    pub unmapped_sales_cents: i64,
    pub unmapped_txn_count: i64,
    pub exceeded_count: usize,
    pub approaching_count: usize,
    pub registered_count: usize,
    pub states: Vec<SalesTaxNexusStateRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertSalesTaxNexusStateInput {
    pub state_code: String,
    pub state_name: String,
    pub sales_threshold_cents: i64,
    pub txn_threshold: i64,
    pub period_rule: Option<String>,
    pub registered: bool,
    pub registration_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesTaxFilingWorksheetRow {
    pub state_code: String,
    pub jurisdiction_id: Option<String>,
    pub jurisdiction_name: String,
    pub filing_frequency: String,
    pub combined_rate_bps: i64,
    pub invoice_count: i64,
    pub gross_sales_cents: i64,
    pub taxable_sales_cents: i64,
    pub exempt_sales_cents: i64,
    pub tax_collected_cents: i64,
    pub estimated_tax_due_cents: i64,
    pub variance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesTaxFilingWorksheet {
    pub start_date: String,
    pub end_date: String,
    pub total_gross_sales_cents: i64,
    pub total_taxable_sales_cents: i64,
    pub total_exempt_sales_cents: i64,
    pub total_tax_collected_cents: i64,
    pub total_estimated_tax_due_cents: i64,
    pub total_variance_cents: i64,
    pub rows: Vec<SalesTaxFilingWorksheetRow>,
}

// ============================================================================
// Internal Helpers
// ============================================================================

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

fn cents_to_dollars_str(cents: i64) -> String {
    format!("{:.2}", (cents as f64) / 100.0)
}

fn round_pct_2dp(numerator: i64, denominator: i64) -> f64 {
    if denominator <= 0 {
        return 0.0;
    }
    ((numerator as f64 / denominator as f64) * 10_000.0).round() / 100.0
}

fn normalize_tax_form(tax_form: &str) -> LedgerResult<&'static str> {
    let upper = tax_form.trim().to_uppercase().replace([' ', '-'], "_");
    match upper.as_str() {
        "SCHEDULE_C" | "SCHED_C" | "SCHEDC" | "1040_C" => Ok("SCHEDULE_C"),
        "FORM_1120" | "1120" | "FORM_1120S" | "1120S" => Ok("FORM_1120"),
        "FORM_1065" | "1065" => Ok("FORM_1065"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported tax form '{}' (expected SCHEDULE_C, FORM_1120, or FORM_1065)",
            other
        ))),
    }
}

fn parse_account_subtype(raw: &str) -> Option<AccountSubtype> {
    let norm = raw.trim().to_uppercase().replace(['_', ' ', '-'], "");
    match norm.as_str() {
        "INCOME" | "REVENUE" => Some(AccountSubtype::Income),
        "OTHERINCOME" => Some(AccountSubtype::OtherIncome),
        "COSTOFGOODSSOLD" | "COGS" => Some(AccountSubtype::CostOfGoodsSold),
        "EXPENSE" | "EXPENSES" => Some(AccountSubtype::Expense),
        "OTHEREXPENSE" => Some(AccountSubtype::OtherExpense),
        "BANK" => Some(AccountSubtype::Bank),
        "ACCOUNTSRECEIVABLE" => Some(AccountSubtype::AccountsReceivable),
        "OTHERCURRENTASSET" => Some(AccountSubtype::OtherCurrentAsset),
        "INVENTORY" => Some(AccountSubtype::Inventory),
        "FIXEDASSET" => Some(AccountSubtype::FixedAsset),
        "OTHERASSET" => Some(AccountSubtype::OtherAsset),
        "ACCOUNTSPAYABLE" => Some(AccountSubtype::AccountsPayable),
        "CREDITCARD" => Some(AccountSubtype::CreditCard),
        "OTHERCURRENTLIABILITY" => Some(AccountSubtype::OtherCurrentLiability),
        "LONGTERMLIABILITY" => Some(AccountSubtype::LongTermLiability),
        "OWNERSEQUITY" => Some(AccountSubtype::OwnersEquity),
        "RETAINEDEARNINGS" => Some(AccountSubtype::RetainedEarnings),
        "OPENINGBALANCEEQUITY" => Some(AccountSubtype::OpeningBalanceEquity),
        _ => None,
    }
}

/// Maps an account's name, subtype, and normalized tax form to an entity-appropriate
/// TurboTax/ProConnect `.TXF` v042 N-code strictly within:
/// - Schedule C: N293–N310
/// - Form 1120:  N620–N645
/// - Form 1065:  N580–N610
fn fallback_txf_code_for_form(
    account_name: &str,
    account_type: &str,
    subtype: Option<AccountSubtype>,
    tax_form: &str,
) -> Option<(i32, &'static str, bool)> {
    let is_income = matches!(
        subtype,
        Some(AccountSubtype::Income | AccountSubtype::OtherIncome)
    ) || (subtype.is_none() && account_type.eq_ignore_ascii_case("REVENUE"));

    let is_other_income = matches!(subtype, Some(AccountSubtype::OtherIncome));

    let is_cogs = matches!(subtype, Some(AccountSubtype::CostOfGoodsSold))
        || account_name.to_lowercase().contains("cost of goods")
        || account_name.to_lowercase().contains("cogs");

    let is_expense = is_cogs
        || matches!(
            subtype,
            Some(AccountSubtype::Expense | AccountSubtype::OtherExpense)
        )
        || (subtype.is_none() && account_type.eq_ignore_ascii_case("EXPENSE"));

    if !is_income && !is_expense {
        return None;
    }

    let lower = account_name.to_lowercase();

    match tax_form {
        "SCHEDULE_C" => {
            if is_income {
                if is_other_income {
                    Some((295, "Schedule C - Other income", true))
                } else if lower.contains("return") || lower.contains("allowance") || lower.contains("discount") {
                    Some((294, "Schedule C - Returns and allowances", true))
                } else {
                    Some((293, "Schedule C - Gross receipts or sales", true))
                }
            } else if is_cogs {
                Some((296, "Schedule C - Cost of goods sold", false))
            } else if lower.contains("advert") || lower.contains("market") {
                Some((300, "Schedule C - Advertising", false))
            } else if lower.contains("car")
                || lower.contains("auto")
                || lower.contains("truck")
                || lower.contains("mileage")
            {
                Some((301, "Schedule C - Car and truck expenses", false))
            } else if lower.contains("commission") {
                Some((302, "Schedule C - Commissions and fees", false))
            } else if lower.contains("contract") || lower.contains("subcontract") {
                Some((303, "Schedule C - Contract labor", false))
            } else if lower.contains("deplet") {
                Some((304, "Schedule C - Depletion", false))
            } else if lower.contains("deprec") {
                Some((305, "Schedule C - Depreciation", false))
            } else if lower.contains("insur") {
                Some((306, "Schedule C - Insurance (other than health)", false))
            } else if lower.contains("interest") {
                Some((308, "Schedule C - Interest", false))
            } else if lower.contains("legal")
                || lower.contains("account")
                || lower.contains("cpa")
                || lower.contains("professional")
            {
                Some((309, "Schedule C - Legal and professional services", false))
            } else {
                Some((310, "Schedule C - Office and operating expenses", false))
            }
        }
        "FORM_1120" => {
            if is_income {
                if is_other_income {
                    Some((621, "Form 1120 - Other income", true))
                } else {
                    Some((620, "Form 1120 - Gross receipts or sales", true))
                }
            } else if is_cogs {
                Some((625, "Form 1120 - Cost of goods sold", false))
            } else if lower.contains("officer") {
                Some((627, "Form 1120 - Compensation of officers", false))
            } else if lower.contains("payroll") || lower.contains("wage") || lower.contains("salar") {
                Some((628, "Form 1120 - Salaries and wages", false))
            } else if lower.contains("repair") || lower.contains("maint") {
                Some((629, "Form 1120 - Repairs and maintenance", false))
            } else if lower.contains("bad debt") {
                Some((630, "Form 1120 - Bad debts", false))
            } else if lower.contains("rent") || lower.contains("lease") {
                Some((631, "Form 1120 - Rents", false))
            } else if lower.contains("tax") || lower.contains("licen") {
                Some((632, "Form 1120 - Taxes and licenses", false))
            } else if lower.contains("interest") {
                Some((633, "Form 1120 - Interest", false))
            } else if lower.contains("charit") || lower.contains("donat") {
                Some((634, "Form 1120 - Charitable contributions", false))
            } else if lower.contains("deprec") {
                Some((635, "Form 1120 - Depreciation", false))
            } else if lower.contains("advert") || lower.contains("market") {
                Some((638, "Form 1120 - Advertising", false))
            } else if lower.contains("benefit") || lower.contains("pension") || lower.contains("401k") {
                Some((640, "Form 1120 - Employee benefit programs", false))
            } else {
                Some((645, "Form 1120 - Other deductions", false))
            }
        }
        "FORM_1065" => {
            if is_income {
                if is_other_income {
                    Some((581, "Form 1065 - Other income", true))
                } else {
                    Some((580, "Form 1065 - Gross receipts or sales", true))
                }
            } else if is_cogs {
                Some((585, "Form 1065 - Cost of goods sold", false))
            } else if lower.contains("payroll") || lower.contains("wage") || lower.contains("salar") {
                Some((587, "Form 1065 - Salaries and wages", false))
            } else if lower.contains("guaranteed") {
                Some((588, "Form 1065 - Guaranteed payments to partners", false))
            } else if lower.contains("repair") || lower.contains("maint") {
                Some((589, "Form 1065 - Repairs and maintenance", false))
            } else if lower.contains("bad debt") {
                Some((590, "Form 1065 - Bad debts", false))
            } else if lower.contains("rent") || lower.contains("lease") {
                Some((591, "Form 1065 - Rent", false))
            } else if lower.contains("tax") || lower.contains("licen") {
                Some((592, "Form 1065 - Taxes and licenses", false))
            } else if lower.contains("interest") {
                Some((593, "Form 1065 - Interest", false))
            } else if lower.contains("deprec") {
                Some((595, "Form 1065 - Depreciation", false))
            } else if lower.contains("advert") || lower.contains("market") {
                Some((598, "Form 1065 - Advertising", false))
            } else if lower.contains("retirement") || lower.contains("benefit") || lower.contains("pension") {
                Some((600, "Form 1065 - Retirement plans and benefits", false))
            } else {
                Some((610, "Form 1065 - Other deductions", false))
            }
        }
        _ => None,
    }
}

fn shift_date_minus_one_year(iso: &str) -> String {
    let Ok(d) = NaiveDate::parse_from_str(iso.trim(), "%Y-%m-%d") else {
        return iso.to_string();
    };
    let target_year = d.year() - 1;
    let shifted = NaiveDate::from_ymd_opt(target_year, d.month(), d.day())
        .or_else(|| NaiveDate::from_ymd_opt(target_year, d.month(), d.day().saturating_sub(1)))
        .unwrap_or(d);
    shifted.format("%Y-%m-%d").to_string()
}

fn is_valid_state_code(code: &str) -> bool {
    US_STATE_CODES.iter().any(|(c, _)| *c == code)
}

fn parse_us_state_code(address: &str) -> Option<String> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Exact 2-letter state code
    if trimmed.len() == 2 {
        let upper = trimmed.to_ascii_uppercase();
        if is_valid_state_code(&upper) {
            return Some(upper);
        }
    }

    // Scan comma/newline-separated segments from right to left (most specific for US addresses)
    let segments: Vec<&str> = trimmed
        .split([',', '\n', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    for seg in segments.iter().rev() {
        let tokens: Vec<&str> = seg
            .split_whitespace()
            .map(|t| t.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-'))
            .filter(|t| !t.is_empty())
            .collect();

        // Look for "CA 94105" or "CA 94105-1234" or standalone "CA"
        for (i, tok) in tokens.iter().enumerate() {
            if tok.len() == 2 && tok.chars().all(|c| c.is_ascii_alphabetic()) {
                let upper = tok.to_ascii_uppercase();
                if is_valid_state_code(&upper) {
                    let followed_by_zip = tokens
                        .get(i + 1)
                        .map(|next| {
                            let prefix: String =
                                next.chars().take_while(|c| c.is_ascii_digit()).collect();
                            prefix.len() == 5
                        })
                        .unwrap_or(false);
                    let is_segment_exact = tokens.len() == 1;
                    let is_trailing_in_comma_seg = segments.len() >= 2 && i + 1 == tokens.len();
                    if followed_by_zip || is_segment_exact || is_trailing_in_comma_seg {
                        return Some(upper);
                    }
                }
            }
        }

        // Check full state name match within the segment (e.g., "California 94105")
        let lower_seg = seg.to_lowercase();
        for (code, full_name) in US_STATE_CODES {
            if lower_seg == *full_name
                || lower_seg.starts_with(&format!("{} ", full_name))
                || lower_seg.ends_with(&format!(" {}", full_name))
            {
                return Some((*code).to_string());
            }
        }
    }

    // Fallback: any 2-letter US state code directly followed by a 5-digit ZIP anywhere
    let all_tokens: Vec<&str> = trimmed
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|t| t.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-'))
        .filter(|t| !t.is_empty())
        .collect();
    for pair in all_tokens.windows(2) {
        let tok = pair[0];
        let next = pair[1];
        if tok.len() == 2 && tok.chars().all(|c| c.is_ascii_alphabetic()) {
            let prefix: String = next.chars().take_while(|c| c.is_ascii_digit()).collect();
            if prefix.len() == 5 {
                let upper = tok.to_ascii_uppercase();
                if is_valid_state_code(&upper) {
                    return Some(upper);
                }
            }
        }
    }

    None
}

fn normalize_filing_frequency(freq: Option<&str>) -> LedgerResult<String> {
    let raw = freq.unwrap_or("QUARTERLY").trim().to_uppercase();
    match raw.as_str() {
        "MONTHLY" | "QUARTERLY" | "ANNUAL" | "ANNUALLY" => {
            if raw == "ANNUALLY" {
                Ok("ANNUAL".to_string())
            } else {
                Ok(raw)
            }
        }
        other => Err(LedgerError::Validation(format!(
            "Unsupported filing_frequency '{}' (expected MONTHLY, QUARTERLY, or ANNUAL)",
            other
        ))),
    }
}

fn compute_nexus_status(
    registered: bool,
    sales_cents: i64,
    sales_threshold_cents: i64,
    txn_count: i64,
    txn_threshold: i64,
) -> (&'static str, f64, f64) {
    let pct_sales = round_pct_2dp(sales_cents, sales_threshold_cents);
    let pct_txn = round_pct_2dp(txn_count, txn_threshold);

    let status = if registered {
        "REGISTERED"
    } else if (sales_threshold_cents > 0 && sales_cents >= sales_threshold_cents)
        || (txn_threshold > 0 && txn_count >= txn_threshold)
    {
        "EXCEEDED"
    } else if pct_sales >= 75.0 || (txn_threshold > 0 && pct_txn >= 75.0) {
        "APPROACHING"
    } else {
        "BELOW"
    };

    (status, pct_sales, pct_txn)
}

fn status_sort_rank(status: &str) -> u8 {
    match status {
        "EXCEEDED" => 0,
        "APPROACHING" => 1,
        "REGISTERED" => 2,
        _ => 3,
    }
}

// ============================================================================
// LedgerStorage Implementation
// ============================================================================

impl LedgerStorage {
    pub(crate) fn ensure_tax_nexus_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS sales_tax_jurisdictions (
                    id TEXT PRIMARY KEY,
                    state_code TEXT NOT NULL,
                    county TEXT NOT NULL DEFAULT '',
                    city TEXT NOT NULL DEFAULT '',
                    jurisdiction_name TEXT NOT NULL,
                    state_rate_bps INTEGER NOT NULL DEFAULT 0,
                    county_rate_bps INTEGER NOT NULL DEFAULT 0,
                    city_rate_bps INTEGER NOT NULL DEFAULT 0,
                    special_rate_bps INTEGER NOT NULL DEFAULT 0,
                    combined_rate_bps INTEGER NOT NULL DEFAULT 0,
                    filing_frequency TEXT NOT NULL DEFAULT 'QUARTERLY',
                    active INTEGER NOT NULL DEFAULT 1,
                    created_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_sales_tax_jurisdictions_state
                    ON sales_tax_jurisdictions(state_code);
                CREATE TABLE IF NOT EXISTS sales_tax_nexus_states (
                    state_code TEXT PRIMARY KEY,
                    state_name TEXT NOT NULL,
                    sales_threshold_cents INTEGER NOT NULL,
                    txn_threshold INTEGER NOT NULL DEFAULT 0,
                    period_rule TEXT NOT NULL DEFAULT 'CURRENT_OR_PRIOR_YEAR',
                    registered INTEGER NOT NULL DEFAULT 0,
                    registration_id TEXT NOT NULL DEFAULT '',
                    updated_at TEXT NOT NULL
                );",
            )
            .map_err(db_err)?;

        let now = Utc::now().to_rfc3339();
        for &(code, name, sales_thresh, txn_thresh, rule) in SEED_NEXUS_STATES {
            self.sqlite
                .execute(
                    "INSERT OR IGNORE INTO sales_tax_nexus_states (
                        state_code, state_name, sales_threshold_cents, txn_threshold,
                        period_rule, registered, registration_id, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, 0, '', ?6)",
                    params![code, name, sales_thresh, txn_thresh, rule, now],
                )
                .map_err(db_err)?;
        }

        Ok(())
    }

    // ------------------------------------------------------------------------
    // 1. Enhanced .TXF Export by Entity Tax Form
    // ------------------------------------------------------------------------

    /// Exports posted period activity into Intuit Tax Exchange Format (`.TXF` v042)
    /// tailored to `SCHEDULE_C` (N293–N310), `FORM_1120` (N620–N645), or `FORM_1065` (N580–N610).
    /// Honors `account_tax_mappings` when present for the requested form, falling back cleanly
    /// to account-type/name heuristics otherwise.
    pub fn export_tax_txf_by_form(
        &self,
        start_date: &str,
        end_date: &str,
        tax_form: &str,
    ) -> LedgerResult<String> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;
        if start_date.trim() > end_date.trim() {
            return Err(LedgerError::Validation(
                "start_date cannot be after end_date".to_string(),
            ));
        }

        let canonical_form = normalize_tax_form(tax_form)?;

        // Load saved account_tax_mappings if the table exists
        let mut mappings: HashMap<String, (i32, String)> = HashMap::new();
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT account_id, tax_form, tax_line_label, txf_code
             FROM account_tax_mappings",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i32>(3)?,
                ))
            }) {
                for (aid, row_form, label, txf_code) in rows.flatten() {
                    if txf_code <= 0 {
                        continue;
                    }
                    let form_matches = row_form.trim().is_empty()
                        || normalize_tax_form(&row_form).ok() == Some(canonical_form);
                    if form_matches {
                        mappings.insert(aid, (txf_code, label));
                    }
                }
            }
        }

        // Aggregate posted journal activity in date range by account
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT a.id, a.name, a.account_type, a.account_subtype,
                        COALESCE(SUM(jl.debit_cents), 0),
                        COALESCE(SUM(jl.credit_cents), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED'
                   AND je.entry_date >= ?1
                   AND je.entry_date <= ?2
                 GROUP BY a.id, a.name, a.account_type, a.account_subtype",
            )
            .map_err(db_err)?;

        let rows_iter = stmt
            .query_map(params![start_date.trim(), end_date.trim()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(db_err)?;

        let mut grouped: BTreeMap<i32, (String, i64)> = BTreeMap::new();

        for item in rows_iter {
            let (aid, acct_name, acct_type, acct_subtype_raw, dr, cr) = item.map_err(db_err)?;
            let subtype = parse_account_subtype(&acct_subtype_raw);
            let is_income = matches!(
                subtype,
                Some(AccountSubtype::Income | AccountSubtype::OtherIncome)
            ) || (subtype.is_none() && acct_type.eq_ignore_ascii_case("REVENUE"));
            let is_expense = matches!(
                subtype,
                Some(
                    AccountSubtype::CostOfGoodsSold
                        | AccountSubtype::Expense
                        | AccountSubtype::OtherExpense
                )
            ) || (subtype.is_none() && acct_type.eq_ignore_ascii_case("EXPENSE"));

            if !is_income && !is_expense {
                continue;
            }

            let signed_cents = if is_income { cr - dr } else { dr - cr };
            if signed_cents == 0 {
                continue;
            }

            let (txf_code, label) = if let Some((mapped_code, mapped_label)) = mappings.get(&aid) {
                let lbl = if mapped_label.trim().is_empty() {
                    fallback_txf_code_for_form(&acct_name, &acct_type, subtype, canonical_form)
                        .map(|(_, l, _)| l.to_string())
                        .unwrap_or_else(|| acct_name.clone())
                } else {
                    mapped_label.trim().to_string()
                };
                (*mapped_code, lbl)
            } else if let Some((code, lbl, _)) =
                fallback_txf_code_for_form(&acct_name, &acct_type, subtype, canonical_form)
            {
                (code, lbl.to_string())
            } else {
                continue;
            };

            let entry = grouped.entry(txf_code).or_insert_with(|| (label, 0));
            entry.1 += signed_cents;
        }

        let today_qb = iso_to_qb_date(&Utc::now().format("%Y-%m-%d").to_string());
        let mut out = format!("V042\r\n{}\r\nD{}\r\n^\r\n", TXF_HEADER_APP, today_qb);

        for (txf_code, (label, total_cents)) in grouped {
            if total_cents == 0 {
                continue;
            }
            out.push_str(&format!(
                "TD\r\nN{}\r\nC1\r\nL1\r\n${}\r\nX{}\r\n^\r\n",
                txf_code,
                cents_to_dollars_str(total_cents),
                label
            ));
        }

        Ok(out)
    }

    // ------------------------------------------------------------------------
    // 2. One-Click CPA Close Binder (ZIP containing multi-sheet XLSX + CSVs + manifest.json)
    // ------------------------------------------------------------------------

    pub fn export_cpa_close_binder_zip(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<CpaCloseBinderResult> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;
        let start = start_date.trim();
        let end = end_date.trim();
        if start > end {
            return Err(LedgerError::Validation(
                "start_date cannot be after end_date".to_string(),
            ));
        }

        let prior_start = shift_date_minus_one_year(start);
        let prior_end = shift_date_minus_one_year(end);
        let generated_at = Utc::now().to_rfc3339();
        let company = self.get_company_metadata()?;

        let tb = self.get_trial_balance(end, ReportEngine::Sqlite)?;
        let comp_pnl = self.get_comparative_financial_report(
            "PNL",
            start,
            end,
            &prior_start,
            &prior_end,
        )?;
        let comp_bs = self.get_comparative_financial_report(
            "BALANCE_SHEET",
            start,
            end,
            &prior_start,
            &prior_end,
        )?;
        let gl = self.get_general_ledger_report(start, end, ReportEngine::Sqlite)?;
        let ar = self.get_ar_aging_report(end, ReportEngine::Sqlite)?;
        let ap = self.get_ap_aging_report(end, ReportEngine::Sqlite)?;
        let recons = self.list_reconciliations(None)?;
        let audit_logs = self.list_audit_logs(1000)?;

        // Query fixed_assets directly with &self.sqlite so this method stays `&self`
        struct FixedAssetRow {
            asset_number: String,
            name: String,
            category: String,
            purchase_date: String,
            purchase_cost_cents: i64,
            salvage_value_cents: i64,
            useful_life_months: i64,
            depreciation_method: String,
            accumulated_depreciation_cents: i64,
            last_depreciation_date: String,
        }
        let mut fixed_assets: Vec<FixedAssetRow> = Vec::new();
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT asset_number, name, category, purchase_date, purchase_cost_cents,
                    salvage_value_cents, useful_life_months, depreciation_method,
                    accumulated_depreciation_cents, COALESCE(last_depreciation_date, '')
             FROM fixed_assets
             ORDER BY asset_number ASC",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(FixedAssetRow {
                    asset_number: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    purchase_date: r.get(3)?,
                    purchase_cost_cents: r.get(4)?,
                    salvage_value_cents: r.get(5)?,
                    useful_life_months: r.get(6)?,
                    depreciation_method: r.get(7)?,
                    accumulated_depreciation_cents: r.get(8)?,
                    last_depreciation_date: r.get(9)?,
                })
            }) {
                for row in rows.flatten() {
                    fixed_assets.push(row);
                }
            }
        }

        // ---- Build XLSX Sheets ----
        let mut tb_sheet: Vec<Vec<String>> = vec![vec![
            "Account Code".into(),
            "Account Name".into(),
            "Type".into(),
            "Subtype".into(),
            "Debit Balance".into(),
            "Credit Balance".into(),
        ]];
        let mut tb_csv = String::from("AccountCode,AccountName,Type,Subtype,Debit,Credit\n");
        for r in &tb.rows {
            let t = format!("{:?}", r.account_type);
            let sub = format!("{:?}", r.account_subtype);
            let dr = cents_to_dollars_str(r.debit_balance_cents);
            let cr = cents_to_dollars_str(r.credit_balance_cents);
            tb_sheet.push(vec![
                r.account_code.clone(),
                r.account_name.clone(),
                t.clone(),
                sub.clone(),
                dr.clone(),
                cr.clone(),
            ]);
            tb_csv.push_str(&format!(
                "{},{},{},{},{},{}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                escape_csv(&t),
                escape_csv(&sub),
                dr,
                cr
            ));
        }
        tb_sheet.push(vec![
            String::new(),
            "TOTAL".into(),
            String::new(),
            if tb.is_balanced { "BALANCED" } else { "OUT_OF_BALANCE" }.into(),
            cents_to_dollars_str(tb.total_debit_cents),
            cents_to_dollars_str(tb.total_credit_cents),
        ]);

        let mut comp_pnl_sheet: Vec<Vec<String>> = vec![vec![
            "Section".into(),
            "Account Code".into(),
            "Account Name".into(),
            comp_pnl.current_label.clone(),
            comp_pnl.prior_label.clone(),
            "Change".into(),
            "Change %".into(),
            "% of Income".into(),
        ]];
        for r in &comp_pnl.rows {
            comp_pnl_sheet.push(vec![
                r.section.clone(),
                r.account_code.clone(),
                r.account_name.clone(),
                cents_to_dollars_str(r.current_cents),
                cents_to_dollars_str(r.prior_cents),
                cents_to_dollars_str(r.change_cents),
                r.change_pct.map(|v| format!("{:.2}", v)).unwrap_or_default(),
                r.pct_of_income
                    .map(|v| format!("{:.2}", v))
                    .unwrap_or_default(),
            ]);
        }
        comp_pnl_sheet.push(vec![
            "NET_INCOME".into(),
            String::new(),
            "Net Income".into(),
            cents_to_dollars_str(comp_pnl.current_total_cents),
            cents_to_dollars_str(comp_pnl.prior_total_cents),
            cents_to_dollars_str(comp_pnl.current_total_cents - comp_pnl.prior_total_cents),
            String::new(),
            String::new(),
        ]);

        let mut comp_bs_sheet: Vec<Vec<String>> = vec![vec![
            "Section".into(),
            "Account Code".into(),
            "Account Name".into(),
            comp_bs.current_label.clone(),
            comp_bs.prior_label.clone(),
            "Change".into(),
            "Change %".into(),
        ]];
        for r in &comp_bs.rows {
            comp_bs_sheet.push(vec![
                r.section.clone(),
                r.account_code.clone(),
                r.account_name.clone(),
                cents_to_dollars_str(r.current_cents),
                cents_to_dollars_str(r.prior_cents),
                cents_to_dollars_str(r.change_cents),
                r.change_pct.map(|v| format!("{:.2}", v)).unwrap_or_default(),
            ]);
        }
        comp_bs_sheet.push(vec![
            "TOTAL".into(),
            String::new(),
            "Total Assets".into(),
            cents_to_dollars_str(comp_bs.current_total_cents),
            cents_to_dollars_str(comp_bs.prior_total_cents),
            cents_to_dollars_str(comp_bs.current_total_cents - comp_bs.prior_total_cents),
            String::new(),
        ]);

        let mut gl_sheet: Vec<Vec<String>> = vec![vec![
            "Account Code".into(),
            "Account Name".into(),
            "Date".into(),
            "Entry #".into(),
            "Split Account".into(),
            "Memo".into(),
            "Line Description".into(),
            "Debit".into(),
            "Credit".into(),
            "Running Balance".into(),
        ]];
        let mut gl_csv = String::from(
            "AccountCode,AccountName,Date,EntryNumber,SplitAccount,Memo,LineDescription,Debit,Credit,RunningBalance\n",
        );
        for sec in &gl.sections {
            for row in &sec.lines {
                let dr = cents_to_dollars_str(row.debit_cents);
                let cr = cents_to_dollars_str(row.credit_cents);
                let bal = cents_to_dollars_str(row.running_balance_cents);
                gl_sheet.push(vec![
                    sec.account_code.clone(),
                    sec.account_name.clone(),
                    row.entry_date.clone(),
                    row.entry_number.clone(),
                    row.split_account_summary.clone(),
                    row.memo.clone(),
                    row.line_description.clone(),
                    dr.clone(),
                    cr.clone(),
                    bal.clone(),
                ]);
                gl_csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{}\n",
                    escape_csv(&sec.account_code),
                    escape_csv(&sec.account_name),
                    escape_csv(&row.entry_date),
                    escape_csv(&row.entry_number),
                    escape_csv(&row.split_account_summary),
                    escape_csv(&row.memo),
                    escape_csv(&row.line_description),
                    dr,
                    cr,
                    bal
                ));
            }
        }

        let mut ar_sheet: Vec<Vec<String>> = vec![vec![
            "Customer".into(),
            "Invoice #".into(),
            "Invoice Date".into(),
            "Due Date".into(),
            "Days Past Due".into(),
            "Bucket".into(),
            "Total".into(),
            "Balance Due".into(),
        ]];
        let mut ar_csv = String::from(
            "Customer,InvoiceNumber,InvoiceDate,DueDate,DaysPastDue,Bucket,Total,BalanceDue\n",
        );
        for r in &ar.invoice_rows {
            let tot = cents_to_dollars_str(r.total_cents);
            let due = cents_to_dollars_str(r.balance_due_cents);
            ar_sheet.push(vec![
                r.customer_name.clone(),
                r.invoice_number.clone(),
                r.invoice_date.clone(),
                r.due_date.clone(),
                r.days_past_due.to_string(),
                r.bucket.clone(),
                tot.clone(),
                due.clone(),
            ]);
            ar_csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                escape_csv(&r.customer_name),
                escape_csv(&r.invoice_number),
                escape_csv(&r.invoice_date),
                escape_csv(&r.due_date),
                r.days_past_due,
                escape_csv(&r.bucket),
                tot,
                due
            ));
        }

        let mut ap_sheet: Vec<Vec<String>> = vec![vec![
            "Vendor".into(),
            "Bill #".into(),
            "Ref No".into(),
            "Bill Date".into(),
            "Due Date".into(),
            "Days Past Due".into(),
            "Bucket".into(),
            "Total".into(),
            "Balance Due".into(),
        ]];
        let mut ap_csv = String::from(
            "Vendor,BillNumber,RefNo,BillDate,DueDate,DaysPastDue,Bucket,Total,BalanceDue\n",
        );
        for r in &ap.bill_rows {
            let tot = cents_to_dollars_str(r.total_cents);
            let due = cents_to_dollars_str(r.balance_due_cents);
            ap_sheet.push(vec![
                r.vendor_name.clone(),
                r.bill_number.clone(),
                r.ref_no.clone(),
                r.bill_date.clone(),
                r.due_date.clone(),
                r.days_past_due.to_string(),
                r.bucket.clone(),
                tot.clone(),
                due.clone(),
            ]);
            ap_csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}\n",
                escape_csv(&r.vendor_name),
                escape_csv(&r.bill_number),
                escape_csv(&r.ref_no),
                escape_csv(&r.bill_date),
                escape_csv(&r.due_date),
                r.days_past_due,
                escape_csv(&r.bucket),
                tot,
                due
            ));
        }

        let mut recon_sheet: Vec<Vec<String>> = vec![vec![
            "Account Code".into(),
            "Account Name".into(),
            "Statement Date".into(),
            "Beginning Balance".into(),
            "Ending Balance".into(),
            "Cleared Inflows".into(),
            "Cleared Outflows".into(),
            "Service Charge".into(),
            "Interest Earned".into(),
            "Reconciled At".into(),
        ]];
        for r in &recons {
            recon_sheet.push(vec![
                r.account_code.clone(),
                r.account_name.clone(),
                r.statement_date.clone(),
                cents_to_dollars_str(r.beginning_balance_cents),
                cents_to_dollars_str(r.ending_balance_cents),
                cents_to_dollars_str(r.cleared_inflows_cents),
                cents_to_dollars_str(r.cleared_outflows_cents),
                cents_to_dollars_str(r.service_charge_cents),
                cents_to_dollars_str(r.interest_earned_cents),
                r.reconciled_at.clone(),
            ]);
        }

        let mut fa_sheet: Vec<Vec<String>> = vec![vec![
            "Asset #".into(),
            "Name".into(),
            "Category".into(),
            "Purchase Date".into(),
            "Purchase Cost".into(),
            "Salvage Value".into(),
            "Useful Life (Months)".into(),
            "Method".into(),
            "Accumulated Depr".into(),
            "Net Book Value".into(),
            "Last Depr Date".into(),
        ]];
        let mut fa_csv = String::from(
            "AssetNumber,Name,Category,PurchaseDate,PurchaseCost,SalvageValue,UsefulLifeMonths,Method,AccumulatedDepreciation,NetBookValue,LastDepreciationDate\n",
        );
        for fa in &fixed_assets {
            let nbv = fa.purchase_cost_cents - fa.accumulated_depreciation_cents;
            let cost = cents_to_dollars_str(fa.purchase_cost_cents);
            let salvage = cents_to_dollars_str(fa.salvage_value_cents);
            let accum = cents_to_dollars_str(fa.accumulated_depreciation_cents);
            let nbv_s = cents_to_dollars_str(nbv);
            fa_sheet.push(vec![
                fa.asset_number.clone(),
                fa.name.clone(),
                fa.category.clone(),
                fa.purchase_date.clone(),
                cost.clone(),
                salvage.clone(),
                fa.useful_life_months.to_string(),
                fa.depreciation_method.clone(),
                accum.clone(),
                nbv_s.clone(),
                fa.last_depreciation_date.clone(),
            ]);
            fa_csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{}\n",
                escape_csv(&fa.asset_number),
                escape_csv(&fa.name),
                escape_csv(&fa.category),
                escape_csv(&fa.purchase_date),
                cost,
                salvage,
                fa.useful_life_months,
                escape_csv(&fa.depreciation_method),
                accum,
                nbv_s,
                escape_csv(&fa.last_depreciation_date)
            ));
        }

        let mut audit_sheet: Vec<Vec<String>> = vec![vec![
            "Timestamp".into(),
            "Event Type".into(),
            "Entity Type".into(),
            "Entity ID".into(),
            "Summary".into(),
        ]];
        let mut audit_csv = String::from("Timestamp,EventType,EntityType,EntityId,Summary\n");
        for l in &audit_logs {
            audit_sheet.push(vec![
                l.created_at.clone(),
                l.event_type.clone(),
                l.entity_type.clone(),
                l.entity_id.clone(),
                l.summary.clone(),
            ]);
            audit_csv.push_str(&format!(
                "{},{},{},{},{}\n",
                escape_csv(&l.created_at),
                escape_csv(&l.event_type),
                escape_csv(&l.entity_type),
                escape_csv(&l.entity_id),
                escape_csv(&l.summary)
            ));
        }

        let xlsx_name = format!("CPA_Close_Binder_{}_{}.xlsx", start, end);
        let xlsx_bytes = crate::qb_xlsx_zip::build_xlsx_workbook(&[
            ("Trial_Balance", tb_sheet),
            ("Comparative_PnL", comp_pnl_sheet),
            ("Comparative_Balance_Sheet", comp_bs_sheet),
            ("General_Ledger", gl_sheet),
            ("AR_Aging", ar_sheet),
            ("AP_Aging", ap_sheet),
            ("Reconciliations", recon_sheet),
            ("Fixed_Assets", fa_sheet),
            ("Audit_Trail", audit_sheet),
        ]);

        let file_entries: Vec<(&str, &[u8])> = vec![
            (xlsx_name.as_str(), xlsx_bytes.as_slice()),
            ("trial_balance.csv", tb_csv.as_bytes()),
            ("general_ledger.csv", gl_csv.as_bytes()),
            ("ar_aging.csv", ar_csv.as_bytes()),
            ("ap_aging.csv", ap_csv.as_bytes()),
            ("fixed_assets.csv", fa_csv.as_bytes()),
            ("audit_trail.csv", audit_csv.as_bytes()),
        ];

        let manifest_files: Vec<serde_json::Value> = file_entries
            .iter()
            .map(|(name, bytes)| {
                serde_json::json!({
                    "file_name": name,
                    "size_bytes": bytes.len(),
                    "sha256": sha256_hex(bytes),
                })
            })
            .collect();

        let company_json = match &company {
            Some(c) => serde_json::json!({
                "id": c.id,
                "name": c.name,
                "legal_name": c.legal_name,
                "currency_code": c.currency_code,
                "fiscal_year_start_month": c.fiscal_year_start_month,
                "closing_date": c.closing_date,
            }),
            None => serde_json::Value::Null,
        };

        let binder_file_name = format!("CPA_Close_Binder_{}_{}.zip", start, end);
        let manifest = serde_json::json!({
            "binder_file_name": binder_file_name,
            "generated_at": generated_at,
            "start_date": start,
            "end_date": end,
            "prior_start_date": prior_start,
            "prior_end_date": prior_end,
            "company": company_json,
            "sheets": [
                "Trial_Balance",
                "Comparative_PnL",
                "Comparative_Balance_Sheet",
                "General_Ledger",
                "AR_Aging",
                "AP_Aging",
                "Reconciliations",
                "Fixed_Assets",
                "Audit_Trail"
            ],
            "summary": {
                "trial_balance_rows": tb.rows.len(),
                "trial_balance_balanced": tb.is_balanced,
                "comparative_pnl_rows": comp_pnl.rows.len(),
                "comparative_bs_rows": comp_bs.rows.len(),
                "general_ledger_sections": gl.sections.len(),
                "ar_invoice_rows": ar.invoice_rows.len(),
                "ap_bill_rows": ap.bill_rows.len(),
                "reconciliations_count": recons.len(),
                "fixed_assets_count": fixed_assets.len(),
                "audit_log_entries": audit_logs.len(),
            },
            "files": manifest_files,
        });
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| LedgerError::Storage(format!("Failed to serialize manifest: {}", e)))?;

        let mut all_zip_entries = file_entries;
        all_zip_entries.push(("manifest.json", manifest_bytes.as_slice()));

        let included_files: Vec<String> = all_zip_entries
            .iter()
            .map(|(name, _)| (*name).to_string())
            .collect();

        let zip_bytes = build_zip_archive(&all_zip_entries);
        let size_bytes = zip_bytes.len();
        let sha256 = sha256_hex(&zip_bytes);
        let zip_base64 = BASE64.encode(&zip_bytes);

        Ok(CpaCloseBinderResult {
            file_name: binder_file_name,
            zip_base64,
            size_bytes,
            sha256,
            included_files,
            generated_at,
        })
    }

    // ------------------------------------------------------------------------
    // 3a. Multi-Jurisdiction Sales Tax Jurisdictions CRUD
    // ------------------------------------------------------------------------

    pub fn list_sales_tax_jurisdictions(&self) -> LedgerResult<Vec<SalesTaxJurisdiction>> {
        self.ensure_tax_nexus_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, state_code, county, city, jurisdiction_name,
                        state_rate_bps, county_rate_bps, city_rate_bps, special_rate_bps,
                        combined_rate_bps, filing_frequency, active, created_at
                 FROM sales_tax_jurisdictions
                 ORDER BY state_code ASC, county ASC, city ASC, jurisdiction_name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(SalesTaxJurisdiction {
                    id: r.get(0)?,
                    state_code: r.get(1)?,
                    county: r.get(2)?,
                    city: r.get(3)?,
                    jurisdiction_name: r.get(4)?,
                    state_rate_bps: r.get(5)?,
                    county_rate_bps: r.get(6)?,
                    city_rate_bps: r.get(7)?,
                    special_rate_bps: r.get(8)?,
                    combined_rate_bps: r.get(9)?,
                    filing_frequency: r.get(10)?,
                    active: r.get::<_, i64>(11)? != 0,
                    created_at: r.get(12)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn upsert_sales_tax_jurisdiction(
        &mut self,
        input: UpsertSalesTaxJurisdictionInput,
    ) -> LedgerResult<SalesTaxJurisdiction> {
        self.ensure_tax_nexus_tables()?;

        let state_code = input.state_code.trim().to_ascii_uppercase();
        if state_code.len() != 2 || !state_code.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(LedgerError::Validation(format!(
                "Invalid state_code '{}' (expected 2-letter US state code)",
                input.state_code
            )));
        }

        let name = input.jurisdiction_name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "jurisdiction_name cannot be empty".to_string(),
            ));
        }

        if input.state_rate_bps < 0
            || input.county_rate_bps < 0
            || input.city_rate_bps < 0
            || input.special_rate_bps < 0
        {
            return Err(LedgerError::Validation(
                "Tax rate basis points cannot be negative".to_string(),
            ));
        }

        let combined_rate_bps = input.state_rate_bps
            + input.county_rate_bps
            + input.city_rate_bps
            + input.special_rate_bps;

        let filing_frequency = normalize_filing_frequency(input.filing_frequency.as_deref())?;
        let county = input.county.unwrap_or_default().trim().to_string();
        let city = input.city.unwrap_or_default().trim().to_string();
        let active = input.active.unwrap_or(true);
        let id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO sales_tax_jurisdictions (
                    id, state_code, county, city, jurisdiction_name,
                    state_rate_bps, county_rate_bps, city_rate_bps, special_rate_bps,
                    combined_rate_bps, filing_frequency, active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ON CONFLICT(id) DO UPDATE SET
                    state_code = excluded.state_code,
                    county = excluded.county,
                    city = excluded.city,
                    jurisdiction_name = excluded.jurisdiction_name,
                    state_rate_bps = excluded.state_rate_bps,
                    county_rate_bps = excluded.county_rate_bps,
                    city_rate_bps = excluded.city_rate_bps,
                    special_rate_bps = excluded.special_rate_bps,
                    combined_rate_bps = excluded.combined_rate_bps,
                    filing_frequency = excluded.filing_frequency,
                    active = excluded.active",
                params![
                    id,
                    state_code,
                    county,
                    city,
                    name,
                    input.state_rate_bps,
                    input.county_rate_bps,
                    input.city_rate_bps,
                    input.special_rate_bps,
                    combined_rate_bps,
                    filing_frequency,
                    if active { 1 } else { 0 },
                    now
                ],
            )
            .map_err(db_err)?;

        let created_at: String = self
            .sqlite
            .query_row(
                "SELECT created_at FROM sales_tax_jurisdictions WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        Ok(SalesTaxJurisdiction {
            id,
            state_code,
            county,
            city,
            jurisdiction_name: name,
            state_rate_bps: input.state_rate_bps,
            county_rate_bps: input.county_rate_bps,
            city_rate_bps: input.city_rate_bps,
            special_rate_bps: input.special_rate_bps,
            combined_rate_bps,
            filing_frequency,
            active,
            created_at,
        })
    }

    pub fn delete_sales_tax_jurisdiction(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_tax_nexus_tables()?;
        let trimmed = id.trim();
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM sales_tax_jurisdictions WHERE id = ?1",
                params![trimmed],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "Sales tax jurisdiction '{}' not found",
                trimmed
            )));
        }
        Ok(())
    }

    // ------------------------------------------------------------------------
    // 3b. Economic Nexus Tracker
    // ------------------------------------------------------------------------

    pub fn get_sales_tax_nexus_report(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<SalesTaxNexusReport> {
        self.ensure_tax_nexus_tables()?;
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;
        let start = start_date.trim();
        let end = end_date.trim();
        if start > end {
            return Err(LedgerError::Validation(
                "start_date cannot be after end_date".to_string(),
            ));
        }

        // Aggregate non-draft, non-voided invoice sales by parsed state code
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT i.subtotal_cents, i.total_cents, COALESCE(c.billing_address, '')
                 FROM invoices i
                 LEFT JOIN customers c ON c.id = i.customer_id
                 WHERE i.status NOT IN ('DRAFT', 'VOIDED')
                   AND i.invoice_date >= ?1
                   AND i.invoice_date <= ?2",
            )
            .map_err(db_err)?;

        let mut sales_by_state: HashMap<String, (i64, i64)> = HashMap::new();
        let mut total_sales_cents = 0i64;
        let mut total_txn_count = 0i64;
        let mut unmapped_sales_cents = 0i64;
        let mut unmapped_txn_count = 0i64;

        let inv_rows = stmt
            .query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(db_err)?;

        for item in inv_rows {
            let (subtotal_cents, total_cents, billing_address) = item.map_err(db_err)?;
            let gross = if subtotal_cents > 0 {
                subtotal_cents
            } else {
                total_cents
            };
            total_sales_cents += gross;
            total_txn_count += 1;
            if let Some(sc) = parse_us_state_code(&billing_address) {
                let entry = sales_by_state.entry(sc).or_insert((0, 0));
                entry.0 += gross;
                entry.1 += 1;
            } else {
                unmapped_sales_cents += gross;
                unmapped_txn_count += 1;
            }
        }

        let mut st_stmt = self
            .sqlite
            .prepare(
                "SELECT state_code, state_name, sales_threshold_cents, txn_threshold,
                        period_rule, registered, registration_id, updated_at
                 FROM sales_tax_nexus_states
                 ORDER BY state_code ASC",
            )
            .map_err(db_err)?;

        let state_defs = st_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)? != 0,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            })
            .map_err(db_err)?;

        let mut states = Vec::new();
        let mut exceeded_count = 0usize;
        let mut approaching_count = 0usize;
        let mut registered_count = 0usize;

        for item in state_defs {
            let (
                state_code,
                state_name,
                sales_threshold_cents,
                txn_threshold,
                period_rule,
                registered,
                registration_id,
                updated_at,
            ) = item.map_err(db_err)?;
            let (sales_cents, txn_count) = sales_by_state
                .get(&state_code)
                .copied()
                .unwrap_or((0, 0));

            let (status, pct_sales_threshold, pct_txn_threshold) = compute_nexus_status(
                registered,
                sales_cents,
                sales_threshold_cents,
                txn_count,
                txn_threshold,
            );

            match status {
                "REGISTERED" => registered_count += 1,
                "EXCEEDED" => exceeded_count += 1,
                "APPROACHING" => approaching_count += 1,
                _ => {}
            }

            states.push(SalesTaxNexusStateRow {
                state_code,
                state_name,
                sales_threshold_cents,
                txn_threshold,
                period_rule,
                registered,
                registration_id,
                sales_cents,
                txn_count,
                pct_sales_threshold,
                pct_txn_threshold,
                status: status.to_string(),
                updated_at,
            });
        }

        states.sort_by(|a, b| {
            status_sort_rank(&a.status)
                .cmp(&status_sort_rank(&b.status))
                .then_with(|| b.sales_cents.cmp(&a.sales_cents))
                .then_with(|| a.state_code.cmp(&b.state_code))
        });

        Ok(SalesTaxNexusReport {
            start_date: start.to_string(),
            end_date: end.to_string(),
            total_sales_cents,
            total_txn_count,
            unmapped_sales_cents,
            unmapped_txn_count,
            exceeded_count,
            approaching_count,
            registered_count,
            states,
        })
    }

    pub fn upsert_sales_tax_nexus_state(
        &mut self,
        input: UpsertSalesTaxNexusStateInput,
    ) -> LedgerResult<SalesTaxNexusStateRow> {
        self.ensure_tax_nexus_tables()?;

        let state_code = input.state_code.trim().to_ascii_uppercase();
        if state_code.len() != 2 || !state_code.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(LedgerError::Validation(format!(
                "Invalid state_code '{}' (expected 2-letter US state code)",
                input.state_code
            )));
        }
        let state_name = input.state_name.trim().to_string();
        if state_name.is_empty() {
            return Err(LedgerError::Validation(
                "state_name cannot be empty".to_string(),
            ));
        }
        if input.sales_threshold_cents < 0 || input.txn_threshold < 0 {
            return Err(LedgerError::Validation(
                "Nexus thresholds cannot be negative".to_string(),
            ));
        }

        let period_rule = input
            .period_rule
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("CURRENT_OR_PRIOR_YEAR")
            .to_uppercase();
        let registration_id = input.registration_id.unwrap_or_default().trim().to_string();
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO sales_tax_nexus_states (
                    state_code, state_name, sales_threshold_cents, txn_threshold,
                    period_rule, registered, registration_id, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(state_code) DO UPDATE SET
                    state_name = excluded.state_name,
                    sales_threshold_cents = excluded.sales_threshold_cents,
                    txn_threshold = excluded.txn_threshold,
                    period_rule = excluded.period_rule,
                    registered = excluded.registered,
                    registration_id = excluded.registration_id,
                    updated_at = excluded.updated_at",
                params![
                    state_code,
                    state_name,
                    input.sales_threshold_cents,
                    input.txn_threshold,
                    period_rule,
                    if input.registered { 1 } else { 0 },
                    registration_id,
                    now
                ],
            )
            .map_err(db_err)?;

        let status = if input.registered {
            "REGISTERED"
        } else {
            "BELOW"
        };

        Ok(SalesTaxNexusStateRow {
            state_code,
            state_name,
            sales_threshold_cents: input.sales_threshold_cents,
            txn_threshold: input.txn_threshold,
            period_rule,
            registered: input.registered,
            registration_id,
            sales_cents: 0,
            txn_count: 0,
            pct_sales_threshold: 0.0,
            pct_txn_threshold: 0.0,
            status: status.to_string(),
            updated_at: now,
        })
    }

    // ------------------------------------------------------------------------
    // 3c. Sales Tax Filing Worksheet
    // ------------------------------------------------------------------------

    pub fn get_sales_tax_filing_worksheet(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<SalesTaxFilingWorksheet> {
        self.ensure_tax_nexus_tables()?;
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;
        let start = start_date.trim();
        let end = end_date.trim();
        if start > end {
            return Err(LedgerError::Validation(
                "start_date cannot be after end_date".to_string(),
            ));
        }

        let jurisdictions = self.list_sales_tax_jurisdictions()?;
        let active_jurisdictions: Vec<SalesTaxJurisdiction> = jurisdictions
            .into_iter()
            .filter(|j| j.active)
            .collect();

        let match_jurisdiction = |state_code: &str, address: &str| -> Option<&SalesTaxJurisdiction> {
            let lower_addr = address.to_lowercase();
            let candidates: Vec<&SalesTaxJurisdiction> = active_jurisdictions
                .iter()
                .filter(|j| j.state_code == state_code)
                .collect();
            if candidates.is_empty() {
                return None;
            }
            // Prefer exact city match, then county match, then state-level (empty city/county), then first
            if let Some(j) = candidates
                .iter()
                .find(|j| !j.city.is_empty() && lower_addr.contains(&j.city.to_lowercase()))
            {
                return Some(*j);
            }
            if let Some(j) = candidates
                .iter()
                .find(|j| !j.county.is_empty() && lower_addr.contains(&j.county.to_lowercase()))
            {
                return Some(*j);
            }
            if let Some(j) = candidates
                .iter()
                .find(|j| j.city.is_empty() && j.county.is_empty())
            {
                return Some(*j);
            }
            Some(candidates[0])
        };

        // Load invoice line taxable/exempt splits for the period
        let mut line_splits: HashMap<String, (i64, i64)> = HashMap::new();
        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT il.invoice_id,
                        COALESCE(SUM(CASE WHEN il.is_taxable != 0 THEN il.amount_cents ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN il.is_taxable = 0 THEN il.amount_cents ELSE 0 END), 0)
                 FROM invoice_lines il
                 JOIN invoices i ON i.id = il.invoice_id
                 WHERE i.status NOT IN ('DRAFT', 'VOIDED')
                   AND i.invoice_date >= ?1
                   AND i.invoice_date <= ?2
                 GROUP BY il.invoice_id",
            )
            .map_err(db_err)?;
        let line_rows = line_stmt
            .query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(db_err)?;
        for item in line_rows {
            let (inv_id, taxable, exempt) = item.map_err(db_err)?;
            line_splits.insert(inv_id, (taxable, exempt));
        }

        // Accumulate worksheet rows keyed by (state_code, jurisdiction_key)
        struct AccRow {
            state_code: String,
            jurisdiction_id: Option<String>,
            jurisdiction_name: String,
            filing_frequency: String,
            combined_rate_bps: i64,
            invoice_count: i64,
            gross_sales_cents: i64,
            taxable_sales_cents: i64,
            exempt_sales_cents: i64,
            tax_collected_cents: i64,
        }
        let mut grouped: BTreeMap<(String, String), AccRow> = BTreeMap::new();

        // Seed active configured jurisdictions so empty filing periods still appear
        for j in &active_jurisdictions {
            grouped.insert(
                (j.state_code.clone(), j.id.clone()),
                AccRow {
                    state_code: j.state_code.clone(),
                    jurisdiction_id: Some(j.id.clone()),
                    jurisdiction_name: j.jurisdiction_name.clone(),
                    filing_frequency: j.filing_frequency.clone(),
                    combined_rate_bps: j.combined_rate_bps,
                    invoice_count: 0,
                    gross_sales_cents: 0,
                    taxable_sales_cents: 0,
                    exempt_sales_cents: 0,
                    tax_collected_cents: 0,
                },
            );
        }

        let mut inv_stmt = self
            .sqlite
            .prepare(
                "SELECT i.id, i.subtotal_cents, i.tax_cents, i.total_cents,
                        COALESCE(c.billing_address, '')
                 FROM invoices i
                 LEFT JOIN customers c ON c.id = i.customer_id
                 WHERE i.status NOT IN ('DRAFT', 'VOIDED')
                   AND i.invoice_date >= ?1
                   AND i.invoice_date <= ?2",
            )
            .map_err(db_err)?;

        let inv_rows = inv_stmt
            .query_map(params![start, end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(db_err)?;

        for item in inv_rows {
            let (inv_id, subtotal_cents, tax_cents, total_cents, billing_address) =
                item.map_err(db_err)?;
            let gross = if subtotal_cents > 0 {
                subtotal_cents
            } else {
                total_cents.saturating_sub(tax_cents)
            };

            let (taxable, exempt) = match line_splits.get(&inv_id).copied() {
                Some((t, e)) if t > 0 || e > 0 => {
                    if t == 0 && tax_cents > 0 {
                        (gross, 0)
                    } else {
                        (t, e)
                    }
                }
                _ => {
                    if tax_cents > 0 {
                        (gross, 0)
                    } else {
                        (0, gross)
                    }
                }
            };

            let state_code = parse_us_state_code(&billing_address)
                .unwrap_or_else(|| "UNASSIGNED".to_string());

            let (key, j_opt) = if let Some(j) = match_jurisdiction(&state_code, &billing_address) {
                ((state_code.clone(), j.id.clone()), Some(j))
            } else {
                ((state_code.clone(), format!("__state_{}", state_code)), None)
            };

            let entry = grouped.entry(key).or_insert_with(|| match j_opt {
                Some(j) => AccRow {
                    state_code: j.state_code.clone(),
                    jurisdiction_id: Some(j.id.clone()),
                    jurisdiction_name: j.jurisdiction_name.clone(),
                    filing_frequency: j.filing_frequency.clone(),
                    combined_rate_bps: j.combined_rate_bps,
                    invoice_count: 0,
                    gross_sales_cents: 0,
                    taxable_sales_cents: 0,
                    exempt_sales_cents: 0,
                    tax_collected_cents: 0,
                },
                None => AccRow {
                    state_code: state_code.clone(),
                    jurisdiction_id: None,
                    jurisdiction_name: if state_code == "UNASSIGNED" {
                        "Unassigned / No State Parsed".to_string()
                    } else {
                        format!("{} (Unconfigured)", state_code)
                    },
                    filing_frequency: "QUARTERLY".to_string(),
                    combined_rate_bps: 0,
                    invoice_count: 0,
                    gross_sales_cents: 0,
                    taxable_sales_cents: 0,
                    exempt_sales_cents: 0,
                    tax_collected_cents: 0,
                },
            });

            entry.invoice_count += 1;
            entry.gross_sales_cents += gross;
            entry.taxable_sales_cents += taxable;
            entry.exempt_sales_cents += exempt;
            entry.tax_collected_cents += tax_cents;
        }

        let mut rows = Vec::with_capacity(grouped.len());
        let mut total_gross_sales_cents = 0i64;
        let mut total_taxable_sales_cents = 0i64;
        let mut total_exempt_sales_cents = 0i64;
        let mut total_tax_collected_cents = 0i64;
        let mut total_estimated_tax_due_cents = 0i64;

        for (_, acc) in grouped {
            let estimated_tax_due_cents = if acc.combined_rate_bps > 0 {
                // Round half-up using basis points (1 bp = 0.01% = 1/10_000)
                (acc.taxable_sales_cents * acc.combined_rate_bps + 5_000) / 10_000
            } else {
                acc.tax_collected_cents
            };
            let variance_cents = estimated_tax_due_cents - acc.tax_collected_cents;

            total_gross_sales_cents += acc.gross_sales_cents;
            total_taxable_sales_cents += acc.taxable_sales_cents;
            total_exempt_sales_cents += acc.exempt_sales_cents;
            total_tax_collected_cents += acc.tax_collected_cents;
            total_estimated_tax_due_cents += estimated_tax_due_cents;

            rows.push(SalesTaxFilingWorksheetRow {
                state_code: acc.state_code,
                jurisdiction_id: acc.jurisdiction_id,
                jurisdiction_name: acc.jurisdiction_name,
                filing_frequency: acc.filing_frequency,
                combined_rate_bps: acc.combined_rate_bps,
                invoice_count: acc.invoice_count,
                gross_sales_cents: acc.gross_sales_cents,
                taxable_sales_cents: acc.taxable_sales_cents,
                exempt_sales_cents: acc.exempt_sales_cents,
                tax_collected_cents: acc.tax_collected_cents,
                estimated_tax_due_cents,
                variance_cents,
            });
        }

        let total_variance_cents = total_estimated_tax_due_cents - total_tax_collected_cents;

        Ok(SalesTaxFilingWorksheet {
            start_date: start.to_string(),
            end_date: end.to_string(),
            total_gross_sales_cents,
            total_taxable_sales_cents,
            total_exempt_sales_cents,
            total_tax_collected_cents,
            total_estimated_tax_due_cents,
            total_variance_cents,
            rows,
        })
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InitCompanyInput, UpsertTaxMappingInput};
    use ledger_core::{ChartTemplate, NewCustomerInput, NewInvoiceInput, NewInvoiceLineInput};

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Apex Tax Test Co".to_string(),
                legal_name: "Apex Tax Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_export_tax_txf_by_form_all_three_entities() {
        let mut storage = setup_storage();

        // Schedule C
        let sched_c = storage
            .export_tax_txf_by_form("2026-01-01", "2026-12-31", "SCHEDULE_C")
            .unwrap();
        assert!(sched_c.starts_with("V042\r\nALedger\r\nD"));
        assert!(sched_c.contains("\r\n^\r\n"));
        assert!(sched_c.contains("N293\r\n")); // Gross receipts

        // Form 1120
        let f1120 = storage
            .export_tax_txf_by_form("2026-01-01", "2026-12-31", "FORM_1120")
            .unwrap();
        assert!(f1120.starts_with("V042\r\nALedger\r\nD"));
        assert!(f1120.contains("N620\r\n")); // Gross receipts 1120

        // Form 1065
        let f1065 = storage
            .export_tax_txf_by_form("2026-01-01", "2026-12-31", "FORM_1065")
            .unwrap();
        assert!(f1065.starts_with("V042\r\nALedger\r\nD"));
        assert!(f1065.contains("N580\r\n")); // Gross receipts 1065

        // Verify explicit account_tax_mappings override is honored for matching form
        let income_acct = storage
            .list_accounts_with_balances(true, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.account_subtype == AccountSubtype::Income && a.balance_cents != 0)
            .unwrap();
        storage
            .upsert_account_tax_mapping(UpsertTaxMappingInput {
                account_id: income_acct.account.id,
                tax_form: "FORM_1120".to_string(),
                tax_line_code: "1120-L1a".to_string(),
                tax_line_label: "Custom Corp Receipts".to_string(),
                txf_code: 622,
            })
            .unwrap();
        let f1120_custom = storage
            .export_tax_txf_by_form("2026-01-01", "2026-12-31", "FORM_1120")
            .unwrap();
        assert!(f1120_custom.contains("N622\r\n"));
        assert!(f1120_custom.contains("XCustom Corp Receipts\r\n"));

        // Invalid form rejected
        assert!(storage
            .export_tax_txf_by_form("2026-01-01", "2026-12-31", "FORM_9999")
            .is_err());
    }

    #[test]
    fn test_cpa_close_binder_zip_and_embedded_xlsx_roundtrip() {
        let storage = setup_storage();
        let res = storage
            .export_cpa_close_binder_zip("2026-01-01", "2026-12-31")
            .unwrap();

        assert_eq!(res.file_name, "CPA_Close_Binder_2026-01-01_2026-12-31.zip");
        assert_eq!(res.sha256.len(), 64);

        let zip_bytes = BASE64.decode(&res.zip_base64).unwrap();
        assert_eq!(zip_bytes.len(), res.size_bytes);
        assert_eq!(sha256_hex(&zip_bytes), res.sha256);

        let entries = crate::qb_xlsx_zip::read_zip_entries(&zip_bytes).unwrap();
        let entry_names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();

        let expected_xlsx = "CPA_Close_Binder_2026-01-01_2026-12-31.xlsx";
        for required in [
            expected_xlsx,
            "trial_balance.csv",
            "general_ledger.csv",
            "ar_aging.csv",
            "ap_aging.csv",
            "fixed_assets.csv",
            "audit_trail.csv",
            "manifest.json",
        ] {
            assert!(
                entry_names.contains(&required),
                "Missing entry {} in {:?}",
                required,
                entry_names
            );
        }

        // Verify embedded XLSX is readable and contains all 9 required sheets
        let xlsx_bytes = &entries
            .iter()
            .find(|(n, _)| n == expected_xlsx)
            .unwrap()
            .1;
        let sheets = crate::qb_xlsx_zip::parse_xlsx_sheets(xlsx_bytes).unwrap();
        let sheet_names: Vec<&str> = sheets.iter().map(|(n, _)| n.as_str()).collect();
        for expected_sheet in [
            "Trial_Balance",
            "Comparative_PnL",
            "Comparative_Balance_Sheet",
            "General_Ledger",
            "AR_Aging",
            "AP_Aging",
            "Reconciliations",
            "Fixed_Assets",
            "Audit_Trail",
        ] {
            assert!(
                sheet_names.contains(&expected_sheet),
                "Missing XLSX sheet {} in {:?}",
                expected_sheet,
                sheet_names
            );
        }

        // Verify manifest.json parses and contains checksums
        let manifest_bytes = &entries
            .iter()
            .find(|(n, _)| n == "manifest.json")
            .unwrap()
            .1;
        let manifest: serde_json::Value = serde_json::from_slice(manifest_bytes).unwrap();
        assert_eq!(manifest["start_date"], "2026-01-01");
        assert_eq!(manifest["end_date"], "2026-12-31");
        assert_eq!(manifest["files"].as_array().unwrap().len(), 7);
    }

    #[test]
    fn test_sales_tax_jurisdictions_crud() {
        let mut storage = setup_storage();

        let created = storage
            .upsert_sales_tax_jurisdiction(UpsertSalesTaxJurisdictionInput {
                id: None,
                state_code: "ca".to_string(),
                county: Some("San Francisco".to_string()),
                city: Some("San Francisco".to_string()),
                jurisdiction_name: "San Francisco Combined".to_string(),
                state_rate_bps: 600,
                county_rate_bps: 125,
                city_rate_bps: 100,
                special_rate_bps: 38,
                filing_frequency: Some("QUARTERLY".to_string()),
                active: Some(true),
            })
            .unwrap();
        assert_eq!(created.state_code, "CA");
        assert_eq!(created.combined_rate_bps, 863);
        assert!(created.active);

        let updated = storage
            .upsert_sales_tax_jurisdiction(UpsertSalesTaxJurisdictionInput {
                id: Some(created.id.clone()),
                state_code: "CA".to_string(),
                county: Some("San Francisco".to_string()),
                city: Some("San Francisco".to_string()),
                jurisdiction_name: "San Francisco Combined Updated".to_string(),
                state_rate_bps: 600,
                county_rate_bps: 125,
                city_rate_bps: 100,
                special_rate_bps: 50,
                filing_frequency: Some("MONTHLY".to_string()),
                active: Some(true),
            })
            .unwrap();
        assert_eq!(updated.id, created.id);
        assert_eq!(updated.combined_rate_bps, 875);
        assert_eq!(updated.filing_frequency, "MONTHLY");

        let list = storage.list_sales_tax_jurisdictions().unwrap();
        assert_eq!(list.len(), 1);

        storage.delete_sales_tax_jurisdiction(&created.id).unwrap();
        assert!(storage.list_sales_tax_jurisdictions().unwrap().is_empty());
        assert!(storage.delete_sales_tax_jurisdiction(&created.id).is_err());
    }

    #[test]
    fn test_nexus_tracker_exceeded_approaching_and_filing_worksheet() {
        let mut storage = setup_storage();

        // Seed jurisdiction for FL (7.00% = 700 bps)
        storage
            .upsert_sales_tax_jurisdiction(UpsertSalesTaxJurisdictionInput {
                id: None,
                state_code: "FL".to_string(),
                county: Some("Miami-Dade".to_string()),
                city: Some("Miami".to_string()),
                jurisdiction_name: "Miami-Dade FL".to_string(),
                state_rate_bps: 600,
                county_rate_bps: 100,
                city_rate_bps: 0,
                special_rate_bps: 0,
                filing_frequency: Some("QUARTERLY".to_string()),
                active: Some(true),
            })
            .unwrap();

        let fl_cust = storage
            .create_customer(NewCustomerInput {
                name: "Miami Corp".to_string(),
                company_name: "Miami Corp".to_string(),
                parent_id: None,
                email: "ap@miami.test".to_string(),
                phone: "305-555-0100".to_string(),
                billing_address: "100 Biscayne Blvd, Miami, FL 33132".to_string(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 0,
            })
            .unwrap();

        let wa_cust = storage
            .create_customer(NewCustomerInput {
                name: "Seattle Tech".to_string(),
                company_name: "Seattle Tech".to_string(),
                parent_id: None,
                email: "ap@seattle.test".to_string(),
                phone: "206-555-0100".to_string(),
                billing_address: "400 Pine St, Seattle, WA 98101".to_string(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 0,
            })
            .unwrap();

        // FL: $120,000 sales ($80k taxable @ 7% + $40k exempt) -> EXCEEDED ($100k threshold)
        storage
            .create_invoice(NewInvoiceInput {
                invoice_number: Some("INV-FL-1".to_string()),
                customer_id: fl_cust.id,
                invoice_date: "2026-06-15".to_string(),
                due_date: "2026-07-15".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "FL enterprise sale".to_string(),
                customer_message: String::new(),
                tax_rate_bps: 700,
                post_immediately: true,
                lines: vec![
                    NewInvoiceLineInput {
                        item_id: None,
                        item_name: "Hardware".to_string(),
                        description: "Taxable hardware".to_string(),
                        quantity_hundredths: 100,
                        unit_price_cents: 8_000_000,
                        amount_cents: 8_000_000,
                        income_account_id: None,
                        class_name: None,
                        is_taxable: true,
                    },
                    NewInvoiceLineInput {
                        item_id: None,
                        item_name: "Exempt Service".to_string(),
                        description: "Exempt consulting".to_string(),
                        quantity_hundredths: 100,
                        unit_price_cents: 4_000_000,
                        amount_cents: 4_000_000,
                        income_account_id: None,
                        class_name: None,
                        is_taxable: false,
                    },
                ],
            })
            .unwrap();

        // WA: $80,000 sales -> APPROACHING (80% of $100k threshold)
        storage
            .create_invoice(NewInvoiceInput {
                invoice_number: Some("INV-WA-1".to_string()),
                customer_id: wa_cust.id,
                invoice_date: "2026-06-20".to_string(),
                due_date: "2026-07-20".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "WA sale".to_string(),
                customer_message: String::new(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Consulting".to_string(),
                    description: "Advisory".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 8_000_000,
                    amount_cents: 8_000_000,
                    income_account_id: None,
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        let nexus = storage
            .get_sales_tax_nexus_report("2026-01-01", "2026-12-31")
            .unwrap();
        assert_eq!(nexus.states.len(), 15);
        assert_eq!(nexus.exceeded_count, 1);
        assert_eq!(nexus.approaching_count, 1);

        let fl_row = nexus.states.iter().find(|s| s.state_code == "FL").unwrap();
        assert_eq!(fl_row.status, "EXCEEDED");
        assert_eq!(fl_row.sales_cents, 12_000_000);
        assert_eq!(fl_row.txn_count, 1);
        assert_eq!(fl_row.pct_sales_threshold, 120.0);

        let wa_row = nexus.states.iter().find(|s| s.state_code == "WA").unwrap();
        assert_eq!(wa_row.status, "APPROACHING");
        assert_eq!(wa_row.sales_cents, 8_000_000);
        assert_eq!(wa_row.pct_sales_threshold, 80.0);

        // Register FL and confirm status flips to REGISTERED
        storage
            .upsert_sales_tax_nexus_state(UpsertSalesTaxNexusStateInput {
                state_code: "FL".to_string(),
                state_name: "Florida".to_string(),
                sales_threshold_cents: 10_000_000,
                txn_threshold: 0,
                period_rule: Some("PRIOR_CALENDAR_YEAR".to_string()),
                registered: true,
                registration_id: Some("FL-ST-998877".to_string()),
            })
            .unwrap();
        let nexus_after = storage
            .get_sales_tax_nexus_report("2026-01-01", "2026-12-31")
            .unwrap();
        let fl_after = nexus_after
            .states
            .iter()
            .find(|s| s.state_code == "FL")
            .unwrap();
        assert_eq!(fl_after.status, "REGISTERED");
        assert_eq!(fl_after.registration_id, "FL-ST-998877");

        // Filing worksheet check
        let ws = storage
            .get_sales_tax_filing_worksheet("2026-01-01", "2026-12-31")
            .unwrap();
        let fl_ws = ws.rows.iter().find(|r| r.state_code == "FL").unwrap();
        assert_eq!(fl_ws.gross_sales_cents, 12_000_000);
        assert_eq!(fl_ws.taxable_sales_cents, 8_000_000);
        assert_eq!(fl_ws.exempt_sales_cents, 4_000_000);
        assert_eq!(fl_ws.estimated_tax_due_cents, 560_000); // 7% of $80k
        assert_eq!(fl_ws.tax_collected_cents, 560_000);
        assert_eq!(fl_ws.variance_cents, 0);
    }

    #[test]
    fn test_parse_us_state_code_variants() {
        assert_eq!(
            parse_us_state_code("123 Main St, San Francisco, CA 94105"),
            Some("CA".to_string())
        );
        assert_eq!(
            parse_us_state_code("456 Elm St\nAustin, TX 78701-1234"),
            Some("TX".to_string())
        );
        assert_eq!(
            parse_us_state_code("New York, NY"),
            Some("NY".to_string())
        );
        assert_eq!(
            parse_us_state_code("Chicago, Illinois 60601"),
            Some("IL".to_string())
        );
        assert_eq!(parse_us_state_code("London, UK"), None);
    }
}
