use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{validate_iso_date, LedgerError, LedgerResult};
use rusqlite::{params, Connection as SqliteConnection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

// ============================================================================
// Constants & DDL
// ============================================================================

const ENTERPRISE_CONTROLS_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS spend_approval_rules (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    doc_type TEXT NOT NULL,
    threshold_cents INTEGER NOT NULL DEFAULT 0,
    required_role TEXT NOT NULL DEFAULT 'ADMIN',
    step_order INTEGER NOT NULL DEFAULT 1,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_spend_approval_rules_doc
    ON spend_approval_rules(doc_type, active, step_order);

CREATE TABLE IF NOT EXISTS spend_approval_requests (
    id TEXT PRIMARY KEY,
    doc_type TEXT NOT NULL,
    doc_id TEXT NOT NULL,
    doc_number TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    vendor_or_payee TEXT NOT NULL DEFAULT '',
    memo TEXT NOT NULL DEFAULT '',
    matched_rule_id TEXT,
    matched_rule_name TEXT,
    required_role TEXT,
    current_step INTEGER NOT NULL DEFAULT 1,
    total_steps INTEGER NOT NULL DEFAULT 1,
    steps_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED')),
    requested_by TEXT NOT NULL DEFAULT 'system',
    decided_by TEXT,
    decided_at TEXT,
    decision_note TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_spend_approval_requests_status
    ON spend_approval_requests(status, created_at DESC);

CREATE TABLE IF NOT EXISTS custom_field_definitions (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    field_key TEXT NOT NULL UNIQUE,
    data_type TEXT NOT NULL CHECK (data_type IN ('TEXT', 'NUMBER', 'DATE', 'DROPDOWN', 'BOOLEAN')),
    applies_to TEXT NOT NULL CHECK (applies_to IN ('CUSTOMER', 'VENDOR', 'ITEM', 'ACCOUNT', 'INVOICE', 'BILL', 'PO', 'JOURNAL', 'ALL')),
    dropdown_options_json TEXT NOT NULL DEFAULT '[]',
    is_required INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS custom_field_values (
    id TEXT PRIMARY KEY,
    definition_id TEXT NOT NULL REFERENCES custom_field_definitions(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    value_text TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    UNIQUE(definition_id, entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_custom_field_values_entity
    ON custom_field_values(entity_type, entity_id);
CREATE INDEX IF NOT EXISTS idx_custom_field_values_def
    ON custom_field_values(definition_id);
"#;

const ACCOUNT_FK_REFS: &[(&str, &str)] = &[
    ("accounts", "parent_id"),
    ("vendors", "default_expense_account_id"),
    ("items", "income_account_id"),
    ("items", "expense_account_id"),
    ("items", "asset_account_id"),
    ("journal_lines", "account_id"),
    ("invoices", "ar_account_id"),
    ("invoice_lines", "income_account_id"),
    ("bank_deposits", "bank_account_id"),
    ("bank_deposits", "fee_account_id"),
    ("customer_payments", "deposit_to_account_id"),
    ("vendor_bills", "ap_account_id"),
    ("vendor_bill_lines", "expense_account_id"),
    ("vendor_bill_payments", "payment_account_id"),
    ("direct_disbursements", "payment_account_id"),
    ("direct_disbursement_lines", "expense_account_id"),
    ("bank_feed_rules", "target_account_id"),
    ("bank_feed_items", "bank_account_id"),
    ("bank_reconciliations", "account_id"),
    ("funds_transfers", "from_account_id"),
    ("funds_transfers", "to_account_id"),
    ("inventory_adjustments", "inventory_asset_account_id"),
    ("inventory_adjustments", "adjustment_account_id"),
    ("sales_tax_codes", "tax_payable_account_id"),
    ("sales_tax_remittances", "bank_account_id"),
    ("sales_tax_remittances", "tax_payable_account_id"),
    ("year_end_closings", "retained_earnings_account_id"),
    ("estimate_lines", "income_account_id"),
    ("sales_receipts", "deposit_to_account_id"),
    ("sales_receipt_lines", "income_account_id"),
    ("credit_memos", "ar_account_id"),
    ("credit_memo_lines", "income_account_id"),
    ("purchase_order_lines", "expense_account_id"),
    ("vendor_credits", "ap_account_id"),
    ("vendor_credit_lines", "expense_account_id"),
    ("paychecks", "bank_account_id"),
    ("paychecks", "expense_account_id"),
    ("paychecks", "liability_account_id"),
    ("sales_order_lines", "income_account_id"),
    ("fixed_assets", "asset_account_id"),
    ("fixed_assets", "accum_depr_account_id"),
    ("fixed_assets", "depr_expense_account_id"),
    ("item_receipt_lines", "expense_account_id"),
    ("customer_refunds", "payment_account_id"),
    ("check_print_queue", "bank_account_id"),
    ("bank_sync_account_links", "ledger_account_id"),
    ("financial_goals", "linked_account_id"),
    ("investment_holdings", "account_id"),
    // Lazy extension tables
    ("budget_envelopes", "category_account_id"),
    ("payroll_tax_runs", "bank_account_id"),
    ("payroll_tax_runs", "payroll_expense_account_id"),
    ("payroll_tax_runs", "tax_liability_account_id"),
    ("loans", "liability_account_id"),
    ("loans", "interest_expense_account_id"),
    ("loans", "escrow_account_id"),
    ("loan_payments", "bank_account_id"),
];

const CUSTOMER_FK_REFS: &[(&str, &str, Option<&str>)] = &[
    ("customers", "parent_id", None),
    ("invoices", "customer_id", Some("customer_name")),
    ("customer_payments", "customer_id", Some("customer_name")),
    ("vendor_bill_lines", "customer_job_id", Some("customer_job_name")),
    ("direct_disbursement_lines", "customer_job_id", Some("customer_job_name")),
    ("time_entries", "customer_id", None),
    ("estimates", "customer_id", Some("customer_name")),
    ("sales_receipts", "customer_id", Some("customer_name")),
    ("credit_memos", "customer_id", Some("customer_name")),
    ("purchase_order_lines", "customer_job_id", Some("customer_job_name")),
    ("sales_orders", "customer_id", Some("customer_name")),
    ("customer_refunds", "customer_id", Some("customer_name")),
    ("mileage_logs", "customer_id", Some("customer_name")),
    // Lazy extension table
    ("recurring_billing_schedules", "customer_id", Some("customer_name")),
];

const VENDOR_FK_REFS: &[(&str, &str, Option<&str>)] = &[
    ("vendor_bills", "vendor_id", Some("vendor_name")),
    ("direct_disbursements", "vendor_id", None),
    ("sales_tax_codes", "tax_agency_vendor_id", None),
    ("sales_tax_remittances", "tax_agency_vendor_id", None),
    ("purchase_orders", "vendor_id", Some("vendor_name")),
    ("vendor_credits", "vendor_id", Some("vendor_name")),
    ("item_receipts", "vendor_id", Some("vendor_name")),
];

const ITEM_FK_REFS: &[(&str, &str, Option<&str>)] = &[
    ("invoice_lines", "item_id", Some("item_name")),
    ("vendor_bill_lines", "item_id", Some("item_name")),
    ("inventory_adjustments", "item_id", None),
    ("time_entries", "service_item_id", None),
    ("estimate_lines", "item_id", Some("item_name")),
    ("sales_receipt_lines", "item_id", Some("item_name")),
    ("credit_memo_lines", "item_id", Some("item_name")),
    ("purchase_order_lines", "item_id", Some("item_name")),
    ("sales_order_lines", "item_id", Some("item_name")),
    ("assembly_builds", "assembly_item_id", Some("assembly_item_name")),
    ("item_receipt_lines", "item_id", Some("item_name")),
    ("inventory_lots", "item_id", Some("item_name")),
    // Lazy extension table
    ("inventory_site_transfers", "item_id", None),
];

// ============================================================================
// Public DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeTableImpact {
    pub table_name: String,
    pub column_name: String,
    pub affected_rows: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeRecordsPreview {
    pub entity_type: String,
    pub source_id: String,
    pub source_name: String,
    pub target_id: String,
    pub target_name: String,
    pub total_affected_rows: usize,
    pub table_impacts: Vec<MergeTableImpact>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeRecordsResult {
    pub entity_type: String,
    pub source_id: String,
    pub source_name: String,
    pub target_id: String,
    pub target_name: String,
    pub total_repointed_rows: usize,
    pub table_impacts: Vec<MergeTableImpact>,
    pub source_removed: bool,
    pub source_deactivated: bool,
    pub completed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpendApprovalRule {
    pub id: String,
    pub name: String,
    pub doc_type: String,
    pub threshold_cents: i64,
    pub required_role: String,
    pub step_order: i32,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertSpendApprovalRuleInput {
    pub id: Option<String>,
    pub name: String,
    pub doc_type: String,
    pub threshold_cents: i64,
    pub required_role: String,
    pub step_order: Option<i32>,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpendApprovalStepRecord {
    pub step_number: i32,
    pub rule_id: String,
    pub rule_name: String,
    pub required_role: String,
    pub status: String,
    pub decided_by: Option<String>,
    pub decided_at: Option<String>,
    pub decision_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitSpendApprovalInput {
    pub doc_type: String,
    pub doc_id: String,
    pub doc_number: Option<String>,
    pub amount_cents: i64,
    pub vendor_or_payee: Option<String>,
    pub memo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpendApprovalRequestRecord {
    pub id: String,
    pub doc_type: String,
    pub doc_id: String,
    pub doc_number: String,
    pub amount_cents: i64,
    pub vendor_or_payee: String,
    pub memo: String,
    pub matched_rule_id: Option<String>,
    pub matched_rule_name: Option<String>,
    pub required_role: Option<String>,
    pub current_step: i32,
    pub total_steps: i32,
    pub steps: Vec<SpendApprovalStepRecord>,
    pub status: String,
    pub requested_by: String,
    pub decided_by: Option<String>,
    pub decided_at: Option<String>,
    pub decision_note: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFieldDefinition {
    pub id: String,
    pub name: String,
    pub field_key: String,
    pub data_type: String,
    pub applies_to: String,
    pub dropdown_options: Vec<String>,
    pub is_required: bool,
    pub active: bool,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertCustomFieldDefinitionInput {
    pub id: Option<String>,
    pub name: String,
    pub field_key: Option<String>,
    pub data_type: String,
    pub applies_to: String,
    pub dropdown_options: Option<Vec<String>>,
    pub is_required: Option<bool>,
    pub active: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFieldValueEntry {
    pub definition_id: String,
    pub name: String,
    pub field_key: String,
    pub data_type: String,
    pub applies_to: String,
    pub dropdown_options: Vec<String>,
    pub is_required: bool,
    pub entity_type: String,
    pub entity_id: String,
    pub value_text: String,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetCustomFieldValueInput {
    pub definition_id: String,
    pub value_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFieldReportEntityRow {
    pub entity_type: String,
    pub entity_id: String,
    pub entity_label: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFieldReportGroup {
    pub value: String,
    pub entity_count: usize,
    pub total_amount_cents: i64,
    pub entities: Vec<CustomFieldReportEntityRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFieldSummaryReport {
    pub definition: CustomFieldDefinition,
    pub total_entities: usize,
    pub grand_total_cents: i64,
    pub groups: Vec<CustomFieldReportGroup>,
}

// ============================================================================
// Internal Helpers
// ============================================================================

#[inline]
fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

fn table_exists(conn: &SqliteConnection, table_name: &str) -> LedgerResult<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1",
            params![table_name],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    Ok(found.is_some())
}

fn column_exists(conn: &SqliteConnection, table_name: &str, col_name: &str) -> LedgerResult<bool> {
    if !table_exists(conn, table_name)? {
        return Ok(false);
    }
    let sql = format!("PRAGMA table_info(\"{}\")", table_name);
    let mut stmt = conn.prepare(&sql).map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(db_err)?;
    for row in rows {
        if row.map_err(db_err)? == col_name {
            return Ok(true);
        }
    }
    Ok(false)
}

fn count_matching_rows(
    conn: &SqliteConnection,
    table_name: &str,
    col_name: &str,
    entity_id: &str,
) -> LedgerResult<usize> {
    if !column_exists(conn, table_name, col_name)? {
        return Ok(0);
    }
    let sql = format!(
        "SELECT COUNT(*) FROM \"{}\" WHERE \"{}\" = ?1",
        table_name, col_name
    );
    let cnt: i64 = conn
        .query_row(&sql, params![entity_id], |r| r.get(0))
        .map_err(db_err)?;
    Ok(cnt.max(0) as usize)
}

fn count_polymorphic_rows(
    conn: &SqliteConnection,
    table_name: &str,
    entity_type: &str,
    entity_id: &str,
) -> LedgerResult<usize> {
    if !column_exists(conn, table_name, "entity_type")?
        || !column_exists(conn, table_name, "entity_id")?
    {
        return Ok(0);
    }
    let sql = format!(
        "SELECT COUNT(*) FROM \"{}\" WHERE UPPER(entity_type) = ?1 AND entity_id = ?2",
        table_name
    );
    let cnt: i64 = conn
        .query_row(&sql, params![entity_type, entity_id], |r| r.get(0))
        .map_err(db_err)?;
    Ok(cnt.max(0) as usize)
}

fn push_impact(impacts: &mut Vec<MergeTableImpact>, table: &str, col: &str, count: usize) {
    if count > 0 {
        impacts.push(MergeTableImpact {
            table_name: table.to_string(),
            column_name: col.to_string(),
            affected_rows: count,
        });
    }
}

fn normalize_merge_entity_type(raw: &str) -> LedgerResult<&'static str> {
    match raw.trim().to_uppercase().as_str() {
        "ACCOUNT" | "ACCOUNTS" => Ok("ACCOUNT"),
        "CUSTOMER" | "CUSTOMERS" => Ok("CUSTOMER"),
        "VENDOR" | "VENDORS" => Ok("VENDOR"),
        "ITEM" | "ITEMS" => Ok("ITEM"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported merge entity_type '{}' (expected ACCOUNT, CUSTOMER, VENDOR, or ITEM)",
            other
        ))),
    }
}

fn validate_merge_ids(source_id: &str, target_id: &str) -> LedgerResult<(String, String)> {
    let src = source_id.trim().to_string();
    let tgt = target_id.trim().to_string();
    if src.is_empty() || tgt.is_empty() {
        return Err(LedgerError::Validation(
            "Both source_id and target_id are required".to_string(),
        ));
    }
    if src == tgt {
        return Err(LedgerError::Validation(
            "Cannot merge a record into itself (source_id == target_id)".to_string(),
        ));
    }
    Ok((src, tgt))
}

fn load_entity_display_name(
    conn: &SqliteConnection,
    entity_type: &str,
    id: &str,
) -> LedgerResult<(String, bool)> {
    match entity_type {
        "ACCOUNT" => {
            let row: Option<(String, String, i64)> = conn
                .query_row(
                    "SELECT code, name, is_system FROM accounts WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(db_err)?;
            let Some((code, name, is_sys)) = row else {
                return Err(LedgerError::NotFound(format!("Account '{}' not found", id)));
            };
            Ok((format!("{} - {}", code, name), is_sys != 0))
        }
        "CUSTOMER" => {
            let name: Option<String> = conn
                .query_row("SELECT name FROM customers WHERE id = ?1", params![id], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(db_err)?;
            name.map(|n| (n, false))
                .ok_or_else(|| LedgerError::NotFound(format!("Customer '{}' not found", id)))
        }
        "VENDOR" => {
            let name: Option<String> = conn
                .query_row("SELECT name FROM vendors WHERE id = ?1", params![id], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(db_err)?;
            name.map(|n| (n, false))
                .ok_or_else(|| LedgerError::NotFound(format!("Vendor '{}' not found", id)))
        }
        "ITEM" => {
            let name: Option<String> = conn
                .query_row("SELECT name FROM items WHERE id = ?1", params![id], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(db_err)?;
            name.map(|n| (n, false))
                .ok_or_else(|| LedgerError::NotFound(format!("Item '{}' not found", id)))
        }
        _ => Err(LedgerError::Validation(format!(
            "Unsupported entity_type '{}'",
            entity_type
        ))),
    }
}

fn repoint_polymorphic_table(
    conn: &SqliteConnection,
    table_name: &str,
    entity_type: &str,
    source_id: &str,
    target_id: &str,
) -> LedgerResult<usize> {
    if !column_exists(conn, table_name, "entity_type")?
        || !column_exists(conn, table_name, "entity_id")?
    {
        return Ok(0);
    }

    match table_name {
        "transaction_tags" => {
            let total = count_polymorphic_rows(conn, table_name, entity_type, source_id)?;
            if total == 0 {
                return Ok(0);
            }
            conn.execute(
                "DELETE FROM transaction_tags
                 WHERE UPPER(entity_type) = ?1 AND entity_id = ?2
                   AND EXISTS (
                       SELECT 1 FROM transaction_tags t2
                       WHERE UPPER(t2.entity_type) = UPPER(transaction_tags.entity_type)
                         AND t2.entity_id = ?3
                         AND t2.tag = transaction_tags.tag
                   )",
                params![entity_type, source_id, target_id],
            )
            .map_err(db_err)?;
            conn.execute(
                "UPDATE transaction_tags
                 SET entity_id = ?1
                 WHERE UPPER(entity_type) = ?2 AND entity_id = ?3",
                params![target_id, entity_type, source_id],
            )
            .map_err(db_err)?;
            Ok(total)
        }
        "custom_field_values" => {
            let total = count_polymorphic_rows(conn, table_name, entity_type, source_id)?;
            if total == 0 {
                return Ok(0);
            }
            // Keep target's value when both source and target have a value for the same definition.
            conn.execute(
                "DELETE FROM custom_field_values
                 WHERE UPPER(entity_type) = ?1 AND entity_id = ?2
                   AND EXISTS (
                       SELECT 1 FROM custom_field_values c2
                       WHERE c2.definition_id = custom_field_values.definition_id
                         AND UPPER(c2.entity_type) = UPPER(custom_field_values.entity_type)
                         AND c2.entity_id = ?3
                   )",
                params![entity_type, source_id, target_id],
            )
            .map_err(db_err)?;
            conn.execute(
                "UPDATE custom_field_values
                 SET entity_id = ?1
                 WHERE UPPER(entity_type) = ?2 AND entity_id = ?3",
                params![target_id, entity_type, source_id],
            )
            .map_err(db_err)?;
            Ok(total)
        }
        _ => {
            let sql = format!(
                "UPDATE \"{}\" SET entity_id = ?1 WHERE UPPER(entity_type) = ?2 AND entity_id = ?3",
                table_name
            );
            let changed = conn
                .execute(&sql, params![target_id, entity_type, source_id])
                .map_err(db_err)?;
            Ok(changed)
        }
    }
}

fn merge_account_budgets(
    conn: &SqliteConnection,
    source_id: &str,
    target_id: &str,
) -> LedgerResult<usize> {
    if !table_exists(conn, "account_budgets")? {
        return Ok(0);
    }
    let mut stmt = conn
        .prepare(
            "SELECT fiscal_year, m01_cents, m02_cents, m03_cents, m04_cents, m05_cents, m06_cents,
                    m07_cents, m08_cents, m09_cents, m10_cents, m11_cents, m12_cents, annual_cents
             FROM account_budgets
             WHERE account_id = ?1",
        )
        .map_err(db_err)?;
    let rows: Vec<(i64, [i64; 13])> = stmt
        .query_map(params![source_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                [
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                    r.get(13)?,
                ],
            ))
        })
        .map_err(db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_err)?;
    drop(stmt);

    let count = rows.len();
    for (fy, vals) in rows {
        let target_exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM account_budgets WHERE fiscal_year = ?1 AND account_id = ?2",
                params![fy, target_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if target_exists.is_some() {
            conn.execute(
                "UPDATE account_budgets SET
                    m01_cents = m01_cents + ?3,
                    m02_cents = m02_cents + ?4,
                    m03_cents = m03_cents + ?5,
                    m04_cents = m04_cents + ?6,
                    m05_cents = m05_cents + ?7,
                    m06_cents = m06_cents + ?8,
                    m07_cents = m07_cents + ?9,
                    m08_cents = m08_cents + ?10,
                    m09_cents = m09_cents + ?11,
                    m10_cents = m10_cents + ?12,
                    m11_cents = m11_cents + ?13,
                    m12_cents = m12_cents + ?14,
                    annual_cents = annual_cents + ?15
                 WHERE fiscal_year = ?1 AND account_id = ?2",
                params![
                    fy, target_id, vals[0], vals[1], vals[2], vals[3], vals[4], vals[5], vals[6],
                    vals[7], vals[8], vals[9], vals[10], vals[11], vals[12]
                ],
            )
            .map_err(db_err)?;
            conn.execute(
                "DELETE FROM account_budgets WHERE fiscal_year = ?1 AND account_id = ?2",
                params![fy, source_id],
            )
            .map_err(db_err)?;
        } else {
            conn.execute(
                "UPDATE account_budgets SET account_id = ?1 WHERE fiscal_year = ?2 AND account_id = ?3",
                params![target_id, fy, source_id],
            )
            .map_err(db_err)?;
        }
    }
    Ok(count)
}

fn merge_single_pk_override(
    conn: &SqliteConnection,
    table: &str,
    pk_col: &str,
    source_id: &str,
    target_id: &str,
) -> LedgerResult<usize> {
    if !column_exists(conn, table, pk_col)? {
        return Ok(0);
    }
    let cnt = count_matching_rows(conn, table, pk_col, source_id)?;
    if cnt == 0 {
        return Ok(0);
    }
    let target_cnt = count_matching_rows(conn, table, pk_col, target_id)?;
    if target_cnt > 0 {
        let del_sql = format!("DELETE FROM \"{}\" WHERE \"{}\" = ?1", table, pk_col);
        conn.execute(&del_sql, params![source_id]).map_err(db_err)?;
    } else {
        let upd_sql = format!(
            "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
            table, pk_col, pk_col
        );
        conn.execute(&upd_sql, params![target_id, source_id])
            .map_err(db_err)?;
    }
    Ok(cnt)
}

fn merge_inventory_item_stock(
    conn: &SqliteConnection,
    source_id: &str,
    target_id: &str,
    now: &str,
) -> LedgerResult<usize> {
    if !table_exists(conn, "inventory_item_stock")? {
        return Ok(0);
    }
    let src_row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT quantity_on_hand, average_cost_cents FROM inventory_item_stock WHERE item_id = ?1",
            params![source_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let Some((src_qty, src_cost)) = src_row else {
        return Ok(0);
    };
    let tgt_row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT quantity_on_hand, average_cost_cents FROM inventory_item_stock WHERE item_id = ?1",
            params![target_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    if let Some((tgt_qty, tgt_cost)) = tgt_row {
        let new_qty = tgt_qty + src_qty;
        let new_avg_cost = if new_qty > 0 && tgt_qty >= 0 && src_qty >= 0 {
            let total_val = (tgt_qty as i128 * tgt_cost as i128)
                + (src_qty as i128 * src_cost as i128);
            (total_val / new_qty as i128) as i64
        } else {
            tgt_cost
        };
        conn.execute(
            "UPDATE inventory_item_stock
             SET quantity_on_hand = ?1, average_cost_cents = ?2, updated_at = ?3
             WHERE item_id = ?4",
            params![new_qty, new_avg_cost, now, target_id],
        )
        .map_err(db_err)?;
        conn.execute(
            "DELETE FROM inventory_item_stock WHERE item_id = ?1",
            params![source_id],
        )
        .map_err(db_err)?;
    } else {
        conn.execute(
            "UPDATE inventory_item_stock SET item_id = ?1, updated_at = ?2 WHERE item_id = ?3",
            params![target_id, now, source_id],
        )
        .map_err(db_err)?;
    }
    Ok(1)
}

fn merge_inventory_site_stock(
    conn: &SqliteConnection,
    source_id: &str,
    target_id: &str,
    now: &str,
) -> LedgerResult<usize> {
    if !table_exists(conn, "inventory_site_stock")? {
        return Ok(0);
    }
    let mut stmt = conn
        .prepare(
            "SELECT warehouse_id, qty_on_hand, unit_cost_cents
             FROM inventory_site_stock
             WHERE item_id = ?1",
        )
        .map_err(db_err)?;
    let rows: Vec<(String, f64, i64)> = stmt
        .query_map(params![source_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_err)?;
    drop(stmt);

    let count = rows.len();
    for (wh_id, src_qty, src_cost) in rows {
        let tgt_row: Option<(f64, i64)> = conn
            .query_row(
                "SELECT qty_on_hand, unit_cost_cents
                 FROM inventory_site_stock
                 WHERE warehouse_id = ?1 AND item_id = ?2",
                params![wh_id, target_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        if let Some((tgt_qty, tgt_cost)) = tgt_row {
            let new_qty = tgt_qty + src_qty;
            let new_cost = if new_qty > 0.0 && tgt_qty >= 0.0 && src_qty >= 0.0 {
                (((tgt_qty * tgt_cost as f64) + (src_qty * src_cost as f64)) / new_qty).round()
                    as i64
            } else {
                tgt_cost
            };
            conn.execute(
                "UPDATE inventory_site_stock
                 SET qty_on_hand = ?1, unit_cost_cents = ?2, updated_at = ?3
                 WHERE warehouse_id = ?4 AND item_id = ?5",
                params![new_qty, new_cost, now, wh_id, target_id],
            )
            .map_err(db_err)?;
            conn.execute(
                "DELETE FROM inventory_site_stock WHERE warehouse_id = ?1 AND item_id = ?2",
                params![wh_id, source_id],
            )
            .map_err(db_err)?;
        } else {
            conn.execute(
                "UPDATE inventory_site_stock
                 SET item_id = ?1, updated_at = ?2
                 WHERE warehouse_id = ?3 AND item_id = ?4",
                params![target_id, now, wh_id, source_id],
            )
            .map_err(db_err)?;
        }
    }
    Ok(count)
}

fn merge_item_bom_components(
    conn: &SqliteConnection,
    source_id: &str,
    target_id: &str,
) -> LedgerResult<(usize, usize)> {
    if !table_exists(conn, "item_bom_components")? {
        return Ok((0, 0));
    }

    // 1. Repoint assembly_item_id = source_id -> target_id
    let mut stmt = conn
        .prepare(
            "SELECT id, component_item_id, quantity_per_assembly
             FROM item_bom_components
             WHERE assembly_item_id = ?1",
        )
        .map_err(db_err)?;
    let asm_rows: Vec<(String, String, i64)> = stmt
        .query_map(params![source_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_err)?;
    drop(stmt);

    let asm_count = asm_rows.len();
    for (row_id, comp_id, qty) in asm_rows {
        if comp_id == target_id || comp_id == source_id {
            conn.execute("DELETE FROM item_bom_components WHERE id = ?1", params![row_id])
                .map_err(db_err)?;
            continue;
        }
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM item_bom_components
                 WHERE assembly_item_id = ?1 AND component_item_id = ?2",
                params![target_id, comp_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if let Some(tgt_row_id) = existing {
            conn.execute(
                "UPDATE item_bom_components SET quantity_per_assembly = quantity_per_assembly + ?1 WHERE id = ?2",
                params![qty, tgt_row_id],
            )
            .map_err(db_err)?;
            conn.execute("DELETE FROM item_bom_components WHERE id = ?1", params![row_id])
                .map_err(db_err)?;
        } else {
            conn.execute(
                "UPDATE item_bom_components SET assembly_item_id = ?1 WHERE id = ?2",
                params![target_id, row_id],
            )
            .map_err(db_err)?;
        }
    }

    // 2. Repoint component_item_id = source_id -> target_id
    let mut stmt = conn
        .prepare(
            "SELECT id, assembly_item_id, quantity_per_assembly
             FROM item_bom_components
             WHERE component_item_id = ?1",
        )
        .map_err(db_err)?;
    let comp_rows: Vec<(String, String, i64)> = stmt
        .query_map(params![source_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_err)?;
    drop(stmt);

    let comp_count = comp_rows.len();
    for (row_id, asm_id, qty) in comp_rows {
        if asm_id == target_id || asm_id == source_id {
            conn.execute("DELETE FROM item_bom_components WHERE id = ?1", params![row_id])
                .map_err(db_err)?;
            continue;
        }
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM item_bom_components
                 WHERE assembly_item_id = ?1 AND component_item_id = ?2",
                params![asm_id, target_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if let Some(tgt_row_id) = existing {
            conn.execute(
                "UPDATE item_bom_components SET quantity_per_assembly = quantity_per_assembly + ?1 WHERE id = ?2",
                params![qty, tgt_row_id],
            )
            .map_err(db_err)?;
            conn.execute("DELETE FROM item_bom_components WHERE id = ?1", params![row_id])
                .map_err(db_err)?;
        } else {
            conn.execute(
                "UPDATE item_bom_components SET component_item_id = ?1 WHERE id = ?2",
                params![target_id, row_id],
            )
            .map_err(db_err)?;
        }
    }

    Ok((asm_count, comp_count))
}

fn normalize_approval_doc_type(raw: &str, allow_any: bool) -> LedgerResult<&'static str> {
    match raw.trim().to_uppercase().as_str() {
        "BILL" | "VENDOR_BILL" => Ok("BILL"),
        "PO" | "PURCHASE_ORDER" => Ok("PO"),
        "CHECK" => Ok("CHECK"),
        "CREDIT_CARD" | "CC" => Ok("CREDIT_CARD"),
        "JOURNAL" | "JOURNAL_ENTRY" => Ok("JOURNAL"),
        "ANY" | "ALL" if allow_any => Ok("ANY"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported spend approval doc_type '{}'",
            other
        ))),
    }
}

fn normalize_cf_data_type(raw: &str) -> LedgerResult<&'static str> {
    match raw.trim().to_uppercase().as_str() {
        "TEXT" => Ok("TEXT"),
        "NUMBER" => Ok("NUMBER"),
        "DATE" => Ok("DATE"),
        "DROPDOWN" => Ok("DROPDOWN"),
        "BOOLEAN" => Ok("BOOLEAN"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported custom field data_type '{}' (expected TEXT, NUMBER, DATE, DROPDOWN, or BOOLEAN)",
            other
        ))),
    }
}

fn normalize_cf_entity_type(raw: &str, allow_all: bool) -> LedgerResult<&'static str> {
    match raw.trim().to_uppercase().as_str() {
        "CUSTOMER" => Ok("CUSTOMER"),
        "VENDOR" => Ok("VENDOR"),
        "ITEM" => Ok("ITEM"),
        "ACCOUNT" => Ok("ACCOUNT"),
        "INVOICE" => Ok("INVOICE"),
        "BILL" => Ok("BILL"),
        "PO" => Ok("PO"),
        "JOURNAL" => Ok("JOURNAL"),
        "ALL" if allow_all => Ok("ALL"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported custom field entity type '{}'",
            other
        ))),
    }
}

fn slugify_field_key(raw: &str) -> String {
    let mut out = String::new();
    let mut last_underscore = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_underscore = false;
        } else if !last_underscore && !out.is_empty() {
            out.push('_');
            last_underscore = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn parse_dropdown_options(json: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(json).unwrap_or_default()
}

fn parse_steps_json(json: &str) -> Vec<SpendApprovalStepRecord> {
    serde_json::from_str::<Vec<SpendApprovalStepRecord>>(json).unwrap_or_default()
}

fn validate_and_normalize_cf_value(
    def: &CustomFieldDefinition,
    raw: &str,
) -> LedgerResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        if def.is_required {
            return Err(LedgerError::Validation(format!(
                "Custom field '{}' is required",
                def.name
            )));
        }
        return Ok(String::new());
    }

    match def.data_type.as_str() {
        "TEXT" => Ok(trimmed.to_string()),
        "NUMBER" => {
            let parsed = trimmed.parse::<f64>().map_err(|_| {
                LedgerError::Validation(format!(
                    "Custom field '{}' expects a valid NUMBER, got '{}'",
                    def.name, trimmed
                ))
            })?;
            if !parsed.is_finite() {
                return Err(LedgerError::Validation(format!(
                    "Custom field '{}' must be a finite number",
                    def.name
                )));
            }
            Ok(trimmed.to_string())
        }
        "DATE" => {
            validate_iso_date(trimmed)?;
            Ok(trimmed.to_string())
        }
        "BOOLEAN" => match trimmed.to_lowercase().as_str() {
            "true" | "1" | "yes" | "y" => Ok("true".to_string()),
            "false" | "0" | "no" | "n" => Ok("false".to_string()),
            _ => Err(LedgerError::Validation(format!(
                "Custom field '{}' expects a BOOLEAN (true/false), got '{}'",
                def.name, trimmed
            ))),
        },
        "DROPDOWN" => {
            if let Some(canonical) = def
                .dropdown_options
                .iter()
                .find(|opt| opt.eq_ignore_ascii_case(trimmed))
            {
                Ok(canonical.clone())
            } else {
                Err(LedgerError::Validation(format!(
                    "Value '{}' is not an allowed option for dropdown field '{}'",
                    trimmed, def.name
                )))
            }
        }
        other => Err(LedgerError::Validation(format!(
            "Unsupported custom field data_type '{}'",
            other
        ))),
    }
}

fn read_spend_approval_request(
    conn: &SqliteConnection,
    request_id: &str,
) -> LedgerResult<Option<SpendApprovalRequestRecord>> {
    conn.query_row(
        "SELECT id, doc_type, doc_id, doc_number, amount_cents, vendor_or_payee, memo,
                matched_rule_id, matched_rule_name, required_role, current_step, total_steps,
                steps_json, status, requested_by, decided_by, decided_at, decision_note,
                created_at, updated_at
         FROM spend_approval_requests
         WHERE id = ?1",
        params![request_id],
        |r| {
            let steps_json: String = r.get(12)?;
            Ok(SpendApprovalRequestRecord {
                id: r.get(0)?,
                doc_type: r.get(1)?,
                doc_id: r.get(2)?,
                doc_number: r.get(3)?,
                amount_cents: r.get(4)?,
                vendor_or_payee: r.get(5)?,
                memo: r.get(6)?,
                matched_rule_id: r.get(7)?,
                matched_rule_name: r.get(8)?,
                required_role: r.get(9)?,
                current_step: r.get(10)?,
                total_steps: r.get(11)?,
                steps: parse_steps_json(&steps_json),
                status: r.get(13)?,
                requested_by: r.get(14)?,
                decided_by: r.get(15)?,
                decided_at: r.get(16)?,
                decision_note: r.get(17)?,
                created_at: r.get(18)?,
                updated_at: r.get(19)?,
            })
        },
    )
    .optional()
    .map_err(db_err)
}

fn read_custom_field_definition(
    conn: &SqliteConnection,
    id: &str,
) -> LedgerResult<Option<CustomFieldDefinition>> {
    conn.query_row(
        "SELECT id, name, field_key, data_type, applies_to, dropdown_options_json,
                is_required, active, sort_order, created_at, updated_at
         FROM custom_field_definitions
         WHERE id = ?1",
        params![id],
        |r| {
            let opts_json: String = r.get(5)?;
            Ok(CustomFieldDefinition {
                id: r.get(0)?,
                name: r.get(1)?,
                field_key: r.get(2)?,
                data_type: r.get(3)?,
                applies_to: r.get(4)?,
                dropdown_options: parse_dropdown_options(&opts_json),
                is_required: r.get::<_, i64>(6)? != 0,
                active: r.get::<_, i64>(7)? != 0,
                sort_order: r.get(8)?,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
            })
        },
    )
    .optional()
    .map_err(db_err)
}

fn resolve_entity_label_and_amount(
    conn: &SqliteConnection,
    entity_type: &str,
    entity_id: &str,
) -> (String, i64) {
    match entity_type {
        "INVOICE" => conn
            .query_row(
                "SELECT invoice_number, CASE WHEN status = 'VOIDED' THEN 0 ELSE total_cents END
                 FROM invoices WHERE id = ?1",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "BILL" => conn
            .query_row(
                "SELECT bill_number, CASE WHEN status = 'VOIDED' THEN 0 ELSE total_cents END
                 FROM vendor_bills WHERE id = ?1",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "PO" => conn
            .query_row(
                "SELECT po_number, total_cents FROM purchase_orders WHERE id = ?1",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "JOURNAL" => conn
            .query_row(
                "SELECT je.entry_number, COALESCE(SUM(jl.debit_cents), 0)
                 FROM journal_entries je
                 LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
                 WHERE je.id = ?1
                 GROUP BY je.id",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "CUSTOMER" => conn
            .query_row(
                "SELECT c.name, COALESCE(SUM(CASE WHEN i.status = 'VOIDED' THEN 0 ELSE i.total_cents END), 0)
                 FROM customers c
                 LEFT JOIN invoices i ON i.customer_id = c.id
                 WHERE c.id = ?1
                 GROUP BY c.id",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "VENDOR" => conn
            .query_row(
                "SELECT v.name, COALESCE(SUM(CASE WHEN b.status = 'VOIDED' THEN 0 ELSE b.total_cents END), 0)
                 FROM vendors v
                 LEFT JOIN vendor_bills b ON b.vendor_id = v.id
                 WHERE v.id = ?1
                 GROUP BY v.id",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "ITEM" => conn
            .query_row(
                "SELECT name, sales_price_cents FROM items WHERE id = ?1",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        "ACCOUNT" => conn
            .query_row(
                "SELECT a.code || ' - ' || a.name,
                        a.opening_balance_cents + COALESCE(SUM(
                            CASE WHEN je.id IS NULL THEN 0
                                 WHEN a.normal_balance = 'DEBIT'
                                 THEN jl.debit_cents - jl.credit_cents
                                 ELSE jl.credit_cents - jl.debit_cents
                            END
                        ), 0)
                 FROM accounts a
                 LEFT JOIN journal_lines jl ON jl.account_id = a.id
                 LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id AND je.status = 'POSTED'
                 WHERE a.id = ?1
                 GROUP BY a.id",
                params![entity_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| (entity_id.to_string(), 0)),
        _ => (entity_id.to_string(), 0),
    }
}

// ============================================================================
// LedgerStorage Implementation
// ============================================================================

impl LedgerStorage {
    fn ensure_enterprise_controls_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(ENTERPRISE_CONTROLS_DDL)
            .map_err(db_err)?;
        Ok(())
    }

    // ------------------------------------------------------------------------
    // 1. Merge Duplicate Records (Accounts, Customers, Vendors, Items)
    // ------------------------------------------------------------------------

    pub fn preview_merge_records(
        &self,
        entity_type: &str,
        source_id: &str,
        target_id: &str,
    ) -> LedgerResult<MergeRecordsPreview> {
        let etype = normalize_merge_entity_type(entity_type)?;
        let (src, tgt) = validate_merge_ids(source_id, target_id)?;

        let (source_name, source_is_system) = load_entity_display_name(&self.sqlite, etype, &src)?;
        let (target_name, _) = load_entity_display_name(&self.sqlite, etype, &tgt)?;

        let mut impacts = Vec::new();
        let mut warnings = Vec::new();

        match etype {
            "ACCOUNT" => {
                if source_is_system {
                    warnings.push(
                        "Source account is marked as a system account and cannot be merged out."
                            .to_string(),
                    );
                }
                for &(table, col) in ACCOUNT_FK_REFS {
                    let cnt = count_matching_rows(&self.sqlite, table, col, &src)?;
                    push_impact(&mut impacts, table, col, cnt);
                }
                let budget_cnt = count_matching_rows(&self.sqlite, "account_budgets", "account_id", &src)?;
                if budget_cnt > 0 {
                    push_impact(&mut impacts, "account_budgets", "account_id", budget_cnt);
                    warnings.push(
                        "Account budgets for matching fiscal years will be summed into the target account."
                            .to_string(),
                    );
                }
                let tax_cnt = count_matching_rows(&self.sqlite, "account_tax_mappings", "account_id", &src)?;
                push_impact(&mut impacts, "account_tax_mappings", "account_id", tax_cnt);
            }
            "CUSTOMER" => {
                for &(table, col, _) in CUSTOMER_FK_REFS {
                    let cnt = count_matching_rows(&self.sqlite, table, col, &src)?;
                    push_impact(&mut impacts, table, col, cnt);
                }
            }
            "VENDOR" => {
                for &(table, col, _) in VENDOR_FK_REFS {
                    let cnt = count_matching_rows(&self.sqlite, table, col, &src)?;
                    push_impact(&mut impacts, table, col, cnt);
                }
                let w9_cnt = count_matching_rows(&self.sqlite, "vendor_w9_records", "vendor_id", &src)?;
                push_impact(&mut impacts, "vendor_w9_records", "vendor_id", w9_cnt);
            }
            "ITEM" => {
                for &(table, col, _) in ITEM_FK_REFS {
                    let cnt = count_matching_rows(&self.sqlite, table, col, &src)?;
                    push_impact(&mut impacts, table, col, cnt);
                }
                let stock_cnt = count_matching_rows(&self.sqlite, "inventory_item_stock", "item_id", &src)?;
                if stock_cnt > 0 {
                    push_impact(&mut impacts, "inventory_item_stock", "item_id", stock_cnt);
                    warnings.push(
                        "On-hand inventory quantities will be combined into the target item with a weighted average cost."
                            .to_string(),
                    );
                }
                let site_cnt = count_matching_rows(&self.sqlite, "inventory_site_stock", "item_id", &src)?;
                push_impact(&mut impacts, "inventory_site_stock", "item_id", site_cnt);
                let bom_asm = count_matching_rows(&self.sqlite, "item_bom_components", "assembly_item_id", &src)?;
                push_impact(&mut impacts, "item_bom_components", "assembly_item_id", bom_asm);
                let bom_comp = count_matching_rows(&self.sqlite, "item_bom_components", "component_item_id", &src)?;
                push_impact(&mut impacts, "item_bom_components", "component_item_id", bom_comp);
            }
            _ => unreachable!(),
        }

        for poly_table in [
            "document_attachments",
            "transaction_tags",
            "entity_crm_notes",
            "custom_field_values",
        ] {
            let cnt = count_polymorphic_rows(&self.sqlite, poly_table, etype, &src)?;
            push_impact(&mut impacts, poly_table, "entity_id", cnt);
        }

        let total_affected_rows = impacts.iter().map(|i| i.affected_rows).sum();

        Ok(MergeRecordsPreview {
            entity_type: etype.to_string(),
            source_id: src,
            source_name,
            target_id: tgt,
            target_name,
            total_affected_rows,
            table_impacts: impacts,
            warnings,
        })
    }

    pub fn execute_merge_records(
        &mut self,
        entity_type: &str,
        source_id: &str,
        target_id: &str,
    ) -> LedgerResult<MergeRecordsResult> {
        self.ensure_enterprise_controls_tables()?;
        let etype = normalize_merge_entity_type(entity_type)?;
        let (src, tgt) = validate_merge_ids(source_id, target_id)?;
        let now = Utc::now().to_rfc3339();

        let tx = self.sqlite.transaction().map_err(db_err)?;

        let (source_name, source_is_system) = load_entity_display_name(&tx, etype, &src)?;
        let (target_name, _) = load_entity_display_name(&tx, etype, &tgt)?;

        let mut impacts = Vec::new();

        match etype {
            "ACCOUNT" => {
                if source_is_system {
                    return Err(LedgerError::Validation(format!(
                        "Cannot merge system account '{}' into another account",
                        source_name
                    )));
                }

                // Combine opening balance into target before deleting source.
                let src_opening: i64 = tx
                    .query_row(
                        "SELECT opening_balance_cents FROM accounts WHERE id = ?1",
                        params![src],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;
                if src_opening != 0 {
                    tx.execute(
                        "UPDATE accounts SET opening_balance_cents = opening_balance_cents + ?1 WHERE id = ?2",
                        params![src_opening, tgt],
                    )
                    .map_err(db_err)?;
                }

                for &(table, col) in ACCOUNT_FK_REFS {
                    if !column_exists(&tx, table, col)? {
                        continue;
                    }
                    let changed = if table == "accounts" && col == "parent_id" {
                        let self_clear = tx
                            .execute(
                                "UPDATE accounts SET parent_id = NULL WHERE id = ?1 AND parent_id = ?2",
                                params![tgt, src],
                            )
                            .map_err(db_err)?;
                        let repoint = tx
                            .execute(
                                "UPDATE accounts SET parent_id = ?1 WHERE parent_id = ?2",
                                params![tgt, src],
                            )
                            .map_err(db_err)?;
                        self_clear + repoint
                    } else {
                        let sql = format!(
                            "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                            table, col, col
                        );
                        tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                    };
                    push_impact(&mut impacts, table, col, changed);
                }

                let budget_cnt = merge_account_budgets(&tx, &src, &tgt)?;
                push_impact(&mut impacts, "account_budgets", "account_id", budget_cnt);

                let tax_cnt = merge_single_pk_override(
                    &tx,
                    "account_tax_mappings",
                    "account_id",
                    &src,
                    &tgt,
                )?;
                push_impact(&mut impacts, "account_tax_mappings", "account_id", tax_cnt);
            }
            "CUSTOMER" => {
                for &(table, col, name_col) in CUSTOMER_FK_REFS {
                    if !column_exists(&tx, table, col)? {
                        continue;
                    }
                    let changed = if table == "customers" && col == "parent_id" {
                        let self_clear = tx
                            .execute(
                                "UPDATE customers SET parent_id = NULL WHERE id = ?1 AND parent_id = ?2",
                                params![tgt, src],
                            )
                            .map_err(db_err)?;
                        let repoint = tx
                            .execute(
                                "UPDATE customers SET parent_id = ?1 WHERE parent_id = ?2",
                                params![tgt, src],
                            )
                            .map_err(db_err)?;
                        self_clear + repoint
                    } else if let Some(nc) = name_col {
                        if column_exists(&tx, table, nc)? {
                            let sql = format!(
                                "UPDATE \"{}\" SET \"{}\" = ?1, \"{}\" = ?2 WHERE \"{}\" = ?3",
                                table, col, nc, col
                            );
                            tx.execute(&sql, params![tgt, target_name, src])
                                .map_err(db_err)?
                        } else {
                            let sql = format!(
                                "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                                table, col, col
                            );
                            tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                        }
                    } else {
                        let sql = format!(
                            "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                            table, col, col
                        );
                        tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                    };
                    push_impact(&mut impacts, table, col, changed);
                }
            }
            "VENDOR" => {
                for &(table, col, name_col) in VENDOR_FK_REFS {
                    if !column_exists(&tx, table, col)? {
                        continue;
                    }
                    let changed = if table == "direct_disbursements" && col == "vendor_id" {
                        tx.execute(
                            "UPDATE direct_disbursements
                             SET vendor_id = ?1,
                                 payee_name = CASE WHEN payee_name = ?2 THEN ?3 ELSE payee_name END
                             WHERE vendor_id = ?4",
                            params![tgt, source_name, target_name, src],
                        )
                        .map_err(db_err)?
                    } else if let Some(nc) = name_col {
                        if column_exists(&tx, table, nc)? {
                            let sql = format!(
                                "UPDATE \"{}\" SET \"{}\" = ?1, \"{}\" = ?2 WHERE \"{}\" = ?3",
                                table, col, nc, col
                            );
                            tx.execute(&sql, params![tgt, target_name, src])
                                .map_err(db_err)?
                        } else {
                            let sql = format!(
                                "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                                table, col, col
                            );
                            tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                        }
                    } else {
                        let sql = format!(
                            "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                            table, col, col
                        );
                        tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                    };
                    push_impact(&mut impacts, table, col, changed);
                }

                let w9_cnt =
                    merge_single_pk_override(&tx, "vendor_w9_records", "vendor_id", &src, &tgt)?;
                push_impact(&mut impacts, "vendor_w9_records", "vendor_id", w9_cnt);
            }
            "ITEM" => {
                for &(table, col, name_col) in ITEM_FK_REFS {
                    if !column_exists(&tx, table, col)? {
                        continue;
                    }
                    let changed = if let Some(nc) = name_col {
                        if column_exists(&tx, table, nc)? {
                            let sql = format!(
                                "UPDATE \"{}\" SET \"{}\" = ?1, \"{}\" = ?2 WHERE \"{}\" = ?3",
                                table, col, nc, col
                            );
                            tx.execute(&sql, params![tgt, target_name, src])
                                .map_err(db_err)?
                        } else {
                            let sql = format!(
                                "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                                table, col, col
                            );
                            tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                        }
                    } else {
                        let sql = format!(
                            "UPDATE \"{}\" SET \"{}\" = ?1 WHERE \"{}\" = ?2",
                            table, col, col
                        );
                        tx.execute(&sql, params![tgt, src]).map_err(db_err)?
                    };
                    push_impact(&mut impacts, table, col, changed);
                }

                let stock_cnt = merge_inventory_item_stock(&tx, &src, &tgt, &now)?;
                push_impact(&mut impacts, "inventory_item_stock", "item_id", stock_cnt);

                let site_cnt = merge_inventory_site_stock(&tx, &src, &tgt, &now)?;
                push_impact(&mut impacts, "inventory_site_stock", "item_id", site_cnt);

                let (bom_asm, bom_comp) = merge_item_bom_components(&tx, &src, &tgt)?;
                push_impact(&mut impacts, "item_bom_components", "assembly_item_id", bom_asm);
                push_impact(&mut impacts, "item_bom_components", "component_item_id", bom_comp);
            }
            _ => unreachable!(),
        }

        for poly_table in [
            "document_attachments",
            "transaction_tags",
            "entity_crm_notes",
            "custom_field_values",
        ] {
            let cnt = repoint_polymorphic_table(&tx, poly_table, etype, &src, &tgt)?;
            push_impact(&mut impacts, poly_table, "entity_id", cnt);
        }

        let delete_sql = match etype {
            "ACCOUNT" => "DELETE FROM accounts WHERE id = ?1",
            "CUSTOMER" => "DELETE FROM customers WHERE id = ?1",
            "VENDOR" => "DELETE FROM vendors WHERE id = ?1",
            "ITEM" => "DELETE FROM items WHERE id = ?1",
            _ => unreachable!(),
        };
        let deleted = tx.execute(delete_sql, params![src]).map_err(db_err)?;
        if deleted == 0 {
            return Err(LedgerError::Storage(format!(
                "Failed to remove merged source {} '{}'",
                etype, src
            )));
        }

        let total_repointed_rows: usize = impacts.iter().map(|i| i.affected_rows).sum();
        Self::record_audit(
            &tx,
            "RECORD_MERGED",
            etype,
            &tgt,
            &format!(
                "Merged {} '{}' ({}) into '{}' ({}); repointed {} row(s)",
                etype, source_name, src, target_name, tgt, total_repointed_rows
            ),
        )?;

        tx.commit().map_err(db_err)?;

        Ok(MergeRecordsResult {
            entity_type: etype.to_string(),
            source_id: src,
            source_name,
            target_id: tgt,
            target_name,
            total_repointed_rows,
            table_impacts: impacts,
            source_removed: true,
            source_deactivated: false,
            completed_at: now,
        })
    }

    // ------------------------------------------------------------------------
    // 2. Multi-Step Spend Approval Workflows
    // ------------------------------------------------------------------------

    pub fn list_spend_approval_rules(&self) -> LedgerResult<Vec<SpendApprovalRule>> {
        self.ensure_enterprise_controls_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, doc_type, threshold_cents, required_role, step_order,
                        active, created_at, updated_at
                 FROM spend_approval_rules
                 ORDER BY doc_type ASC, step_order ASC, threshold_cents ASC, name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SpendApprovalRule {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    doc_type: r.get(2)?,
                    threshold_cents: r.get(3)?,
                    required_role: r.get(4)?,
                    step_order: r.get(5)?,
                    active: r.get::<_, i64>(6)? != 0,
                    created_at: r.get(7)?,
                    updated_at: r.get(8)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn upsert_spend_approval_rule(
        &mut self,
        input: UpsertSpendApprovalRuleInput,
    ) -> LedgerResult<SpendApprovalRule> {
        self.ensure_enterprise_controls_tables()?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Approval rule name is required".to_string(),
            ));
        }
        let doc_type = normalize_approval_doc_type(&input.doc_type, true)?.to_string();
        if input.threshold_cents < 0 {
            return Err(LedgerError::Validation(
                "Approval rule threshold_cents cannot be negative".to_string(),
            ));
        }
        let required_role = input.required_role.trim().to_uppercase();
        if required_role.is_empty() {
            return Err(LedgerError::Validation(
                "Approval rule required_role is required".to_string(),
            ));
        }
        let step_order = input.step_order.unwrap_or(1).max(1);
        let active = input.active.unwrap_or(true);
        let now = Utc::now().to_rfc3339();

        let requested_id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let (id, created_at) = if let Some(existing_id) = requested_id {
            let existing_created: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT created_at FROM spend_approval_rules WHERE id = ?1",
                    params![existing_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            (existing_id, existing_created.unwrap_or_else(|| now.clone()))
        } else {
            (Uuid::new_v4().to_string(), now.clone())
        };

        self.sqlite
            .execute(
                "INSERT INTO spend_approval_rules (
                    id, name, doc_type, threshold_cents, required_role, step_order,
                    active, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    doc_type = excluded.doc_type,
                    threshold_cents = excluded.threshold_cents,
                    required_role = excluded.required_role,
                    step_order = excluded.step_order,
                    active = excluded.active,
                    updated_at = excluded.updated_at",
                params![
                    id,
                    name,
                    doc_type,
                    input.threshold_cents,
                    required_role,
                    step_order,
                    if active { 1 } else { 0 },
                    created_at,
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "SPEND_APPROVAL_RULE_SAVED",
            "SPEND_APPROVAL_RULE",
            &id,
            &format!(
                "Saved spend approval rule '{}' ({} >= {} cents, step {}, role {})",
                name, doc_type, input.threshold_cents, step_order, required_role
            ),
        )?;

        Ok(SpendApprovalRule {
            id,
            name,
            doc_type,
            threshold_cents: input.threshold_cents,
            required_role,
            step_order,
            active,
            created_at,
            updated_at: now,
        })
    }

    pub fn delete_spend_approval_rule(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_enterprise_controls_tables()?;
        let rule_id = id.trim();
        let deleted = self
            .sqlite
            .execute(
                "DELETE FROM spend_approval_rules WHERE id = ?1",
                params![rule_id],
            )
            .map_err(db_err)?;
        if deleted == 0 {
            return Err(LedgerError::NotFound(format!(
                "Spend approval rule '{}' not found",
                rule_id
            )));
        }
        Self::record_audit(
            &self.sqlite,
            "SPEND_APPROVAL_RULE_DELETED",
            "SPEND_APPROVAL_RULE",
            rule_id,
            &format!("Deleted spend approval rule '{}'", rule_id),
        )?;
        Ok(())
    }

    pub fn submit_for_spend_approval(
        &mut self,
        input: SubmitSpendApprovalInput,
    ) -> LedgerResult<SpendApprovalRequestRecord> {
        self.ensure_enterprise_controls_tables()?;
        let doc_type = normalize_approval_doc_type(&input.doc_type, false)?.to_string();
        let doc_id = input.doc_id.trim().to_string();
        if doc_id.is_empty() {
            return Err(LedgerError::Validation("doc_id is required".to_string()));
        }
        if input.amount_cents < 0 {
            return Err(LedgerError::Validation(
                "amount_cents cannot be negative".to_string(),
            ));
        }
        let doc_number = input.doc_number.unwrap_or_default().trim().to_string();
        let vendor_or_payee = input.vendor_or_payee.unwrap_or_default().trim().to_string();
        let memo = input.memo.unwrap_or_default().trim().to_string();

        let active_user = self.get_active_app_user()?;
        let requested_by = active_user
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_else(|| "system".to_string());

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, required_role
                 FROM spend_approval_rules
                 WHERE active = 1
                   AND (doc_type = ?1 OR doc_type = 'ANY')
                   AND threshold_cents <= ?2
                 ORDER BY step_order ASC, threshold_cents ASC, created_at ASC",
            )
            .map_err(db_err)?;
        let matched: Vec<(String, String, String)> = stmt
            .query_map(params![doc_type, input.amount_cents], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let (
            status,
            matched_rule_id,
            matched_rule_name,
            required_role,
            current_step,
            total_steps,
            steps,
            decided_by,
            decided_at,
            decision_note,
        ) = if matched.is_empty() {
            (
                "APPROVED".to_string(),
                None,
                None,
                None,
                0,
                0,
                Vec::new(),
                Some("AUTO_APPROVAL".to_string()),
                Some(now.clone()),
                Some("No active approval rule threshold met; auto-approved.".to_string()),
            )
        } else {
            let steps: Vec<SpendApprovalStepRecord> = matched
                .iter()
                .enumerate()
                .map(|(idx, (rid, rname, rrole))| SpendApprovalStepRecord {
                    step_number: (idx + 1) as i32,
                    rule_id: rid.clone(),
                    rule_name: rname.clone(),
                    required_role: rrole.clone(),
                    status: "PENDING".to_string(),
                    decided_by: None,
                    decided_at: None,
                    decision_note: None,
                })
                .collect();
            let first = &matched[0];
            (
                "PENDING".to_string(),
                Some(first.0.clone()),
                Some(first.1.clone()),
                Some(first.2.clone()),
                1,
                steps.len() as i32,
                steps,
                None,
                None,
                None,
            )
        };

        let steps_json = serde_json::to_string(&steps).map_err(db_err)?;

        self.sqlite
            .execute(
                "INSERT INTO spend_approval_requests (
                    id, doc_type, doc_id, doc_number, amount_cents, vendor_or_payee, memo,
                    matched_rule_id, matched_rule_name, required_role, current_step, total_steps,
                    steps_json, status, requested_by, decided_by, decided_at, decision_note,
                    created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                    ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16, ?17, ?18,
                    ?19, ?20
                )",
                params![
                    id,
                    doc_type,
                    doc_id,
                    doc_number,
                    input.amount_cents,
                    vendor_or_payee,
                    memo,
                    matched_rule_id,
                    matched_rule_name,
                    required_role,
                    current_step,
                    total_steps,
                    steps_json,
                    status,
                    requested_by,
                    decided_by,
                    decided_at,
                    decision_note,
                    now,
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            if status == "APPROVED" {
                "SPEND_APPROVAL_AUTO_APPROVED"
            } else {
                "SPEND_APPROVAL_SUBMITTED"
            },
            "SPEND_APPROVAL",
            &id,
            &format!(
                "Submitted {} '{}' ({} cents) for spend approval -> {} ({} step(s))",
                doc_type, doc_number, input.amount_cents, status, total_steps
            ),
        )?;

        Ok(SpendApprovalRequestRecord {
            id,
            doc_type,
            doc_id,
            doc_number,
            amount_cents: input.amount_cents,
            vendor_or_payee,
            memo,
            matched_rule_id,
            matched_rule_name,
            required_role,
            current_step,
            total_steps,
            steps,
            status,
            requested_by,
            decided_by,
            decided_at,
            decision_note,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_spend_approval_requests(
        &self,
        status_filter: Option<&str>,
    ) -> LedgerResult<Vec<SpendApprovalRequestRecord>> {
        self.ensure_enterprise_controls_tables()?;
        let filter = status_filter
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty() && s != "ALL");

        let mut out = Vec::new();
        let sql_all = "SELECT id, doc_type, doc_id, doc_number, amount_cents, vendor_or_payee, memo,
                              matched_rule_id, matched_rule_name, required_role, current_step, total_steps,
                              steps_json, status, requested_by, decided_by, decided_at, decision_note,
                              created_at, updated_at
                       FROM spend_approval_requests
                       ORDER BY created_at DESC, rowid DESC";
        let sql_filtered = "SELECT id, doc_type, doc_id, doc_number, amount_cents, vendor_or_payee, memo,
                                   matched_rule_id, matched_rule_name, required_role, current_step, total_steps,
                                   steps_json, status, requested_by, decided_by, decided_at, decision_note,
                                   created_at, updated_at
                            FROM spend_approval_requests
                            WHERE status = ?1
                            ORDER BY created_at DESC, rowid DESC";

        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<SpendApprovalRequestRecord> {
            let steps_json: String = r.get(12)?;
            Ok(SpendApprovalRequestRecord {
                id: r.get(0)?,
                doc_type: r.get(1)?,
                doc_id: r.get(2)?,
                doc_number: r.get(3)?,
                amount_cents: r.get(4)?,
                vendor_or_payee: r.get(5)?,
                memo: r.get(6)?,
                matched_rule_id: r.get(7)?,
                matched_rule_name: r.get(8)?,
                required_role: r.get(9)?,
                current_step: r.get(10)?,
                total_steps: r.get(11)?,
                steps: parse_steps_json(&steps_json),
                status: r.get(13)?,
                requested_by: r.get(14)?,
                decided_by: r.get(15)?,
                decided_at: r.get(16)?,
                decision_note: r.get(17)?,
                created_at: r.get(18)?,
                updated_at: r.get(19)?,
            })
        };

        if let Some(status) = filter {
            let mut stmt = self.sqlite.prepare(sql_filtered).map_err(db_err)?;
            let rows = stmt.query_map(params![status], map_row).map_err(db_err)?;
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
        } else {
            let mut stmt = self.sqlite.prepare(sql_all).map_err(db_err)?;
            let rows = stmt.query_map([], map_row).map_err(db_err)?;
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
        }
        Ok(out)
    }

    pub fn decide_spend_approval(
        &mut self,
        request_id: &str,
        approve: bool,
        decision_note: Option<&str>,
    ) -> LedgerResult<SpendApprovalRequestRecord> {
        self.ensure_enterprise_controls_tables()?;
        let req_id = request_id.trim();
        let mut req = read_spend_approval_request(&self.sqlite, req_id)?.ok_or_else(|| {
            LedgerError::NotFound(format!("Spend approval request '{}' not found", req_id))
        })?;

        if req.status != "PENDING" {
            return Err(LedgerError::Validation(format!(
                "Spend approval request '{}' is already {}",
                req_id, req.status
            )));
        }

        let active_user = self.get_active_app_user()?;
        if let Some(ref user) = active_user {
            if let Some(ref needed_role) = req.required_role {
                let user_role = user.role.trim().to_uppercase();
                let req_role = needed_role.trim().to_uppercase();
                if user_role != req_role && user_role != "ADMIN" {
                    return Err(LedgerError::Validation(format!(
                        "User '{}' (role '{}') is not authorized to decide step {} (requires role '{}')",
                        user.username, user_role, req.current_step, req_role
                    )));
                }
            }
        }

        let actor = active_user
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_else(|| "system".to_string());
        let note = decision_note
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let now = Utc::now().to_rfc3339();

        let step_idx = req.current_step.saturating_sub(1) as usize;
        if let Some(step) = req.steps.get_mut(step_idx) {
            step.status = if approve { "APPROVED" } else { "REJECTED" }.to_string();
            step.decided_by = Some(actor.clone());
            step.decided_at = Some(now.clone());
            step.decision_note = note.clone();
        }

        if !approve {
            req.status = "REJECTED".to_string();
            req.decided_by = Some(actor.clone());
            req.decided_at = Some(now.clone());
            req.decision_note = note.clone();
        } else if req.current_step < req.total_steps {
            let next_step_num = req.current_step + 1;
            req.current_step = next_step_num;
            if let Some(next_step) = req.steps.get((next_step_num - 1) as usize) {
                req.matched_rule_id = Some(next_step.rule_id.clone());
                req.matched_rule_name = Some(next_step.rule_name.clone());
                req.required_role = Some(next_step.required_role.clone());
            }
            req.status = "PENDING".to_string();
        } else {
            req.status = "APPROVED".to_string();
            req.decided_by = Some(actor.clone());
            req.decided_at = Some(now.clone());
            req.decision_note = note.clone();
        }
        req.updated_at = now.clone();

        let steps_json = serde_json::to_string(&req.steps).map_err(db_err)?;

        let tx = self.sqlite.transaction().map_err(db_err)?;
        tx.execute(
            "UPDATE spend_approval_requests SET
                matched_rule_id = ?1,
                matched_rule_name = ?2,
                required_role = ?3,
                current_step = ?4,
                steps_json = ?5,
                status = ?6,
                decided_by = ?7,
                decided_at = ?8,
                decision_note = ?9,
                updated_at = ?10
             WHERE id = ?11",
            params![
                req.matched_rule_id,
                req.matched_rule_name,
                req.required_role,
                req.current_step,
                steps_json,
                req.status,
                req.decided_by,
                req.decided_at,
                req.decision_note,
                req.updated_at,
                req.id
            ],
        )
        .map_err(db_err)?;

        let event_type = if !approve {
            "SPEND_APPROVAL_REJECTED"
        } else if req.status == "PENDING" {
            "SPEND_APPROVAL_STEP_APPROVED"
        } else {
            "SPEND_APPROVAL_APPROVED"
        };
        Self::record_audit(
            &tx,
            event_type,
            "SPEND_APPROVAL",
            &req.id,
            &format!(
                "{} by '{}' for {} '{}' -> {} (step {}/{})",
                event_type,
                actor,
                req.doc_type,
                req.doc_number,
                req.status,
                req.current_step,
                req.total_steps
            ),
        )?;
        tx.commit().map_err(db_err)?;

        Ok(req)
    }

    // ------------------------------------------------------------------------
    // 3. Custom Fields on Entities & Transactions
    // ------------------------------------------------------------------------

    pub fn list_custom_field_definitions(
        &self,
        applies_to: Option<&str>,
    ) -> LedgerResult<Vec<CustomFieldDefinition>> {
        self.ensure_enterprise_controls_tables()?;
        let filter = applies_to
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
            .map(|s| normalize_cf_entity_type(s, true))
            .transpose()?;

        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<CustomFieldDefinition> {
            let opts_json: String = r.get(5)?;
            Ok(CustomFieldDefinition {
                id: r.get(0)?,
                name: r.get(1)?,
                field_key: r.get(2)?,
                data_type: r.get(3)?,
                applies_to: r.get(4)?,
                dropdown_options: parse_dropdown_options(&opts_json),
                is_required: r.get::<_, i64>(6)? != 0,
                active: r.get::<_, i64>(7)? != 0,
                sort_order: r.get(8)?,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
            })
        };

        let mut out = Vec::new();
        if let Some(target) = filter {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, field_key, data_type, applies_to, dropdown_options_json,
                            is_required, active, sort_order, created_at, updated_at
                     FROM custom_field_definitions
                     WHERE applies_to = ?1 OR applies_to = 'ALL'
                     ORDER BY sort_order ASC, name ASC",
                )
                .map_err(db_err)?;
            let rows = stmt.query_map(params![target], map_row).map_err(db_err)?;
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
        } else {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, field_key, data_type, applies_to, dropdown_options_json,
                            is_required, active, sort_order, created_at, updated_at
                     FROM custom_field_definitions
                     ORDER BY sort_order ASC, name ASC",
                )
                .map_err(db_err)?;
            let rows = stmt.query_map([], map_row).map_err(db_err)?;
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
        }
        Ok(out)
    }

    pub fn upsert_custom_field_definition(
        &mut self,
        input: UpsertCustomFieldDefinitionInput,
    ) -> LedgerResult<CustomFieldDefinition> {
        self.ensure_enterprise_controls_tables()?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Custom field name is required".to_string(),
            ));
        }
        let data_type = normalize_cf_data_type(&input.data_type)?.to_string();
        let applies_to = normalize_cf_entity_type(&input.applies_to, true)?.to_string();
        let field_key_raw = input
            .field_key
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&name);
        let field_key = slugify_field_key(field_key_raw);
        if field_key.is_empty() {
            return Err(LedgerError::Validation(
                "Custom field_key must contain at least one alphanumeric character".to_string(),
            ));
        }

        let mut dropdown_options = Vec::new();
        if let Some(opts) = input.dropdown_options {
            for opt in opts {
                let t = opt.trim().to_string();
                if !t.is_empty()
                    && !dropdown_options
                        .iter()
                        .any(|existing: &String| existing.eq_ignore_ascii_case(&t))
                {
                    dropdown_options.push(t);
                }
            }
        }
        if data_type == "DROPDOWN" && dropdown_options.is_empty() {
            return Err(LedgerError::Validation(
                "DROPDOWN custom fields require at least one dropdown option".to_string(),
            ));
        }

        let opts_json = serde_json::to_string(&dropdown_options).map_err(db_err)?;
        let is_required = input.is_required.unwrap_or(false);
        let active = input.active.unwrap_or(true);
        let sort_order = input.sort_order.unwrap_or(0);
        let now = Utc::now().to_rfc3339();

        let requested_id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let (id, created_at) = if let Some(existing_id) = requested_id {
            let existing_created: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT created_at FROM custom_field_definitions WHERE id = ?1",
                    params![existing_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            (existing_id, existing_created.unwrap_or_else(|| now.clone()))
        } else {
            (Uuid::new_v4().to_string(), now.clone())
        };

        self.sqlite
            .execute(
                "INSERT INTO custom_field_definitions (
                    id, name, field_key, data_type, applies_to, dropdown_options_json,
                    is_required, active, sort_order, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    field_key = excluded.field_key,
                    data_type = excluded.data_type,
                    applies_to = excluded.applies_to,
                    dropdown_options_json = excluded.dropdown_options_json,
                    is_required = excluded.is_required,
                    active = excluded.active,
                    sort_order = excluded.sort_order,
                    updated_at = excluded.updated_at",
                params![
                    id,
                    name,
                    field_key,
                    data_type,
                    applies_to,
                    opts_json,
                    if is_required { 1 } else { 0 },
                    if active { 1 } else { 0 },
                    sort_order,
                    created_at,
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "CUSTOM_FIELD_SAVED",
            "CUSTOM_FIELD",
            &id,
            &format!(
                "Saved custom field '{}' (key={}, type={}, applies_to={})",
                name, field_key, data_type, applies_to
            ),
        )?;

        Ok(CustomFieldDefinition {
            id,
            name,
            field_key,
            data_type,
            applies_to,
            dropdown_options,
            is_required,
            active,
            sort_order,
            created_at,
            updated_at: now,
        })
    }

    pub fn delete_custom_field_definition(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_enterprise_controls_tables()?;
        let def_id = id.trim();
        let deleted = self
            .sqlite
            .execute(
                "DELETE FROM custom_field_definitions WHERE id = ?1",
                params![def_id],
            )
            .map_err(db_err)?;
        if deleted == 0 {
            return Err(LedgerError::NotFound(format!(
                "Custom field definition '{}' not found",
                def_id
            )));
        }
        Self::record_audit(
            &self.sqlite,
            "CUSTOM_FIELD_DELETED",
            "CUSTOM_FIELD",
            def_id,
            &format!("Deleted custom field definition '{}'", def_id),
        )?;
        Ok(())
    }

    pub fn get_entity_custom_field_values(
        &self,
        entity_type: &str,
        entity_id: &str,
    ) -> LedgerResult<Vec<CustomFieldValueEntry>> {
        self.ensure_enterprise_controls_tables()?;
        let etype = normalize_cf_entity_type(entity_type, false)?;
        let eid = entity_id.trim();
        if eid.is_empty() {
            return Err(LedgerError::Validation("entity_id is required".to_string()));
        }

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT d.id, d.name, d.field_key, d.data_type, d.applies_to,
                        d.dropdown_options_json, d.is_required,
                        COALESCE(v.value_text, ''), v.updated_at
                 FROM custom_field_definitions d
                 LEFT JOIN custom_field_values v
                   ON v.definition_id = d.id
                  AND UPPER(v.entity_type) = ?1
                  AND v.entity_id = ?2
                 WHERE (d.applies_to = ?1 OR d.applies_to = 'ALL')
                   AND (d.active = 1 OR v.id IS NOT NULL)
                 ORDER BY d.sort_order ASC, d.name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![etype, eid], |r| {
                let opts_json: String = r.get(5)?;
                Ok(CustomFieldValueEntry {
                    definition_id: r.get(0)?,
                    name: r.get(1)?,
                    field_key: r.get(2)?,
                    data_type: r.get(3)?,
                    applies_to: r.get(4)?,
                    dropdown_options: parse_dropdown_options(&opts_json),
                    is_required: r.get::<_, i64>(6)? != 0,
                    entity_type: etype.to_string(),
                    entity_id: eid.to_string(),
                    value_text: r.get(7)?,
                    updated_at: r.get(8)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn set_entity_custom_field_values(
        &mut self,
        entity_type: &str,
        entity_id: &str,
        values: Vec<SetCustomFieldValueInput>,
    ) -> LedgerResult<Vec<CustomFieldValueEntry>> {
        self.ensure_enterprise_controls_tables()?;
        let etype = normalize_cf_entity_type(entity_type, false)?;
        let eid = entity_id.trim().to_string();
        if eid.is_empty() {
            return Err(LedgerError::Validation("entity_id is required".to_string()));
        }

        let now = Utc::now().to_rfc3339();
        let tx = self.sqlite.transaction().map_err(db_err)?;

        for item in &values {
            let def_id = item.definition_id.trim();
            let def = read_custom_field_definition(&tx, def_id)?.ok_or_else(|| {
                LedgerError::NotFound(format!("Custom field definition '{}' not found", def_id))
            })?;
            if def.applies_to != "ALL" && def.applies_to != etype {
                return Err(LedgerError::Validation(format!(
                    "Custom field '{}' applies to '{}', not '{}'",
                    def.name, def.applies_to, etype
                )));
            }
            let normalized_val = validate_and_normalize_cf_value(&def, &item.value_text)?;
            if normalized_val.is_empty() {
                tx.execute(
                    "DELETE FROM custom_field_values
                     WHERE definition_id = ?1 AND UPPER(entity_type) = ?2 AND entity_id = ?3",
                    params![def.id, etype, eid],
                )
                .map_err(db_err)?;
            } else {
                let row_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO custom_field_values (
                        id, definition_id, entity_type, entity_id, value_text, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                    ON CONFLICT(definition_id, entity_type, entity_id) DO UPDATE SET
                        value_text = excluded.value_text,
                        updated_at = excluded.updated_at",
                    params![row_id, def.id, etype, eid, normalized_val, now],
                )
                .map_err(db_err)?;
            }
        }

        Self::record_audit(
            &tx,
            "CUSTOM_FIELD_VALUES_UPDATED",
            etype,
            &eid,
            &format!(
                "Updated {} custom field value(s) on {} '{}'",
                values.len(),
                etype,
                eid
            ),
        )?;
        tx.commit().map_err(db_err)?;

        self.get_entity_custom_field_values(etype, &eid)
    }

    pub fn query_custom_field_report(
        &self,
        definition_id: &str,
    ) -> LedgerResult<CustomFieldSummaryReport> {
        self.ensure_enterprise_controls_tables()?;
        let def = read_custom_field_definition(&self.sqlite, definition_id.trim())?.ok_or_else(
            || {
                LedgerError::NotFound(format!(
                    "Custom field definition '{}' not found",
                    definition_id.trim()
                ))
            },
        )?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT entity_type, entity_id, value_text
                 FROM custom_field_values
                 WHERE definition_id = ?1
                 ORDER BY entity_type ASC, entity_id ASC",
            )
            .map_err(db_err)?;
        let raw_rows: Vec<(String, String, String)> = stmt
            .query_map(params![def.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut grouped: BTreeMap<String, Vec<CustomFieldReportEntityRow>> = BTreeMap::new();
        let mut label_cache: HashMap<(String, String), (String, i64)> = HashMap::new();
        let mut total_entities = 0usize;
        let mut grand_total_cents = 0i64;

        for (raw_etype, eid, raw_val) in raw_rows {
            let etype = raw_etype.trim().to_uppercase();
            let bucket = if raw_val.trim().is_empty() {
                "(Unassigned)".to_string()
            } else {
                raw_val.trim().to_string()
            };
            let cache_key = (etype.clone(), eid.clone());
            let (entity_label, amount_cents) = label_cache
                .entry(cache_key)
                .or_insert_with(|| resolve_entity_label_and_amount(&self.sqlite, &etype, &eid))
                .clone();

            total_entities += 1;
            grand_total_cents = grand_total_cents.saturating_add(amount_cents);

            grouped
                .entry(bucket)
                .or_default()
                .push(CustomFieldReportEntityRow {
                    entity_type: etype,
                    entity_id: eid,
                    entity_label,
                    amount_cents,
                });
        }

        let mut groups: Vec<CustomFieldReportGroup> = grouped
            .into_iter()
            .map(|(value, entities)| {
                let entity_count = entities.len();
                let total_amount_cents = entities
                    .iter()
                    .fold(0i64, |acc, r| acc.saturating_add(r.amount_cents));
                CustomFieldReportGroup {
                    value,
                    entity_count,
                    total_amount_cents,
                    entities,
                }
            })
            .collect();

        groups.sort_by(|a, b| {
            b.total_amount_cents
                .cmp(&a.total_amount_cents)
                .then_with(|| a.value.cmp(&b.value))
        });

        Ok(CustomFieldSummaryReport {
            definition: def,
            total_entities,
            grand_total_cents,
            groups,
        })
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{AccountSubtype, ChartTemplate, NewAccountInput};

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().expect("open in-memory storage");
        storage
            .init_company(InitCompanyInput {
                name: "Enterprise Controls Test Co".to_string(),
                legal_name: "Enterprise Controls Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::Blank,
                seed_sample_data: false,
            })
            .expect("init company");
        storage
    }

    fn assert_no_fk_violations(storage: &LedgerStorage) {
        let mut stmt = storage
            .sqlite
            .prepare("PRAGMA foreign_key_check")
            .expect("prepare fk check");
        let violations: Vec<String> = stmt
            .query_map([], |r| {
                let table: String = r.get(0)?;
                let rowid: i64 = r.get(1)?;
                let parent: String = r.get(2)?;
                Ok(format!("{table}#{rowid}->{parent}"))
            })
            .expect("query fk check")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect fk check");
        assert!(violations.is_empty(), "FK violations found: {:?}", violations);
    }

    #[test]
    fn test_merge_accounts_and_validation() {
        let mut s = setup_storage();
        let src_acc = s
            .create_account(NewAccountInput {
                code: "6100".to_string(),
                name: "Office Supplies Dup".to_string(),
                account_subtype: AccountSubtype::Expense,
                parent_id: None,
                description: String::new(),
                opening_balance_cents: 25_000,
                opening_balance_date: None,
            })
            .expect("src account")
            .account;
        let tgt_acc = s
            .create_account(NewAccountInput {
                code: "6101".to_string(),
                name: "Office Supplies".to_string(),
                account_subtype: AccountSubtype::Expense,
                parent_id: Some(src_acc.id.clone()),
                description: String::new(),
                opening_balance_cents: 10_000,
                opening_balance_date: None,
            })
            .expect("tgt account")
            .account;
        let cash_acc = s
            .create_account(NewAccountInput {
                code: "1000".to_string(),
                name: "Checking".to_string(),
                account_subtype: AccountSubtype::Bank,
                parent_id: None,
                description: String::new(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .expect("cash account")
            .account;

        // Self-merge and missing-record rejections
        assert!(s.preview_merge_records("ACCOUNT", &src_acc.id, &src_acc.id).is_err());
        assert!(s.preview_merge_records("ACCOUNT", "missing-id", &tgt_acc.id).is_err());

        // Insert JE referencing src_acc, budgets for both, and tax mappings for both
        s.sqlite
            .execute(
                "INSERT INTO journal_entries (id, entry_number, entry_date, memo, status, source_type, created_at)
                 VALUES ('je-1', 'JE-1', '2026-01-15', 'Supplies', 'POSTED', 'GENERAL_JOURNAL', '2026-01-15T00:00:00Z')",
                [],
            )
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO journal_lines (id, journal_entry_id, line_number, account_id, description, debit_cents, credit_cents)
                 VALUES ('jl-1', 'je-1', 1, ?1, 'Paper', 5000, 0),
                        ('jl-2', 'je-1', 2, ?2, 'Cash', 0, 5000)",
                params![src_acc.id, cash_acc.id],
            )
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO account_budgets (fiscal_year, account_id, m01_cents, annual_cents)
                 VALUES (2026, ?1, 1000, 12000), (2026, ?2, 2000, 24000)",
                params![src_acc.id, tgt_acc.id],
            )
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO account_tax_mappings (account_id, tax_form, tax_line_code, tax_line_label, txf_code, updated_at)
                 VALUES (?1, 'SCH_C', '18', 'Office', 1, '2026-01-01'),
                        (?2, 'SCH_C', '18', 'Office Main', 1, '2026-01-01')",
                params![src_acc.id, tgt_acc.id],
            )
            .unwrap();

        let preview = s
            .preview_merge_records("ACCOUNT", &src_acc.id, &tgt_acc.id)
            .expect("preview merge");
        assert!(preview.total_affected_rows >= 4);

        let res = s
            .execute_merge_records("ACCOUNT", &src_acc.id, &tgt_acc.id)
            .expect("execute merge");
        assert!(res.source_removed);
        assert_no_fk_violations(&s);

        let jl_acc: String = s
            .sqlite
            .query_row("SELECT account_id FROM journal_lines WHERE id = 'jl-1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(jl_acc, tgt_acc.id);

        let parent: Option<String> = s
            .sqlite
            .query_row("SELECT parent_id FROM accounts WHERE id = ?1", params![tgt_acc.id], |r| r.get(0))
            .unwrap();
        assert_eq!(parent, None);

        let opening: i64 = s
            .sqlite
            .query_row(
                "SELECT opening_balance_cents FROM accounts WHERE id = ?1",
                params![tgt_acc.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(opening, 35_000);

        let (m01, annual): (i64, i64) = s
            .sqlite
            .query_row(
                "SELECT m01_cents, annual_cents FROM account_budgets WHERE fiscal_year = 2026 AND account_id = ?1",
                params![tgt_acc.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((m01, annual), (3000, 36000));
    }

    #[test]
    fn test_merge_customers_vendors_and_items() {
        let mut s = setup_storage();
        let ar = s
            .create_account(NewAccountInput {
                code: "1100".to_string(),
                name: "AR".to_string(),
                account_subtype: AccountSubtype::AccountsReceivable,
                parent_id: None,
                description: String::new(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap()
            .account;
        let ap = s
            .create_account(NewAccountInput {
                code: "2000".to_string(),
                name: "AP".to_string(),
                account_subtype: AccountSubtype::AccountsPayable,
                parent_id: None,
                description: String::new(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap()
            .account;
        let rev = s
            .create_account(NewAccountInput {
                code: "4000".to_string(),
                name: "Sales".to_string(),
                account_subtype: AccountSubtype::Income,
                parent_id: None,
                description: String::new(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap()
            .account;

        // Customers + duplicate tag + invoice
        let c_src = s
            .upsert_customer("Acme Dup", "", "", "", "", "Net 30", 0)
            .unwrap();
        let c_tgt = s
            .upsert_customer("Acme Corp", "", "", "", "", "Net 30", 0)
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO invoices (id, invoice_number, customer_id, customer_name, invoice_date, due_date, status, ar_account_id, total_cents, balance_due_cents, created_at)
                 VALUES ('inv-1', 'INV-1', ?1, 'Acme Dup', '2026-01-10', '2026-02-09', 'OPEN', ?2, 10000, 10000, '2026-01-10')",
                params![c_src.id, ar.id],
            )
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO transaction_tags (id, entity_type, entity_id, tag, created_at)
                 VALUES ('t1', 'CUSTOMER', ?1, 'vip', '2026-01-01'),
                        ('t2', 'CUSTOMER', ?1, 'legacy', '2026-01-01'),
                        ('t3', 'CUSTOMER', ?2, 'vip', '2026-01-01')",
                params![c_src.id, c_tgt.id],
            )
            .unwrap();

        // Vendors + bill
        let v_src = s
            .upsert_vendor("Cloud Dup", "", "", "", "", "Net 30", "", false)
            .unwrap();
        let v_tgt = s
            .upsert_vendor("Cloud Co", "", "", "", "", "Net 30", "", false)
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO vendor_bills (id, bill_number, vendor_id, vendor_name, bill_date, due_date, status, ap_account_id, total_cents, balance_due_cents, created_at)
                 VALUES ('bill-1', 'BILL-1', ?1, 'Cloud Dup', '2026-01-12', '2026-02-11', 'OPEN', ?2, 5000, 5000, '2026-01-12')",
                params![v_src.id, ap.id],
            )
            .unwrap();

        // Items + stock + invoice line + BOM
        let i_src = s.upsert_item("Widget A Dup", "INVENTORY", "", 2000, 1000).unwrap();
        let i_tgt = s.upsert_item("Widget A", "INVENTORY", "", 2000, 1000).unwrap();
        s.sqlite
            .execute(
                "INSERT INTO inventory_item_stock (item_id, quantity_on_hand, reorder_point, average_cost_cents, updated_at)
                 VALUES (?1, 10, 2, 1000, '2026-01-01'), (?2, 30, 5, 2000, '2026-01-01')",
                params![i_src.id, i_tgt.id],
            )
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO invoice_lines (id, invoice_id, line_number, item_id, item_name, description, amount_cents, income_account_id)
                 VALUES ('il-1', 'inv-1', 1, ?1, 'Widget A Dup', 'W', 10000, ?2)",
                params![i_src.id, rev.id],
            )
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO item_bom_components (id, assembly_item_id, component_item_id, quantity_per_assembly)
                 VALUES ('bom-self', ?1, ?2, 2)",
                params![i_src.id, i_tgt.id],
            )
            .unwrap();

        s.execute_merge_records("CUSTOMER", &c_src.id, &c_tgt.id).unwrap();
        s.execute_merge_records("VENDOR", &v_src.id, &v_tgt.id).unwrap();
        s.execute_merge_records("ITEM", &i_src.id, &i_tgt.id).unwrap();
        assert_no_fk_violations(&s);

        let (inv_cid, inv_cname): (String, String) = s
            .sqlite
            .query_row("SELECT customer_id, customer_name FROM invoices WHERE id = 'inv-1'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((inv_cid, inv_cname), (c_tgt.id.clone(), "Acme Corp".to_string()));

        let tag_cnt: i64 = s
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM transaction_tags WHERE entity_type = 'CUSTOMER' AND entity_id = ?1",
                params![c_tgt.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tag_cnt, 2);

        let (bill_vid, bill_vname): (String, String) = s
            .sqlite
            .query_row("SELECT vendor_id, vendor_name FROM vendor_bills WHERE id = 'bill-1'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((bill_vid, bill_vname), (v_tgt.id, "Cloud Co".to_string()));

        let (qty, avg_cost): (i64, i64) = s
            .sqlite
            .query_row(
                "SELECT quantity_on_hand, average_cost_cents FROM inventory_item_stock WHERE item_id = ?1",
                params![i_tgt.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((qty, avg_cost), (40, 1750));

        let bom_left: i64 = s
            .sqlite
            .query_row("SELECT COUNT(*) FROM item_bom_components", [], |r| r.get(0))
            .unwrap();
        assert_eq!(bom_left, 0);
    }

    #[test]
    fn test_spend_approval_multistep_and_rbac() {
        let mut s = setup_storage();

        let r1 = s
            .upsert_spend_approval_rule(UpsertSpendApprovalRuleInput {
                id: None,
                name: "Manager Review >= $100".to_string(),
                doc_type: "BILL".to_string(),
                threshold_cents: 10_000,
                required_role: "BOOKKEEPER".to_string(),
                step_order: Some(1),
                active: Some(true),
            })
            .unwrap();
        let _r2 = s
            .upsert_spend_approval_rule(UpsertSpendApprovalRuleInput {
                id: None,
                name: "Admin Review >= $500".to_string(),
                doc_type: "BILL".to_string(),
                threshold_cents: 50_000,
                required_role: "ADMIN".to_string(),
                step_order: Some(2),
                active: Some(true),
            })
            .unwrap();
        assert_eq!(s.list_spend_approval_rules().unwrap().len(), 2);

        // Under threshold -> auto-approved
        let auto_req = s
            .submit_for_spend_approval(SubmitSpendApprovalInput {
                doc_type: "BILL".to_string(),
                doc_id: "b-small".to_string(),
                doc_number: Some("BILL-S1".to_string()),
                amount_cents: 5_000,
                vendor_or_payee: Some("Small Vendor".to_string()),
                memo: None,
            })
            .unwrap();
        assert_eq!(auto_req.status, "APPROVED");
        assert_eq!(auto_req.total_steps, 0);

        // Over both thresholds -> 2-step PENDING
        let big_req = s
            .submit_for_spend_approval(SubmitSpendApprovalInput {
                doc_type: "BILL".to_string(),
                doc_id: "b-big".to_string(),
                doc_number: Some("BILL-B1".to_string()),
                amount_cents: 75_000,
                vendor_or_payee: Some("Big Vendor".to_string()),
                memo: Some("Annual contract".to_string()),
            })
            .unwrap();
        assert_eq!(big_req.status, "PENDING");
        assert_eq!(big_req.total_steps, 2);
        assert_eq!(big_req.current_step, 1);
        assert_eq!(big_req.required_role.as_deref(), Some("BOOKKEEPER"));

        // Create users and test RBAC enforcement
        let ar_user = s.create_app_user("ar_clerk_u", "AR_CLERK").unwrap();
        let bk_user = s.create_app_user("bookkeeper_u", "BOOKKEEPER").unwrap();
        let admin_user = s.create_app_user("admin_u", "ADMIN").unwrap();
        s.set_app_user_password(&ar_user.id, "pass1234").unwrap();
        s.set_app_user_password(&bk_user.id, "pass1234").unwrap();
        s.set_app_user_password(&admin_user.id, "pass1234").unwrap();

        s.sign_in_app_user("ar_clerk_u", "pass1234").unwrap();
        assert!(s.decide_spend_approval(&big_req.id, true, Some("nope")).is_err());

        s.sign_in_app_user("bookkeeper_u", "pass1234").unwrap();
        let after_step1 = s
            .decide_spend_approval(&big_req.id, true, Some("Verified PO"))
            .unwrap();
        assert_eq!(after_step1.status, "PENDING");
        assert_eq!(after_step1.current_step, 2);
        assert_eq!(after_step1.required_role.as_deref(), Some("ADMIN"));

        // Bookkeeper cannot approve ADMIN step 2
        assert!(s.decide_spend_approval(&big_req.id, true, Some("try")).is_err());

        s.sign_in_app_user("admin_u", "pass1234").unwrap();
        let final_req = s
            .decide_spend_approval(&big_req.id, true, Some("Approved final"))
            .unwrap();
        assert_eq!(final_req.status, "APPROVED");
        assert_eq!(final_req.decided_by.as_deref(), Some("admin_u"));

        // Rejection flow
        let rej_req = s
            .submit_for_spend_approval(SubmitSpendApprovalInput {
                doc_type: "BILL".to_string(),
                doc_id: "b-rej".to_string(),
                doc_number: Some("BILL-R1".to_string()),
                amount_cents: 15_000,
                vendor_or_payee: None,
                memo: None,
            })
            .unwrap();
        let rejected = s
            .decide_spend_approval(&rej_req.id, false, Some("Duplicate charge"))
            .unwrap();
        assert_eq!(rejected.status, "REJECTED");
        assert_eq!(
            s.list_spend_approval_requests(Some("REJECTED")).unwrap().len(),
            1
        );

        s.delete_spend_approval_rule(&r1.id).unwrap();
        assert_eq!(s.list_spend_approval_rules().unwrap().len(), 1);
    }

    #[test]
    fn test_custom_fields_validation_and_grouped_report() {
        let mut s = setup_storage();
        let ar = s
            .create_account(NewAccountInput {
                code: "1100".to_string(),
                name: "AR".to_string(),
                account_subtype: AccountSubtype::AccountsReceivable,
                parent_id: None,
                description: String::new(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap()
            .account;
        let c1 = s
            .upsert_customer("North Co", "", "", "", "", "Net 30", 0)
            .unwrap();
        s.sqlite
            .execute(
                "INSERT INTO invoices (id, invoice_number, customer_id, customer_name, invoice_date, due_date, status, ar_account_id, total_cents, balance_due_cents, created_at)
                 VALUES ('i-1', 'INV-101', ?1, 'North Co', '2026-01-01', '2026-01-31', 'OPEN', ?2, 40000, 40000, '2026-01-01'),
                        ('i-2', 'INV-102', ?1, 'North Co', '2026-01-05', '2026-02-04', 'OPEN', ?2, 25000, 25000, '2026-01-05'),
                        ('i-3', 'INV-103', ?1, 'North Co', '2026-01-09', '2026-02-08', 'OPEN', ?2, 10000, 10000, '2026-01-09')",
                params![c1.id, ar.id],
            )
            .unwrap();

        let region_def = s
            .upsert_custom_field_definition(UpsertCustomFieldDefinitionInput {
                id: None,
                name: "Sales Region".to_string(),
                field_key: None,
                data_type: "DROPDOWN".to_string(),
                applies_to: "INVOICE".to_string(),
                dropdown_options: Some(vec!["East".to_string(), "West".to_string()]),
                is_required: Some(true),
                active: Some(true),
                sort_order: Some(1),
            })
            .unwrap();
        assert_eq!(region_def.field_key, "sales_region");

        let date_def = s
            .upsert_custom_field_definition(UpsertCustomFieldDefinitionInput {
                id: None,
                name: "Ship Target".to_string(),
                field_key: None,
                data_type: "DATE".to_string(),
                applies_to: "INVOICE".to_string(),
                dropdown_options: None,
                is_required: Some(false),
                active: Some(true),
                sort_order: Some(2),
            })
            .unwrap();

        // Validation: invalid dropdown value & invalid date & wrong entity type
        assert!(s
            .set_entity_custom_field_values(
                "INVOICE",
                "i-1",
                vec![SetCustomFieldValueInput {
                    definition_id: region_def.id.clone(),
                    value_text: "Invalid".to_string(),
                }],
            )
            .is_err());
        assert!(s
            .set_entity_custom_field_values(
                "INVOICE",
                "i-1",
                vec![SetCustomFieldValueInput {
                    definition_id: date_def.id.clone(),
                    value_text: "not-a-date".to_string(),
                }],
            )
            .is_err());
        assert!(s
            .set_entity_custom_field_values(
                "VENDOR",
                "v-1",
                vec![SetCustomFieldValueInput {
                    definition_id: region_def.id.clone(),
                    value_text: "East".to_string(),
                }],
            )
            .is_err());

        s.set_entity_custom_field_values(
            "INVOICE",
            "i-1",
            vec![
                SetCustomFieldValueInput {
                    definition_id: region_def.id.clone(),
                    value_text: "East".to_string(),
                },
                SetCustomFieldValueInput {
                    definition_id: date_def.id.clone(),
                    value_text: "2026-02-01".to_string(),
                },
            ],
        )
        .unwrap();
        s.set_entity_custom_field_values(
            "INVOICE",
            "i-2",
            vec![SetCustomFieldValueInput {
                definition_id: region_def.id.clone(),
                value_text: "East".to_string(),
            }],
        )
        .unwrap();
        s.set_entity_custom_field_values(
            "INVOICE",
            "i-3",
            vec![SetCustomFieldValueInput {
                definition_id: region_def.id.clone(),
                value_text: "West".to_string(),
            }],
        )
        .unwrap();

        let vals = s.get_entity_custom_field_values("INVOICE", "i-1").unwrap();
        assert_eq!(vals.len(), 2);
        assert_eq!(vals[0].value_text, "East");
        assert_eq!(vals[1].value_text, "2026-02-01");

        let report = s.query_custom_field_report(&region_def.id).unwrap();
        assert_eq!(report.total_entities, 3);
        assert_eq!(report.grand_total_cents, 75_000);
        assert_eq!(report.groups.len(), 2);
        assert_eq!(report.groups[0].value, "East");
        assert_eq!(report.groups[0].entity_count, 2);
        assert_eq!(report.groups[0].total_amount_cents, 65_000);
        assert_eq!(report.groups[1].value, "West");
        assert_eq!(report.groups[1].total_amount_cents, 10_000);

        s.delete_custom_field_definition(&region_def.id).unwrap();
        assert_eq!(
            s.list_custom_field_definitions(Some("INVOICE")).unwrap().len(),
            1
        );
    }
}
