use crate::error::LedgerError;
use crate::reports::ReportEngine;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InvoiceStatus {
    Draft,
    Open,
    Partial,
    Paid,
    Voided,
}

impl InvoiceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            InvoiceStatus::Draft => "DRAFT",
            InvoiceStatus::Open => "OPEN",
            InvoiceStatus::Partial => "PARTIAL",
            InvoiceStatus::Paid => "PAID",
            InvoiceStatus::Voided => "VOIDED",
        }
    }
}

impl fmt::Display for InvoiceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for InvoiceStatus {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "DRAFT" => Ok(InvoiceStatus::Draft),
            "OPEN" => Ok(InvoiceStatus::Open),
            "PARTIAL" => Ok(InvoiceStatus::Partial),
            "PAID" => Ok(InvoiceStatus::Paid),
            "VOIDED" | "VOID" => Ok(InvoiceStatus::Voided),
            other => Err(LedgerError::Validation(format!(
                "Unknown invoice status '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvoiceLine {
    pub id: String,
    pub invoice_id: String,
    pub line_number: usize,
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    /// Quantity scaled by 100 (e.g. 100 = 1.00 unit, 250 = 2.50 hours)
    pub quantity_hundredths: i64,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
    pub income_account_id: String,
    pub income_account_code: String,
    pub income_account_name: String,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Invoice {
    pub id: String,
    pub invoice_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub invoice_date: String,
    pub due_date: String,
    pub terms: String,
    pub status: InvoiceStatus,
    pub ar_account_id: String,
    pub memo: String,
    pub customer_message: String,
    pub subtotal_cents: i64,
    /// Sales tax rate in basis points (e.g., 825 = 8.25%)
    pub tax_rate_bps: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub amount_paid_cents: i64,
    pub balance_due_cents: i64,
    pub journal_entry_id: Option<String>,
    pub created_at: String,
    pub lines: Vec<InvoiceLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewInvoiceLineInput {
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    pub quantity_hundredths: i64,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
    pub income_account_id: Option<String>,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewInvoiceInput {
    pub invoice_number: Option<String>,
    pub customer_id: String,
    pub invoice_date: String,
    pub due_date: String,
    pub terms: String,
    pub ar_account_id: Option<String>,
    pub memo: String,
    pub customer_message: String,
    pub tax_rate_bps: i64,
    pub post_immediately: bool,
    pub lines: Vec<NewInvoiceLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaymentAllocation {
    pub id: String,
    pub payment_id: String,
    pub invoice_id: String,
    pub invoice_number: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomerPayment {
    pub id: String,
    pub payment_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub payment_date: String,
    pub payment_method: String, // "CHECK", "ACH", "CREDIT_CARD", "WIRE", "CASH"
    pub reference_number: String,
    pub deposit_to_account_id: String,
    pub deposit_to_account_name: String,
    pub total_amount_cents: i64,
    pub memo: String,
    pub journal_entry_id: String,
    /// Set once a payment sitting in Undeposited Funds is batched into a BankDeposit
    pub bank_deposit_id: Option<String>,
    pub created_at: String,
    pub allocations: Vec<PaymentAllocation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewPaymentAllocationInput {
    pub invoice_id: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCustomerPaymentInput {
    pub customer_id: String,
    pub payment_date: String,
    pub payment_method: String,
    pub reference_number: String,
    /// If None, defaults to `1200 · Undeposited Funds` (standard QuickBooks workflow)
    pub deposit_to_account_id: Option<String>,
    pub memo: String,
    pub allocations: Vec<NewPaymentAllocationInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BankDeposit {
    pub id: String,
    pub deposit_number: String,
    pub deposit_date: String,
    pub bank_account_id: String,
    pub bank_account_name: String,
    pub memo: String,
    pub gross_deposit_cents: i64,
    pub fee_account_id: Option<String>,
    pub fee_cents: i64,
    pub net_deposit_cents: i64,
    pub journal_entry_id: String,
    pub payment_ids: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewBankDepositInput {
    pub deposit_date: String,
    pub bank_account_id: String,
    pub memo: String,
    pub payment_ids: Vec<String>,
    pub fee_account_id: Option<String>,
    pub fee_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCustomerInput {
    pub name: String,
    pub company_name: String,
    pub parent_id: Option<String>,
    pub email: String,
    pub phone: String,
    pub billing_address: String,
    pub terms: String,
    pub credit_limit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCatalogItemInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub item_type: String,
    pub description: String,
    pub sales_price_cents: i64,
    pub purchase_cost_cents: i64,
    pub income_account_id: Option<String>,
    pub expense_account_id: Option<String>,
    #[serde(default)]
    pub asset_account_id: Option<String>,
    #[serde(default)]
    pub quantity_on_hand: Option<i64>,
    #[serde(default)]
    pub reorder_point: Option<i64>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArAgingInvoiceRow {
    pub invoice_id: String,
    pub invoice_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub invoice_date: String,
    pub due_date: String,
    pub days_past_due: i64,
    pub bucket: String, // "CURRENT", "1_30", "31_60", "61_90", "OVER_90"
    pub total_cents: i64,
    pub balance_due_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArAgingCustomerRow {
    pub customer_id: String,
    pub customer_name: String,
    pub current_cents: i64,
    pub days_1_30_cents: i64,
    pub days_31_60_cents: i64,
    pub days_61_90_cents: i64,
    pub over_90_cents: i64,
    pub total_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArAgingReport {
    pub engine: ReportEngine,
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub customer_rows: Vec<ArAgingCustomerRow>,
    pub invoice_rows: Vec<ArAgingInvoiceRow>,
    pub total_current_cents: i64,
    pub total_1_30_cents: i64,
    pub total_31_60_cents: i64,
    pub total_61_90_cents: i64,
    pub total_over_90_cents: i64,
    pub grand_total_cents: i64,
}

// ============================================================================
// Phase 8: Customer Estimates, Sales Receipts & Credit Memos
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EstimateLine {
    pub id: String,
    pub estimate_id: String,
    pub line_number: usize,
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    pub quantity_hundredths: i64,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
    pub income_account_id: String,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Estimate {
    pub id: String,
    pub estimate_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub estimate_date: String,
    pub expiration_date: String,
    pub status: String, // "ACTIVE", "ACCEPTED", "CONVERTED", "DECLINED"
    pub memo: String,
    pub customer_message: String,
    pub subtotal_cents: i64,
    pub tax_rate_bps: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub converted_invoice_id: Option<String>,
    pub converted_invoice_number: Option<String>,
    pub created_at: String,
    pub lines: Vec<EstimateLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewEstimateInput {
    pub estimate_number: Option<String>,
    pub customer_id: String,
    pub estimate_date: String,
    pub expiration_date: String,
    pub memo: String,
    pub customer_message: String,
    pub tax_rate_bps: i64,
    pub lines: Vec<NewInvoiceLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesReceiptLine {
    pub id: String,
    pub receipt_id: String,
    pub line_number: usize,
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    pub quantity_hundredths: i64,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
    pub income_account_id: String,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesReceipt {
    pub id: String,
    pub receipt_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub receipt_date: String,
    pub payment_method: String,
    pub reference_number: String,
    pub deposit_to_account_id: String,
    pub deposit_to_account_name: String,
    pub memo: String,
    pub subtotal_cents: i64,
    pub tax_rate_bps: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub journal_entry_id: String,
    pub created_at: String,
    pub lines: Vec<SalesReceiptLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewSalesReceiptInput {
    pub receipt_number: Option<String>,
    pub customer_id: String,
    pub receipt_date: String,
    pub payment_method: String,
    pub reference_number: String,
    pub deposit_to_account_id: Option<String>,
    pub memo: String,
    pub tax_rate_bps: i64,
    pub lines: Vec<NewInvoiceLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreditMemoLine {
    pub id: String,
    pub credit_memo_id: String,
    pub line_number: usize,
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    pub quantity_hundredths: i64,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
    pub income_account_id: String,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreditMemo {
    pub id: String,
    pub credit_memo_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub credit_date: String,
    pub ar_account_id: String,
    pub memo: String,
    pub subtotal_cents: i64,
    pub tax_rate_bps: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub remaining_credit_cents: i64,
    pub status: String, // "OPEN", "APPLIED"
    pub applied_invoice_id: Option<String>,
    pub applied_invoice_number: Option<String>,
    pub journal_entry_id: String,
    pub created_at: String,
    pub lines: Vec<CreditMemoLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCreditMemoInput {
    pub credit_memo_number: Option<String>,
    pub customer_id: String,
    pub credit_date: String,
    pub ar_account_id: Option<String>,
    pub memo: String,
    pub tax_rate_bps: i64,
    pub apply_to_invoice_id: Option<String>,
    pub lines: Vec<NewInvoiceLineInput>,
}

// ============================================================================
// Phase 14 & 15: Sales Orders, Progress Invoicing, Statements & Price Levels
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesOrderLine {
    pub id: String,
    pub so_id: String,
    pub line_number: usize,
    pub item_id: Option<String>,
    pub item_name: String,
    pub description: String,
    pub quantity_ordered_hundredths: i64,
    pub quantity_fulfilled_hundredths: i64,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
    pub income_account_id: String,
    pub class_name: Option<String>,
    pub is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SalesOrder {
    pub id: String,
    pub so_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub so_date: String,
    pub ship_date: String,
    pub status: String, // "OPEN" | "PARTIAL" | "FULFILLED" | "CLOSED"
    pub memo: String,
    pub customer_message: String,
    pub subtotal_cents: i64,
    pub tax_rate_bps: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub converted_invoice_id: Option<String>,
    pub converted_invoice_number: Option<String>,
    pub created_at: String,
    pub lines: Vec<SalesOrderLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewSalesOrderInput {
    pub so_number: Option<String>,
    pub customer_id: String,
    pub so_date: String,
    pub ship_date: String,
    pub memo: String,
    pub customer_message: String,
    pub tax_rate_bps: i64,
    pub lines: Vec<NewInvoiceLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FulfillSalesOrderLineSpec {
    pub line_number: usize,
    pub quantity_to_fulfill_hundredths: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FulfillSalesOrderInput {
    pub sales_order_id: String,
    pub invoice_date: String,
    pub due_date: String,
    pub ar_account_id: Option<String>,
    pub line_specs: Option<Vec<FulfillSalesOrderLineSpec>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressInvoiceEstimateInput {
    pub estimate_id: String,
    /// Milestone percentage in basis points (e.g. 2500 = 25%, 5000 = 50%, 10000 = 100%)
    pub percentage_bps: i64,
    pub invoice_date: String,
    pub due_date: String,
    pub ar_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomerStatementLine {
    pub date: String,
    pub doc_type: String,
    pub doc_number: String,
    pub description: String,
    pub charge_cents: i64,
    pub credit_cents: i64,
    pub running_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomerStatementReport {
    pub customer_id: String,
    pub customer_name: String,
    pub company_name: String,
    pub billing_address: String,
    pub start_date: String,
    pub end_date: String,
    pub opening_balance_cents: i64,
    pub lines: Vec<CustomerStatementLine>,
    pub total_charges_cents: i64,
    pub total_credits_cents: i64,
    pub ending_balance_cents: i64,
    pub current_cents: i64,
    pub days_1_30_cents: i64,
    pub days_31_60_cents: i64,
    pub days_61_90_cents: i64,
    pub over_90_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssessFinanceChargeInput {
    pub as_of_date: String,
    pub annual_rate_bps: i64, // e.g., 1800 = 18.00% APR
    pub min_charge_cents: i64,
    pub grace_days: i64,
    pub ar_account_id: Option<String>,
    pub income_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceLevel {
    pub id: String,
    pub name: String,
    pub level_type: String, // "FIXED_PCT"
    /// Adjustment in basis points (-1500 = -15.0% discount, +1000 = +10.0% markup)
    pub adjustment_bps: i64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertPriceLevelInput {
    pub id: Option<String>,
    pub name: String,
    pub adjustment_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomerRefund {
    pub id: String,
    pub refund_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub refund_date: String,
    pub payment_account_id: String,
    pub payment_method: String,
    pub credit_memo_id: Option<String>,
    pub memo: String,
    pub amount_cents: i64,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCustomerRefundInput {
    pub refund_number: Option<String>,
    pub customer_id: String,
    pub refund_date: String,
    pub payment_account_id: String,
    pub payment_method: String,
    pub credit_memo_id: Option<String>,
    pub memo: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BillableCostCandidate {
    pub source_type: String,
    pub source_id: String,
    pub line_id: String,
    pub doc_number: String,
    pub tx_date: String,
    pub vendor_or_worker: String,
    pub description: String,
    pub amount_cents: i64,
}

