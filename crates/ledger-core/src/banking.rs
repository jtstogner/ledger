use crate::account::AccountSubtype;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BankFeedRule {
    pub id: String,
    pub rule_name: String,
    pub match_text: String,
    pub direction: String, // "ANY" | "INFLOW" | "OUTFLOW"
    pub assign_payee: String,
    pub target_account_id: String,
    pub target_account_code: String,
    pub target_account_name: String,
    pub class_name: Option<String>,
    pub auto_clear: bool,
    pub priority: i32,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewBankFeedRuleInput {
    pub rule_name: String,
    pub match_text: String,
    pub direction: String,
    pub assign_payee: String,
    pub target_account_id: String,
    pub class_name: Option<String>,
    pub auto_clear: bool,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BankFeedItem {
    pub id: String,
    pub bank_account_id: String,
    pub bank_account_code: String,
    pub bank_account_name: String,
    pub fit_id: String,
    pub posted_date: String,
    pub payee_name: String,
    pub memo: String,
    pub amount_cents: i64, // positive = inflow/deposit, negative = outflow/check/charge
    pub trn_type: String,
    pub status: String, // "FOR_REVIEW" | "MATCHED" | "ADDED" | "EXCLUDED"
    pub matched_journal_entry_id: Option<String>,
    pub matched_entry_number: Option<String>,
    pub matched_line_id: Option<String>,
    pub suggested_rule_id: Option<String>,
    pub suggested_rule_name: Option<String>,
    pub suggested_payee: Option<String>,
    pub suggested_account_id: Option<String>,
    pub suggested_account_code: Option<String>,
    pub suggested_account_name: Option<String>,
    pub suggested_class_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportBankFeedInput {
    pub bank_account_id: String,
    pub file_name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcceptBankFeedItemInput {
    pub feed_item_id: String,
    pub action: String, // "MATCH_EXISTING" | "ADD_NEW" | "EXCLUDE"
    pub target_account_id: Option<String>,
    pub payee_name: Option<String>,
    pub memo: Option<String>,
    pub class_name: Option<String>,
    pub matched_journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReconciliationCandidateLine {
    pub line_id: String,
    pub journal_entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub source_type: String,
    pub memo: String,
    pub line_description: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub is_outflow: bool,
    pub amount_cents: i64,
    pub cleared_status: String, // "UNCLEARED" | "CLEARED" | "RECONCILED"
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReconciliationWorkspace {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_subtype: AccountSubtype,
    pub statement_date: String,
    pub beginning_balance_cents: i64,
    pub reconciled_count: usize,
    pub outflows: Vec<ReconciliationCandidateLine>,
    pub inflows: Vec<ReconciliationCandidateLine>,
    pub cleared_outflows_count: usize,
    pub cleared_outflows_cents: i64,
    pub cleared_inflows_count: usize,
    pub cleared_inflows_cents: i64,
    pub cleared_balance_cents: i64,
    pub register_ending_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishReconciliationInput {
    pub account_id: String,
    pub statement_date: String,
    pub statement_ending_balance_cents: i64,
    pub cleared_line_ids: Vec<String>,
    pub service_charge_cents: i64,
    pub service_charge_date: Option<String>,
    pub service_charge_account_id: Option<String>,
    pub interest_earned_cents: i64,
    pub interest_earned_date: Option<String>,
    pub interest_earned_account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BankReconciliationRecord {
    pub id: String,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub statement_date: String,
    pub beginning_balance_cents: i64,
    pub ending_balance_cents: i64,
    pub cleared_inflows_count: usize,
    pub cleared_inflows_cents: i64,
    pub cleared_outflows_count: usize,
    pub cleared_outflows_cents: i64,
    pub service_charge_cents: i64,
    pub interest_earned_cents: i64,
    pub reconciled_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FundsTransferRecord {
    pub id: String,
    pub transfer_number: String,
    pub transfer_date: String,
    pub from_account_id: String,
    pub from_account_code: String,
    pub from_account_name: String,
    pub to_account_id: String,
    pub to_account_code: String,
    pub to_account_name: String,
    pub amount_cents: i64,
    pub memo: String,
    pub journal_entry_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewFundsTransferInput {
    pub transfer_date: String,
    pub from_account_id: String,
    pub to_account_id: String,
    pub amount_cents: i64,
    pub memo: String,
}

