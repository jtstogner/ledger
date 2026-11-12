use crate::{LedgerError, LedgerResult, ReportEngine};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillStatus {
    Draft,
    Open,
    Partial,
    Paid,
    Voided,
}

impl BillStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            BillStatus::Draft => "Draft",
            BillStatus::Open => "Open",
            BillStatus::Partial => "Partial",
            BillStatus::Paid => "Paid",
            BillStatus::Voided => "Voided",
        }
    }
}

impl FromStr for BillStatus {
    type Err = LedgerError;

    fn from_str(s: &str) -> LedgerResult<Self> {
        match s.trim().to_uppercase().as_str() {
            "DRAFT" => Ok(BillStatus::Draft),
            "OPEN" => Ok(BillStatus::Open),
            "PARTIAL" => Ok(BillStatus::Partial),
            "PAID" => Ok(BillStatus::Paid),
            "VOIDED" | "VOID" => Ok(BillStatus::Voided),
            other => Err(LedgerError::Validation(format!(
                "Invalid bill status '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VendorBillLine {
    pub id: String,
    pub bill_id: String,
    pub line_number: usize,
    pub expense_account_id: String,
    pub expense_account_code: String,
    pub expense_account_name: String,
    pub item_id: Option<String>,
    pub item_name: Option<String>,
    pub description: String,
    pub amount_cents: i64,
    pub customer_job_id: Option<String>,
    pub customer_job_name: Option<String>,
    pub is_billable: bool,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VendorBill {
    pub id: String,
    pub bill_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub ref_no: String,
    pub bill_date: String,
    pub due_date: String,
    pub terms: String,
    pub status: BillStatus,
    pub ap_account_id: String,
    pub memo: String,
    pub total_cents: i64,
    pub amount_paid_cents: i64,
    pub balance_due_cents: i64,
    pub journal_entry_id: Option<String>,
    pub created_at: String,
    pub lines: Vec<VendorBillLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVendorBillLineInput {
    pub expense_account_id: String,
    pub item_id: Option<String>,
    pub item_name: Option<String>,
    pub description: String,
    pub amount_cents: i64,
    pub customer_job_id: Option<String>,
    pub is_billable: bool,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVendorBillInput {
    pub bill_number: Option<String>,
    pub vendor_id: String,
    pub ref_no: String,
    pub bill_date: String,
    pub due_date: String,
    pub terms: String,
    pub ap_account_id: Option<String>,
    pub memo: String,
    pub lines: Vec<NewVendorBillLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BillPaymentAllocation {
    pub id: String,
    pub bill_payment_id: String,
    pub bill_id: String,
    pub bill_number: String,
    pub vendor_name: String,
    pub applied_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VendorBillPayment {
    pub id: String,
    pub payment_number: String,
    pub payment_date: String,
    pub payment_account_id: String,
    pub payment_account_name: String,
    pub payment_method: String, // "Check", "ACH", "Credit Card", "Wire"
    pub reference_number: String,
    pub memo: String,
    pub total_amount_cents: i64,
    pub journal_entry_id: String,
    pub created_at: String,
    pub allocations: Vec<BillPaymentAllocation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewBillPaymentAllocationInput {
    pub bill_id: String,
    pub applied_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVendorBillPaymentInput {
    pub payment_date: String,
    pub payment_account_id: String,
    pub payment_method: String,
    pub reference_number: String,
    pub memo: String,
    pub allocations: Vec<NewBillPaymentAllocationInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirectDisbursementLine {
    pub id: String,
    pub disbursement_id: String,
    pub line_number: usize,
    pub expense_account_id: String,
    pub expense_account_code: String,
    pub expense_account_name: String,
    pub description: String,
    pub amount_cents: i64,
    pub customer_job_id: Option<String>,
    pub customer_job_name: Option<String>,
    pub is_billable: bool,
    pub class_name: Option<String>,
}

/// QuickBooks "Write Checks" or "Enter Credit Card Charges" immediate disbursement.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirectDisbursement {
    pub id: String,
    pub disbursement_type: String, // "CHECK" or "CREDIT_CARD"
    pub doc_number: String,
    pub disbursement_date: String,
    pub payment_account_id: String,
    pub payment_account_code: String,
    pub payment_account_name: String,
    pub vendor_id: Option<String>,
    pub payee_name: String,
    pub memo: String,
    pub total_cents: i64,
    pub journal_entry_id: String,
    pub created_at: String,
    pub lines: Vec<DirectDisbursementLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDirectDisbursementLineInput {
    pub expense_account_id: String,
    pub description: String,
    pub amount_cents: i64,
    pub customer_job_id: Option<String>,
    pub is_billable: bool,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDirectDisbursementInput {
    pub disbursement_type: String, // "CHECK" or "CREDIT_CARD"
    pub doc_number: Option<String>,
    pub disbursement_date: String,
    pub payment_account_id: String,
    pub vendor_id: Option<String>,
    pub payee_name: String,
    pub memo: String,
    pub lines: Vec<NewDirectDisbursementLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVendorInput {
    pub name: String,
    pub company_name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub terms: String,
    pub tax_id: String,
    pub is_1099_eligible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApAgingBillRow {
    pub bill_id: String,
    pub bill_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub ref_no: String,
    pub bill_date: String,
    pub due_date: String,
    pub days_past_due: i64,
    pub bucket: String,
    pub total_cents: i64,
    pub balance_due_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApAgingVendorRow {
    pub vendor_id: String,
    pub vendor_name: String,
    pub current_cents: i64,
    pub days_1_30_cents: i64,
    pub days_31_60_cents: i64,
    pub days_61_90_cents: i64,
    pub over_90_cents: i64,
    pub total_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApAgingReport {
    pub engine: ReportEngine,
    pub as_of_date: String,
    pub execution_time_us: u64,
    pub vendor_rows: Vec<ApAgingVendorRow>,
    pub bill_rows: Vec<ApAgingBillRow>,
    pub total_current_cents: i64,
    pub total_1_30_cents: i64,
    pub total_31_60_cents: i64,
    pub total_61_90_cents: i64,
    pub total_over_90_cents: i64,
    pub grand_total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vendor1099Row {
    pub vendor_id: String,
    pub vendor_name: String,
    pub company_name: String,
    pub tax_id: String,
    pub is_1099_eligible: bool,
    pub bill_payments_cents: i64,
    pub direct_checks_cents: i64,
    pub total_1099_payments_cents: i64,
    pub meets_threshold: bool, // >= $600.00 (60_000 cents)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vendor1099Report {
    pub start_date: String,
    pub end_date: String,
    pub threshold_cents: i64,
    pub rows: Vec<Vendor1099Row>,
    pub total_1099_disbursed_cents: i64,
    pub reportable_vendor_count: usize,
}

// ============================================================================
// Phase 8: Purchase Orders & Vendor Credits
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurchaseOrderLine {
    pub id: String,
    pub po_id: String,
    pub line_number: usize,
    pub expense_account_id: String,
    pub item_id: Option<String>,
    pub item_name: Option<String>,
    pub description: String,
    pub quantity: i64,
    #[serde(default)]
    pub quantity_received: i64,
    pub unit_cost_cents: i64,
    pub amount_cents: i64,
    pub customer_job_id: Option<String>,
    pub customer_job_name: Option<String>,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivePurchaseOrderLineSpec {
    pub line_number: usize,
    pub quantity_to_receive: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivePurchaseOrderPartialInput {
    pub po_id: String,
    pub bill_date: String,
    pub due_date: String,
    pub ap_account_id: Option<String>,
    pub line_specs: Vec<ReceivePurchaseOrderLineSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurchaseOrder {
    pub id: String,
    pub po_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub po_date: String,
    pub expected_date: String,
    pub status: String, // "OPEN", "RECEIVED", "CLOSED"
    pub memo: String,
    pub total_cents: i64,
    pub converted_bill_id: Option<String>,
    pub converted_bill_number: Option<String>,
    pub created_at: String,
    pub lines: Vec<PurchaseOrderLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewPurchaseOrderLineInput {
    pub expense_account_id: String,
    pub item_id: Option<String>,
    pub item_name: Option<String>,
    pub description: String,
    pub quantity: i64,
    pub unit_cost_cents: i64,
    pub amount_cents: i64,
    pub customer_job_id: Option<String>,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewPurchaseOrderInput {
    pub po_number: Option<String>,
    pub vendor_id: String,
    pub po_date: String,
    pub expected_date: String,
    pub memo: String,
    pub lines: Vec<NewPurchaseOrderLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VendorCreditLine {
    pub id: String,
    pub vendor_credit_id: String,
    pub line_number: usize,
    pub expense_account_id: String,
    pub expense_account_code: String,
    pub expense_account_name: String,
    pub description: String,
    pub amount_cents: i64,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VendorCredit {
    pub id: String,
    pub credit_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub ref_no: String,
    pub credit_date: String,
    pub ap_account_id: String,
    pub memo: String,
    pub total_cents: i64,
    pub remaining_credit_cents: i64,
    pub status: String, // "OPEN", "APPLIED"
    pub applied_bill_id: Option<String>,
    pub applied_bill_number: Option<String>,
    pub journal_entry_id: String,
    pub created_at: String,
    pub lines: Vec<VendorCreditLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVendorCreditInput {
    pub credit_number: Option<String>,
    pub vendor_id: String,
    pub ref_no: String,
    pub credit_date: String,
    pub ap_account_id: Option<String>,
    pub memo: String,
    pub apply_to_bill_id: Option<String>,
    pub lines: Vec<NewVendorBillLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemReceiptLine {
    pub id: String,
    pub receipt_id: String,
    pub line_number: usize,
    pub po_line_id: Option<String>,
    pub item_id: Option<String>,
    pub item_name: Option<String>,
    pub expense_account_id: String,
    pub description: String,
    pub quantity: i64,
    pub unit_cost_cents: i64,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemReceipt {
    pub id: String,
    pub receipt_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub po_id: Option<String>,
    pub receipt_date: String,
    pub ref_no: String,
    pub memo: String,
    pub status: String, // "OPEN", "BILLED"
    pub total_cents: i64,
    pub converted_bill_id: Option<String>,
    pub journal_entry_id: String,
    pub created_at: String,
    pub lines: Vec<ItemReceiptLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewItemReceiptLineInput {
    pub po_line_id: Option<String>,
    pub item_id: Option<String>,
    pub expense_account_id: String,
    pub description: String,
    pub quantity: i64,
    pub unit_cost_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewItemReceiptInput {
    pub receipt_number: Option<String>,
    pub vendor_id: String,
    pub po_id: Option<String>,
    pub receipt_date: String,
    pub ref_no: String,
    pub memo: String,
    pub lines: Vec<NewItemReceiptLineInput>,
}

