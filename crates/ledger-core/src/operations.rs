use serde::{Deserialize, Serialize};

// ─────────────────────────────────────────────────────────────────────────────
// 1. Inventory Valuation & Quantity/Value Adjustments
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryValuationRow {
    pub item_id: String,
    pub item_name: String,
    pub item_type: String,
    pub description: String,
    pub quantity_on_hand: i64,
    pub reorder_point: i64,
    pub average_cost_cents: i64,
    pub sales_price_cents: i64,
    pub asset_value_cents: i64,
    pub retail_value_cents: i64,
    pub percent_of_total_bps: i64,
    pub needs_reorder: bool,
    pub asset_account_id: Option<String>,
    pub expense_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryValuationReport {
    pub as_of_date: String,
    pub rows: Vec<InventoryValuationRow>,
    pub total_quantity: i64,
    pub total_asset_value_cents: i64,
    pub total_retail_value_cents: i64,
    pub reorder_alert_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryAdjustmentRecord {
    pub id: String,
    pub adjustment_date: String,
    pub reference_number: String,
    pub item_id: String,
    pub item_name: String,
    pub old_qty: i64,
    pub new_qty: i64,
    pub qty_change: i64,
    pub unit_cost_cents: i64,
    pub value_change_cents: i64,
    pub inventory_asset_account_id: String,
    pub adjustment_account_id: String,
    pub adjustment_account_name: String,
    pub memo: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewInventoryAdjustmentInput {
    pub adjustment_date: String,
    pub reference_number: String,
    pub item_id: String,
    pub new_qty: i64,
    pub unit_cost_cents: Option<i64>,
    pub inventory_asset_account_id: String,
    pub adjustment_account_id: String,
    pub memo: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. Memorized (Recurring) Transactions
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemorizedLineSpec {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub description: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemorizedTransaction {
    pub id: String,
    pub name: String,
    pub category: String,
    pub frequency: String,
    pub next_due_date: String,
    pub last_posted_date: Option<String>,
    pub auto_post: bool,
    pub memo: String,
    pub source_type: String,
    pub total_amount_cents: i64,
    pub lines: Vec<MemorizedLineSpec>,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewMemorizedLineInput {
    pub account_id: String,
    pub description: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewMemorizedTransactionInput {
    pub name: String,
    pub category: String,
    pub frequency: String,
    pub next_due_date: String,
    pub auto_post: bool,
    pub memo: String,
    pub lines: Vec<NewMemorizedLineInput>,
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Sales Tax Center (Multi-Rate Tax Codes, Liability Report & Pay Sales Tax)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesTaxCode {
    pub id: String,
    pub code: String,
    pub name: String,
    pub description: String,
    pub rate_bps: i64,
    pub tax_agency_vendor_id: Option<String>,
    pub tax_agency_vendor_name: String,
    pub tax_payable_account_id: String,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewSalesTaxCodeInput {
    pub code: String,
    pub name: String,
    pub description: String,
    pub rate_bps: i64,
    pub tax_agency_vendor_id: Option<String>,
    pub tax_payable_account_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesTaxLiabilityRow {
    pub code_id: String,
    pub code: String,
    pub name: String,
    pub tax_agency_name: String,
    pub rate_bps: i64,
    pub gross_sales_cents: i64,
    pub non_taxable_sales_cents: i64,
    pub taxable_sales_cents: i64,
    pub tax_collected_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesTaxRemittanceRecord {
    pub id: String,
    pub payment_date: String,
    pub period_end_date: String,
    pub reference_number: String,
    pub tax_agency_vendor_id: Option<String>,
    pub tax_agency_name: String,
    pub bank_account_id: String,
    pub bank_account_name: String,
    pub tax_payable_account_id: String,
    pub amount_cents: i64,
    pub memo: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesTaxLiabilityReport {
    pub start_date: String,
    pub end_date: String,
    pub rows: Vec<SalesTaxLiabilityRow>,
    pub total_gross_sales_cents: i64,
    pub total_non_taxable_sales_cents: i64,
    pub total_taxable_sales_cents: i64,
    pub total_tax_collected_cents: i64,
    pub current_tax_payable_balance_cents: i64,
    pub remittances: Vec<SalesTaxRemittanceRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaySalesTaxInput {
    pub payment_date: String,
    pub period_end_date: String,
    pub reference_number: String,
    pub tax_agency_vendor_id: Option<String>,
    pub bank_account_id: String,
    pub tax_payable_account_id: String,
    pub amount_cents: i64,
    pub memo: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. Time Tracking & Billable Hours to Invoice
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimeActivityEntry {
    pub id: String,
    pub activity_date: String,
    pub worker_name: String,
    pub customer_id: String,
    pub customer_name: String,
    pub service_item_id: Option<String>,
    pub service_item_name: String,
    pub description: String,
    pub duration_minutes: i64,
    pub hourly_rate_cents: i64,
    pub billable_amount_cents: i64,
    pub is_billable: bool,
    pub billing_status: String,
    pub invoice_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewTimeActivityInput {
    pub activity_date: String,
    pub worker_name: String,
    pub customer_id: String,
    pub service_item_id: Option<String>,
    pub description: String,
    pub duration_minutes: i64,
    pub hourly_rate_cents: i64,
    pub is_billable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConvertTimeToInvoiceInput {
    pub customer_id: String,
    pub time_entry_ids: Vec<String>,
    pub invoice_date: String,
    pub due_date: String,
    pub ar_account_id: String,
    pub default_income_account_id: String,
    pub memo: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. Year-End Closing & Retained Earnings Rollover
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YearEndClosingAccountRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YearEndClosingRecord {
    pub id: String,
    pub fiscal_year_end_date: String,
    pub retained_earnings_account_id: String,
    pub retained_earnings_account_name: String,
    pub total_revenue_cents: i64,
    pub total_expense_cents: i64,
    pub net_income_cents: i64,
    pub journal_entry_id: String,
    pub closed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YearEndClosePreview {
    pub fiscal_year_end_date: String,
    pub retained_earnings_account_id: String,
    pub retained_earnings_account_name: String,
    pub current_retained_earnings_cents: i64,
    pub post_close_retained_earnings_cents: i64,
    pub revenue_accounts: Vec<YearEndClosingAccountRow>,
    pub expense_accounts: Vec<YearEndClosingAccountRow>,
    pub total_revenue_cents: i64,
    pub total_expense_cents: i64,
    pub net_income_cents: i64,
    pub past_closings: Vec<YearEndClosingRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecuteYearEndCloseInput {
    pub fiscal_year_end_date: String,
    pub retained_earnings_account_id: String,
    pub set_period_lock_to_fiscal_end: bool,
    pub memo: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 6. Phase 12: Employees & Payroll Center
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Employee {
    pub id: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role_title: String,
    pub compensation_type: String, // "HOURLY" | "SALARY"
    pub hourly_rate_cents: i64,
    pub annual_salary_cents: i64,
    pub filing_status: String, // "SINGLE" | "MARRIED" | "HEAD_OF_HOUSEHOLD"
    pub allowances: i64,
    pub bank_routing_masked: String,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewEmployeeInput {
    pub id: Option<String>,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role_title: String,
    pub compensation_type: String,
    pub hourly_rate_cents: i64,
    pub annual_salary_cents: i64,
    pub filing_status: String,
    pub allowances: i64,
    pub bank_routing_masked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaycheckRecord {
    pub id: String,
    pub check_number: String,
    pub employee_id: String,
    pub employee_name: String,
    pub pay_period_start: String,
    pub pay_period_end: String,
    pub pay_date: String,
    pub hours_worked_hundredths: i64,
    pub gross_pay_cents: i64,
    pub federal_withholding_cents: i64,
    pub state_withholding_cents: i64,
    pub employee_ss_cents: i64,
    pub employee_medicare_cents: i64,
    pub employer_taxes_cents: i64,
    pub net_pay_cents: i64,
    pub bank_account_id: String,
    pub expense_account_id: String,
    pub liability_account_id: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunPayrollInput {
    pub employee_id: String,
    pub pay_period_start: String,
    pub pay_period_end: String,
    pub pay_date: String,
    pub hours_worked_hundredths: i64,
    pub bank_account_id: String,
    pub expense_account_id: Option<String>,
    pub liability_account_id: Option<String>,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayPayrollLiabilitiesInput {
    pub payment_date: String,
    pub reference_number: String,
    pub bank_account_id: String,
    pub liability_account_id: String,
    pub amount_cents: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayrollSummaryReport {
    pub start_date: String,
    pub end_date: String,
    pub paychecks: Vec<PaycheckRecord>,
    pub total_gross_pay_cents: i64,
    pub total_employee_withholdings_cents: i64,
    pub total_employer_taxes_cents: i64,
    pub total_net_pay_cents: i64,
    pub current_payroll_liability_balance_cents: i64,
}

// ─────────────────────────────────────────────────────────────────────────────
// 7. Phase 14: Inventory Assemblies & Bill of Materials (BOM)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BomComponent {
    pub id: String,
    pub assembly_item_id: String,
    pub component_item_id: String,
    pub component_item_name: String,
    pub quantity_per_assembly: i64,
    pub unit_cost_cents: i64,
    pub extended_cost_cents: i64,
    pub available_on_hand: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BomComponentInput {
    pub component_item_id: String,
    pub quantity_per_assembly: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaveItemBomInput {
    pub assembly_item_id: String,
    pub components: Vec<BomComponentInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssemblyBuildRecord {
    pub id: String,
    pub build_number: String,
    pub build_date: String,
    pub assembly_item_id: String,
    pub assembly_item_name: String,
    pub quantity_built: i64,
    pub unit_build_cost_cents: i64,
    pub total_build_cost_cents: i64,
    pub memo: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BuildAssemblyInput {
    pub assembly_item_id: String,
    pub quantity_to_build: i64,
    pub build_date: String,
    pub memo: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 8. Phase 16: Fixed Asset Manager & Multi-Currency Exchange Rates
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FixedAsset {
    pub id: String,
    pub asset_number: String,
    pub name: String,
    pub category: String,
    pub purchase_date: String,
    pub purchase_cost_cents: i64,
    pub salvage_value_cents: i64,
    pub useful_life_months: i64,
    pub depreciation_method: String, // "STRAIGHT_LINE" | "DOUBLE_DECLINING"
    pub accumulated_depreciation_cents: i64,
    pub net_book_value_cents: i64,
    pub asset_account_id: String,
    pub accum_depr_account_id: String,
    pub depr_expense_account_id: String,
    pub last_depreciation_date: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewFixedAssetInput {
    pub id: Option<String>,
    pub asset_number: Option<String>,
    pub name: String,
    pub category: String,
    pub purchase_date: String,
    pub purchase_cost_cents: i64,
    pub salvage_value_cents: i64,
    pub useful_life_months: i64,
    pub depreciation_method: String,
    pub asset_account_id: Option<String>,
    pub accum_depr_account_id: Option<String>,
    pub depr_expense_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordDepreciationInput {
    pub asset_id: String,
    pub depreciation_date: String,
    pub months_to_depreciate: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CurrencyExchangeRate {
    pub currency_code: String,
    pub currency_name: String,
    pub symbol: String,
    /// Exchange rate to USD in micro-units (1_000_000 = 1.000000 USD per 1 unit of foreign currency)
    pub rate_to_usd_micros: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertCurrencyRateInput {
    pub currency_code: String,
    pub currency_name: String,
    pub symbol: String,
    pub rate_to_usd_micros: i64,
}

