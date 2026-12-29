use crate::LedgerStorage;
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, LedgerError, LedgerResult, NewJournalEntryInput, NewJournalLineInput,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

// 2025 IRS statutory wage bases and rates
const SS_WAGE_BASE_CENTS: i64 = 17_610_000; // $176,100.00
const ADDITIONAL_MEDICARE_THRESHOLD_CENTS: i64 = 20_000_000; // $200,000.00
const FUTA_WAGE_BASE_CENTS: i64 = 700_000; // $7,000.00
const SUTA_WAGE_BASE_CENTS: i64 = 700_000; // $7,000.00

const SS_RATE_BPS: i64 = 620; // 6.20%
const MEDICARE_RATE_BPS: i64 = 145; // 1.45%
const ADDITIONAL_MEDICARE_RATE_BPS: i64 = 90; // 0.90%
const FUTA_RATE_BPS: i64 = 60; // 0.60% (after 5.4% credit)

const FORM_1099_THRESHOLD_CENTS: i64 = 60_000; // $600.00

// =========================================================================
// Public Data Structures
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollCalcInput {
    pub gross_pay_cents: i64,
    pub ytd_gross_before_cents: i64,
    pub pay_periods_per_year: i64,
    pub filing_status: String,
    pub allowances: i64,
    pub pre_tax_401k_cents: i64,
    pub pre_tax_health_cents: i64,
    pub suta_rate_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayrollTaxBreakdown {
    pub gross_pay_cents: i64,
    pub federal_taxable_cents: i64,
    pub federal_withholding_cents: i64,
    pub social_security_employee_cents: i64,
    pub medicare_employee_cents: i64,
    pub additional_medicare_cents: i64,
    pub pre_tax_deductions_cents: i64,
    pub net_pay_cents: i64,
    pub social_security_employer_cents: i64,
    pub medicare_employer_cents: i64,
    pub futa_cents: i64,
    pub suta_cents: i64,
    pub total_employer_tax_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunFullPayrollInput {
    pub employee_id: String,
    pub pay_date: String,
    pub period_start: String,
    pub period_end: String,
    pub gross_pay_cents: i64,
    pub pay_periods_per_year: i64,
    pub filing_status: String,
    pub pre_tax_401k_cents: i64,
    pub pre_tax_health_cents: i64,
    pub suta_rate_bps: i64,
    pub pto_accrued_hours: f64,
    pub pto_used_hours: f64,
    pub bank_account_id: String,
    pub payroll_expense_account_id: String,
    pub tax_liability_account_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollTaxRunRecord {
    pub id: String,
    pub employee_id: String,
    pub employee_name: String,
    pub pay_date: String,
    pub period_start: String,
    pub period_end: String,
    pub pay_periods_per_year: i64,
    pub filing_status: String,
    pub pre_tax_401k_cents: i64,
    pub pre_tax_health_cents: i64,
    pub suta_rate_bps: i64,
    pub ytd_gross_before_cents: i64,
    pub breakdown: PayrollTaxBreakdown,
    pub pto_accrued_hours: f64,
    pub pto_used_hours: f64,
    pub pto_balance_after_hours: f64,
    pub bank_account_id: String,
    pub payroll_expense_account_id: String,
    pub tax_liability_account_id: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Form941Summary {
    pub year: i32,
    pub quarter: u8,
    pub employee_count: usize,
    pub total_wages_cents: i64,
    pub federal_tax_withheld_cents: i64,
    pub ss_taxable_wages_cents: i64,
    pub ss_tax_cents: i64,
    pub medicare_taxable_wages_cents: i64,
    pub medicare_tax_cents: i64,
    pub total_taxes_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Form940Summary {
    pub year: i32,
    pub total_payments_cents: i64,
    pub exempt_payments_cents: i64,
    pub excess_over_7k_cents: i64,
    pub futa_taxable_wages_cents: i64,
    pub futa_tax_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct W2EmployeeSummary {
    pub employee_id: String,
    pub employee_name: String,
    pub wages_box1_cents: i64,
    pub federal_withheld_box2_cents: i64,
    pub ss_wages_box3_cents: i64,
    pub ss_tax_box4_cents: i64,
    pub medicare_wages_box5_cents: i64,
    pub medicare_tax_box6_cents: i64,
    pub pre_tax_401k_box12d_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct W2W3SummaryReport {
    pub year: i32,
    pub employee_forms: Vec<W2EmployeeSummary>,
    pub w3_total_wages_cents: i64,
    pub w3_total_fed_withheld_cents: i64,
    pub w3_total_ss_wages_cents: i64,
    pub w3_total_ss_tax_cents: i64,
    pub w3_total_medicare_wages_cents: i64,
    pub w3_total_medicare_tax_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NachaEntryInput {
    pub recipient_name: String,
    pub routing_number: String,
    pub account_number: String,
    pub account_type: String,
    pub amount_cents: i64,
    pub id_number: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NachaBatchInput {
    pub company_name: String,
    pub company_ein: String,
    pub bank_name: String,
    pub originating_routing: String,
    pub effective_entry_date: String,
    pub sec_code: String,
    pub entries: Vec<NachaEntryInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorW9Input {
    pub vendor_id: String,
    pub tin_type: String,
    pub tin_masked_or_value: String,
    pub legal_name: String,
    pub tax_classification: String,
    pub w9_received_date: Option<String>,
    pub is_1099_eligible: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorW9Record {
    pub vendor_id: String,
    pub vendor_name: String,
    pub tin_type: String,
    pub tin_masked_or_value: String,
    pub legal_name: String,
    pub tax_classification: String,
    pub w9_received_date: Option<String>,
    pub is_1099_eligible: bool,
    pub notes: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Compliance1099VendorRow {
    pub vendor_id: String,
    pub vendor_name: String,
    pub total_payments_cents: i64,
    pub excluded_card_or_tpso_cents: i64,
    pub reportable_1099_cents: i64,
    pub has_w9: bool,
    pub meets_threshold: bool,
    pub action_needed: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Compliance1099Report {
    pub year: i32,
    pub threshold_cents: i64,
    pub missing_w9_count: usize,
    pub rows: Vec<Compliance1099VendorRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewLoanInput {
    pub name: String,
    pub lender: String,
    pub principal_cents: i64,
    pub annual_rate_bps: i64,
    pub term_months: i64,
    pub start_date: String,
    pub escrow_monthly_cents: i64,
    pub liability_account_id: String,
    pub interest_expense_account_id: String,
    pub escrow_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LoanRecord {
    pub id: String,
    pub name: String,
    pub lender: String,
    pub original_principal_cents: i64,
    pub remaining_principal_cents: i64,
    pub annual_rate_bps: i64,
    pub term_months: i64,
    pub monthly_payment_cents: i64,
    pub escrow_monthly_cents: i64,
    pub start_date: String,
    pub liability_account_id: String,
    pub interest_expense_account_id: String,
    pub escrow_account_id: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AmortizationRow {
    pub payment_number: i64,
    pub due_date: String,
    pub payment_cents: i64,
    pub principal_cents: i64,
    pub interest_cents: i64,
    pub escrow_cents: i64,
    pub remaining_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordLoanPaymentInput {
    pub loan_id: String,
    pub payment_date: String,
    pub bank_account_id: String,
    pub principal_cents: i64,
    pub interest_cents: i64,
    pub escrow_cents: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LoanPaymentRecord {
    pub id: String,
    pub loan_id: String,
    pub payment_date: String,
    pub bank_account_id: String,
    pub principal_cents: i64,
    pub interest_cents: i64,
    pub escrow_cents: i64,
    pub total_payment_cents: i64,
    pub remaining_principal_after_cents: i64,
    pub memo: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

// =========================================================================
// Pure Tax / Formatting / Date Helpers
// =========================================================================

fn db_err(e: rusqlite::Error) -> LedgerError {
    LedgerError::Storage(e.to_string())
}

/// Half-up integer multiply by basis points (`rate_bps / 10_000`).
fn mul_bps(amount_cents: i64, rate_bps: i64) -> i64 {
    if amount_cents <= 0 || rate_bps <= 0 {
        return 0;
    }
    (((amount_cents as i128) * (rate_bps as i128) + 5_000) / 10_000) as i64
}

/// Amount of `gross_cents` earned strictly below `cap_cents` given `ytd_before_cents`.
fn taxable_under_cap(ytd_before_cents: i64, gross_cents: i64, cap_cents: i64) -> i64 {
    if gross_cents <= 0 || ytd_before_cents >= cap_cents {
        return 0;
    }
    let remaining = cap_cents - ytd_before_cents.max(0);
    gross_cents.min(remaining)
}

/// Amount of `gross_cents` earned strictly above `threshold_cents` given `ytd_before_cents`.
fn taxable_over_threshold(ytd_before_cents: i64, gross_cents: i64, threshold_cents: i64) -> i64 {
    if gross_cents <= 0 {
        return 0;
    }
    let ytd_after = ytd_before_cents.max(0).saturating_add(gross_cents);
    if ytd_after <= threshold_cents {
        return 0;
    }
    (ytd_after - threshold_cents).min(gross_cents)
}

/// 2025 IRS Pub 15-T annualized federal income tax withholding in cents.
fn annual_federal_tax_cents(annual_taxable_cents: i64, filing_status: &str) -> i64 {
    if annual_taxable_cents <= 0 {
        return 0;
    }
    let status = filing_status.trim().to_uppercase();
    // (upper_bound_cents, rate_bps) on income AFTER standard deduction
    let (std_deduction_cents, brackets): (i64, &[(i64, i64)]) = match status.as_str() {
        "MARRIED" | "MFJ" | "MARRIED_FILING_JOINTLY" | "QUALIFYING_SURVIVING_SPOUSE" => (
            3_000_000, // $30,000
            &[
                (2_385_000, 1_000),   // 10% up to $23,850
                (9_695_000, 1_200),   // 12% up to $96,950
                (20_670_000, 2_200),  // 22% up to $206,700
                (39_460_000, 2_400),  // 24% up to $394,600
                (50_105_000, 3_200),  // 32% up to $501,050
                (75_160_000, 3_500),  // 35% up to $751,600
                (i64::MAX, 3_700),    // 37% over $751,600
            ],
        ),
        "HEAD_OF_HOUSEHOLD" | "HOH" => (
            2_250_000, // $22,500
            &[
                (1_700_000, 1_000),   // 10% up to $17,000
                (6_485_000, 1_200),   // 12% up to $64,850
                (10_335_000, 2_200),  // 22% up to $103,350
                (19_730_000, 2_400),  // 24% up to $197,300
                (25_050_000, 3_200),  // 32% up to $250,500
                (62_635_000, 3_500),  // 35% up to $626,350
                (i64::MAX, 3_700),    // 37% over $626,350
            ],
        ),
        _ => (
            1_500_000, // $15,000 Single / MFS
            &[
                (1_192_500, 1_000),   // 10% up to $11,925
                (4_847_500, 1_200),   // 12% up to $48,475
                (10_335_000, 2_200),  // 22% up to $103,350
                (19_730_000, 2_400),  // 24% up to $197,300
                (25_052_500, 3_200),  // 32% up to $250,525
                (62_635_000, 3_500),  // 35% up to $626,350
                (i64::MAX, 3_700),    // 37% over $626,350
            ],
        ),
    };

    let after_std = (annual_taxable_cents - std_deduction_cents).max(0);
    if after_std == 0 {
        return 0;
    }

    let mut tax_cents = 0i128;
    let mut prev_bound = 0i64;
    for &(upper, rate_bps) in brackets {
        if after_std <= prev_bound {
            break;
        }
        let slice = after_std.min(upper) - prev_bound;
        tax_cents += (slice as i128) * (rate_bps as i128);
        prev_bound = upper;
    }
    ((tax_cents + 5_000) / 10_000) as i64
}

/// Pure payroll tax withholding & employer tax calculation engine.
///
/// Applies 2025 IRS Pub 15-T single/married/head-of-household annualized brackets,
/// pre-tax 401(k) and health deductions, Social Security 6.2% capped at $176,100 YTD,
/// Medicare 1.45% + 0.9% Additional Medicare over $200,000 YTD,
/// FUTA 0.6% capped at $7,000 YTD, and SUTA at `suta_rate_bps` capped at $7,000 YTD.
pub fn calculate_payroll_withholding(input: &PayrollCalcInput) -> PayrollTaxBreakdown {
    let gross = input.gross_pay_cents.max(0);
    let ytd_before = input.ytd_gross_before_cents.max(0);
    let pay_periods = input.pay_periods_per_year.max(1);
    let pre_401k = input.pre_tax_401k_cents.max(0);
    let pre_health = input.pre_tax_health_cents.max(0);
    let pre_tax_deductions_cents = pre_401k.saturating_add(pre_health).min(gross);
    let federal_taxable_cents = (gross - pre_tax_deductions_cents).max(0);

    // Annualize taxable wages, subtract legacy allowances ($4,300 each), apply Pub 15-T brackets
    let allowance_deduction_cents = input.allowances.max(0).saturating_mul(430_000);
    let annualized_taxable = (federal_taxable_cents as i128)
        .saturating_mul(pay_periods as i128)
        .saturating_sub(allowance_deduction_cents as i128)
        .max(0) as i64;
    let annual_fed_tax = annual_federal_tax_cents(annualized_taxable, &input.filing_status);
    let federal_withholding_cents =
        (((annual_fed_tax as i128) + (pay_periods as i128) / 2) / (pay_periods as i128)) as i64;

    // FICA, FUTA, and SUTA wage bases
    let ss_taxable = taxable_under_cap(ytd_before, gross, SS_WAGE_BASE_CENTS);
    let social_security_employee_cents = mul_bps(ss_taxable, SS_RATE_BPS);
    let social_security_employer_cents = mul_bps(ss_taxable, SS_RATE_BPS);

    let medicare_employee_cents = mul_bps(gross, MEDICARE_RATE_BPS);
    let medicare_employer_cents = mul_bps(gross, MEDICARE_RATE_BPS);

    let add_med_taxable =
        taxable_over_threshold(ytd_before, gross, ADDITIONAL_MEDICARE_THRESHOLD_CENTS);
    let additional_medicare_cents = mul_bps(add_med_taxable, ADDITIONAL_MEDICARE_RATE_BPS);

    let futa_taxable = taxable_under_cap(ytd_before, gross, FUTA_WAGE_BASE_CENTS);
    let futa_cents = mul_bps(futa_taxable, FUTA_RATE_BPS);

    let suta_taxable = taxable_under_cap(ytd_before, gross, SUTA_WAGE_BASE_CENTS);
    let suta_cents = mul_bps(suta_taxable, input.suta_rate_bps.max(0));

    let total_employer_tax_cents =
        social_security_employer_cents + medicare_employer_cents + futa_cents + suta_cents;

    let total_employee_deductions = pre_tax_deductions_cents
        + federal_withholding_cents
        + social_security_employee_cents
        + medicare_employee_cents
        + additional_medicare_cents;
    let net_pay_cents = (gross - total_employee_deductions).max(0);

    PayrollTaxBreakdown {
        gross_pay_cents: gross,
        federal_taxable_cents,
        federal_withholding_cents,
        social_security_employee_cents,
        medicare_employee_cents,
        additional_medicare_cents,
        pre_tax_deductions_cents,
        net_pay_cents,
        social_security_employer_cents,
        medicare_employer_cents,
        futa_cents,
        suta_cents,
        total_employer_tax_cents,
    }
}

fn digits_only(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn ascii_upper_pad_right(s: &str, width: usize) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .map(|c| c.to_ascii_uppercase())
        .take(width)
        .collect();
    format!("{:<width$}", cleaned, width = width)
}

fn ascii_pad_right(s: &str, width: usize) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .take(width)
        .collect();
    format!("{:<width$}", cleaned, width = width)
}

fn format_yymmdd(date_str: &str) -> String {
    if let Ok(d) = validate_iso_date(date_str) {
        return d.format("%y%m%d").to_string();
    }
    let digits = digits_only(date_str);
    if digits.len() == 6 {
        digits
    } else if digits.len() == 8 {
        digits[2..8].to_string()
    } else {
        Utc::now().format("%y%m%d").to_string()
    }
}

fn is_card_or_tpso_method(value: &str) -> bool {
    let upper = value.trim().to_uppercase();
    [
        "CREDIT_CARD",
        "CREDIT CARD",
        "DEBIT_CARD",
        "DEBIT CARD",
        "CARD",
        "PAYPAL",
        "STRIPE",
        "SQUARE",
        "VENMO",
        "1099-K",
        "1099K",
        "TPSO",
        "THIRD_PARTY",
        "THIRD PARTY",
        "MERCHANT",
    ]
    .iter()
    .any(|kw| upper.contains(kw))
}

fn compute_monthly_payment_cents(principal_cents: i64, annual_rate_bps: i64, term_months: i64) -> i64 {
    if term_months <= 0 || principal_cents <= 0 {
        return 0;
    }
    if annual_rate_bps <= 0 {
        return (principal_cents as f64 / term_months as f64).round() as i64;
    }
    let r = (annual_rate_bps as f64) / 10_000.0 / 12.0;
    let n = term_months as f64;
    let p = principal_cents as f64;
    let factor = (1.0 + r).powf(n);
    ((p * r * factor) / (factor - 1.0)).round() as i64
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn add_months(date: NaiveDate, months: u32) -> NaiveDate {
    let total_months = (date.year() as i64 * 12) + (date.month() as i64 - 1) + months as i64;
    let new_year = (total_months / 12) as i32;
    let new_month = (total_months % 12 + 1) as u32;
    let new_day = date.day().min(days_in_month(new_year, new_month));
    NaiveDate::from_ymd_opt(new_year, new_month, new_day).unwrap_or(date)
}

fn round_hours(h: f64) -> f64 {
    (h * 10_000.0).round() / 10_000.0
}

// =========================================================================
// LedgerStorage Implementation
// =========================================================================

impl LedgerStorage {
    /// Lazily initializes the payroll tax, PTO, vendor W-9, and loan manager tables.
    pub fn ensure_payroll_loans_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS payroll_tax_runs (
                    id TEXT PRIMARY KEY,
                    employee_id TEXT NOT NULL,
                    employee_name TEXT NOT NULL,
                    pay_date TEXT NOT NULL,
                    period_start TEXT NOT NULL,
                    period_end TEXT NOT NULL,
                    pay_periods_per_year INTEGER NOT NULL,
                    filing_status TEXT NOT NULL,
                    pre_tax_401k_cents INTEGER NOT NULL DEFAULT 0,
                    pre_tax_health_cents INTEGER NOT NULL DEFAULT 0,
                    suta_rate_bps INTEGER NOT NULL DEFAULT 0,
                    ytd_gross_before_cents INTEGER NOT NULL DEFAULT 0,
                    gross_pay_cents INTEGER NOT NULL,
                    federal_taxable_cents INTEGER NOT NULL,
                    federal_withholding_cents INTEGER NOT NULL,
                    ss_taxable_cents INTEGER NOT NULL,
                    social_security_employee_cents INTEGER NOT NULL,
                    medicare_employee_cents INTEGER NOT NULL,
                    additional_medicare_cents INTEGER NOT NULL,
                    pre_tax_deductions_cents INTEGER NOT NULL,
                    net_pay_cents INTEGER NOT NULL,
                    social_security_employer_cents INTEGER NOT NULL,
                    medicare_employer_cents INTEGER NOT NULL,
                    futa_cents INTEGER NOT NULL,
                    suta_cents INTEGER NOT NULL,
                    total_employer_tax_cents INTEGER NOT NULL,
                    pto_accrued_hours REAL NOT NULL DEFAULT 0.0,
                    pto_used_hours REAL NOT NULL DEFAULT 0.0,
                    pto_balance_after_hours REAL NOT NULL DEFAULT 0.0,
                    bank_account_id TEXT NOT NULL,
                    payroll_expense_account_id TEXT NOT NULL,
                    tax_liability_account_id TEXT NOT NULL,
                    journal_entry_id TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_payroll_tax_runs_emp_date
                    ON payroll_tax_runs(employee_id, pay_date);
                CREATE INDEX IF NOT EXISTS idx_payroll_tax_runs_date
                    ON payroll_tax_runs(pay_date);

                CREATE TABLE IF NOT EXISTS employee_pto_balances (
                    employee_id TEXT PRIMARY KEY,
                    balance_hours REAL NOT NULL DEFAULT 0.0,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS vendor_w9_records (
                    vendor_id TEXT PRIMARY KEY,
                    tin_type TEXT NOT NULL DEFAULT 'EIN',
                    tin_masked_or_value TEXT NOT NULL DEFAULT '',
                    legal_name TEXT NOT NULL DEFAULT '',
                    tax_classification TEXT NOT NULL DEFAULT '',
                    w9_received_date TEXT,
                    is_1099_eligible INTEGER NOT NULL DEFAULT 1,
                    notes TEXT NOT NULL DEFAULT '',
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS loans (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    lender TEXT NOT NULL DEFAULT '',
                    original_principal_cents INTEGER NOT NULL,
                    remaining_principal_cents INTEGER NOT NULL,
                    annual_rate_bps INTEGER NOT NULL DEFAULT 0,
                    term_months INTEGER NOT NULL,
                    monthly_payment_cents INTEGER NOT NULL,
                    escrow_monthly_cents INTEGER NOT NULL DEFAULT 0,
                    start_date TEXT NOT NULL,
                    liability_account_id TEXT NOT NULL,
                    interest_expense_account_id TEXT NOT NULL,
                    escrow_account_id TEXT,
                    active INTEGER NOT NULL DEFAULT 1,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS loan_payments (
                    id TEXT PRIMARY KEY,
                    loan_id TEXT NOT NULL REFERENCES loans(id) ON DELETE CASCADE,
                    payment_date TEXT NOT NULL,
                    bank_account_id TEXT NOT NULL,
                    principal_cents INTEGER NOT NULL DEFAULT 0,
                    interest_cents INTEGER NOT NULL DEFAULT 0,
                    escrow_cents INTEGER NOT NULL DEFAULT 0,
                    total_payment_cents INTEGER NOT NULL,
                    remaining_principal_after_cents INTEGER NOT NULL,
                    memo TEXT NOT NULL DEFAULT '',
                    journal_entry_id TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_loan_payments_loan
                    ON loan_payments(loan_id, payment_date);",
            )
            .map_err(db_err)?;
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Full Payroll Tax Engine, Form 941 / 940 / W-2 / W-3
    // ---------------------------------------------------------------------

    pub fn run_full_payroll_v2(
        &mut self,
        input: RunFullPayrollInput,
    ) -> LedgerResult<PayrollTaxRunRecord> {
        self.ensure_payroll_loans_tables()?;

        let pay_date = validate_iso_date(&input.pay_date)?;
        validate_iso_date(&input.period_start)?;
        validate_iso_date(&input.period_end)?;

        if input.gross_pay_cents <= 0 {
            return Err(LedgerError::Validation(
                "Gross pay must be greater than zero".to_string(),
            ));
        }
        if input.pay_periods_per_year <= 0 {
            return Err(LedgerError::Validation(
                "pay_periods_per_year must be positive".to_string(),
            ));
        }
        if input.pto_accrued_hours < 0.0 || input.pto_used_hours < 0.0 {
            return Err(LedgerError::Validation(
                "PTO accrued/used hours cannot be negative".to_string(),
            ));
        }

        let emp_id = input.employee_id.trim().to_string();
        let (employee_name, emp_filing_status, emp_allowances): (String, String, i64) = self
            .sqlite
            .query_row(
                "SELECT name, filing_status, allowances FROM employees WHERE id = ?1",
                params![emp_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Employee '{}' not found", emp_id)))?;

        let filing_status = if input.filing_status.trim().is_empty() {
            emp_filing_status
        } else {
            input.filing_status.trim().to_uppercase()
        };

        let year = pay_date.year();
        let y_start = format!("{year:04}-01-01");
        let y_end = format!("{year:04}-12-31");
        let ytd_gross_before_cents: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(gross_pay_cents), 0)
                 FROM payroll_tax_runs
                 WHERE employee_id = ?1 AND pay_date >= ?2 AND pay_date <= ?3",
                params![emp_id, y_start, y_end],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let calc = PayrollCalcInput {
            gross_pay_cents: input.gross_pay_cents,
            ytd_gross_before_cents,
            pay_periods_per_year: input.pay_periods_per_year,
            filing_status: filing_status.clone(),
            allowances: emp_allowances,
            pre_tax_401k_cents: input.pre_tax_401k_cents.max(0),
            pre_tax_health_cents: input.pre_tax_health_cents.max(0),
            suta_rate_bps: input.suta_rate_bps.max(0),
        };
        let breakdown = calculate_payroll_withholding(&calc);
        let ss_taxable_cents =
            taxable_under_cap(ytd_gross_before_cents, breakdown.gross_pay_cents, SS_WAGE_BASE_CENTS);

        // Post balanced double-entry journal entry:
        //   Dr Payroll Expense  = Gross + Employer Taxes
        //   Cr Bank Account     = Net Pay
        //   Cr Tax/Withholding  = (Gross - Net Pay) + Employer Taxes
        let total_expense_cents = breakdown.gross_pay_cents + breakdown.total_employer_tax_cents;
        let total_liability_cents =
            (breakdown.gross_pay_cents - breakdown.net_pay_cents) + breakdown.total_employer_tax_cents;

        let mut je_lines = vec![NewJournalLineInput {
            account_id: input.payroll_expense_account_id.trim().to_string(),
            description: format!(
                "Payroll gross & employer taxes — {} ({} to {})",
                employee_name,
                input.period_start.trim(),
                input.period_end.trim()
            ),
            debit_cents: total_expense_cents,
            credit_cents: 0,
        }];
        if breakdown.net_pay_cents > 0 {
            je_lines.push(NewJournalLineInput {
                account_id: input.bank_account_id.trim().to_string(),
                description: format!("Net payroll disbursement — {}", employee_name),
                debit_cents: 0,
                credit_cents: breakdown.net_pay_cents,
            });
        }
        if total_liability_cents > 0 {
            je_lines.push(NewJournalLineInput {
                account_id: input.tax_liability_account_id.trim().to_string(),
                description: format!(
                    "Payroll taxes & pre-tax withholdings — {}",
                    employee_name
                ),
                debit_cents: 0,
                credit_cents: total_liability_cents,
            });
        }

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.pay_date.trim().to_string(),
            memo: format!(
                "Full Payroll Run — {} ({} to {})",
                employee_name,
                input.period_start.trim(),
                input.period_end.trim()
            ),
            post_immediately: true,
            source_type: Some("PAYROLL_V2".to_string()),
            lines: je_lines,
        })?;

        let prev_pto: f64 = self
            .sqlite
            .query_row(
                "SELECT balance_hours FROM employee_pto_balances WHERE employee_id = ?1",
                params![emp_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .unwrap_or(0.0);
        let pto_balance_after_hours =
            round_hours(prev_pto + input.pto_accrued_hours - input.pto_used_hours);

        let now = Utc::now().to_rfc3339();
        let run_id = Uuid::new_v4().to_string();

        self.sqlite
            .execute(
                "INSERT INTO employee_pto_balances (employee_id, balance_hours, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(employee_id) DO UPDATE SET
                   balance_hours = excluded.balance_hours,
                   updated_at = excluded.updated_at",
                params![emp_id, pto_balance_after_hours, now],
            )
            .map_err(db_err)?;

        self.sqlite
            .execute(
                "INSERT INTO payroll_tax_runs (
                    id, employee_id, employee_name, pay_date, period_start, period_end,
                    pay_periods_per_year, filing_status, pre_tax_401k_cents, pre_tax_health_cents,
                    suta_rate_bps, ytd_gross_before_cents, gross_pay_cents, federal_taxable_cents,
                    federal_withholding_cents, ss_taxable_cents, social_security_employee_cents,
                    medicare_employee_cents, additional_medicare_cents, pre_tax_deductions_cents,
                    net_pay_cents, social_security_employer_cents, medicare_employer_cents,
                    futa_cents, suta_cents, total_employer_tax_cents,
                    pto_accrued_hours, pto_used_hours, pto_balance_after_hours,
                    bank_account_id, payroll_expense_account_id, tax_liability_account_id,
                    journal_entry_id, created_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10,
                    ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17,
                    ?18, ?19, ?20,
                    ?21, ?22, ?23,
                    ?24, ?25, ?26,
                    ?27, ?28, ?29,
                    ?30, ?31, ?32,
                    ?33, ?34
                )",
                params![
                    run_id,
                    emp_id,
                    employee_name,
                    input.pay_date.trim(),
                    input.period_start.trim(),
                    input.period_end.trim(),
                    input.pay_periods_per_year,
                    filing_status,
                    calc.pre_tax_401k_cents,
                    calc.pre_tax_health_cents,
                    calc.suta_rate_bps,
                    ytd_gross_before_cents,
                    breakdown.gross_pay_cents,
                    breakdown.federal_taxable_cents,
                    breakdown.federal_withholding_cents,
                    ss_taxable_cents,
                    breakdown.social_security_employee_cents,
                    breakdown.medicare_employee_cents,
                    breakdown.additional_medicare_cents,
                    breakdown.pre_tax_deductions_cents,
                    breakdown.net_pay_cents,
                    breakdown.social_security_employer_cents,
                    breakdown.medicare_employer_cents,
                    breakdown.futa_cents,
                    breakdown.suta_cents,
                    breakdown.total_employer_tax_cents,
                    input.pto_accrued_hours,
                    input.pto_used_hours,
                    pto_balance_after_hours,
                    input.bank_account_id.trim(),
                    input.payroll_expense_account_id.trim(),
                    input.tax_liability_account_id.trim(),
                    je.id,
                    now,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "PAYROLL_V2_RUN",
            "PAYROLL_TAX_RUN",
            &run_id,
            &format!(
                "Ran payroll for {} on {} (gross ${:.2}, net ${:.2}, JE {})",
                employee_name,
                input.pay_date.trim(),
                breakdown.gross_pay_cents as f64 / 100.0,
                breakdown.net_pay_cents as f64 / 100.0,
                je.entry_number
            ),
        )?;

        Ok(PayrollTaxRunRecord {
            id: run_id,
            employee_id: emp_id,
            employee_name,
            pay_date: input.pay_date.trim().to_string(),
            period_start: input.period_start.trim().to_string(),
            period_end: input.period_end.trim().to_string(),
            pay_periods_per_year: input.pay_periods_per_year,
            filing_status,
            pre_tax_401k_cents: calc.pre_tax_401k_cents,
            pre_tax_health_cents: calc.pre_tax_health_cents,
            suta_rate_bps: calc.suta_rate_bps,
            ytd_gross_before_cents,
            breakdown,
            pto_accrued_hours: input.pto_accrued_hours,
            pto_used_hours: input.pto_used_hours,
            pto_balance_after_hours,
            bank_account_id: input.bank_account_id.trim().to_string(),
            payroll_expense_account_id: input.payroll_expense_account_id.trim().to_string(),
            tax_liability_account_id: input.tax_liability_account_id.trim().to_string(),
            journal_entry_id: je.id,
            created_at: now,
        })
    }

    pub fn list_payroll_tax_runs(
        &self,
        year: Option<i32>,
    ) -> LedgerResult<Vec<PayrollTaxRunRecord>> {
        self.ensure_payroll_loans_tables()?;

        let (start_date, end_date) = match year {
            Some(y) => (format!("{y:04}-01-01"), format!("{y:04}-12-31")),
            None => ("0000-01-01".to_string(), "9999-12-31".to_string()),
        };

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, employee_id, employee_name, pay_date, period_start, period_end,
                        pay_periods_per_year, filing_status, pre_tax_401k_cents, pre_tax_health_cents,
                        suta_rate_bps, ytd_gross_before_cents, gross_pay_cents, federal_taxable_cents,
                        federal_withholding_cents, social_security_employee_cents, medicare_employee_cents,
                        additional_medicare_cents, pre_tax_deductions_cents, net_pay_cents,
                        social_security_employer_cents, medicare_employer_cents, futa_cents, suta_cents,
                        total_employer_tax_cents, pto_accrued_hours, pto_used_hours,
                        pto_balance_after_hours, bank_account_id, payroll_expense_account_id,
                        tax_liability_account_id, journal_entry_id, created_at
                 FROM payroll_tax_runs
                 WHERE pay_date >= ?1 AND pay_date <= ?2
                 ORDER BY pay_date DESC, created_at DESC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![start_date, end_date], |r| {
                Ok(PayrollTaxRunRecord {
                    id: r.get(0)?,
                    employee_id: r.get(1)?,
                    employee_name: r.get(2)?,
                    pay_date: r.get(3)?,
                    period_start: r.get(4)?,
                    period_end: r.get(5)?,
                    pay_periods_per_year: r.get(6)?,
                    filing_status: r.get(7)?,
                    pre_tax_401k_cents: r.get(8)?,
                    pre_tax_health_cents: r.get(9)?,
                    suta_rate_bps: r.get(10)?,
                    ytd_gross_before_cents: r.get(11)?,
                    breakdown: PayrollTaxBreakdown {
                        gross_pay_cents: r.get(12)?,
                        federal_taxable_cents: r.get(13)?,
                        federal_withholding_cents: r.get(14)?,
                        social_security_employee_cents: r.get(15)?,
                        medicare_employee_cents: r.get(16)?,
                        additional_medicare_cents: r.get(17)?,
                        pre_tax_deductions_cents: r.get(18)?,
                        net_pay_cents: r.get(19)?,
                        social_security_employer_cents: r.get(20)?,
                        medicare_employer_cents: r.get(21)?,
                        futa_cents: r.get(22)?,
                        suta_cents: r.get(23)?,
                        total_employer_tax_cents: r.get(24)?,
                    },
                    pto_accrued_hours: r.get(25)?,
                    pto_used_hours: r.get(26)?,
                    pto_balance_after_hours: r.get(27)?,
                    bank_account_id: r.get(28)?,
                    payroll_expense_account_id: r.get(29)?,
                    tax_liability_account_id: r.get(30)?,
                    journal_entry_id: r.get(31)?,
                    created_at: r.get(32)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn generate_form_941_summary(
        &self,
        year: i32,
        quarter: u8,
    ) -> LedgerResult<Form941Summary> {
        self.ensure_payroll_loans_tables()?;
        if !(1..=4).contains(&quarter) {
            return Err(LedgerError::Validation(
                "Quarter must be between 1 and 4".to_string(),
            ));
        }

        let start_month = (quarter - 1) * 3 + 1;
        let end_month = quarter * 3;
        let q_start = format!("{year:04}-{start_month:02}-01");
        let q_end = format!("{year:04}-{end_month:02}-31");

        let mut emp_set: HashSet<String> = HashSet::new();
        let mut total_wages_cents = 0i64;
        let mut federal_tax_withheld_cents = 0i64;
        let mut ss_taxable_wages_cents = 0i64;
        let mut ss_tax_cents = 0i64;
        let mut medicare_taxable_wages_cents = 0i64;
        let mut medicare_tax_cents = 0i64;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT employee_id, gross_pay_cents, federal_taxable_cents, federal_withholding_cents,
                        ss_taxable_cents, social_security_employee_cents, social_security_employer_cents,
                        medicare_employee_cents, medicare_employer_cents, additional_medicare_cents
                 FROM payroll_tax_runs
                 WHERE pay_date >= ?1 AND pay_date <= ?2",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![q_start, q_end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                ))
            })
            .map_err(db_err)?;

        for row in rows {
            let (emp_id, gross, fed_wages, fed_wh, ss_wages, ss_ee, ss_er, med_ee, med_er, add_med) =
                row.map_err(db_err)?;
            emp_set.insert(emp_id);
            total_wages_cents += fed_wages;
            federal_tax_withheld_cents += fed_wh;
            ss_taxable_wages_cents += ss_wages;
            ss_tax_cents += ss_ee + ss_er;
            medicare_taxable_wages_cents += gross;
            medicare_tax_cents += med_ee + med_er + add_med;
        }

        let total_taxes_cents = federal_tax_withheld_cents + ss_tax_cents + medicare_tax_cents;

        Ok(Form941Summary {
            year,
            quarter,
            employee_count: emp_set.len(),
            total_wages_cents,
            federal_tax_withheld_cents,
            ss_taxable_wages_cents,
            ss_tax_cents,
            medicare_taxable_wages_cents,
            medicare_tax_cents,
            total_taxes_cents,
        })
    }

    pub fn generate_form_940_summary(&self, year: i32) -> LedgerResult<Form940Summary> {
        self.ensure_payroll_loans_tables()?;

        let y_start = format!("{year:04}-01-01");
        let y_end = format!("{year:04}-12-31");

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT employee_id,
                        COALESCE(SUM(gross_pay_cents), 0),
                        COALESCE(SUM(pre_tax_health_cents), 0)
                 FROM payroll_tax_runs
                 WHERE pay_date >= ?1 AND pay_date <= ?2
                 GROUP BY employee_id",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![y_start, y_end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(db_err)?;

        let mut total_payments_cents = 0i64;
        let mut exempt_payments_cents = 0i64;
        let mut excess_over_7k_cents = 0i64;
        let mut futa_taxable_wages_cents = 0i64;

        for row in rows {
            let (_emp_id, gross, health) = row.map_err(db_err)?;
            let exempt = health.max(0).min(gross.max(0));
            let non_exempt = (gross - exempt).max(0);
            let taxable = non_exempt.min(FUTA_WAGE_BASE_CENTS);
            let excess = (non_exempt - taxable).max(0);

            total_payments_cents += gross;
            exempt_payments_cents += exempt;
            excess_over_7k_cents += excess;
            futa_taxable_wages_cents += taxable;
        }

        let futa_tax_cents = mul_bps(futa_taxable_wages_cents, FUTA_RATE_BPS);

        Ok(Form940Summary {
            year,
            total_payments_cents,
            exempt_payments_cents,
            excess_over_7k_cents,
            futa_taxable_wages_cents,
            futa_tax_cents,
        })
    }

    pub fn generate_w2_w3_summaries(&self, year: i32) -> LedgerResult<W2W3SummaryReport> {
        self.ensure_payroll_loans_tables()?;

        let y_start = format!("{year:04}-01-01");
        let y_end = format!("{year:04}-12-31");

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT employee_id, employee_name,
                        COALESCE(SUM(federal_taxable_cents), 0),
                        COALESCE(SUM(federal_withholding_cents), 0),
                        COALESCE(SUM(ss_taxable_cents), 0),
                        COALESCE(SUM(social_security_employee_cents), 0),
                        COALESCE(SUM(gross_pay_cents), 0),
                        COALESCE(SUM(medicare_employee_cents + additional_medicare_cents), 0),
                        COALESCE(SUM(pre_tax_401k_cents), 0)
                 FROM payroll_tax_runs
                 WHERE pay_date >= ?1 AND pay_date <= ?2
                 GROUP BY employee_id, employee_name
                 ORDER BY employee_name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![y_start, y_end], |r| {
                Ok(W2EmployeeSummary {
                    employee_id: r.get(0)?,
                    employee_name: r.get(1)?,
                    wages_box1_cents: r.get(2)?,
                    federal_withheld_box2_cents: r.get(3)?,
                    ss_wages_box3_cents: r.get(4)?,
                    ss_tax_box4_cents: r.get(5)?,
                    medicare_wages_box5_cents: r.get(6)?,
                    medicare_tax_box6_cents: r.get(7)?,
                    pre_tax_401k_box12d_cents: r.get(8)?,
                })
            })
            .map_err(db_err)?;

        let mut employee_forms = Vec::new();
        let mut w3_total_wages_cents = 0i64;
        let mut w3_total_fed_withheld_cents = 0i64;
        let mut w3_total_ss_wages_cents = 0i64;
        let mut w3_total_ss_tax_cents = 0i64;
        let mut w3_total_medicare_wages_cents = 0i64;
        let mut w3_total_medicare_tax_cents = 0i64;

        for row in rows {
            let f = row.map_err(db_err)?;
            w3_total_wages_cents += f.wages_box1_cents;
            w3_total_fed_withheld_cents += f.federal_withheld_box2_cents;
            w3_total_ss_wages_cents += f.ss_wages_box3_cents;
            w3_total_ss_tax_cents += f.ss_tax_box4_cents;
            w3_total_medicare_wages_cents += f.medicare_wages_box5_cents;
            w3_total_medicare_tax_cents += f.medicare_tax_box6_cents;
            employee_forms.push(f);
        }

        Ok(W2W3SummaryReport {
            year,
            employee_forms,
            w3_total_wages_cents,
            w3_total_fed_withheld_cents,
            w3_total_ss_wages_cents,
            w3_total_ss_tax_cents,
            w3_total_medicare_wages_cents,
            w3_total_medicare_tax_cents,
        })
    }

    // ---------------------------------------------------------------------
    // NACHA ACH Direct Deposit Export (strict 94-char fixed width, 10-line blocks)
    // ---------------------------------------------------------------------

    pub fn export_nacha_ach_file(&self, input: NachaBatchInput) -> LedgerResult<String> {
        let orig_routing = digits_only(&input.originating_routing);
        if orig_routing.len() != 9 {
            return Err(LedgerError::Validation(
                "Originating routing number must be exactly 9 digits".to_string(),
            ));
        }
        let ein_digits = digits_only(&input.company_ein);
        let ein_9 = format!("{:0>9}", &ein_digits[..ein_digits.len().min(9)]);
        let company_id_10 = format!("1{ein_9}");
        let orig_dfi_8 = &orig_routing[0..8];

        let sec_raw = if input.sec_code.trim().is_empty() {
            "PPD"
        } else {
            input.sec_code.trim()
        };
        let sec_code = ascii_upper_pad_right(sec_raw, 3);
        let eff_date = format_yymmdd(&input.effective_entry_date);
        let now = Utc::now();
        let file_date = now.format("%y%m%d").to_string();
        let file_time = now.format("%H%M").to_string();

        if input.entries.is_empty() {
            return Err(LedgerError::Validation(
                "NACHA batch must contain at least one entry".to_string(),
            ));
        }

        let mut lines: Vec<String> = Vec::new();

        // Record Type 1: File Header (94 chars)
        let rec1 = format!(
            "101 {originating} {ein}{fdate}{ftime}A094101{bank}{company}        ",
            originating = orig_routing,
            ein = ein_9,
            fdate = file_date,
            ftime = file_time,
            bank = ascii_upper_pad_right(&input.bank_name, 23),
            company = ascii_upper_pad_right(&input.company_name, 23),
        );
        lines.push(rec1);

        // Record Type 5: Company / Batch Header (94 chars)
        let rec5 = format!(
            "5220{company}{disc}{cid}{sec}{edesc}{ddate}{edate}   1{odfi}0000001",
            company = ascii_upper_pad_right(&input.company_name, 16),
            disc = " ".repeat(20),
            cid = company_id_10,
            sec = sec_code,
            edesc = ascii_upper_pad_right("PAYROLL", 10),
            ddate = eff_date,
            edate = eff_date,
            odfi = orig_dfi_8,
        );
        lines.push(rec5);

        // Record Type 6: Entry Detail lines (94 chars each)
        let mut entry_hash: u128 = 0;
        let mut total_credit_cents: u128 = 0;

        for (idx, entry) in input.entries.iter().enumerate() {
            let routing = digits_only(&entry.routing_number);
            if routing.len() != 9 {
                return Err(LedgerError::Validation(format!(
                    "Entry '{}' routing number must be exactly 9 digits",
                    entry.recipient_name
                )));
            }
            if entry.account_number.trim().is_empty() {
                return Err(LedgerError::Validation(format!(
                    "Entry '{}' account number cannot be empty",
                    entry.recipient_name
                )));
            }
            if entry.amount_cents <= 0 {
                return Err(LedgerError::Validation(format!(
                    "Entry '{}' amount must be positive",
                    entry.recipient_name
                )));
            }

            let tx_code = if entry.account_type.trim().eq_ignore_ascii_case("SAVINGS") {
                "32"
            } else {
                "22"
            };
            let rdfi_8 = &routing[0..8];
            let check_digit = &routing[8..9];
            let rdfi_val: u128 = rdfi_8
                .parse()
                .map_err(|_| LedgerError::Validation("Invalid routing digits".to_string()))?;
            entry_hash = (entry_hash + rdfi_val) % 10_000_000_000;
            total_credit_cents += entry.amount_cents as u128;

            let seq = idx + 1;
            let rec6 = format!(
                "6{tx}{rdfi8}{chk}{acct}{amt:010}{id}{name}  0{odfi}{seq:07}",
                tx = tx_code,
                rdfi8 = rdfi_8,
                chk = check_digit,
                acct = ascii_pad_right(entry.account_number.trim(), 17),
                amt = entry.amount_cents as u128,
                id = ascii_pad_right(entry.id_number.trim(), 15),
                name = ascii_upper_pad_right(&entry.recipient_name, 22),
                odfi = orig_dfi_8,
                seq = seq,
            );
            lines.push(rec6);
        }

        let entry_count = input.entries.len();
        let hash_mod_10 = entry_hash % 10_000_000_000;

        // Record Type 8: Batch Control (94 chars)
        let rec8 = format!(
            "8220{cnt:06}{hash:010}{dr:012}{cr:012}{cid}{mac}{res}{odfi}0000001",
            cnt = entry_count,
            hash = hash_mod_10,
            dr = 0u64,
            cr = total_credit_cents,
            cid = company_id_10,
            mac = " ".repeat(19),
            res = " ".repeat(6),
            odfi = orig_dfi_8,
        );
        lines.push(rec8);

        // Record Type 9: File Control (94 chars)
        let block_count = (lines.len() + 1).div_ceil(10);
        let rec9 = format!(
            "9{batches:06}{blocks:06}{cnt:08}{hash:010}{dr:012}{cr:012}{res}",
            batches = 1u64,
            blocks = block_count,
            cnt = entry_count,
            hash = hash_mod_10,
            dr = 0u64,
            cr = total_credit_cents,
            res = " ".repeat(39),
        );
        lines.push(rec9);

        // Pad to multiple of 10 lines with 94 '9's
        let pad_line = "9".repeat(94);
        while lines.len() % 10 != 0 {
            lines.push(pad_line.clone());
        }

        // Verify strict 94-character width
        for (i, line) in lines.iter().enumerate() {
            if line.len() != 94 {
                return Err(LedgerError::Storage(format!(
                    "Internal NACHA formatting error on line {}: length {} != 94",
                    i + 1,
                    line.len()
                )));
            }
        }

        Ok(lines.join("\n"))
    }

    // ---------------------------------------------------------------------
    // Vendor W-9 & 1099-K Compliance
    // ---------------------------------------------------------------------

    pub fn upsert_vendor_w9(&mut self, input: VendorW9Input) -> LedgerResult<VendorW9Record> {
        self.ensure_payroll_loans_tables()?;

        let vendor_id = input.vendor_id.trim().to_string();
        let vendor_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM vendors WHERE id = ?1",
                params![vendor_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Vendor '{}' not found", vendor_id)))?;

        let received_date = input
            .w9_received_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                validate_iso_date(s)?;
                Ok::<_, LedgerError>(s.to_string())
            })
            .transpose()?;

        let tin_type = if input.tin_type.trim().is_empty() {
            "EIN".to_string()
        } else {
            input.tin_type.trim().to_uppercase()
        };
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO vendor_w9_records (
                    vendor_id, tin_type, tin_masked_or_value, legal_name,
                    tax_classification, w9_received_date, is_1099_eligible, notes, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(vendor_id) DO UPDATE SET
                    tin_type = excluded.tin_type,
                    tin_masked_or_value = excluded.tin_masked_or_value,
                    legal_name = excluded.legal_name,
                    tax_classification = excluded.tax_classification,
                    w9_received_date = excluded.w9_received_date,
                    is_1099_eligible = excluded.is_1099_eligible,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at",
                params![
                    vendor_id,
                    tin_type,
                    input.tin_masked_or_value.trim(),
                    input.legal_name.trim(),
                    input.tax_classification.trim(),
                    received_date,
                    if input.is_1099_eligible { 1 } else { 0 },
                    input.notes.trim(),
                    now,
                ],
            )
            .map_err(db_err)?;

        // Keep vendors.is_1099_eligible synchronized with W-9 compliance status
        self.sqlite
            .execute(
                "UPDATE vendors SET is_1099_eligible = ?1 WHERE id = ?2",
                params![if input.is_1099_eligible { 1 } else { 0 }, vendor_id],
            )
            .map_err(db_err)?;

        Ok(VendorW9Record {
            vendor_id,
            vendor_name,
            tin_type,
            tin_masked_or_value: input.tin_masked_or_value.trim().to_string(),
            legal_name: input.legal_name.trim().to_string(),
            tax_classification: input.tax_classification.trim().to_string(),
            w9_received_date: received_date,
            is_1099_eligible: input.is_1099_eligible,
            notes: input.notes.trim().to_string(),
            updated_at: now,
        })
    }

    pub fn list_vendor_w9s(&self) -> LedgerResult<Vec<VendorW9Record>> {
        self.ensure_payroll_loans_tables()?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT w.vendor_id, v.name, w.tin_type, w.tin_masked_or_value, w.legal_name,
                        w.tax_classification, w.w9_received_date, w.is_1099_eligible, w.notes, w.updated_at
                 FROM vendor_w9_records w
                 JOIN vendors v ON v.id = w.vendor_id
                 ORDER BY v.name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(VendorW9Record {
                    vendor_id: r.get(0)?,
                    vendor_name: r.get(1)?,
                    tin_type: r.get(2)?,
                    tin_masked_or_value: r.get(3)?,
                    legal_name: r.get(4)?,
                    tax_classification: r.get(5)?,
                    w9_received_date: r.get(6)?,
                    is_1099_eligible: r.get::<_, i64>(7)? != 0,
                    notes: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn get_1099_compliance_report(&self, year: i32) -> LedgerResult<Compliance1099Report> {
        self.ensure_payroll_loans_tables()?;

        let y_start = format!("{year:04}-01-01");
        let y_end = format!("{year:04}-12-31");

        let vendors = self.list_vendors()?;
        let w9_map: HashMap<String, VendorW9Record> = self
            .list_vendor_w9s()?
            .into_iter()
            .map(|w| (w.vendor_id.clone(), w))
            .collect();

        // Map vendor lowercase name -> vendor_id for direct disbursements without vendor_id
        let name_to_id: HashMap<String, String> = vendors
            .iter()
            .map(|v| (v.name.trim().to_lowercase(), v.id.clone()))
            .collect();

        // (total_payments_cents, excluded_card_or_tpso_cents) per vendor_id
        let mut totals: BTreeMap<String, (i64, i64)> = BTreeMap::new();

        // 1. Direct disbursements (CHECK vs CREDIT_CARD)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT vendor_id, payee_name, disbursement_type, total_cents
                     FROM direct_disbursements
                     WHERE disbursement_date >= ?1 AND disbursement_date <= ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![y_start, y_end], |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (vid_opt, payee_name, dtype, amt) = row.map_err(db_err)?;
                let resolved_id = vid_opt
                    .or_else(|| name_to_id.get(&payee_name.trim().to_lowercase()).cloned());
                if let Some(vid) = resolved_id {
                    let entry = totals.entry(vid).or_insert((0, 0));
                    entry.0 += amt;
                    if is_card_or_tpso_method(&dtype) {
                        entry.1 += amt;
                    }
                }
            }
        }

        // 2. Vendor bill payments (excludes credit card / PayPal / Stripe / 1099-K TPSO)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT b.vendor_id, p.payment_method, a.applied_cents
                     FROM bill_payment_allocations a
                     JOIN vendor_bill_payments p ON p.id = a.bill_payment_id
                     JOIN vendor_bills b ON b.id = a.bill_id
                     WHERE p.payment_date >= ?1 AND p.payment_date <= ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![y_start, y_end], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (vid, method, amt) = row.map_err(db_err)?;
                let entry = totals.entry(vid).or_insert((0, 0));
                entry.0 += amt;
                if is_card_or_tpso_method(&method) {
                    entry.1 += amt;
                }
            }
        }

        let mut report_rows = Vec::new();
        let mut missing_w9_count = 0usize;

        for v in vendors {
            let w9_opt = w9_map.get(&v.id);
            let is_eligible = w9_opt
                .map(|w| w.is_1099_eligible)
                .unwrap_or(v.is_1099_eligible);
            if !is_eligible {
                continue;
            }

            let (total_payments_cents, excluded_card_or_tpso_cents) =
                totals.get(&v.id).copied().unwrap_or((0, 0));
            let reportable_1099_cents =
                (total_payments_cents - excluded_card_or_tpso_cents).max(0);

            let has_w9 = w9_opt.is_some_and(|w| {
                !w.tin_masked_or_value.trim().is_empty()
                    && w.w9_received_date
                        .as_deref()
                        .is_some_and(|d| !d.trim().is_empty())
            });
            let meets_threshold = reportable_1099_cents >= FORM_1099_THRESHOLD_CENTS;

            let action_needed = if meets_threshold && !has_w9 {
                missing_w9_count += 1;
                "REQUEST_W9_REQUIRED"
            } else if meets_threshold && has_w9 {
                "ISSUE_1099_NEC"
            } else if excluded_card_or_tpso_cents > 0 && reportable_1099_cents == 0 {
                "EXCLUDED_1099K"
            } else if !has_w9 && reportable_1099_cents > 0 {
                "COLLECT_W9_RECOMMENDED"
            } else {
                "BELOW_THRESHOLD"
            }
            .to_string();

            report_rows.push(Compliance1099VendorRow {
                vendor_id: v.id,
                vendor_name: v.name,
                total_payments_cents,
                excluded_card_or_tpso_cents,
                reportable_1099_cents,
                has_w9,
                meets_threshold,
                action_needed,
            });
        }

        report_rows.sort_by(|a, b| {
            b.reportable_1099_cents
                .cmp(&a.reportable_1099_cents)
                .then_with(|| a.vendor_name.cmp(&b.vendor_name))
        });

        Ok(Compliance1099Report {
            year,
            threshold_cents: FORM_1099_THRESHOLD_CENTS,
            missing_w9_count,
            rows: report_rows,
        })
    }

    // ---------------------------------------------------------------------
    // Loan Manager: Amortization & Auto-JE Payments
    // ---------------------------------------------------------------------

    pub fn create_loan(&mut self, input: NewLoanInput) -> LedgerResult<LoanRecord> {
        self.ensure_payroll_loans_tables()?;

        if input.name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Loan name cannot be empty".to_string(),
            ));
        }
        if input.principal_cents <= 0 {
            return Err(LedgerError::Validation(
                "Loan principal must be greater than zero".to_string(),
            ));
        }
        if input.term_months <= 0 {
            return Err(LedgerError::Validation(
                "Loan term_months must be greater than zero".to_string(),
            ));
        }
        if input.annual_rate_bps < 0 {
            return Err(LedgerError::Validation(
                "annual_rate_bps cannot be negative".to_string(),
            ));
        }
        if input.escrow_monthly_cents < 0 {
            return Err(LedgerError::Validation(
                "escrow_monthly_cents cannot be negative".to_string(),
            ));
        }
        validate_iso_date(&input.start_date)?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let monthly_payment_cents = compute_monthly_payment_cents(
            input.principal_cents,
            input.annual_rate_bps,
            input.term_months,
        );
        let escrow_account_id = input
            .escrow_account_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        self.sqlite
            .execute(
                "INSERT INTO loans (
                    id, name, lender, original_principal_cents, remaining_principal_cents,
                    annual_rate_bps, term_months, monthly_payment_cents, escrow_monthly_cents,
                    start_date, liability_account_id, interest_expense_account_id,
                    escrow_account_id, active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 1, ?13)",
                params![
                    id,
                    input.name.trim(),
                    input.lender.trim(),
                    input.principal_cents,
                    input.annual_rate_bps,
                    input.term_months,
                    monthly_payment_cents,
                    input.escrow_monthly_cents,
                    input.start_date.trim(),
                    input.liability_account_id.trim(),
                    input.interest_expense_account_id.trim(),
                    escrow_account_id,
                    now,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "LOAN_CREATED",
            "LOAN",
            &id,
            &format!(
                "Created loan '{}' for ${:.2} over {} months at {:.2}% APR",
                input.name.trim(),
                input.principal_cents as f64 / 100.0,
                input.term_months,
                input.annual_rate_bps as f64 / 100.0
            ),
        )?;

        Ok(LoanRecord {
            id,
            name: input.name.trim().to_string(),
            lender: input.lender.trim().to_string(),
            original_principal_cents: input.principal_cents,
            remaining_principal_cents: input.principal_cents,
            annual_rate_bps: input.annual_rate_bps,
            term_months: input.term_months,
            monthly_payment_cents,
            escrow_monthly_cents: input.escrow_monthly_cents,
            start_date: input.start_date.trim().to_string(),
            liability_account_id: input.liability_account_id.trim().to_string(),
            interest_expense_account_id: input.interest_expense_account_id.trim().to_string(),
            escrow_account_id,
            active: true,
        })
    }

    pub fn list_loans(&self) -> LedgerResult<Vec<LoanRecord>> {
        self.ensure_payroll_loans_tables()?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, lender, original_principal_cents, remaining_principal_cents,
                        annual_rate_bps, term_months, monthly_payment_cents, escrow_monthly_cents,
                        start_date, liability_account_id, interest_expense_account_id,
                        escrow_account_id, active
                 FROM loans
                 ORDER BY name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(LoanRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    lender: r.get(2)?,
                    original_principal_cents: r.get(3)?,
                    remaining_principal_cents: r.get(4)?,
                    annual_rate_bps: r.get(5)?,
                    term_months: r.get(6)?,
                    monthly_payment_cents: r.get(7)?,
                    escrow_monthly_cents: r.get(8)?,
                    start_date: r.get(9)?,
                    liability_account_id: r.get(10)?,
                    interest_expense_account_id: r.get(11)?,
                    escrow_account_id: r.get(12)?,
                    active: r.get::<_, i64>(13)? != 0,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn generate_amortization_schedule(
        &self,
        loan_id: &str,
    ) -> LedgerResult<Vec<AmortizationRow>> {
        self.ensure_payroll_loans_tables()?;

        let loan = self
            .list_loans()?
            .into_iter()
            .find(|l| l.id == loan_id.trim())
            .ok_or_else(|| LedgerError::NotFound(format!("Loan '{}' not found", loan_id)))?;

        let start_date = validate_iso_date(&loan.start_date)?;
        let monthly_rate = (loan.annual_rate_bps as f64) / 10_000.0 / 12.0;
        let mut balance = loan.original_principal_cents;
        let mut schedule = Vec::with_capacity(loan.term_months as usize);

        for n in 1..=loan.term_months {
            if balance <= 0 {
                break;
            }
            let due_date = add_months(start_date, n as u32)
                .format("%Y-%m-%d")
                .to_string();
            let interest_cents = (balance as f64 * monthly_rate).round() as i64;
            let escrow_cents = loan.escrow_monthly_cents;
            let scheduled_principal = (loan.monthly_payment_cents - interest_cents).max(0);
            let principal_cents = if n == loan.term_months || scheduled_principal >= balance {
                balance
            } else {
                scheduled_principal
            };
            let payment_cents = principal_cents + interest_cents + escrow_cents;
            balance = (balance - principal_cents).max(0);

            schedule.push(AmortizationRow {
                payment_number: n,
                due_date,
                payment_cents,
                principal_cents,
                interest_cents,
                escrow_cents,
                remaining_balance_cents: balance,
            });
        }

        Ok(schedule)
    }

    pub fn record_loan_payment(
        &mut self,
        input: RecordLoanPaymentInput,
    ) -> LedgerResult<LoanPaymentRecord> {
        self.ensure_payroll_loans_tables()?;
        validate_iso_date(&input.payment_date)?;

        if input.principal_cents < 0 || input.interest_cents < 0 || input.escrow_cents < 0 {
            return Err(LedgerError::Validation(
                "Loan payment components cannot be negative".to_string(),
            ));
        }
        let total_payment_cents =
            input.principal_cents + input.interest_cents + input.escrow_cents;
        if total_payment_cents <= 0 {
            return Err(LedgerError::Validation(
                "Loan payment total must be greater than zero".to_string(),
            ));
        }

        let loan = self
            .list_loans()?
            .into_iter()
            .find(|l| l.id == input.loan_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Loan '{}' not found", input.loan_id))
            })?;

        if input.escrow_cents > 0 && loan.escrow_account_id.is_none() {
            return Err(LedgerError::Validation(
                "Loan has no escrow_account_id configured for escrow payments".to_string(),
            ));
        }

        let mut je_lines = Vec::new();
        if input.principal_cents > 0 {
            je_lines.push(NewJournalLineInput {
                account_id: loan.liability_account_id.clone(),
                description: format!("Principal reduction — {}", loan.name),
                debit_cents: input.principal_cents,
                credit_cents: 0,
            });
        }
        if input.interest_cents > 0 {
            je_lines.push(NewJournalLineInput {
                account_id: loan.interest_expense_account_id.clone(),
                description: format!("Interest expense — {}", loan.name),
                debit_cents: input.interest_cents,
                credit_cents: 0,
            });
        }
        if input.escrow_cents > 0 {
            if let Some(ref escrow_acc) = loan.escrow_account_id {
                je_lines.push(NewJournalLineInput {
                    account_id: escrow_acc.clone(),
                    description: format!("Escrow funding — {}", loan.name),
                    debit_cents: input.escrow_cents,
                    credit_cents: 0,
                });
            }
        }
        je_lines.push(NewJournalLineInput {
            account_id: input.bank_account_id.trim().to_string(),
            description: format!("Loan payment — {}", loan.name),
            debit_cents: 0,
            credit_cents: total_payment_cents,
        });

        let memo = if input.memo.trim().is_empty() {
            format!("Loan payment — {}", loan.name)
        } else {
            input.memo.trim().to_string()
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.payment_date.trim().to_string(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("LOAN_PAYMENT".to_string()),
            lines: je_lines,
        })?;

        let remaining_principal_after_cents =
            (loan.remaining_principal_cents - input.principal_cents).max(0);
        let new_active = if remaining_principal_after_cents > 0 {
            1
        } else {
            0
        };

        let payment_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "UPDATE loans SET remaining_principal_cents = ?1, active = ?2 WHERE id = ?3",
                params![remaining_principal_after_cents, new_active, loan.id],
            )
            .map_err(db_err)?;

        self.sqlite
            .execute(
                "INSERT INTO loan_payments (
                    id, loan_id, payment_date, bank_account_id,
                    principal_cents, interest_cents, escrow_cents, total_payment_cents,
                    remaining_principal_after_cents, memo, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    payment_id,
                    loan.id,
                    input.payment_date.trim(),
                    input.bank_account_id.trim(),
                    input.principal_cents,
                    input.interest_cents,
                    input.escrow_cents,
                    total_payment_cents,
                    remaining_principal_after_cents,
                    memo,
                    je.id,
                    now,
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "LOAN_PAYMENT_RECORDED",
            "LOAN_PAYMENT",
            &payment_id,
            &format!(
                "Recorded payment of ${:.2} on '{}' (remaining ${:.2}, JE {})",
                total_payment_cents as f64 / 100.0,
                loan.name,
                remaining_principal_after_cents as f64 / 100.0,
                je.entry_number
            ),
        )?;

        Ok(LoanPaymentRecord {
            id: payment_id,
            loan_id: loan.id,
            payment_date: input.payment_date.trim().to_string(),
            bank_account_id: input.bank_account_id.trim().to_string(),
            principal_cents: input.principal_cents,
            interest_cents: input.interest_cents,
            escrow_cents: input.escrow_cents,
            total_payment_cents,
            remaining_principal_after_cents,
            memo,
            journal_entry_id: je.id,
            created_at: now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        AccountSubtype, ChartTemplate, NewAccountInput, NewBillPaymentAllocationInput,
        NewDirectDisbursementInput, NewDirectDisbursementLineInput, NewEmployeeInput,
        NewVendorBillInput, NewVendorBillLineInput, NewVendorBillPaymentInput,
    };

    fn setup_storage() -> (LedgerStorage, String, String, String, String, String) {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Payroll Test Co".to_string(),
                legal_name: "Payroll Test Co LLC".to_string(),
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
        let interest_id = storage
            .resolve_or_create_system_account(
                "6900",
                "Loan Interest Expense",
                AccountSubtype::Expense,
            )
            .unwrap();
        let escrow_id = storage
            .create_account(NewAccountInput {
                code: "1350".to_string(),
                name: "Loan Escrow Asset".to_string(),
                account_subtype: AccountSubtype::OtherCurrentAsset,
                parent_id: None,
                description: "Property tax and insurance escrow".to_string(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap()
            .account
            .id;
        (storage, bank_id, expense_id, liab_id, interest_id, escrow_id)
    }

    #[test]
    fn test_payroll_tax_caps_ss_medicare_futa_suta() {
        // 1. Social Security cap ($176,100) — only $1,000 of $5,000 gross is SS-taxable
        let ss_cap = calculate_payroll_withholding(&PayrollCalcInput {
            gross_pay_cents: 500_000,         // $5,000
            ytd_gross_before_cents: 17_510_000, // $175,100
            pay_periods_per_year: 26,
            filing_status: "SINGLE".to_string(),
            allowances: 0,
            pre_tax_401k_cents: 50_000,   // $500
            pre_tax_health_cents: 25_000, // $250
            suta_rate_bps: 270,           // 2.7%
        });
        assert_eq!(ss_cap.pre_tax_deductions_cents, 75_000);
        assert_eq!(ss_cap.federal_taxable_cents, 425_000);
        assert_eq!(ss_cap.social_security_employee_cents, 6_200); // 6.2% of $1,000
        assert_eq!(ss_cap.social_security_employer_cents, 6_200);
        assert_eq!(ss_cap.medicare_employee_cents, 7_250); // 1.45% of $5,000
        assert_eq!(ss_cap.additional_medicare_cents, 0);
        assert_eq!(ss_cap.futa_cents, 0); // already over $7,000
        assert_eq!(ss_cap.suta_cents, 0);
        assert!(ss_cap.federal_withholding_cents > 0);
        assert_eq!(
            ss_cap.net_pay_cents,
            500_000
                - 75_000
                - ss_cap.federal_withholding_cents
                - ss_cap.social_security_employee_cents
                - ss_cap.medicare_employee_cents
        );

        // 2. Additional Medicare over $200,000 — crosses threshold by $3,000
        let med_add = calculate_payroll_withholding(&PayrollCalcInput {
            gross_pay_cents: 500_000,         // $5,000
            ytd_gross_before_cents: 19_800_000, // $198,000
            pay_periods_per_year: 26,
            filing_status: "MARRIED".to_string(),
            allowances: 0,
            pre_tax_401k_cents: 0,
            pre_tax_health_cents: 0,
            suta_rate_bps: 300,
        });
        assert_eq!(med_add.social_security_employee_cents, 0); // over $176,100
        assert_eq!(med_add.medicare_employee_cents, 7_250); // 1.45% of $5,000
        assert_eq!(med_add.additional_medicare_cents, 2_700); // 0.9% of $3,000

        // 3. FUTA & SUTA cap ($7,000) — $2,000 remaining of $4,000 gross
        let futa_cap = calculate_payroll_withholding(&PayrollCalcInput {
            gross_pay_cents: 400_000,        // $4,000
            ytd_gross_before_cents: 500_000, // $5,000
            pay_periods_per_year: 26,
            filing_status: "SINGLE".to_string(),
            allowances: 0,
            pre_tax_401k_cents: 0,
            pre_tax_health_cents: 0,
            suta_rate_bps: 270, // 2.7%
        });
        assert_eq!(futa_cap.futa_cents, 1_200); // 0.6% of $2,000
        assert_eq!(futa_cap.suta_cents, 5_400); // 2.7% of $2,000
        assert_eq!(
            futa_cap.total_employer_tax_cents,
            futa_cap.social_security_employer_cents
                + futa_cap.medicare_employer_cents
                + 1_200
                + 5_400
        );
    }

    #[test]
    fn test_payroll_runs_forms_941_940_w2_w3_and_pto() {
        let (mut storage, bank_id, expense_id, liab_id, _, _) = setup_storage();
        let emp = storage
            .upsert_employee(NewEmployeeInput {
                id: None,
                name: "Ada Lovelace".to_string(),
                email: "ada@example.com".to_string(),
                phone: "555-0100".to_string(),
                role_title: "Engineer".to_string(),
                compensation_type: "SALARY".to_string(),
                hourly_rate_cents: 0,
                annual_salary_cents: 130_000_00,
                filing_status: "SINGLE".to_string(),
                allowances: 0,
                bank_routing_masked: "****1234".to_string(),
            })
            .unwrap();

        let r1 = storage
            .run_full_payroll_v2(RunFullPayrollInput {
                employee_id: emp.id.clone(),
                pay_date: "2026-01-15".to_string(),
                period_start: "2026-01-01".to_string(),
                period_end: "2026-01-14".to_string(),
                gross_pay_cents: 500_000, // $5,000
                pay_periods_per_year: 26,
                filing_status: "SINGLE".to_string(),
                pre_tax_401k_cents: 30_000,   // $300
                pre_tax_health_cents: 20_000, // $200
                suta_rate_bps: 270,
                pto_accrued_hours: 4.0,
                pto_used_hours: 0.0,
                bank_account_id: bank_id.clone(),
                payroll_expense_account_id: expense_id.clone(),
                tax_liability_account_id: liab_id.clone(),
            })
            .unwrap();
        assert_eq!(r1.ytd_gross_before_cents, 0);
        assert_eq!(r1.pto_balance_after_hours, 4.0);
        assert_eq!(r1.breakdown.futa_cents, 3_000); // 0.6% of $5,000

        let r2 = storage
            .run_full_payroll_v2(RunFullPayrollInput {
                employee_id: emp.id.clone(),
                pay_date: "2026-01-29".to_string(),
                period_start: "2026-01-15".to_string(),
                period_end: "2026-01-28".to_string(),
                gross_pay_cents: 500_000, // $5,000 (YTD becomes $10,000)
                pay_periods_per_year: 26,
                filing_status: "SINGLE".to_string(),
                pre_tax_401k_cents: 30_000,
                pre_tax_health_cents: 20_000,
                suta_rate_bps: 270,
                pto_accrued_hours: 4.0,
                pto_used_hours: 1.5,
                bank_account_id: bank_id,
                payroll_expense_account_id: expense_id,
                tax_liability_account_id: liab_id,
            })
            .unwrap();
        assert_eq!(r2.ytd_gross_before_cents, 500_000);
        assert_eq!(r2.pto_balance_after_hours, 6.5);
        assert_eq!(r2.breakdown.futa_cents, 1_200); // 0.6% of remaining $2,000

        let runs = storage.list_payroll_tax_runs(Some(2026)).unwrap();
        assert_eq!(runs.len(), 2);

        // Verify balanced JE was posted
        let je = storage.get_journal_entry(&r1.journal_entry_id).unwrap();
        assert_eq!(je.total_debit_cents, je.total_credit_cents);
        assert_eq!(
            je.total_debit_cents,
            r1.breakdown.gross_pay_cents + r1.breakdown.total_employer_tax_cents
        );

        let f941 = storage.generate_form_941_summary(2026, 1).unwrap();
        assert_eq!(f941.employee_count, 1);
        assert_eq!(f941.total_wages_cents, 900_000); // $9,000 federal taxable
        assert_eq!(f941.ss_taxable_wages_cents, 1_000_000); // $10,000
        assert_eq!(f941.ss_tax_cents, 124_000); // 12.4% of $10,000
        assert_eq!(f941.medicare_taxable_wages_cents, 1_000_000);
        assert_eq!(f941.medicare_tax_cents, 29_000); // 2.9% of $10,000
        assert_eq!(
            f941.total_taxes_cents,
            f941.federal_tax_withheld_cents + f941.ss_tax_cents + f941.medicare_tax_cents
        );

        let f940 = storage.generate_form_940_summary(2026).unwrap();
        assert_eq!(f940.total_payments_cents, 1_000_000);
        assert_eq!(f940.exempt_payments_cents, 40_000); // $400 health
        assert_eq!(f940.futa_taxable_wages_cents, 700_000); // $7,000 cap
        assert_eq!(f940.excess_over_7k_cents, 260_000); // $9,600 - $7,000
        assert_eq!(f940.futa_tax_cents, 4_200); // 0.6% of $7,000

        let w2w3 = storage.generate_w2_w3_summaries(2026).unwrap();
        assert_eq!(w2w3.employee_forms.len(), 1);
        let w2 = &w2w3.employee_forms[0];
        assert_eq!(w2.wages_box1_cents, 900_000);
        assert_eq!(w2.ss_wages_box3_cents, 1_000_000);
        assert_eq!(w2.ss_tax_box4_cents, 62_000);
        assert_eq!(w2.medicare_wages_box5_cents, 1_000_000);
        assert_eq!(w2.medicare_tax_box6_cents, 14_500);
        assert_eq!(w2.pre_tax_401k_box12d_cents, 60_000);
        assert_eq!(w2w3.w3_total_wages_cents, w2.wages_box1_cents);
        assert_eq!(w2w3.w3_total_fed_withheld_cents, w2.federal_withheld_box2_cents);
        assert_eq!(w2w3.w3_total_ss_tax_cents, w2.ss_tax_box4_cents);
    }

    #[test]
    fn test_nacha_ach_fixed_width_and_padding() {
        let (storage, _, _, _, _, _) = setup_storage();
        let content = storage
            .export_nacha_ach_file(NachaBatchInput {
                company_name: "Acme Robotics Inc".to_string(),
                company_ein: "12-3456789".to_string(),
                bank_name: "First National Bank".to_string(),
                originating_routing: "021000021".to_string(),
                effective_entry_date: "2026-12-30".to_string(),
                sec_code: "PPD".to_string(),
                entries: vec![
                    NachaEntryInput {
                        recipient_name: "Ada Lovelace".to_string(),
                        routing_number: "011000015".to_string(),
                        account_number: "1234567890".to_string(),
                        account_type: "CHECKING".to_string(),
                        amount_cents: 250_000,
                        id_number: "EMP001".to_string(),
                    },
                    NachaEntryInput {
                        recipient_name: "Grace Hopper".to_string(),
                        routing_number: "026009593".to_string(),
                        account_number: "987654321".to_string(),
                        account_type: "SAVINGS".to_string(),
                        amount_cents: 375_000,
                        id_number: "EMP002".to_string(),
                    },
                ],
            })
            .unwrap();

        let lines: Vec<&str> = content.split('\n').collect();
        assert_eq!(lines.len(), 10); // 1+5+6+6+8+9 = 6 lines -> padded to 10
        assert!(lines.iter().all(|l| l.len() == 94));
        assert!(lines[0].starts_with('1'));
        assert!(lines[1].starts_with("5220"));
        assert!(lines[2].starts_with("622011000015"));
        assert!(lines[3].starts_with("632026009593"));
        assert!(lines[4].starts_with("8220"));
        assert!(lines[5].starts_with('9'));
        assert_eq!(lines[6], "9".repeat(94));
        assert_eq!(lines[9], "9".repeat(94));

        // Entry hash: (01100001 + 02600959) % 10^10 = 0003700960
        assert_eq!(&lines[4][10..20], "0003700960");
        assert_eq!(&lines[5][21..31], "0003700960");
        // Total credits: 250000 + 375000 = 625000
        assert_eq!(&lines[4][32..44], "000000625000");
        assert_eq!(&lines[5][43..55], "000000625000");
    }

    #[test]
    fn test_w9_and_1099_card_exclusion() {
        let (mut storage, bank_id, expense_id, _, _, _) = setup_storage();
        let codes = storage.get_account_code_to_id_map().unwrap();
        let ap_id = codes["2000"].clone();
        let cc_id = codes["2100"].clone();

        let v_check_no_w9 = storage
            .upsert_vendor(
                "Contractor Alpha",
                "Alpha Consulting",
                "alpha@example.com",
                "",
                "1 Main St",
                "Net 30",
                "",
                true,
            )
            .unwrap();

        let v_card_only = storage
            .upsert_vendor(
                "Contractor Beta",
                "Beta Labs",
                "beta@example.com",
                "",
                "2 Main St",
                "Net 30",
                "",
                true,
            )
            .unwrap();

        let v_w9_on_file = storage
            .upsert_vendor(
                "Contractor Gamma",
                "Gamma LLC",
                "gamma@example.com",
                "",
                "3 Main St",
                "Net 30",
                "99-1234567",
                true,
            )
            .unwrap();

        // Alpha: $1,200 by CHECK (reportable, missing W-9)
        storage
            .create_direct_disbursement(NewDirectDisbursementInput {
                disbursement_type: "CHECK".to_string(),
                doc_number: Some("CHK-101".to_string()),
                disbursement_date: "2026-04-10".to_string(),
                payment_account_id: bank_id.clone(),
                vendor_id: Some(v_check_no_w9.id.clone()),
                payee_name: v_check_no_w9.name.clone(),
                memo: "Consulting".to_string(),
                lines: vec![NewDirectDisbursementLineInput {
                    expense_account_id: expense_id.clone(),
                    description: "Dev work".to_string(),
                    amount_cents: 120_000,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: None,
                }],
            })
            .unwrap();

        // Beta: $1,000 by CREDIT_CARD + $500 PayPal bill payment (100% excluded 1099-K)
        storage
            .create_direct_disbursement(NewDirectDisbursementInput {
                disbursement_type: "CREDIT_CARD".to_string(),
                doc_number: Some("CC-201".to_string()),
                disbursement_date: "2026-05-01".to_string(),
                payment_account_id: cc_id.clone(),
                vendor_id: Some(v_card_only.id.clone()),
                payee_name: v_card_only.name.clone(),
                memo: "Paid by card".to_string(),
                lines: vec![NewDirectDisbursementLineInput {
                    expense_account_id: expense_id.clone(),
                    description: "Design".to_string(),
                    amount_cents: 100_000,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: None,
                }],
            })
            .unwrap();

        let beta_bill = storage
            .create_vendor_bill(NewVendorBillInput {
                bill_number: Some("BILL-B1".to_string()),
                vendor_id: v_card_only.id.clone(),
                ref_no: "".to_string(),
                bill_date: "2026-05-05".to_string(),
                due_date: "2026-06-04".to_string(),
                terms: "Net 30".to_string(),
                ap_account_id: Some(ap_id),
                memo: "".to_string(),
                lines: vec![NewVendorBillLineInput {
                    expense_account_id: expense_id.clone(),
                    item_id: None,
                    item_name: None,
                    description: "PayPal work".to_string(),
                    amount_cents: 50_000,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: None,
                }],
            })
            .unwrap();
        storage
            .pay_vendor_bills(NewVendorBillPaymentInput {
                payment_date: "2026-05-10".to_string(),
                payment_account_id: bank_id.clone(),
                payment_method: "PayPal".to_string(),
                reference_number: "PP-99".to_string(),
                memo: "".to_string(),
                allocations: vec![NewBillPaymentAllocationInput {
                    bill_id: beta_bill.id,
                    applied_cents: 50_000,
                }],
            })
            .unwrap();

        // Gamma: $900 by CHECK with valid W-9 on file
        storage
            .create_direct_disbursement(NewDirectDisbursementInput {
                disbursement_type: "CHECK".to_string(),
                doc_number: Some("CHK-301".to_string()),
                disbursement_date: "2026-06-01".to_string(),
                payment_account_id: bank_id,
                vendor_id: Some(v_w9_on_file.id.clone()),
                payee_name: v_w9_on_file.name.clone(),
                memo: "Advisory".to_string(),
                lines: vec![NewDirectDisbursementLineInput {
                    expense_account_id: expense_id,
                    description: "Advisory".to_string(),
                    amount_cents: 90_000,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: None,
                }],
            })
            .unwrap();
        storage
            .upsert_vendor_w9(VendorW9Input {
                vendor_id: v_w9_on_file.id.clone(),
                tin_type: "EIN".to_string(),
                tin_masked_or_value: "**-***4567".to_string(),
                legal_name: "Gamma LLC".to_string(),
                tax_classification: "LLC-S".to_string(),
                w9_received_date: Some("2026-01-10".to_string()),
                is_1099_eligible: true,
                notes: "Signed PDF received".to_string(),
            })
            .unwrap();

        assert_eq!(storage.list_vendor_w9s().unwrap().len(), 1);

        let report = storage.get_1099_compliance_report(2026).unwrap();
        assert_eq!(report.threshold_cents, 60_000);
        assert_eq!(report.missing_w9_count, 1);

        let alpha = report
            .rows
            .iter()
            .find(|r| r.vendor_id == v_check_no_w9.id)
            .unwrap();
        assert_eq!(alpha.reportable_1099_cents, 120_000);
        assert_eq!(alpha.excluded_card_or_tpso_cents, 0);
        assert!(!alpha.has_w9);
        assert!(alpha.meets_threshold);
        assert_eq!(alpha.action_needed, "REQUEST_W9_REQUIRED");

        let beta = report
            .rows
            .iter()
            .find(|r| r.vendor_id == v_card_only.id)
            .unwrap();
        assert_eq!(beta.total_payments_cents, 150_000);
        assert_eq!(beta.excluded_card_or_tpso_cents, 150_000);
        assert_eq!(beta.reportable_1099_cents, 0);
        assert!(!beta.meets_threshold);
        assert_eq!(beta.action_needed, "EXCLUDED_1099K");

        let gamma = report
            .rows
            .iter()
            .find(|r| r.vendor_id == v_w9_on_file.id)
            .unwrap();
        assert!(gamma.has_w9);
        assert!(gamma.meets_threshold);
        assert_eq!(gamma.action_needed, "ISSUE_1099_NEC");
    }

    #[test]
    fn test_loan_amortization_and_balanced_payment_je() {
        let (mut storage, bank_id, _, liab_id, interest_id, escrow_id) = setup_storage();
        let loan = storage
            .create_loan(NewLoanInput {
                name: "Equipment Note".to_string(),
                lender: "First Commercial Bank".to_string(),
                principal_cents: 1_200_000, // $12,000
                annual_rate_bps: 600,       // 6.00% APR
                term_months: 12,
                start_date: "2026-01-31".to_string(),
                escrow_monthly_cents: 10_000, // $100/mo escrow
                liability_account_id: liab_id,
                interest_expense_account_id: interest_id,
                escrow_account_id: Some(escrow_id),
            })
            .unwrap();

        assert_eq!(storage.list_loans().unwrap().len(), 1);
        assert!(loan.monthly_payment_cents > 100_000);

        let sched = storage.generate_amortization_schedule(&loan.id).unwrap();
        assert_eq!(sched.len(), 12);
        // Month-end clamping check: Jan 31 + 1 month -> Feb 28 (2026 non-leap)
        assert_eq!(sched[0].due_date, "2026-02-28");
        assert_eq!(sched[11].remaining_balance_cents, 0);
        let sum_principal: i64 = sched.iter().map(|r| r.principal_cents).sum();
        assert_eq!(sum_principal, 1_200_000);

        let first = &sched[0];
        let pmt = storage
            .record_loan_payment(RecordLoanPaymentInput {
                loan_id: loan.id.clone(),
                payment_date: first.due_date.clone(),
                bank_account_id: bank_id,
                principal_cents: first.principal_cents,
                interest_cents: first.interest_cents,
                escrow_cents: first.escrow_cents,
                memo: "Month 1 installment".to_string(),
            })
            .unwrap();

        assert_eq!(pmt.total_payment_cents, first.payment_cents);
        assert_eq!(
            pmt.remaining_principal_after_cents,
            first.remaining_balance_cents
        );

        let je = storage.get_journal_entry(&pmt.journal_entry_id).unwrap();
        assert_eq!(je.total_debit_cents, first.payment_cents);
        assert_eq!(je.total_credit_cents, first.payment_cents);

        let updated = storage.list_loans().unwrap();
        assert_eq!(
            updated[0].remaining_principal_cents,
            first.remaining_balance_cents
        );
        assert!(updated[0].active);
    }
}
