use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckPrintQueueItem {
    pub id: String,
    pub source_type: String, // "CHECK" | "BILL_PAYMENT"
    pub source_id: String,
    pub bank_account_id: String,
    pub payee_name: String,
    pub payment_date: String,
    pub amount_cents: i64,
    pub memo: String,
    pub check_number: Option<String>,
    pub status: String, // "QUEUED" | "PRINTED"
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueCheckPrintInput {
    pub source_type: String,
    pub source_id: String,
    pub bank_account_id: String,
    pub payee_name: String,
    pub payment_date: String,
    pub amount_cents: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkChecksPrintedInput {
    pub ids: Vec<String>,
    pub starting_check_number: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocumentAttachment {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub content_base64: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDocumentAttachmentInput {
    pub entity_type: String,
    pub entity_id: String,
    pub file_name: String,
    pub mime_type: String,
    pub content_base64: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FormTemplateConfig {
    pub form_type: String, // "INVOICE" | "ESTIMATE" | "PURCHASE_ORDER" | "PACKING_SLIP"
    pub company_display_name: String,
    pub header_note: String,
    pub footer_note: String,
    pub accent_color: String,
    pub show_class_col: bool,
    pub show_tax_col: bool,
    pub show_balance_due: bool,
    pub logo_data_url: String,
    pub updated_at: String,
}

