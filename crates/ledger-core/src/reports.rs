use crate::account::{AccountSubtype, AccountType, AccountWithBalance, NormalBalance};
use crate::error::LedgerError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportEngine {
    Sqlite,
    DuckDb,
}

impl ReportEngine {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReportEngine::Sqlite => "SQLITE",
            ReportEngine::DuckDb => "DUCKDB",
        }
    }
}

impl fmt::Display for ReportEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for ReportEngine {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "SQLITE" | "SQLITE3" => Ok(ReportEngine::Sqlite),
            "DUCKDB" | "DUCK" => Ok(ReportEngine::DuckDb),
            other => Err(LedgerError::Validation(format!(
                "Unknown report engine '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountingBasis {
    Accrual,
    Cash,
}

impl AccountingBasis {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountingBasis::Accrual => "ACCRUAL",
            AccountingBasis::Cash => "CASH",
        }
    }
}

impl fmt::Display for AccountingBasis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for AccountingBasis {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "ACCRUAL" | "" => Ok(AccountingBasis::Accrual),
            "CASH" => Ok(AccountingBasis::Cash),
            other => Err(LedgerError::Validation(format!(
                "Unknown accounting basis '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrialBalanceRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub account_subtype: AccountSubtype,
    pub normal_balance: NormalBalance,
    pub raw_debit_cents: i64,
    pub raw_credit_cents: i64,
    pub debit_balance_cents: i64,
    pub credit_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrialBalanceReport {
    pub engine: ReportEngine,
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<TrialBalanceRow>,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    pub is_balanced: bool,
}

fn default_cleared_status() -> String {
    "UNCLEARED".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegisterEntryRow {
    pub line_id: String,
    pub journal_entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub memo: String,
    pub line_description: String,
    pub split_account_summary: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub signed_change_cents: i64,
    pub running_balance_cents: i64,
    #[serde(default = "default_cleared_status")]
    pub cleared_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountRegisterReport {
    pub account: AccountWithBalance,
    pub opening_balance_cents: i64,
    pub rows: Vec<RegisterEntryRow>,
    pub ending_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GeneralLedgerAccountSection {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub normal_balance: NormalBalance,
    pub opening_balance_cents: i64,
    pub lines: Vec<RegisterEntryRow>,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    pub ending_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GeneralLedgerReport {
    pub engine: ReportEngine,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub sections: Vec<GeneralLedgerAccountSection>,
    pub grand_total_debit_cents: i64,
    pub grand_total_credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StatementAccountRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub account_subtype: AccountSubtype,
    pub parent_id: Option<String>,
    pub amount_cents: i64,
    /// Basis points of total income (e.g., 10000 = 100.00%)
    pub pct_of_income_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfitAndLossReport {
    pub engine: ReportEngine,
    pub basis: AccountingBasis,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub income_rows: Vec<StatementAccountRow>,
    pub total_income_cents: i64,
    pub cogs_rows: Vec<StatementAccountRow>,
    pub total_cogs_cents: i64,
    pub gross_profit_cents: i64,
    pub expense_rows: Vec<StatementAccountRow>,
    pub total_expense_cents: i64,
    pub net_ordinary_income_cents: i64,
    pub other_income_rows: Vec<StatementAccountRow>,
    pub total_other_income_cents: i64,
    pub other_expense_rows: Vec<StatementAccountRow>,
    pub total_other_expense_cents: i64,
    pub net_other_income_cents: i64,
    pub net_income_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BalanceSheetReport {
    pub engine: ReportEngine,
    pub basis: AccountingBasis,
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub current_asset_rows: Vec<StatementAccountRow>,
    pub total_current_assets_cents: i64,
    pub fixed_asset_rows: Vec<StatementAccountRow>,
    pub total_fixed_assets_cents: i64,
    pub other_asset_rows: Vec<StatementAccountRow>,
    pub total_other_assets_cents: i64,
    pub total_assets_cents: i64,
    pub current_liability_rows: Vec<StatementAccountRow>,
    pub total_current_liabilities_cents: i64,
    pub long_term_liability_rows: Vec<StatementAccountRow>,
    pub total_long_term_liabilities_cents: i64,
    pub total_liabilities_cents: i64,
    pub equity_rows: Vec<StatementAccountRow>,
    /// Cumulative Net Income from periods prior to current fiscal year rolled into Retained Earnings
    pub prior_retained_earnings_cents: i64,
    /// Current fiscal year-to-date Net Income displayed at the bottom of Equity (QuickBooks standard)
    pub net_income_ytd_cents: i64,
    pub total_equity_cents: i64,
    pub total_liabilities_and_equity_cents: i64,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CashFlowReport {
    pub engine: ReportEngine,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub net_income_cents: i64,
    pub operating_adjustments: Vec<StatementAccountRow>,
    pub net_cash_from_operating_cents: i64,
    pub investing_activities: Vec<StatementAccountRow>,
    pub net_cash_from_investing_cents: i64,
    pub financing_activities: Vec<StatementAccountRow>,
    pub net_cash_from_financing_cents: i64,
    pub net_cash_change_cents: i64,
    pub beginning_cash_cents: i64,
    pub ending_cash_cents: i64,
}

// ============================================================================
// Phase 11: Profit & Loss by Class, Job Profitability & Global Find
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PnlByClassAccountRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub account_subtype: AccountSubtype,
    pub class_amounts_cents: Vec<i64>,
    pub unclassified_cents: i64,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfitAndLossByClassReport {
    pub engine: ReportEngine,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub class_names: Vec<String>,
    pub income_rows: Vec<PnlByClassAccountRow>,
    pub expense_rows: Vec<PnlByClassAccountRow>,
    pub class_income_totals_cents: Vec<i64>,
    pub unclassified_income_cents: i64,
    pub total_income_cents: i64,
    pub class_expense_totals_cents: Vec<i64>,
    pub unclassified_expense_cents: i64,
    pub total_expense_cents: i64,
    pub class_net_income_cents: Vec<i64>,
    pub unclassified_net_income_cents: i64,
    pub total_net_income_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobProfitabilityRow {
    pub customer_id: String,
    pub customer_name: String,
    pub company_name: String,
    pub billed_revenue_cents: i64,
    pub direct_cost_cents: i64,
    pub billable_time_cents: i64,
    pub gross_profit_cents: i64,
    pub margin_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobProfitabilityReport {
    pub engine: ReportEngine,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<JobProfitabilityRow>,
    pub total_revenue_cents: i64,
    pub total_cost_cents: i64,
    pub total_profit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GlobalFindResultRow {
    pub journal_entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub source_type: String,
    pub payee_or_entity: String,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub memo: String,
    pub amount_cents: i64,
    pub cleared_status: String,
}

// ============================================================================
// Phase 13: Budgets & Budget vs. Actual Reporting
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetAccountTarget {
    pub fiscal_year: i32,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub account_subtype: AccountSubtype,
    pub monthly_cents: [i64; 12],
    pub annual_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertBudgetTargetInput {
    pub fiscal_year: i32,
    pub account_id: String,
    pub monthly_cents: [i64; 12],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetVsActualRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub actual_cents: i64,
    pub budget_cents: i64,
    pub variance_cents: i64,
    pub pct_of_budget_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetVsActualReport {
    pub engine: ReportEngine,
    pub fiscal_year: i32,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub income_rows: Vec<BudgetVsActualRow>,
    pub expense_rows: Vec<BudgetVsActualRow>,
    pub total_actual_income_cents: i64,
    pub total_budget_income_cents: i64,
    pub total_actual_expense_cents: i64,
    pub total_budget_expense_cents: i64,
    pub actual_net_income_cents: i64,
    pub budget_net_income_cents: i64,
    pub variance_net_income_cents: i64,
    pub pct_of_budget_net_bps: i64,
}

// ============================================================================
// Milestone 1: Extended Report Center & Memorized Reports
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PeriodGranularity {
    Monthly,
    Quarterly,
}

impl FromStr for PeriodGranularity {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "MONTHLY" | "MONTH" | "" => Ok(PeriodGranularity::Monthly),
            "QUARTERLY" | "QUARTER" => Ok(PeriodGranularity::Quarterly),
            other => Err(LedgerError::Validation(format!(
                "Unknown period granularity '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PnlByPeriodAccountRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: AccountType,
    pub account_subtype: AccountSubtype,
    pub period_amounts_cents: Vec<i64>,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfitAndLossByPeriodReport {
    pub engine: ReportEngine,
    pub basis: AccountingBasis,
    pub granularity: PeriodGranularity,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub period_labels: Vec<String>,
    pub income_rows: Vec<PnlByPeriodAccountRow>,
    pub cogs_rows: Vec<PnlByPeriodAccountRow>,
    pub expense_rows: Vec<PnlByPeriodAccountRow>,
    pub period_income_totals_cents: Vec<i64>,
    pub total_income_cents: i64,
    pub period_cogs_totals_cents: Vec<i64>,
    pub total_cogs_cents: i64,
    pub period_gross_profit_cents: Vec<i64>,
    pub total_gross_profit_cents: i64,
    pub period_expense_totals_cents: Vec<i64>,
    pub total_expense_cents: i64,
    pub period_net_income_cents: Vec<i64>,
    pub total_net_income_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesBreakdownRow {
    pub key_id: String,
    pub name: String,
    pub secondary_label: String,
    pub transaction_count: i64,
    pub quantity_sold: i64,
    pub total_cents: i64,
    pub pct_of_total_bps: i64,
    pub average_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesBreakdownReport {
    pub engine: ReportEngine,
    pub dimension: String,
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<SalesBreakdownRow>,
    pub total_transactions: i64,
    pub total_amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenInvoiceRow {
    pub invoice_id: String,
    pub invoice_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub invoice_date: String,
    pub due_date: String,
    pub terms: String,
    pub days_past_due: i64,
    pub total_cents: i64,
    pub balance_due_cents: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenInvoicesReport {
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<OpenInvoiceRow>,
    pub total_open_balance_cents: i64,
    pub overdue_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnpaidBillRow {
    pub bill_id: String,
    pub bill_number: String,
    pub ref_no: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub bill_date: String,
    pub due_date: String,
    pub days_past_due: i64,
    pub total_cents: i64,
    pub balance_due_cents: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnpaidBillsReport {
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<UnpaidBillRow>,
    pub total_unpaid_cents: i64,
    pub overdue_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryStockStatusRow {
    pub item_id: String,
    pub sku: String,
    pub name: String,
    pub item_type: String,
    pub qty_on_hand: i64,
    pub reorder_point: i64,
    pub qty_on_po: i64,
    pub qty_on_so: i64,
    pub avg_cost_cents: i64,
    pub sales_price_cents: i64,
    pub asset_value_cents: i64,
    pub needs_reorder: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryStockStatusReport {
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<InventoryStockStatusRow>,
    pub total_asset_value_cents: i64,
    pub reorder_alert_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnbilledJobCostRow {
    pub source_type: String,
    pub source_id: String,
    pub doc_number: String,
    pub tx_date: String,
    pub customer_id: String,
    pub customer_name: String,
    pub vendor_or_worker: String,
    pub description: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnbilledJobCostsReport {
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<UnbilledJobCostRow>,
    pub total_unbilled_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransactionListRow {
    pub journal_entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub source_type: String,
    pub status: String,
    pub memo: String,
    pub account_summary: String,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransactionListReport {
    pub start_date: String,
    pub end_date: String,
    pub include_voided_only: bool,
    pub execution_time_us: u64,
    pub rows: Vec<TransactionListRow>,
    pub total_amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditTrailRow {
    pub id: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditTrailReport {
    pub start_date: String,
    pub end_date: String,
    pub execution_time_us: u64,
    pub rows: Vec<AuditTrailRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemorizedReport {
    pub id: String,
    pub name: String,
    pub group_name: String,
    pub report_type: String,
    pub basis: String,
    pub engine: String,
    pub start_date: String,
    pub end_date: String,
    pub as_of_date: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewMemorizedReportInput {
    pub name: String,
    pub group_name: String,
    pub report_type: String,
    pub basis: String,
    pub engine: String,
    pub start_date: String,
    pub end_date: String,
    pub as_of_date: String,
    pub notes: String,
}
