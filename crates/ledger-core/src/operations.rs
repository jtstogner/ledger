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

