use crate::LedgerStorage;
use chrono::{Datelike, Duration, Utc};
use ledger_core::{validate_iso_date, LedgerError, LedgerResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

// =========================================================================
// Public Data Structures — Area 4: Payroll & Time Tracking (QB Desktop)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayStubBenefitLine {
    pub benefit_id: String,
    pub name: String,
    pub benefit_type: String,
    pub is_pre_tax: bool,
    pub employee_amount_cents: i64,
    pub employer_match_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EmployeePayStub {
    pub id: String,
    pub source_type: String,
    pub employee_id: String,
    pub employee_name: String,
    pub role_title: String,
    pub check_number: String,
    pub pay_date: String,
    pub period_start: String,
    pub period_end: String,
    pub filing_status: String,
    pub pay_year: i32,
    pub gross_pay_cents: i64,
    pub pre_tax_401k_cents: i64,
    pub pre_tax_health_cents: i64,
    pub pre_tax_deductions_cents: i64,
    pub federal_taxable_cents: i64,
    pub federal_withholding_cents: i64,
    pub state_withholding_cents: i64,
    pub social_security_cents: i64,
    pub medicare_cents: i64,
    pub additional_medicare_cents: i64,
    pub post_tax_deductions_cents: i64,
    pub employer_match_cents: i64,
    pub total_employer_tax_cents: i64,
    pub net_pay_cents: i64,
    pub ytd_gross_cents: i64,
    pub ytd_pre_tax_deductions_cents: i64,
    pub ytd_federal_withholding_cents: i64,
    pub ytd_state_withholding_cents: i64,
    pub ytd_social_security_cents: i64,
    pub ytd_medicare_cents: i64,
    pub ytd_post_tax_deductions_cents: i64,
    pub ytd_employer_match_cents: i64,
    pub ytd_net_pay_cents: i64,
    pub pto_accrued_hours: f64,
    pub pto_used_hours: f64,
    pub pto_balance_after_hours: f64,
    pub journal_entry_id: String,
    pub benefit_lines: Vec<PayStubBenefitLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyTimesheetRowInput {
    pub id: Option<String>,
    pub customer_id: Option<String>,
    pub service_item_id: Option<String>,
    pub description: String,
    pub hourly_rate_cents: i64,
    pub is_billable: bool,
    pub mon_hours: f64,
    pub tue_hours: f64,
    pub wed_hours: f64,
    pub thu_hours: f64,
    pub fri_hours: f64,
    pub sat_hours: f64,
    pub sun_hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeeklyTimesheetRow {
    pub id: String,
    pub employee_id: String,
    pub week_start_date: String,
    pub line_order: i64,
    pub customer_id: Option<String>,
    pub customer_name: String,
    pub service_item_id: Option<String>,
    pub service_item_name: String,
    pub description: String,
    pub hourly_rate_cents: i64,
    pub is_billable: bool,
    pub mon_hours: f64,
    pub tue_hours: f64,
    pub wed_hours: f64,
    pub thu_hours: f64,
    pub fri_hours: f64,
    pub sat_hours: f64,
    pub sun_hours: f64,
    pub row_total_hours: f64,
    pub status: String,
    pub synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeeklyTimesheetReport {
    pub employee_id: String,
    pub employee_name: String,
    pub week_start_date: String,
    pub week_end_date: String,
    pub status: String,
    pub rows: Vec<WeeklyTimesheetRow>,
    pub daily_totals: [f64; 7],
    pub total_hours: f64,
    pub billable_hours: f64,
    pub non_billable_hours: f64,
    pub regular_hours: f64,
    pub overtime_hours: f64,
    pub estimated_billable_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeeklyTimesheetSyncResult {
    pub employee_id: String,
    pub employee_name: String,
    pub week_start_date: String,
    pub week_end_date: String,
    pub created_time_entry_ids: Vec<String>,
    pub synced_entry_count: usize,
    pub total_hours: f64,
    pub regular_hours: f64,
    pub overtime_hours: f64,
    pub billable_hours: f64,
    pub non_billable_hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmployeeBenefitDeduction {
    pub id: String,
    pub employee_id: String,
    pub employee_name: String,
    pub name: String,
    pub benefit_type: String,
    pub calc_mode: String,
    pub amount_cents: i64,
    pub rate_bps: i64,
    pub is_pre_tax: bool,
    pub employer_match_bps: i64,
    pub employer_match_cap_bps: i64,
    pub annual_cap_cents: i64,
    pub ytd_deducted_cents: i64,
    pub is_active: bool,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertEmployeeBenefitInput {
    pub id: Option<String>,
    pub employee_id: String,
    pub name: String,
    pub benefit_type: String,
    pub calc_mode: String,
    pub amount_cents: i64,
    pub rate_bps: i64,
    pub is_pre_tax: bool,
    pub employer_match_bps: i64,
    pub employer_match_cap_bps: i64,
    pub annual_cap_cents: i64,
    pub ytd_deducted_cents: i64,
    pub is_active: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BenefitCalcLine {
    pub benefit_id: String,
    pub name: String,
    pub benefit_type: String,
    pub is_pre_tax: bool,
    pub employee_deduction_cents: i64,
    pub employer_match_cents: i64,
    pub cap_limited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BenefitsAndStateTaxResult {
    pub employee_id: String,
    pub state_code: String,
    pub gross_cents: i64,
    pub pre_tax_deductions_cents: i64,
    pub state_taxable_wages_cents: i64,
    pub post_tax_deductions_cents: i64,
    pub garnishments_cents: i64,
    pub employer_match_cents: i64,
    pub state_income_tax_cents: i64,
    pub state_sdi_cents: i64,
    pub state_pfml_employee_cents: i64,
    pub state_pfml_employer_cents: i64,
    pub state_suta_employer_cents: i64,
    pub total_state_employee_tax_cents: i64,
    pub total_state_employer_tax_cents: i64,
    pub total_employee_deductions_cents: i64,
    pub estimated_net_after_benefits_and_state_cents: i64,
    pub benefit_lines: Vec<BenefitCalcLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StatePayrollTaxRate {
    pub state_code: String,
    pub state_name: String,
    pub income_tax_bps: i64,
    pub sdi_rate_bps: i64,
    pub sdi_wage_cap_cents: i64,
    pub pfml_employee_bps: i64,
    pub pfml_employer_bps: i64,
    pub suta_rate_bps: i64,
    pub suta_wage_cap_cents: i64,
    pub has_state_income_tax: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertStatePayrollTaxRateInput {
    pub state_code: String,
    pub state_name: String,
    pub income_tax_bps: i64,
    pub sdi_rate_bps: i64,
    pub sdi_wage_cap_cents: i64,
    pub pfml_employee_bps: i64,
    pub pfml_employer_bps: i64,
    pub suta_rate_bps: i64,
    pub suta_wage_cap_cents: i64,
    pub has_state_income_tax: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkersCompClass {
    pub class_code: String,
    pub description: String,
    pub rate_per_100_cents: i64,
    pub rate_bps: i64,
    pub experience_mod_bps: i64,
    pub is_active: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertWorkersCompClassInput {
    pub class_code: String,
    pub description: String,
    pub rate_per_100_cents: i64,
    pub experience_mod_bps: i64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkersCompEmployeeRow {
    pub employee_id: String,
    pub employee_name: String,
    pub class_code: String,
    pub gross_payroll_cents: i64,
    pub premium_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkersCompClassSummaryRow {
    pub class_code: String,
    pub description: String,
    pub rate_per_100_cents: i64,
    pub experience_mod_bps: i64,
    pub employee_count: usize,
    pub total_payroll_cents: i64,
    pub estimated_premium_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkersCompReport {
    pub start_date: String,
    pub end_date: String,
    pub total_payroll_cents: i64,
    pub total_premium_cents: i64,
    pub class_rows: Vec<WorkersCompClassSummaryRow>,
    pub employee_rows: Vec<WorkersCompEmployeeRow>,
}

// =========================================================================
// Internal Helpers
// =========================================================================

fn db_err(e: rusqlite::Error) -> LedgerError {
    LedgerError::Storage(e.to_string())
}

fn mul_bps(amount_cents: i64, rate_bps: i64) -> i64 {
    if amount_cents <= 0 || rate_bps <= 0 {
        return 0;
    }
    (((amount_cents as i128) * (rate_bps as i128) + 5_000) / 10_000) as i64
}

fn round_hours(h: f64) -> f64 {
    (h * 100.0).round() / 100.0
}

fn taxable_under_cap(ytd_before_cents: i64, gross_cents: i64, cap_cents: i64) -> i64 {
    if gross_cents <= 0 {
        return 0;
    }
    if cap_cents <= 0 {
        return gross_cents;
    }
    if ytd_before_cents >= cap_cents {
        return 0;
    }
    let remaining = cap_cents - ytd_before_cents.max(0);
    gross_cents.min(remaining)
}

fn parse_year_from_iso(date_str: &str) -> i32 {
    date_str
        .get(0..4)
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or_else(|| Utc::now().year())
}

fn validate_day_hours(label: &str, h: f64) -> LedgerResult<f64> {
    if !h.is_finite() || h < 0.0 || h > 24.0 {
        return Err(LedgerError::Validation(format!(
            "{} hours must be between 0.0 and 24.0 (got {})",
            label, h
        )));
    }
    Ok(round_hours(h))
}

const DEFAULT_STATE_TAX_RATES: &[(&str, &str, i64, i64, i64, i64, i64, i64, i64, bool)] = &[
    // (code, name, income_bps, sdi_bps, sdi_cap_cents, pfml_ee_bps, pfml_er_bps, suta_bps, suta_cap_cents, has_income_tax)
    ("CA", "California", 660, 120, 0, 0, 0, 340, 700_000, true),
    ("NY", "New York", 585, 50, 624_000, 39, 0, 410, 1_250_000, true),
    ("TX", "Texas", 0, 0, 0, 0, 0, 270, 900_000, false),
    ("FL", "Florida", 0, 0, 0, 0, 0, 270, 700_000, false),
    ("WA", "Washington", 0, 0, 0, 66, 26, 210, 6_850_000, false),
    ("IL", "Illinois", 495, 0, 0, 0, 0, 360, 1_359_000, true),
    ("PA", "Pennsylvania", 307, 0, 0, 0, 0, 368, 1_000_000, true),
    ("OH", "Ohio", 350, 0, 0, 0, 0, 270, 900_000, true),
    ("GA", "Georgia", 539, 0, 0, 0, 0, 270, 950_000, true),
    ("NC", "North Carolina", 425, 0, 0, 0, 0, 210, 3_140_000, true),
    ("NJ", "New Jersey", 552, 33, 16_140_000, 33, 0, 320, 4_230_000, true),
    ("MA", "Massachusetts", 500, 0, 0, 46, 42, 242, 1_500_000, true),
];

#[derive(Debug, Clone)]
struct RawStubRow {
    id: String,
    source_type: String,
    employee_id: String,
    employee_name: String,
    check_number: String,
    pay_date: String,
    period_start: String,
    period_end: String,
    filing_status: String,
    pay_year: i32,
    gross_pay_cents: i64,
    pre_tax_401k_cents: i64,
    pre_tax_health_cents: i64,
    pre_tax_deductions_cents: i64,
    federal_taxable_cents: i64,
    federal_withholding_cents: i64,
    state_withholding_cents: i64,
    social_security_cents: i64,
    medicare_cents: i64,
    additional_medicare_cents: i64,
    total_employer_tax_cents: i64,
    net_pay_cents: i64,
    pto_accrued_hours: f64,
    pto_used_hours: f64,
    pto_balance_after_hours: f64,
    journal_entry_id: String,
    created_at: String,
}

// =========================================================================
// LedgerStorage Implementation
// =========================================================================

impl LedgerStorage {
    /// Lazily initializes weekly timesheet, employee benefits, state payroll tax rates,
    /// and Workers' Comp tables, and auto-seeds 12 representative US state tax rates.
    pub fn ensure_payroll_timesheets_tables(&self) -> LedgerResult<()> {
        self.ensure_payroll_loans_tables()?;

        self.sqlite
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS weekly_timesheet_rows (
                    id TEXT PRIMARY KEY,
                    employee_id TEXT NOT NULL,
                    week_start_date TEXT NOT NULL,
                    line_order INTEGER NOT NULL DEFAULT 0,
                    customer_id TEXT,
                    service_item_id TEXT,
                    description TEXT NOT NULL DEFAULT '',
                    hourly_rate_cents INTEGER NOT NULL DEFAULT 0,
                    is_billable INTEGER NOT NULL DEFAULT 1,
                    mon_hours REAL NOT NULL DEFAULT 0.0,
                    tue_hours REAL NOT NULL DEFAULT 0.0,
                    wed_hours REAL NOT NULL DEFAULT 0.0,
                    thu_hours REAL NOT NULL DEFAULT 0.0,
                    fri_hours REAL NOT NULL DEFAULT 0.0,
                    sat_hours REAL NOT NULL DEFAULT 0.0,
                    sun_hours REAL NOT NULL DEFAULT 0.0,
                    status TEXT NOT NULL DEFAULT 'DRAFT',
                    synced_at TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_weekly_timesheet_emp_week
                    ON weekly_timesheet_rows(employee_id, week_start_date);

                CREATE TABLE IF NOT EXISTS employee_benefit_deductions (
                    id TEXT PRIMARY KEY,
                    employee_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    benefit_type TEXT NOT NULL,
                    calc_mode TEXT NOT NULL DEFAULT 'FIXED_CENTS',
                    amount_cents INTEGER NOT NULL DEFAULT 0,
                    rate_bps INTEGER NOT NULL DEFAULT 0,
                    is_pre_tax INTEGER NOT NULL DEFAULT 1,
                    employer_match_bps INTEGER NOT NULL DEFAULT 0,
                    employer_match_cap_bps INTEGER NOT NULL DEFAULT 0,
                    annual_cap_cents INTEGER NOT NULL DEFAULT 0,
                    ytd_deducted_cents INTEGER NOT NULL DEFAULT 0,
                    is_active INTEGER NOT NULL DEFAULT 1,
                    notes TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_emp_benefits_emp
                    ON employee_benefit_deductions(employee_id);

                CREATE TABLE IF NOT EXISTS state_payroll_tax_rates (
                    state_code TEXT PRIMARY KEY,
                    state_name TEXT NOT NULL,
                    income_tax_bps INTEGER NOT NULL DEFAULT 0,
                    sdi_rate_bps INTEGER NOT NULL DEFAULT 0,
                    sdi_wage_cap_cents INTEGER NOT NULL DEFAULT 0,
                    pfml_employee_bps INTEGER NOT NULL DEFAULT 0,
                    pfml_employer_bps INTEGER NOT NULL DEFAULT 0,
                    suta_rate_bps INTEGER NOT NULL DEFAULT 0,
                    suta_wage_cap_cents INTEGER NOT NULL DEFAULT 700000,
                    has_state_income_tax INTEGER NOT NULL DEFAULT 1,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS workers_comp_classes (
                    class_code TEXT PRIMARY KEY,
                    description TEXT NOT NULL,
                    rate_per_100_cents INTEGER NOT NULL DEFAULT 0,
                    rate_bps INTEGER NOT NULL DEFAULT 0,
                    experience_mod_bps INTEGER NOT NULL DEFAULT 10000,
                    is_active INTEGER NOT NULL DEFAULT 1,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS employee_workers_comp_map (
                    employee_id TEXT PRIMARY KEY,
                    class_code TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );",
            )
            .map_err(db_err)?;

        let state_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM state_payroll_tax_rates", [], |r| r.get(0))
            .map_err(db_err)?;
        if state_count == 0 {
            let now = Utc::now().to_rfc3339();
            for &(
                code,
                name,
                income_bps,
                sdi_bps,
                sdi_cap,
                pfml_ee,
                pfml_er,
                suta_bps,
                suta_cap,
                has_income,
            ) in DEFAULT_STATE_TAX_RATES
            {
                self.sqlite
                    .execute(
                        "INSERT OR IGNORE INTO state_payroll_tax_rates (
                            state_code, state_name, income_tax_bps, sdi_rate_bps,
                            sdi_wage_cap_cents, pfml_employee_bps, pfml_employer_bps,
                            suta_rate_bps, suta_wage_cap_cents, has_state_income_tax, updated_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            code,
                            name,
                            income_bps,
                            sdi_bps,
                            sdi_cap,
                            pfml_ee,
                            pfml_er,
                            suta_bps,
                            suta_cap,
                            if has_income { 1 } else { 0 },
                            now,
                        ],
                    )
                    .map_err(db_err)?;
            }
        }

        Ok(())
    }

    fn load_employee_name_and_rate(&self, employee_id: &str) -> LedgerResult<(String, String, i64)> {
        self.sqlite
            .query_row(
                "SELECT name, role_title, hourly_rate_cents FROM employees WHERE id = ?1",
                params![employee_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Employee '{}' not found", employee_id)))
    }

    fn load_raw_stubs_for_year(
        &self,
        employee_id: Option<&str>,
        year: i32,
    ) -> LedgerResult<Vec<RawStubRow>> {
        let y_start = format!("{year:04}-01-01");
        let y_end = format!("{year:04}-12-31");

        let mut rows_out: Vec<RawStubRow> = Vec::new();

        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, employee_id, employee_name, pay_date, period_start, period_end,
                            filing_status, gross_pay_cents, pre_tax_401k_cents, pre_tax_health_cents,
                            pre_tax_deductions_cents, federal_taxable_cents, federal_withholding_cents,
                            social_security_employee_cents, medicare_employee_cents,
                            additional_medicare_cents, total_employer_tax_cents, net_pay_cents,
                            pto_accrued_hours, pto_used_hours, pto_balance_after_hours,
                            journal_entry_id, created_at
                     FROM payroll_tax_runs
                     WHERE pay_date >= ?1 AND pay_date <= ?2
                       AND (?3 IS NULL OR employee_id = ?3)
                     ORDER BY pay_date ASC, created_at ASC, id ASC",
                )
                .map_err(db_err)?;

            let iter = stmt
                .query_map(params![y_start, y_end, employee_id], |r| {
                    let pay_date: String = r.get(3)?;
                    let id: String = r.get(0)?;
                    let check_number = format!(
                        "PR-{}",
                        id.chars().take(8).collect::<String>().to_uppercase()
                    );
                    Ok(RawStubRow {
                        id,
                        source_type: "PAYROLL_TAX_RUN".to_string(),
                        employee_id: r.get(1)?,
                        employee_name: r.get(2)?,
                        check_number,
                        pay_year: parse_year_from_iso(&pay_date),
                        pay_date,
                        period_start: r.get(4)?,
                        period_end: r.get(5)?,
                        filing_status: r.get(6)?,
                        gross_pay_cents: r.get(7)?,
                        pre_tax_401k_cents: r.get(8)?,
                        pre_tax_health_cents: r.get(9)?,
                        pre_tax_deductions_cents: r.get(10)?,
                        federal_taxable_cents: r.get(11)?,
                        federal_withholding_cents: r.get(12)?,
                        state_withholding_cents: 0,
                        social_security_cents: r.get(13)?,
                        medicare_cents: r.get(14)?,
                        additional_medicare_cents: r.get(15)?,
                        total_employer_tax_cents: r.get(16)?,
                        net_pay_cents: r.get(17)?,
                        pto_accrued_hours: r.get(18)?,
                        pto_used_hours: r.get(19)?,
                        pto_balance_after_hours: r.get(20)?,
                        journal_entry_id: r.get(21)?,
                        created_at: r.get(22)?,
                    })
                })
                .map_err(db_err)?;

            for item in iter {
                rows_out.push(item.map_err(db_err)?);
            }
        }

        // Also include legacy `paychecks` rows (deduping by id if ever equal)
        let existing_ids: HashMap<String, ()> =
            rows_out.iter().map(|r| (r.id.clone(), ())).collect();

        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT p.id, p.check_number, p.employee_id, p.employee_name,
                            p.pay_date, p.pay_period_start, p.pay_period_end,
                            COALESCE(e.filing_status, 'SINGLE'),
                            p.gross_pay_cents, p.federal_withholding_cents,
                            p.state_withholding_cents, p.employee_ss_cents,
                            p.employee_medicare_cents, p.employer_taxes_cents,
                            p.net_pay_cents, p.journal_entry_id, p.created_at
                     FROM paychecks p
                     LEFT JOIN employees e ON e.id = p.employee_id
                     WHERE p.pay_date >= ?1 AND p.pay_date <= ?2
                       AND (?3 IS NULL OR p.employee_id = ?3)
                     ORDER BY p.pay_date ASC, p.created_at ASC, p.id ASC",
                )
                .map_err(db_err)?;

            let iter = stmt
                .query_map(params![y_start, y_end, employee_id], |r| {
                    let pay_date: String = r.get(4)?;
                    let gross: i64 = r.get(8)?;
                    Ok(RawStubRow {
                        id: r.get(0)?,
                        source_type: "PAYCHECK".to_string(),
                        employee_id: r.get(2)?,
                        employee_name: r.get(3)?,
                        check_number: r.get(1)?,
                        pay_year: parse_year_from_iso(&pay_date),
                        pay_date,
                        period_start: r.get(5)?,
                        period_end: r.get(6)?,
                        filing_status: r.get(7)?,
                        gross_pay_cents: gross,
                        pre_tax_401k_cents: 0,
                        pre_tax_health_cents: 0,
                        pre_tax_deductions_cents: 0,
                        federal_taxable_cents: gross,
                        federal_withholding_cents: r.get(9)?,
                        state_withholding_cents: r.get(10)?,
                        social_security_cents: r.get(11)?,
                        medicare_cents: r.get(12)?,
                        additional_medicare_cents: 0,
                        total_employer_tax_cents: r.get(13)?,
                        net_pay_cents: r.get(14)?,
                        pto_accrued_hours: 0.0,
                        pto_used_hours: 0.0,
                        pto_balance_after_hours: 0.0,
                        journal_entry_id: r.get(15)?,
                        created_at: r.get(16)?,
                    })
                })
                .map_err(db_err)?;

            for item in iter {
                let row = item.map_err(db_err)?;
                if !existing_ids.contains_key(&row.id) {
                    rows_out.push(row);
                }
            }
        }

        rows_out.sort_by(|a, b| {
            a.pay_date
                .cmp(&b.pay_date)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });

        Ok(rows_out)
    }

    fn build_stubs_with_ytd(&self, raw_rows: Vec<RawStubRow>) -> LedgerResult<Vec<EmployeePayStub>> {
        // Preload role titles and active 401(k) employer match rules per employee
        let mut role_map: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare("SELECT id, role_title FROM employees")
                .map_err(db_err)?;
            let iter = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(db_err)?;
            for item in iter {
                let (id, role) = item.map_err(db_err)?;
                role_map.insert(id, role);
            }
        }

        let mut match_rule_map: HashMap<String, (String, String, i64, i64)> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT employee_id, id, name, employer_match_bps, employer_match_cap_bps
                     FROM employee_benefit_deductions
                     WHERE is_active = 1 AND UPPER(benefit_type) IN ('401K', 'ROTH_401K')
                       AND employer_match_bps > 0
                     ORDER BY created_at ASC",
                )
                .map_err(db_err)?;
            let iter = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        (
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, i64>(4)?,
                        ),
                    ))
                })
                .map_err(db_err)?;
            for item in iter {
                let (emp_id, rule) = item.map_err(db_err)?;
                match_rule_map.entry(emp_id).or_insert(rule);
            }
        }

        // Running YTD totals keyed by (employee_id, pay_year)
        #[derive(Default)]
        struct YtdAcc {
            gross: i64,
            pre_tax: i64,
            fed: i64,
            state: i64,
            ss: i64,
            medicare: i64,
            post_tax: i64,
            employer_match: i64,
            net: i64,
        }
        let mut ytd_map: HashMap<(String, i32), YtdAcc> = HashMap::new();
        let mut stubs = Vec::with_capacity(raw_rows.len());

        for r in raw_rows {
            let mut benefit_lines = Vec::new();
            let mut employer_match_cents = 0i64;

            if r.pre_tax_401k_cents > 0 {
                let (b_id, b_name, m_bps, m_cap_bps) = match_rule_map
                    .get(&r.employee_id)
                    .cloned()
                    .unwrap_or_else(|| {
                        ("401k-pretax".to_string(), "401(k) Pre-Tax".to_string(), 0, 0)
                    });
                let eligible = if m_cap_bps > 0 {
                    r.pre_tax_401k_cents
                        .min(mul_bps(r.gross_pay_cents, m_cap_bps))
                } else {
                    r.pre_tax_401k_cents
                };
                employer_match_cents = mul_bps(eligible, m_bps);
                benefit_lines.push(PayStubBenefitLine {
                    benefit_id: b_id,
                    name: b_name,
                    benefit_type: "401K".to_string(),
                    is_pre_tax: true,
                    employee_amount_cents: r.pre_tax_401k_cents,
                    employer_match_cents,
                });
            }
            if r.pre_tax_health_cents > 0 {
                benefit_lines.push(PayStubBenefitLine {
                    benefit_id: "health-pretax".to_string(),
                    name: "Pre-Tax Health Insurance".to_string(),
                    benefit_type: "HEALTH_INSURANCE".to_string(),
                    is_pre_tax: true,
                    employee_amount_cents: r.pre_tax_health_cents,
                    employer_match_cents: 0,
                });
            }

            let post_tax_deductions_cents = 0i64;
            let acc = ytd_map
                .entry((r.employee_id.clone(), r.pay_year))
                .or_default();
            acc.gross += r.gross_pay_cents;
            acc.pre_tax += r.pre_tax_deductions_cents;
            acc.fed += r.federal_withholding_cents;
            acc.state += r.state_withholding_cents;
            acc.ss += r.social_security_cents;
            acc.medicare += r.medicare_cents + r.additional_medicare_cents;
            acc.post_tax += post_tax_deductions_cents;
            acc.employer_match += employer_match_cents;
            acc.net += r.net_pay_cents;

            let role_title = role_map.get(&r.employee_id).cloned().unwrap_or_default();

            stubs.push(EmployeePayStub {
                id: r.id,
                source_type: r.source_type,
                employee_id: r.employee_id,
                employee_name: r.employee_name,
                role_title,
                check_number: r.check_number,
                pay_date: r.pay_date,
                period_start: r.period_start,
                period_end: r.period_end,
                filing_status: r.filing_status,
                pay_year: r.pay_year,
                gross_pay_cents: r.gross_pay_cents,
                pre_tax_401k_cents: r.pre_tax_401k_cents,
                pre_tax_health_cents: r.pre_tax_health_cents,
                pre_tax_deductions_cents: r.pre_tax_deductions_cents,
                federal_taxable_cents: r.federal_taxable_cents,
                federal_withholding_cents: r.federal_withholding_cents,
                state_withholding_cents: r.state_withholding_cents,
                social_security_cents: r.social_security_cents,
                medicare_cents: r.medicare_cents,
                additional_medicare_cents: r.additional_medicare_cents,
                post_tax_deductions_cents,
                employer_match_cents,
                total_employer_tax_cents: r.total_employer_tax_cents,
                net_pay_cents: r.net_pay_cents,
                ytd_gross_cents: acc.gross,
                ytd_pre_tax_deductions_cents: acc.pre_tax,
                ytd_federal_withholding_cents: acc.fed,
                ytd_state_withholding_cents: acc.state,
                ytd_social_security_cents: acc.ss,
                ytd_medicare_cents: acc.medicare,
                ytd_post_tax_deductions_cents: acc.post_tax,
                ytd_employer_match_cents: acc.employer_match,
                ytd_net_pay_cents: acc.net,
                pto_accrued_hours: r.pto_accrued_hours,
                pto_used_hours: r.pto_used_hours,
                pto_balance_after_hours: r.pto_balance_after_hours,
                journal_entry_id: r.journal_entry_id,
                benefit_lines,
            });
        }

        Ok(stubs)
    }

    // ---------------------------------------------------------------------
    // 1. Employee Pay Stubs (Current + YTD)
    // ---------------------------------------------------------------------

    pub fn get_employee_pay_stub(&self, payroll_run_id: &str) -> LedgerResult<EmployeePayStub> {
        self.ensure_payroll_timesheets_tables()?;
        let target_id = payroll_run_id.trim();

        // Determine employee_id and year from payroll_tax_runs, falling back to paychecks
        let lookup: Option<(String, String)> = self
            .sqlite
            .query_row(
                "SELECT employee_id, pay_date FROM payroll_tax_runs WHERE id = ?1",
                params![target_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;

        let (emp_id, pay_date) = match lookup {
            Some(pair) => pair,
            None => self
                .sqlite
                .query_row(
                    "SELECT employee_id, pay_date FROM paychecks WHERE id = ?1",
                    params![target_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| {
                    LedgerError::NotFound(format!("Payroll run or paycheck '{}' not found", target_id))
                })?,
        };

        let year = parse_year_from_iso(&pay_date);
        let raw_rows = self.load_raw_stubs_for_year(Some(&emp_id), year)?;
        let stubs = self.build_stubs_with_ytd(raw_rows)?;
        stubs
            .into_iter()
            .find(|s| s.id == target_id)
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Pay stub '{}' could not be built", target_id))
            })
    }

    pub fn list_employee_pay_stubs(
        &self,
        employee_id: Option<&str>,
        year: i32,
    ) -> LedgerResult<Vec<EmployeePayStub>> {
        self.ensure_payroll_timesheets_tables()?;
        let emp_filter = employee_id
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        let raw_rows = self.load_raw_stubs_for_year(emp_filter, year)?;
        let mut stubs = self.build_stubs_with_ytd(raw_rows)?;
        stubs.sort_by(|a, b| b.pay_date.cmp(&a.pay_date).then_with(|| b.id.cmp(&a.id)));
        Ok(stubs)
    }

    // ---------------------------------------------------------------------
    // 2. Weekly Timesheet Grid (Mon–Sun Matrix)
    // ---------------------------------------------------------------------

    pub fn get_weekly_timesheet(
        &self,
        employee_id: &str,
        week_start_date: &str,
    ) -> LedgerResult<WeeklyTimesheetReport> {
        self.ensure_payroll_timesheets_tables()?;
        let start = validate_iso_date(week_start_date)?;
        let week_start = start.format("%Y-%m-%d").to_string();
        let week_end = (start + Duration::days(6)).format("%Y-%m-%d").to_string();
        let emp_id = employee_id.trim();
        let (employee_name, _, emp_hourly_rate) = self.load_employee_name_and_rate(emp_id)?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT w.id, w.employee_id, w.week_start_date, w.line_order,
                        w.customer_id, COALESCE(c.name, ''),
                        w.service_item_id, COALESCE(i.name, ''),
                        w.description, w.hourly_rate_cents, w.is_billable,
                        w.mon_hours, w.tue_hours, w.wed_hours, w.thu_hours,
                        w.fri_hours, w.sat_hours, w.sun_hours,
                        w.status, w.synced_at
                 FROM weekly_timesheet_rows w
                 LEFT JOIN customers c ON c.id = w.customer_id
                 LEFT JOIN items i ON i.id = w.service_item_id
                 WHERE w.employee_id = ?1 AND w.week_start_date = ?2
                 ORDER BY w.line_order ASC, w.created_at ASC",
            )
            .map_err(db_err)?;

        let rows_iter = stmt
            .query_map(params![emp_id, week_start], |r| {
                let mon: f64 = r.get(11)?;
                let tue: f64 = r.get(12)?;
                let wed: f64 = r.get(13)?;
                let thu: f64 = r.get(14)?;
                let fri: f64 = r.get(15)?;
                let sat: f64 = r.get(16)?;
                let sun: f64 = r.get(17)?;
                let row_total = round_hours(mon + tue + wed + thu + fri + sat + sun);
                Ok(WeeklyTimesheetRow {
                    id: r.get(0)?,
                    employee_id: r.get(1)?,
                    week_start_date: r.get(2)?,
                    line_order: r.get(3)?,
                    customer_id: r.get(4)?,
                    customer_name: r.get(5)?,
                    service_item_id: r.get(6)?,
                    service_item_name: r.get(7)?,
                    description: r.get(8)?,
                    hourly_rate_cents: r.get(9)?,
                    is_billable: r.get::<_, i64>(10)? != 0,
                    mon_hours: mon,
                    tue_hours: tue,
                    wed_hours: wed,
                    thu_hours: thu,
                    fri_hours: fri,
                    sat_hours: sat,
                    sun_hours: sun,
                    row_total_hours: row_total,
                    status: r.get(18)?,
                    synced_at: r.get(19)?,
                })
            })
            .map_err(db_err)?;

        let mut rows = Vec::new();
        let mut daily_totals = [0.0f64; 7];
        let mut billable_hours = 0.0f64;
        let mut non_billable_hours = 0.0f64;
        let mut estimated_billable_cents = 0i64;
        let mut all_approved = true;

        for item in rows_iter {
            let row = item.map_err(db_err)?;
            daily_totals[0] = round_hours(daily_totals[0] + row.mon_hours);
            daily_totals[1] = round_hours(daily_totals[1] + row.tue_hours);
            daily_totals[2] = round_hours(daily_totals[2] + row.wed_hours);
            daily_totals[3] = round_hours(daily_totals[3] + row.thu_hours);
            daily_totals[4] = round_hours(daily_totals[4] + row.fri_hours);
            daily_totals[5] = round_hours(daily_totals[5] + row.sat_hours);
            daily_totals[6] = round_hours(daily_totals[6] + row.sun_hours);
            if row.is_billable {
                billable_hours = round_hours(billable_hours + row.row_total_hours);
                let rate = if row.hourly_rate_cents > 0 {
                    row.hourly_rate_cents
                } else {
                    emp_hourly_rate
                };
                estimated_billable_cents += (row.row_total_hours * rate as f64).round() as i64;
            } else {
                non_billable_hours = round_hours(non_billable_hours + row.row_total_hours);
            }
            if row.status != "APPROVED" {
                all_approved = false;
            }
            rows.push(row);
        }

        let total_hours = round_hours(billable_hours + non_billable_hours);
        let regular_hours = round_hours(total_hours.min(40.0));
        let overtime_hours = round_hours((total_hours - 40.0).max(0.0));
        let status = if !rows.is_empty() && all_approved {
            "APPROVED".to_string()
        } else {
            "DRAFT".to_string()
        };

        Ok(WeeklyTimesheetReport {
            employee_id: emp_id.to_string(),
            employee_name,
            week_start_date: week_start,
            week_end_date: week_end,
            status,
            rows,
            daily_totals,
            total_hours,
            billable_hours,
            non_billable_hours,
            regular_hours,
            overtime_hours,
            estimated_billable_cents,
        })
    }

    pub fn save_weekly_timesheet_rows(
        &mut self,
        employee_id: &str,
        week_start_date: &str,
        rows: Vec<WeeklyTimesheetRowInput>,
    ) -> LedgerResult<WeeklyTimesheetReport> {
        self.ensure_payroll_timesheets_tables()?;
        let start = validate_iso_date(week_start_date)?;
        let week_start = start.format("%Y-%m-%d").to_string();
        let emp_id = employee_id.trim().to_string();
        let _ = self.load_employee_name_and_rate(&emp_id)?;

        // Reject edits to an already-approved week to prevent drift vs synced time_entries
        let approved_count: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM weekly_timesheet_rows
                 WHERE employee_id = ?1 AND week_start_date = ?2 AND status = 'APPROVED'",
                params![emp_id, week_start],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if approved_count > 0 {
            return Err(LedgerError::Validation(format!(
                "Weekly timesheet for {} is already approved and synced",
                week_start
            )));
        }

        // Validate inputs before touching DB
        let mut validated = Vec::with_capacity(rows.len());
        for (idx, row) in rows.into_iter().enumerate() {
            if row.hourly_rate_cents < 0 {
                return Err(LedgerError::Validation(
                    "Hourly rate cannot be negative".to_string(),
                ));
            }
            let mon = validate_day_hours("Monday", row.mon_hours)?;
            let tue = validate_day_hours("Tuesday", row.tue_hours)?;
            let wed = validate_day_hours("Wednesday", row.wed_hours)?;
            let thu = validate_day_hours("Thursday", row.thu_hours)?;
            let fri = validate_day_hours("Friday", row.fri_hours)?;
            let sat = validate_day_hours("Saturday", row.sat_hours)?;
            let sun = validate_day_hours("Sunday", row.sun_hours)?;
            let cust_id = row
                .customer_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let item_id = row
                .service_item_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let row_id = row
                .id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            validated.push((
                row_id,
                idx as i64,
                cust_id,
                item_id,
                row.description.trim().to_string(),
                row.hourly_rate_cents,
                row.is_billable,
                mon,
                tue,
                wed,
                thu,
                fri,
                sat,
                sun,
            ));
        }

        let now = Utc::now().to_rfc3339();
        let tx = self.sqlite.transaction().map_err(db_err)?;
        tx.execute(
            "DELETE FROM weekly_timesheet_rows
             WHERE employee_id = ?1 AND week_start_date = ?2 AND status = 'DRAFT'",
            params![emp_id, week_start],
        )
        .map_err(db_err)?;

        for (id, line_order, cust_id, item_id, desc, rate, billable, mon, tue, wed, thu, fri, sat, sun) in
            validated
        {
            tx.execute(
                "INSERT INTO weekly_timesheet_rows (
                    id, employee_id, week_start_date, line_order, customer_id,
                    service_item_id, description, hourly_rate_cents, is_billable,
                    mon_hours, tue_hours, wed_hours, thu_hours, fri_hours, sat_hours, sun_hours,
                    status, synced_at, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9,
                    ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                    'DRAFT', NULL, ?17, ?17
                )",
                params![
                    id,
                    emp_id,
                    week_start,
                    line_order,
                    cust_id,
                    item_id,
                    desc,
                    rate,
                    if billable { 1 } else { 0 },
                    mon,
                    tue,
                    wed,
                    thu,
                    fri,
                    sat,
                    sun,
                    now,
                ],
            )
            .map_err(db_err)?;
        }
        tx.commit().map_err(db_err)?;

        self.get_weekly_timesheet(&emp_id, &week_start)
    }

    pub fn approve_and_sync_weekly_timesheet(
        &mut self,
        employee_id: &str,
        week_start_date: &str,
    ) -> LedgerResult<WeeklyTimesheetSyncResult> {
        self.ensure_payroll_timesheets_tables()?;
        let start = validate_iso_date(week_start_date)?;
        let week_start = start.format("%Y-%m-%d").to_string();
        let week_end = (start + Duration::days(6)).format("%Y-%m-%d").to_string();
        let emp_id = employee_id.trim().to_string();
        let (employee_name, _, emp_hourly_rate) = self.load_employee_name_and_rate(&emp_id)?;

        let report = self.get_weekly_timesheet(&emp_id, &week_start)?;
        if report.rows.is_empty() {
            return Err(LedgerError::Validation(
                "Cannot approve an empty weekly timesheet".to_string(),
            ));
        }
        if report.status == "APPROVED" {
            return Err(LedgerError::Validation(format!(
                "Weekly timesheet for {} is already approved and synced",
                week_start
            )));
        }

        // Validate every row with logged hours has a valid customer_id (required by time_entries FK)
        for row in &report.rows {
            if row.row_total_hours > 0.0 {
                let cid = row.customer_id.as_deref().ok_or_else(|| {
                    LedgerError::Validation(format!(
                        "Timesheet row '{}' requires a customer to sync into time_entries",
                        if row.description.is_empty() {
                            &row.id
                        } else {
                            &row.description
                        }
                    ))
                })?;
                let exists: Option<String> = self
                    .sqlite
                    .query_row(
                        "SELECT id FROM customers WHERE id = ?1",
                        params![cid],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(db_err)?;
                if exists.is_none() {
                    return Err(LedgerError::NotFound(format!("Customer '{}' not found", cid)));
                }
            }
        }

        let now = Utc::now().to_rfc3339();
        let mut created_ids = Vec::new();
        let tx = self.sqlite.transaction().map_err(db_err)?;

        for row in &report.rows {
            if row.status == "APPROVED" {
                continue;
            }
            let days = [
                row.mon_hours,
                row.tue_hours,
                row.wed_hours,
                row.thu_hours,
                row.fri_hours,
                row.sat_hours,
                row.sun_hours,
            ];
            let rate_cents = if row.hourly_rate_cents > 0 {
                row.hourly_rate_cents
            } else {
                emp_hourly_rate
            };
            let billing_status = if row.is_billable {
                "UNBILLED"
            } else {
                "NON_BILLABLE"
            };
            let is_billable_int = if row.is_billable { 1 } else { 0 };

            for (day_idx, hrs) in days.iter().enumerate() {
                if *hrs <= 0.0 {
                    continue;
                }
                let duration_minutes = (*hrs * 60.0).round() as i64;
                if duration_minutes <= 0 {
                    continue;
                }
                let activity_date = (start + Duration::days(day_idx as i64))
                    .format("%Y-%m-%d")
                    .to_string();
                let entry_id = Uuid::new_v4().to_string();
                let cid = row.customer_id.as_deref().unwrap_or("");
                let desc = if row.description.is_empty() {
                    format!("Weekly timesheet ({})", week_start)
                } else {
                    row.description.clone()
                };

                tx.execute(
                    "INSERT INTO time_entries (
                        id, activity_date, worker_name, customer_id, service_item_id,
                        description, duration_minutes, hourly_rate_cents, is_billable,
                        billing_status, invoice_id, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11)",
                    params![
                        entry_id,
                        activity_date,
                        employee_name,
                        cid,
                        row.service_item_id,
                        desc,
                        duration_minutes,
                        rate_cents,
                        is_billable_int,
                        billing_status,
                        now,
                    ],
                )
                .map_err(db_err)?;
                created_ids.push(entry_id);
            }
        }

        tx.execute(
            "UPDATE weekly_timesheet_rows
             SET status = 'APPROVED', synced_at = ?1, updated_at = ?1
             WHERE employee_id = ?2 AND week_start_date = ?3",
            params![now, emp_id, week_start],
        )
        .map_err(db_err)?;

        tx.commit().map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "WEEKLY_TIMESHEET_APPROVED",
            "WEEKLY_TIMESHEET",
            &format!("{}:{}", emp_id, week_start),
            &format!(
                "Approved & synced {} time entries ({:.2}h total, {:.2}h reg, {:.2}h OT) for {}",
                created_ids.len(),
                report.total_hours,
                report.regular_hours,
                report.overtime_hours,
                employee_name
            ),
        )?;

        Ok(WeeklyTimesheetSyncResult {
            employee_id: emp_id,
            employee_name,
            week_start_date: week_start,
            week_end_date: week_end,
            synced_entry_count: created_ids.len(),
            created_time_entry_ids: created_ids,
            total_hours: report.total_hours,
            regular_hours: report.regular_hours,
            overtime_hours: report.overtime_hours,
            billable_hours: report.billable_hours,
            non_billable_hours: report.non_billable_hours,
        })
    }

    // ---------------------------------------------------------------------
    // 3. Benefits, 401(k) Match, Garnishments, State Tax & Workers' Comp
    // ---------------------------------------------------------------------

    pub fn list_employee_benefits(
        &self,
        employee_id: Option<&str>,
    ) -> LedgerResult<Vec<EmployeeBenefitDeduction>> {
        self.ensure_payroll_timesheets_tables()?;
        let emp_filter = employee_id
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT b.id, b.employee_id, COALESCE(e.name, ''), b.name, b.benefit_type,
                        b.calc_mode, b.amount_cents, b.rate_bps, b.is_pre_tax,
                        b.employer_match_bps, b.employer_match_cap_bps,
                        b.annual_cap_cents, b.ytd_deducted_cents, b.is_active,
                        b.notes, b.created_at, b.updated_at
                 FROM employee_benefit_deductions b
                 LEFT JOIN employees e ON e.id = b.employee_id
                 WHERE (?1 IS NULL OR b.employee_id = ?1)
                 ORDER BY e.name ASC, b.is_pre_tax DESC, b.name ASC",
            )
            .map_err(db_err)?;

        let iter = stmt
            .query_map(params![emp_filter], |r| {
                Ok(EmployeeBenefitDeduction {
                    id: r.get(0)?,
                    employee_id: r.get(1)?,
                    employee_name: r.get(2)?,
                    name: r.get(3)?,
                    benefit_type: r.get(4)?,
                    calc_mode: r.get(5)?,
                    amount_cents: r.get(6)?,
                    rate_bps: r.get(7)?,
                    is_pre_tax: r.get::<_, i64>(8)? != 0,
                    employer_match_bps: r.get(9)?,
                    employer_match_cap_bps: r.get(10)?,
                    annual_cap_cents: r.get(11)?,
                    ytd_deducted_cents: r.get(12)?,
                    is_active: r.get::<_, i64>(13)? != 0,
                    notes: r.get(14)?,
                    created_at: r.get(15)?,
                    updated_at: r.get(16)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for item in iter {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn upsert_employee_benefit(
        &mut self,
        input: UpsertEmployeeBenefitInput,
    ) -> LedgerResult<EmployeeBenefitDeduction> {
        self.ensure_payroll_timesheets_tables()?;
        let emp_id = input.employee_id.trim().to_string();
        let _ = self.load_employee_name_and_rate(&emp_id)?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Benefit/deduction name is required".to_string(),
            ));
        }
        let calc_mode = input.calc_mode.trim().to_uppercase();
        if calc_mode != "FIXED_CENTS" && calc_mode != "PERCENT_GROSS" {
            return Err(LedgerError::Validation(
                "calc_mode must be FIXED_CENTS or PERCENT_GROSS".to_string(),
            ));
        }
        if input.amount_cents < 0
            || input.rate_bps < 0
            || input.employer_match_bps < 0
            || input.employer_match_cap_bps < 0
            || input.annual_cap_cents < 0
            || input.ytd_deducted_cents < 0
        {
            return Err(LedgerError::Validation(
                "Benefit amounts, rates, and caps cannot be negative".to_string(),
            ));
        }

        let benefit_type = input.benefit_type.trim().to_uppercase();
        let now = Utc::now().to_rfc3339();
        let id = input
            .id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM employee_benefit_deductions WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;

        if exists.is_some() {
            self.sqlite
                .execute(
                    "UPDATE employee_benefit_deductions
                     SET employee_id = ?1, name = ?2, benefit_type = ?3, calc_mode = ?4,
                         amount_cents = ?5, rate_bps = ?6, is_pre_tax = ?7,
                         employer_match_bps = ?8, employer_match_cap_bps = ?9,
                         annual_cap_cents = ?10, ytd_deducted_cents = ?11,
                         is_active = ?12, notes = ?13, updated_at = ?14
                     WHERE id = ?15",
                    params![
                        emp_id,
                        name,
                        benefit_type,
                        calc_mode,
                        input.amount_cents,
                        input.rate_bps,
                        if input.is_pre_tax { 1 } else { 0 },
                        input.employer_match_bps,
                        input.employer_match_cap_bps,
                        input.annual_cap_cents,
                        input.ytd_deducted_cents,
                        if input.is_active { 1 } else { 0 },
                        input.notes.trim(),
                        now,
                        id,
                    ],
                )
                .map_err(db_err)?;
        } else {
            self.sqlite
                .execute(
                    "INSERT INTO employee_benefit_deductions (
                        id, employee_id, name, benefit_type, calc_mode, amount_cents,
                        rate_bps, is_pre_tax, employer_match_bps, employer_match_cap_bps,
                        annual_cap_cents, ytd_deducted_cents, is_active, notes,
                        created_at, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)",
                    params![
                        id,
                        emp_id,
                        name,
                        benefit_type,
                        calc_mode,
                        input.amount_cents,
                        input.rate_bps,
                        if input.is_pre_tax { 1 } else { 0 },
                        input.employer_match_bps,
                        input.employer_match_cap_bps,
                        input.annual_cap_cents,
                        input.ytd_deducted_cents,
                        if input.is_active { 1 } else { 0 },
                        input.notes.trim(),
                        now,
                    ],
                )
                .map_err(db_err)?;
        }

        self.list_employee_benefits(Some(&emp_id))?
            .into_iter()
            .find(|b| b.id == id)
            .ok_or_else(|| LedgerError::NotFound("Benefit deduction missing after upsert".to_string()))
    }

    pub fn delete_employee_benefit(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_payroll_timesheets_tables()?;
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM employee_benefit_deductions WHERE id = ?1",
                params![id.trim()],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "Employee benefit '{}' not found",
                id.trim()
            )));
        }
        Ok(())
    }

    pub fn list_state_payroll_tax_rates(&self) -> LedgerResult<Vec<StatePayrollTaxRate>> {
        self.ensure_payroll_timesheets_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT state_code, state_name, income_tax_bps, sdi_rate_bps,
                        sdi_wage_cap_cents, pfml_employee_bps, pfml_employer_bps,
                        suta_rate_bps, suta_wage_cap_cents, has_state_income_tax, updated_at
                 FROM state_payroll_tax_rates
                 ORDER BY state_code ASC",
            )
            .map_err(db_err)?;

        let iter = stmt
            .query_map([], |r| {
                Ok(StatePayrollTaxRate {
                    state_code: r.get(0)?,
                    state_name: r.get(1)?,
                    income_tax_bps: r.get(2)?,
                    sdi_rate_bps: r.get(3)?,
                    sdi_wage_cap_cents: r.get(4)?,
                    pfml_employee_bps: r.get(5)?,
                    pfml_employer_bps: r.get(6)?,
                    suta_rate_bps: r.get(7)?,
                    suta_wage_cap_cents: r.get(8)?,
                    has_state_income_tax: r.get::<_, i64>(9)? != 0,
                    updated_at: r.get(10)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for item in iter {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn upsert_state_payroll_tax_rate(
        &mut self,
        input: UpsertStatePayrollTaxRateInput,
    ) -> LedgerResult<StatePayrollTaxRate> {
        self.ensure_payroll_timesheets_tables()?;
        let code = input.state_code.trim().to_uppercase();
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(LedgerError::Validation(
                "state_code must be a 2-letter US state abbreviation".to_string(),
            ));
        }
        let name = input.state_name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "state_name is required".to_string(),
            ));
        }
        if input.income_tax_bps < 0
            || input.sdi_rate_bps < 0
            || input.sdi_wage_cap_cents < 0
            || input.pfml_employee_bps < 0
            || input.pfml_employer_bps < 0
            || input.suta_rate_bps < 0
            || input.suta_wage_cap_cents < 0
        {
            return Err(LedgerError::Validation(
                "State tax rates and wage caps cannot be negative".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO state_payroll_tax_rates (
                    state_code, state_name, income_tax_bps, sdi_rate_bps,
                    sdi_wage_cap_cents, pfml_employee_bps, pfml_employer_bps,
                    suta_rate_bps, suta_wage_cap_cents, has_state_income_tax, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(state_code) DO UPDATE SET
                    state_name = excluded.state_name,
                    income_tax_bps = excluded.income_tax_bps,
                    sdi_rate_bps = excluded.sdi_rate_bps,
                    sdi_wage_cap_cents = excluded.sdi_wage_cap_cents,
                    pfml_employee_bps = excluded.pfml_employee_bps,
                    pfml_employer_bps = excluded.pfml_employer_bps,
                    suta_rate_bps = excluded.suta_rate_bps,
                    suta_wage_cap_cents = excluded.suta_wage_cap_cents,
                    has_state_income_tax = excluded.has_state_income_tax,
                    updated_at = excluded.updated_at",
                params![
                    code,
                    name,
                    input.income_tax_bps,
                    input.sdi_rate_bps,
                    input.sdi_wage_cap_cents,
                    input.pfml_employee_bps,
                    input.pfml_employer_bps,
                    input.suta_rate_bps,
                    input.suta_wage_cap_cents,
                    if input.has_state_income_tax { 1 } else { 0 },
                    now,
                ],
            )
            .map_err(db_err)?;

        Ok(StatePayrollTaxRate {
            state_code: code,
            state_name: name,
            income_tax_bps: input.income_tax_bps,
            sdi_rate_bps: input.sdi_rate_bps,
            sdi_wage_cap_cents: input.sdi_wage_cap_cents,
            pfml_employee_bps: input.pfml_employee_bps,
            pfml_employer_bps: input.pfml_employer_bps,
            suta_rate_bps: input.suta_rate_bps,
            suta_wage_cap_cents: input.suta_wage_cap_cents,
            has_state_income_tax: input.has_state_income_tax,
            updated_at: now,
        })
    }

    pub fn calculate_payroll_benefits_and_state_tax(
        &self,
        employee_id: &str,
        gross_cents: i64,
        state_code: &str,
    ) -> LedgerResult<BenefitsAndStateTaxResult> {
        self.ensure_payroll_timesheets_tables()?;
        if gross_cents < 0 {
            return Err(LedgerError::Validation(
                "gross_cents cannot be negative".to_string(),
            ));
        }
        let emp_id = employee_id.trim();
        let _ = self.load_employee_name_and_rate(emp_id)?;
        let st_code = state_code.trim().to_uppercase();

        let rate = self
            .sqlite
            .query_row(
                "SELECT state_code, state_name, income_tax_bps, sdi_rate_bps,
                        sdi_wage_cap_cents, pfml_employee_bps, pfml_employer_bps,
                        suta_rate_bps, suta_wage_cap_cents, has_state_income_tax, updated_at
                 FROM state_payroll_tax_rates
                 WHERE state_code = ?1",
                params![st_code],
                |r| {
                    Ok(StatePayrollTaxRate {
                        state_code: r.get(0)?,
                        state_name: r.get(1)?,
                        income_tax_bps: r.get(2)?,
                        sdi_rate_bps: r.get(3)?,
                        sdi_wage_cap_cents: r.get(4)?,
                        pfml_employee_bps: r.get(5)?,
                        pfml_employer_bps: r.get(6)?,
                        suta_rate_bps: r.get(7)?,
                        suta_wage_cap_cents: r.get(8)?,
                        has_state_income_tax: r.get::<_, i64>(9)? != 0,
                        updated_at: r.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("State payroll tax rate '{}' not found", st_code))
            })?;

        let benefits = self.list_employee_benefits(Some(emp_id))?;
        let mut remaining_gross = gross_cents;
        let mut pre_tax_deductions_cents = 0i64;
        let mut post_tax_deductions_cents = 0i64;
        let mut garnishments_cents = 0i64;
        let mut employer_match_cents = 0i64;
        let mut benefit_lines = Vec::new();

        // Sort so pre-tax apply first, then post-tax, then garnishments
        let mut active: Vec<EmployeeBenefitDeduction> =
            benefits.into_iter().filter(|b| b.is_active).collect();
        active.sort_by_key(|b| {
            if b.is_pre_tax {
                0
            } else if b.benefit_type == "GARNISHMENT" {
                2
            } else {
                1
            }
        });

        for b in active {
            let raw_deduction = if b.calc_mode == "PERCENT_GROSS" {
                mul_bps(gross_cents, b.rate_bps)
            } else {
                b.amount_cents
            };

            let (capped_deduction, cap_limited) = if b.annual_cap_cents > 0 {
                let remaining_cap = (b.annual_cap_cents - b.ytd_deducted_cents.max(0)).max(0);
                let limited = raw_deduction > remaining_cap;
                (raw_deduction.min(remaining_cap), limited)
            } else {
                (raw_deduction, false)
            };

            let ee_deduction = capped_deduction.min(remaining_gross);
            remaining_gross -= ee_deduction;

            let match_amt = if b.employer_match_bps > 0 && ee_deduction > 0 {
                let eligible = if b.employer_match_cap_bps > 0 {
                    ee_deduction.min(mul_bps(gross_cents, b.employer_match_cap_bps))
                } else {
                    ee_deduction
                };
                mul_bps(eligible, b.employer_match_bps)
            } else {
                0
            };
            employer_match_cents += match_amt;

            if b.is_pre_tax {
                pre_tax_deductions_cents += ee_deduction;
            } else if b.benefit_type == "GARNISHMENT" {
                garnishments_cents += ee_deduction;
            } else {
                post_tax_deductions_cents += ee_deduction;
            }

            benefit_lines.push(BenefitCalcLine {
                benefit_id: b.id,
                name: b.name,
                benefit_type: b.benefit_type,
                is_pre_tax: b.is_pre_tax,
                employee_deduction_cents: ee_deduction,
                employer_match_cents: match_amt,
                cap_limited,
            });
        }

        // Current-year YTD gross for wage-cap checks (SDI / SUTA)
        let cur_year = Utc::now().year();
        let y_start = format!("{cur_year:04}-01-01");
        let y_end = format!("{cur_year:04}-12-31");
        let ytd_runs: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(gross_pay_cents), 0)
                 FROM payroll_tax_runs
                 WHERE employee_id = ?1 AND pay_date >= ?2 AND pay_date <= ?3",
                params![emp_id, y_start, y_end],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let ytd_checks: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(gross_pay_cents), 0)
                 FROM paychecks
                 WHERE employee_id = ?1 AND pay_date >= ?2 AND pay_date <= ?3",
                params![emp_id, y_start, y_end],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let ytd_gross_before = ytd_runs + ytd_checks;

        let state_taxable_wages_cents = (gross_cents - pre_tax_deductions_cents).max(0);
        let state_income_tax_cents = if rate.has_state_income_tax {
            mul_bps(state_taxable_wages_cents, rate.income_tax_bps)
        } else {
            0
        };
        let sdi_taxable = taxable_under_cap(ytd_gross_before, gross_cents, rate.sdi_wage_cap_cents);
        let state_sdi_cents = mul_bps(sdi_taxable, rate.sdi_rate_bps);
        let state_pfml_employee_cents = mul_bps(gross_cents, rate.pfml_employee_bps);
        let state_pfml_employer_cents = mul_bps(gross_cents, rate.pfml_employer_bps);
        let suta_taxable =
            taxable_under_cap(ytd_gross_before, gross_cents, rate.suta_wage_cap_cents);
        let state_suta_employer_cents = mul_bps(suta_taxable, rate.suta_rate_bps);

        let total_state_employee_tax_cents =
            state_income_tax_cents + state_sdi_cents + state_pfml_employee_cents;
        let total_state_employer_tax_cents = state_pfml_employer_cents + state_suta_employer_cents;

        let total_employee_deductions_cents = pre_tax_deductions_cents
            + post_tax_deductions_cents
            + garnishments_cents
            + total_state_employee_tax_cents;
        let estimated_net_after_benefits_and_state_cents =
            (gross_cents - total_employee_deductions_cents).max(0);

        Ok(BenefitsAndStateTaxResult {
            employee_id: emp_id.to_string(),
            state_code: st_code,
            gross_cents,
            pre_tax_deductions_cents,
            state_taxable_wages_cents,
            post_tax_deductions_cents,
            garnishments_cents,
            employer_match_cents,
            state_income_tax_cents,
            state_sdi_cents,
            state_pfml_employee_cents,
            state_pfml_employer_cents,
            state_suta_employer_cents,
            total_state_employee_tax_cents,
            total_state_employer_tax_cents,
            total_employee_deductions_cents,
            estimated_net_after_benefits_and_state_cents,
            benefit_lines,
        })
    }

    pub fn list_workers_comp_classes(&self) -> LedgerResult<Vec<WorkersCompClass>> {
        self.ensure_payroll_timesheets_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT class_code, description, rate_per_100_cents, rate_bps,
                        experience_mod_bps, is_active, updated_at
                 FROM workers_comp_classes
                 ORDER BY class_code ASC",
            )
            .map_err(db_err)?;

        let iter = stmt
            .query_map([], |r| {
                Ok(WorkersCompClass {
                    class_code: r.get(0)?,
                    description: r.get(1)?,
                    rate_per_100_cents: r.get(2)?,
                    rate_bps: r.get(3)?,
                    experience_mod_bps: r.get(4)?,
                    is_active: r.get::<_, i64>(5)? != 0,
                    updated_at: r.get(6)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for item in iter {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn upsert_workers_comp_class(
        &mut self,
        input: UpsertWorkersCompClassInput,
    ) -> LedgerResult<WorkersCompClass> {
        self.ensure_payroll_timesheets_tables()?;
        let code = input.class_code.trim().to_uppercase();
        if code.is_empty() {
            return Err(LedgerError::Validation(
                "Workers' Comp class_code is required".to_string(),
            ));
        }
        if input.rate_per_100_cents < 0 || input.experience_mod_bps <= 0 {
            return Err(LedgerError::Validation(
                "Workers' Comp rate must be >= 0 and experience_mod_bps must be > 0".to_string(),
            ));
        }
        let desc = input.description.trim().to_string();
        let rate_bps = input.rate_per_100_cents;
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO workers_comp_classes (
                    class_code, description, rate_per_100_cents, rate_bps,
                    experience_mod_bps, is_active, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(class_code) DO UPDATE SET
                    description = excluded.description,
                    rate_per_100_cents = excluded.rate_per_100_cents,
                    rate_bps = excluded.rate_bps,
                    experience_mod_bps = excluded.experience_mod_bps,
                    is_active = excluded.is_active,
                    updated_at = excluded.updated_at",
                params![
                    code,
                    desc,
                    input.rate_per_100_cents,
                    rate_bps,
                    input.experience_mod_bps,
                    if input.is_active { 1 } else { 0 },
                    now,
                ],
            )
            .map_err(db_err)?;

        Ok(WorkersCompClass {
            class_code: code,
            description: desc,
            rate_per_100_cents: input.rate_per_100_cents,
            rate_bps,
            experience_mod_bps: input.experience_mod_bps,
            is_active: input.is_active,
            updated_at: now,
        })
    }

    pub fn assign_employee_workers_comp(
        &mut self,
        employee_id: &str,
        class_code: &str,
    ) -> LedgerResult<()> {
        self.ensure_payroll_timesheets_tables()?;
        let emp_id = employee_id.trim();
        let _ = self.load_employee_name_and_rate(emp_id)?;
        let code = class_code.trim().to_uppercase();
        let exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT class_code FROM workers_comp_classes WHERE class_code = ?1",
                params![code],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if exists.is_none() {
            return Err(LedgerError::NotFound(format!(
                "Workers' Comp class '{}' not found",
                code
            )));
        }

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO employee_workers_comp_map (employee_id, class_code, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(employee_id) DO UPDATE SET
                     class_code = excluded.class_code,
                     updated_at = excluded.updated_at",
                params![emp_id, code, now],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn get_workers_comp_report(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<WorkersCompReport> {
        self.ensure_payroll_timesheets_tables()?;
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;

        // Aggregate gross payroll per employee from both payroll_tax_runs and paychecks
        let mut payroll_by_emp: BTreeMap<String, (String, i64)> = BTreeMap::new();

        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT employee_id, employee_name, COALESCE(SUM(gross_pay_cents), 0)
                     FROM payroll_tax_runs
                     WHERE pay_date >= ?1 AND pay_date <= ?2
                     GROUP BY employee_id, employee_name",
                )
                .map_err(db_err)?;
            let iter = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            for item in iter {
                let (eid, ename, gross) = item.map_err(db_err)?;
                let entry = payroll_by_emp.entry(eid).or_insert((ename, 0));
                entry.1 += gross;
            }
        }

        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT employee_id, employee_name, COALESCE(SUM(gross_pay_cents), 0)
                     FROM paychecks
                     WHERE pay_date >= ?1 AND pay_date <= ?2
                     GROUP BY employee_id, employee_name",
                )
                .map_err(db_err)?;
            let iter = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            for item in iter {
                let (eid, ename, gross) = item.map_err(db_err)?;
                let entry = payroll_by_emp.entry(eid).or_insert((ename, 0));
                entry.1 += gross;
            }
        }

        let mut class_map: HashMap<String, WorkersCompClass> = HashMap::new();
        for c in self.list_workers_comp_classes()? {
            class_map.insert(c.class_code.clone(), c);
        }

        let mut emp_class_map: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare("SELECT employee_id, class_code FROM employee_workers_comp_map")
                .map_err(db_err)?;
            let iter = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(db_err)?;
            for item in iter {
                let (eid, code) = item.map_err(db_err)?;
                emp_class_map.insert(eid, code);
            }
        }

        let mut employee_rows = Vec::new();
        let mut class_totals: BTreeMap<String, (usize, i64, i64)> = BTreeMap::new();
        let mut total_payroll_cents = 0i64;
        let mut total_premium_cents = 0i64;

        for (eid, (ename, gross)) in payroll_by_emp {
            let class_code = emp_class_map
                .get(&eid)
                .cloned()
                .unwrap_or_else(|| "UNASSIGNED".to_string());
            let (rate_per_100, exp_mod) = class_map
                .get(&class_code)
                .map(|c| (c.rate_per_100_cents, c.experience_mod_bps))
                .unwrap_or((0, 10_000));
            let base_premium = mul_bps(gross, rate_per_100);
            let premium_cents = mul_bps(base_premium, exp_mod);

            total_payroll_cents += gross;
            total_premium_cents += premium_cents;

            let agg = class_totals.entry(class_code.clone()).or_insert((0, 0, 0));
            agg.0 += 1;
            agg.1 += gross;
            agg.2 += premium_cents;

            employee_rows.push(WorkersCompEmployeeRow {
                employee_id: eid,
                employee_name: ename,
                class_code,
                gross_payroll_cents: gross,
                premium_cents,
            });
        }

        let mut class_rows = Vec::new();
        for (code, (emp_count, payroll, premium)) in class_totals {
            let (desc, rate_per_100, exp_mod) = class_map
                .get(&code)
                .map(|c| {
                    (
                        c.description.clone(),
                        c.rate_per_100_cents,
                        c.experience_mod_bps,
                    )
                })
                .unwrap_or_else(|| ("Unassigned Class".to_string(), 0, 10_000));
            class_rows.push(WorkersCompClassSummaryRow {
                class_code: code,
                description: desc,
                rate_per_100_cents: rate_per_100,
                experience_mod_bps: exp_mod,
                employee_count: emp_count,
                total_payroll_cents: payroll,
                estimated_premium_cents: premium,
            });
        }

        Ok(WorkersCompReport {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            total_payroll_cents,
            total_premium_cents,
            class_rows,
            employee_rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qb_payroll_loans::RunFullPayrollInput;
    use crate::InitCompanyInput;
    use ledger_core::{AccountSubtype, ChartTemplate, NewEmployeeInput, RunPayrollInput};

    fn setup_storage() -> (LedgerStorage, String, String, String, String, String) {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Timesheet Payroll Co".to_string(),
                legal_name: "Timesheet Payroll Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        let codes = storage.get_account_code_to_id_map().unwrap();
        let bank_id = codes["1000"].clone();
        let expense_id = storage
            .resolve_or_create_system_account(
                "6000",
                "Wages & Payroll Expenses",
                AccountSubtype::Expense,
            )
            .unwrap();
        let liab_id = storage
            .resolve_or_create_system_account(
                "2200",
                "Payroll Tax Liabilities",
                AccountSubtype::OtherCurrentLiability,
            )
            .unwrap();
        let emp = storage
            .upsert_employee(NewEmployeeInput {
                id: None,
                name: "Grace Hopper".to_string(),
                email: "grace@example.com".to_string(),
                phone: "555-0199".to_string(),
                role_title: "Staff Engineer".to_string(),
                compensation_type: "HOURLY".to_string(),
                hourly_rate_cents: 10_000, // $100/hr
                annual_salary_cents: 0,
                filing_status: "SINGLE".to_string(),
                allowances: 1,
                bank_routing_masked: "****5678".to_string(),
            })
            .unwrap();
        let cust = storage
            .upsert_customer(
                "Acme Defense",
                "Acme Defense Inc",
                "ap@acme.example",
                "555-0200",
                "100 Navy Way",
                "Net 30",
                0,
            )
            .unwrap();
        (storage, bank_id, expense_id, liab_id, emp.id, cust.id)
    }

    #[test]
    fn test_pay_stub_ytd_aggregation_and_paycheck_fallback() {
        let (mut storage, bank_id, expense_id, liab_id, emp_id, _) = setup_storage();

        // Add active 401(k) benefit with 100% match up to 4% of gross
        storage
            .upsert_employee_benefit(UpsertEmployeeBenefitInput {
                id: None,
                employee_id: emp_id.clone(),
                name: "Traditional 401(k)".to_string(),
                benefit_type: "401K".to_string(),
                calc_mode: "PERCENT_GROSS".to_string(),
                amount_cents: 0,
                rate_bps: 600,
                is_pre_tax: true,
                employer_match_bps: 10_000,
                employer_match_cap_bps: 400,
                annual_cap_cents: 2_350_000,
                ytd_deducted_cents: 0,
                is_active: true,
                notes: "".to_string(),
            })
            .unwrap();

        let r1 = storage
            .run_full_payroll_v2(RunFullPayrollInput {
                employee_id: emp_id.clone(),
                pay_date: "2026-01-15".to_string(),
                period_start: "2026-01-01".to_string(),
                period_end: "2026-01-14".to_string(),
                gross_pay_cents: 500_000,
                pay_periods_per_year: 26,
                filing_status: "SINGLE".to_string(),
                pre_tax_401k_cents: 30_000,   // 6% of $5,000
                pre_tax_health_cents: 15_000, // $150
                suta_rate_bps: 270,
                pto_accrued_hours: 4.0,
                pto_used_hours: 0.0,
                bank_account_id: bank_id.clone(),
                payroll_expense_account_id: expense_id.clone(),
                tax_liability_account_id: liab_id.clone(),
            })
            .unwrap();

        let r2 = storage
            .run_full_payroll_v2(RunFullPayrollInput {
                employee_id: emp_id.clone(),
                pay_date: "2026-01-29".to_string(),
                period_start: "2026-01-15".to_string(),
                period_end: "2026-01-28".to_string(),
                gross_pay_cents: 500_000,
                pay_periods_per_year: 26,
                filing_status: "SINGLE".to_string(),
                pre_tax_401k_cents: 30_000,
                pre_tax_health_cents: 15_000,
                suta_rate_bps: 270,
                pto_accrued_hours: 4.0,
                pto_used_hours: 2.0,
                bank_account_id: bank_id.clone(),
                payroll_expense_account_id: expense_id.clone(),
                tax_liability_account_id: liab_id.clone(),
            })
            .unwrap();

        let stub2 = storage.get_employee_pay_stub(&r2.id).unwrap();
        assert_eq!(stub2.source_type, "PAYROLL_TAX_RUN");
        assert_eq!(stub2.ytd_gross_cents, 1_000_000);
        assert_eq!(stub2.ytd_pre_tax_deductions_cents, 90_000);
        assert_eq!(stub2.employer_match_cents, 20_000); // 4% cap of $5,000
        assert_eq!(stub2.ytd_employer_match_cents, 40_000);
        assert_eq!(stub2.pto_balance_after_hours, 6.0);
        assert_eq!(
            stub2.ytd_federal_withholding_cents,
            r1.breakdown.federal_withholding_cents + r2.breakdown.federal_withholding_cents
        );

        // Fallback to legacy `paychecks`
        let chk = storage
            .run_employee_payroll(RunPayrollInput {
                employee_id: emp_id.clone(),
                pay_period_start: "2026-02-01".to_string(),
                pay_period_end: "2026-02-14".to_string(),
                pay_date: "2026-02-15".to_string(),
                hours_worked_hundredths: 8000,
                bank_account_id: bank_id,
                expense_account_id: Some(expense_id),
                liability_account_id: Some(liab_id),
                memo: "Legacy check".to_string(),
            })
            .unwrap();

        let chk_stub = storage.get_employee_pay_stub(&chk.id).unwrap();
        assert_eq!(chk_stub.source_type, "PAYCHECK");
        assert_eq!(chk_stub.check_number, chk.check_number);
        assert!(chk_stub.state_withholding_cents > 0);
        assert_eq!(chk_stub.ytd_gross_cents, 1_000_000 + chk.gross_pay_cents);

        let all_stubs = storage.list_employee_pay_stubs(Some(&emp_id), 2026).unwrap();
        assert_eq!(all_stubs.len(), 3);
    }

    #[test]
    fn test_weekly_timesheet_save_sync_and_overtime_split() {
        let (mut storage, _, _, _, emp_id, cust_id) = setup_storage();

        let saved = storage
            .save_weekly_timesheet_rows(
                &emp_id,
                "2026-03-02",
                vec![
                    WeeklyTimesheetRowInput {
                        id: None,
                        customer_id: Some(cust_id.clone()),
                        service_item_id: None,
                        description: "Compiler architecture".to_string(),
                        hourly_rate_cents: 15_000,
                        is_billable: true,
                        mon_hours: 8.0,
                        tue_hours: 8.0,
                        wed_hours: 8.0,
                        thu_hours: 8.0,
                        fri_hours: 8.0,
                        sat_hours: 0.0,
                        sun_hours: 0.0,
                    },
                    WeeklyTimesheetRowInput {
                        id: None,
                        customer_id: Some(cust_id.clone()),
                        service_item_id: None,
                        description: "Internal debugging".to_string(),
                        hourly_rate_cents: 10_000,
                        is_billable: false,
                        mon_hours: 0.0,
                        tue_hours: 0.0,
                        wed_hours: 0.0,
                        thu_hours: 0.0,
                        fri_hours: 0.0,
                        sat_hours: 5.5,
                        sun_hours: 0.0,
                    },
                ],
            )
            .unwrap();

        assert_eq!(saved.week_end_date, "2026-03-08");
        assert_eq!(saved.status, "DRAFT");
        assert_eq!(saved.total_hours, 45.5);
        assert_eq!(saved.regular_hours, 40.0);
        assert_eq!(saved.overtime_hours, 5.5);
        assert_eq!(saved.billable_hours, 40.0);
        assert_eq!(saved.non_billable_hours, 5.5);
        assert_eq!(saved.estimated_billable_cents, 600_000);

        let sync = storage
            .approve_and_sync_weekly_timesheet(&emp_id, "2026-03-02")
            .unwrap();
        assert_eq!(sync.synced_entry_count, 6);
        assert_eq!(sync.overtime_hours, 5.5);

        let time_entries = storage.list_time_entries(Some(&cust_id)).unwrap();
        assert_eq!(time_entries.len(), 6);
        assert_eq!(
            time_entries
                .iter()
                .filter(|t| t.billing_status == "UNBILLED")
                .count(),
            5
        );
        assert_eq!(
            time_entries
                .iter()
                .filter(|t| t.billing_status == "NON_BILLABLE")
                .count(),
            1
        );

        // Re-approving or overwriting an approved sheet must fail cleanly
        assert!(storage
            .approve_and_sync_weekly_timesheet(&emp_id, "2026-03-02")
            .is_err());
        assert!(storage
            .save_weekly_timesheet_rows(&emp_id, "2026-03-02", vec![])
            .is_err());
    }

    #[test]
    fn test_benefits_annual_cap_garnishment_and_state_tax_calc() {
        let (mut storage, _, _, _, emp_id, _) = setup_storage();

        // Auto-seeded 12 states
        let states = storage.list_state_payroll_tax_rates().unwrap();
        assert_eq!(states.len(), 12);
        assert!(states.iter().any(|s| s.state_code == "CA"));
        assert!(states.iter().any(|s| s.state_code == "TX" && !s.has_state_income_tax));

        // 401(k): 10% of $5,000 = $500, but only $200 left under annual cap!
        let b_401k = storage
            .upsert_employee_benefit(UpsertEmployeeBenefitInput {
                id: None,
                employee_id: emp_id.clone(),
                name: "401(k) Plan".to_string(),
                benefit_type: "401K".to_string(),
                calc_mode: "PERCENT_GROSS".to_string(),
                amount_cents: 0,
                rate_bps: 1_000,
                is_pre_tax: true,
                employer_match_bps: 5_000,     // 50% match
                employer_match_cap_bps: 600,   // up to 6% of gross ($300)
                annual_cap_cents: 2_350_000,
                ytd_deducted_cents: 2_330_000, // $200 remaining!
                is_active: true,
                notes: "Near cap".to_string(),
            })
            .unwrap();

        storage
            .upsert_employee_benefit(UpsertEmployeeBenefitInput {
                id: None,
                employee_id: emp_id.clone(),
                name: "Health PPO".to_string(),
                benefit_type: "HEALTH_INSURANCE".to_string(),
                calc_mode: "FIXED_CENTS".to_string(),
                amount_cents: 30_000,
                rate_bps: 0,
                is_pre_tax: true,
                employer_match_bps: 0,
                employer_match_cap_bps: 0,
                annual_cap_cents: 0,
                ytd_deducted_cents: 0,
                is_active: true,
                notes: "".to_string(),
            })
            .unwrap();

        storage
            .upsert_employee_benefit(UpsertEmployeeBenefitInput {
                id: None,
                employee_id: emp_id.clone(),
                name: "Court Garnishment".to_string(),
                benefit_type: "GARNISHMENT".to_string(),
                calc_mode: "FIXED_CENTS".to_string(),
                amount_cents: 25_000,
                rate_bps: 0,
                is_pre_tax: false,
                employer_match_bps: 0,
                employer_match_cap_bps: 0,
                annual_cap_cents: 0,
                ytd_deducted_cents: 0,
                is_active: true,
                notes: "".to_string(),
            })
            .unwrap();

        let res_ca = storage
            .calculate_payroll_benefits_and_state_tax(&emp_id, 500_000, "CA")
            .unwrap();
        assert_eq!(res_ca.pre_tax_deductions_cents, 50_000); // $200 capped 401k + $300 health
        assert_eq!(res_ca.state_taxable_wages_cents, 450_000);
        assert_eq!(res_ca.employer_match_cents, 10_000); // 50% of capped $200
        assert_eq!(res_ca.garnishments_cents, 25_000);
        assert_eq!(res_ca.state_income_tax_cents, 29_700); // 6.60% of $4,500
        assert_eq!(res_ca.state_sdi_cents, 6_000); // 1.20% of $5,000
        assert_eq!(res_ca.state_suta_employer_cents, 17_000); // 3.40% of $5,000
        assert!(
            res_ca
                .benefit_lines
                .iter()
                .find(|l| l.benefit_id == b_401k.id)
                .unwrap()
                .cap_limited
        );

        let res_tx = storage
            .calculate_payroll_benefits_and_state_tax(&emp_id, 500_000, "TX")
            .unwrap();
        assert_eq!(res_tx.state_income_tax_cents, 0);
        assert_eq!(res_tx.state_sdi_cents, 0);

        // Delete works
        storage.delete_employee_benefit(&b_401k.id).unwrap();
        assert_eq!(storage.list_employee_benefits(Some(&emp_id)).unwrap().len(), 2);

        // Custom state tax upsert works
        storage
            .upsert_state_payroll_tax_rate(UpsertStatePayrollTaxRateInput {
                state_code: "CO".to_string(),
                state_name: "Colorado".to_string(),
                income_tax_bps: 440,
                sdi_rate_bps: 0,
                sdi_wage_cap_cents: 0,
                pfml_employee_bps: 45,
                pfml_employer_bps: 45,
                suta_rate_bps: 300,
                suta_wage_cap_cents: 2_380_000,
                has_state_income_tax: true,
            })
            .unwrap();
        assert_eq!(storage.list_state_payroll_tax_rates().unwrap().len(), 13);
    }

    #[test]
    fn test_workers_comp_classes_assignment_and_report() {
        let (mut storage, bank_id, expense_id, liab_id, emp_id, _) = setup_storage();

        storage
            .upsert_workers_comp_class(UpsertWorkersCompClassInput {
                class_code: "8810".to_string(),
                description: "Clerical Office / Engineering".to_string(),
                rate_per_100_cents: 25, // $0.25 per $100 (0.25%)
                experience_mod_bps: 11_000, // 1.10x e-mod
                is_active: true,
            })
            .unwrap();

        storage.assign_employee_workers_comp(&emp_id, "8810").unwrap();

        storage
            .run_full_payroll_v2(RunFullPayrollInput {
                employee_id: emp_id,
                pay_date: "2026-04-15".to_string(),
                period_start: "2026-04-01".to_string(),
                period_end: "2026-04-14".to_string(),
                gross_pay_cents: 1_000_000, // $10,000.00
                pay_periods_per_year: 26,
                filing_status: "SINGLE".to_string(),
                pre_tax_401k_cents: 0,
                pre_tax_health_cents: 0,
                suta_rate_bps: 270,
                pto_accrued_hours: 0.0,
                pto_used_hours: 0.0,
                bank_account_id: bank_id,
                payroll_expense_account_id: expense_id,
                tax_liability_account_id: liab_id,
            })
            .unwrap();

        let report = storage
            .get_workers_comp_report("2026-04-01", "2026-04-30")
            .unwrap();
        assert_eq!(report.total_payroll_cents, 1_000_000);
        // $10,000 * 0.0025 = $25.00 (2500 cents); * 1.10 = $27.50 (2750 cents)
        assert_eq!(report.total_premium_cents, 2_750);
        assert_eq!(report.class_rows.len(), 1);
        assert_eq!(report.class_rows[0].class_code, "8810");
        assert_eq!(report.employee_rows.len(), 1);
    }
}
