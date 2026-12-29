use crate::{LedgerStorage, RecordEmailDispatchInput};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, LedgerError, LedgerResult, NewInvoiceInput, NewInvoiceLineInput,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const INVOICING_AUTOMATION_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS invoice_brand_templates (
    form_type TEXT PRIMARY KEY,
    logo_data_url TEXT NOT NULL DEFAULT '',
    primary_color TEXT NOT NULL DEFAULT '#0f172a',
    accent_color TEXT NOT NULL DEFAULT '#10b981',
    font_family TEXT NOT NULL DEFAULT 'sans',
    show_logo INTEGER NOT NULL DEFAULT 1,
    show_item_col INTEGER NOT NULL DEFAULT 1,
    show_qty_col INTEGER NOT NULL DEFAULT 1,
    show_rate_col INTEGER NOT NULL DEFAULT 1,
    show_tax_col INTEGER NOT NULL DEFAULT 1,
    show_memo INTEGER NOT NULL DEFAULT 1,
    show_qr_payment INTEGER NOT NULL DEFAULT 1,
    header_title TEXT NOT NULL DEFAULT '',
    footer_note TEXT NOT NULL DEFAULT 'Thank you for your business.',
    payment_instructions TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payment_link_settings (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL DEFAULT 'STRIPE',
    stripe_payment_link_base TEXT NOT NULL DEFAULT '',
    paypal_me_handle TEXT NOT NULL DEFAULT '',
    ach_bank_name TEXT NOT NULL DEFAULT '',
    ach_routing_masked TEXT NOT NULL DEFAULT '',
    ach_account_masked TEXT NOT NULL DEFAULT '',
    ach_instructions TEXT NOT NULL DEFAULT '',
    custom_pay_url_template TEXT NOT NULL DEFAULT '',
    enabled INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS recurring_billing_schedules (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL,
    customer_name TEXT NOT NULL DEFAULT '',
    template_name TEXT NOT NULL,
    frequency TEXT NOT NULL DEFAULT 'MONTHLY',
    next_run_date TEXT NOT NULL,
    days_until_due INTEGER NOT NULL DEFAULT 30,
    auto_send_email INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    lines_json TEXT NOT NULL DEFAULT '[]',
    memo TEXT NOT NULL DEFAULT '',
    last_run_at TEXT,
    total_runs INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS automation_runner_settings (
    id TEXT PRIMARY KEY,
    recurring_enabled INTEGER NOT NULL DEFAULT 1,
    reminders_enabled INTEGER NOT NULL DEFAULT 1,
    reminder_buckets_csv TEXT NOT NULL DEFAULT '30,60,90',
    auto_send_smtp INTEGER NOT NULL DEFAULT 0,
    last_recurring_run_at TEXT,
    last_reminder_run_at TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS automation_run_history (
    id TEXT PRIMARY KEY,
    job_type TEXT NOT NULL,
    dry_run INTEGER NOT NULL DEFAULT 0,
    items_processed INTEGER NOT NULL DEFAULT 0,
    items_emailed INTEGER NOT NULL DEFAULT 0,
    summary TEXT NOT NULL,
    details_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);
"#;

const DEFAULT_FORM_TYPES: &[&str] = &["INVOICE", "ESTIMATE", "STATEMENT"];
const ALLOWED_FREQUENCIES: &[&str] = &["WEEKLY", "BIWEEKLY", "MONTHLY", "QUARTERLY", "YEARLY"];
const ALLOWED_PROVIDERS: &[&str] = &["STRIPE", "PAYPAL", "ACH", "CUSTOM"];

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvoiceBrandTemplate {
    pub form_type: String,
    pub logo_data_url: String,
    pub primary_color: String,
    pub accent_color: String,
    pub font_family: String,
    pub show_logo: bool,
    pub show_item_col: bool,
    pub show_qty_col: bool,
    pub show_rate_col: bool,
    pub show_tax_col: bool,
    pub show_memo: bool,
    pub show_qr_payment: bool,
    pub header_title: String,
    pub footer_note: String,
    pub payment_instructions: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaymentLinkSettings {
    pub id: String,
    pub provider: String,
    pub stripe_payment_link_base: String,
    pub paypal_me_handle: String,
    pub ach_bank_name: String,
    pub ach_routing_masked: String,
    pub ach_account_masked: String,
    pub ach_instructions: String,
    pub custom_pay_url_template: String,
    pub enabled: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolvedInvoicePayLink {
    pub invoice_number: String,
    pub amount_cents: i64,
    pub pay_url: Option<String>,
    pub provider: String,
    pub ach_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecurringBillingSchedule {
    pub id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub template_name: String,
    pub frequency: String,
    pub next_run_date: String,
    pub days_until_due: i64,
    pub auto_send_email: bool,
    pub active: bool,
    pub lines_json: String,
    pub memo: String,
    pub last_run_at: Option<String>,
    pub total_runs: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertRecurringBillingScheduleInput {
    pub id: Option<String>,
    pub customer_id: String,
    pub customer_name: String,
    pub template_name: String,
    pub frequency: String,
    pub next_run_date: String,
    pub days_until_due: i64,
    pub auto_send_email: bool,
    pub active: bool,
    pub lines_json: String,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutomationRunnerSettings {
    pub id: String,
    pub recurring_enabled: bool,
    pub reminders_enabled: bool,
    pub reminder_buckets_csv: String,
    pub auto_send_smtp: bool,
    pub last_recurring_run_at: Option<String>,
    pub last_reminder_run_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutomationRunHistoryEntry {
    pub id: String,
    pub job_type: String,
    pub dry_run: bool,
    pub items_processed: i64,
    pub items_emailed: i64,
    pub summary: String,
    pub details_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutomationBatchItemPreview {
    pub entity_id: String,
    pub label: String,
    pub customer_name: String,
    pub customer_email: String,
    pub amount_cents: i64,
    pub due_date: String,
    pub bucket_days: Option<i64>,
    pub pay_url: Option<String>,
    pub would_email: bool,
    pub created_doc_number: Option<String>,
    pub next_run_date: Option<String>,
    pub status: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutomationBatchRunResult {
    pub job_type: String,
    pub dry_run: bool,
    pub as_of_date: String,
    pub items_processed: i64,
    pub items_emailed: i64,
    pub summary: String,
    pub history_id: Option<String>,
    pub items: Vec<AutomationBatchItemPreview>,
}

/// Flexible serde adapter so recurring schedule JSON can omit optional `NewInvoiceLineInput` fields.
#[derive(Debug, Deserialize)]
struct FlexibleInvoiceLine {
    #[serde(default)]
    item_id: Option<String>,
    #[serde(default)]
    item_name: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_qty_hundredths")]
    quantity_hundredths: i64,
    #[serde(default)]
    unit_price_cents: i64,
    #[serde(default)]
    amount_cents: i64,
    #[serde(default)]
    income_account_id: Option<String>,
    #[serde(default)]
    class_name: Option<String>,
    #[serde(default)]
    is_taxable: bool,
}

fn default_qty_hundredths() -> i64 {
    100
}

fn default_brand_template(form_type: &str) -> InvoiceBrandTemplate {
    let normalized = form_type.trim().to_uppercase();
    let header_title = match normalized.as_str() {
        "INVOICE" => "INVOICE".to_string(),
        "ESTIMATE" => "ESTIMATE".to_string(),
        "STATEMENT" => "STATEMENT".to_string(),
        other => other.to_string(),
    };
    InvoiceBrandTemplate {
        form_type: normalized,
        logo_data_url: String::new(),
        primary_color: "#0f172a".to_string(),
        accent_color: "#10b981".to_string(),
        font_family: "sans".to_string(),
        show_logo: true,
        show_item_col: true,
        show_qty_col: true,
        show_rate_col: true,
        show_tax_col: true,
        show_memo: true,
        show_qr_payment: true,
        header_title,
        footer_note: "Thank you for your business.".to_string(),
        payment_instructions: String::new(),
        updated_at: String::new(),
    }
}

fn default_payment_link_settings() -> PaymentLinkSettings {
    PaymentLinkSettings {
        id: "default".to_string(),
        provider: "STRIPE".to_string(),
        stripe_payment_link_base: String::new(),
        paypal_me_handle: String::new(),
        ach_bank_name: String::new(),
        ach_routing_masked: String::new(),
        ach_account_masked: String::new(),
        ach_instructions: String::new(),
        custom_pay_url_template: String::new(),
        enabled: false,
        updated_at: String::new(),
    }
}

fn default_automation_runner_settings() -> AutomationRunnerSettings {
    AutomationRunnerSettings {
        id: "default".to_string(),
        recurring_enabled: true,
        reminders_enabled: true,
        reminder_buckets_csv: "30,60,90".to_string(),
        auto_send_smtp: false,
        last_recurring_run_at: None,
        last_reminder_run_at: None,
        updated_at: String::new(),
    }
}

fn is_valid_hex_color(color: &str) -> bool {
    if !color.starts_with('#') {
        return false;
    }
    let hex = &color[1..];
    (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

fn validate_logo_data_url(raw: &str) -> LedgerResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(LedgerError::Validation(
            "Logo URL must not contain whitespace or control characters".to_string(),
        ));
    }
    let lower = trimmed.to_lowercase();
    let is_safe_data_image = lower.starts_with("data:image/png;")
        || lower.starts_with("data:image/jpeg;")
        || lower.starts_with("data:image/jpg;")
        || lower.starts_with("data:image/webp;")
        || lower.starts_with("data:image/gif;");
    if is_safe_data_image || validate_http_url(trimmed, true).is_ok() {
        Ok(trimmed.to_string())
    } else {
        Err(LedgerError::Validation(
            "Logo must be a valid https:// URL or PNG/JPEG/WEBP/GIF data URL".to_string(),
        ))
    }
}

fn validate_http_url(raw: &str, require_https: bool) -> LedgerResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LedgerError::Validation("URL cannot be empty".to_string()));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(LedgerError::Validation(
            "URL must not contain whitespace or control characters".to_string(),
        ));
    }
    let lower = trimmed.to_lowercase();
    let rest = if lower.starts_with("https://") {
        &trimmed[8..]
    } else if !require_https && lower.starts_with("http://") {
        &trimmed[7..]
    } else if require_https {
        return Err(LedgerError::Validation(
            "Payment URL must start with https://".to_string(),
        ));
    } else {
        return Err(LedgerError::Validation(
            "Payment URL must start with http:// or https://".to_string(),
        ));
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err(LedgerError::Validation(
            "Payment URL must include a valid host".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn sanitize_paypal_handle(raw: &str) -> LedgerResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LedgerError::Validation(
            "PayPal.me handle cannot be empty".to_string(),
        ));
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("file:")
    {
        return Err(LedgerError::Validation(
            "Unsafe scheme is not allowed in PayPal.me handle".to_string(),
        ));
    }
    let stripped = if lower.starts_with("https://paypal.me/") {
        &trimmed["https://paypal.me/".len()..]
    } else if lower.starts_with("http://paypal.me/") {
        &trimmed["http://paypal.me/".len()..]
    } else if lower.starts_with("paypal.me/") {
        &trimmed["paypal.me/".len()..]
    } else {
        trimmed
    };
    let handle = stripped.trim_start_matches('@').trim_end_matches('/');
    if handle.is_empty() || handle.contains("..") {
        return Err(LedgerError::Validation(
            "PayPal.me handle is invalid".to_string(),
        ));
    }
    if !handle
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(LedgerError::Validation(
            "PayPal.me handle may only contain letters, digits, '.', '_', and '-'".to_string(),
        ));
    }
    Ok(handle.to_string())
}

fn url_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

fn build_ach_summary(settings: &PaymentLinkSettings) -> Option<String> {
    let mut parts = Vec::new();
    if !settings.ach_bank_name.trim().is_empty() {
        parts.push(format!("Bank: {}", settings.ach_bank_name.trim()));
    }
    if !settings.ach_routing_masked.trim().is_empty() {
        parts.push(format!("Routing: {}", settings.ach_routing_masked.trim()));
    }
    if !settings.ach_account_masked.trim().is_empty() {
        parts.push(format!("Account: {}", settings.ach_account_masked.trim()));
    }
    if !settings.ach_instructions.trim().is_empty() {
        parts.push(settings.ach_instructions.trim().to_string());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn parse_reminder_buckets_csv(csv: &str) -> Vec<i64> {
    let mut buckets: Vec<i64> = csv
        .split(',')
        .filter_map(|part| part.trim().parse::<i64>().ok())
        .filter(|days| *days > 0)
        .collect();
    buckets.sort_unstable();
    buckets.dedup();
    buckets
}

fn normalize_frequency(raw: &str) -> LedgerResult<String> {
    let normalized = raw.trim().to_uppercase();
    if ALLOWED_FREQUENCIES.contains(&normalized.as_str()) {
        Ok(normalized)
    } else {
        Err(LedgerError::Validation(format!(
            "Unsupported recurring billing frequency '{}'. Expected one of: {}",
            raw,
            ALLOWED_FREQUENCIES.join(", ")
        )))
    }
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

fn add_months_clamped(date: NaiveDate, months: u32) -> LedgerResult<NaiveDate> {
    let total_months = date.year() * 12 + (date.month() as i32 - 1) + months as i32;
    let new_year = total_months.div_euclid(12);
    let new_month = (total_months.rem_euclid(12) + 1) as u32;
    let new_day = date.day().min(days_in_month(new_year, new_month));
    NaiveDate::from_ymd_opt(new_year, new_month, new_day).ok_or_else(|| {
        LedgerError::Validation(format!(
            "Failed to advance date '{}' by {} month(s)",
            date, months
        ))
    })
}

fn advance_schedule_date(current: NaiveDate, frequency: &str) -> LedgerResult<NaiveDate> {
    match frequency.trim().to_uppercase().as_str() {
        "WEEKLY" => Ok(current + Duration::days(7)),
        "BIWEEKLY" => Ok(current + Duration::days(14)),
        "MONTHLY" => add_months_clamped(current, 1),
        "QUARTERLY" => add_months_clamped(current, 3),
        "YEARLY" => add_months_clamped(current, 12),
        other => Err(LedgerError::Validation(format!(
            "Unsupported recurring billing frequency '{}'",
            other
        ))),
    }
}

fn parse_schedule_lines(lines_json: &str) -> LedgerResult<(Vec<NewInvoiceLineInput>, i64)> {
    let parsed: Vec<FlexibleInvoiceLine> = serde_json::from_str(lines_json).map_err(|e| {
        LedgerError::Validation(format!("Invalid recurring schedule lines_json: {}", e))
    })?;
    if parsed.is_empty() {
        return Err(LedgerError::Validation(
            "Recurring billing schedule must include at least one line item".to_string(),
        ));
    }
    let mut lines = Vec::with_capacity(parsed.len());
    let mut total_cents = 0i64;
    for raw in parsed {
        let amt = if raw.amount_cents != 0 {
            raw.amount_cents
        } else {
            (raw.quantity_hundredths * raw.unit_price_cents) / 100
        };
        if amt <= 0 {
            return Err(LedgerError::Validation(
                "Recurring billing line amount must be greater than $0.00".to_string(),
            ));
        }
        total_cents += amt;
        lines.push(NewInvoiceLineInput {
            item_id: raw.item_id,
            item_name: raw.item_name,
            description: raw.description,
            quantity_hundredths: raw.quantity_hundredths,
            unit_price_cents: raw.unit_price_cents,
            amount_cents: amt,
            income_account_id: raw.income_account_id,
            class_name: raw.class_name,
            is_taxable: raw.is_taxable,
        });
    }
    Ok((lines, total_cents))
}

fn map_brand_template_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<InvoiceBrandTemplate> {
    Ok(InvoiceBrandTemplate {
        form_type: r.get(0)?,
        logo_data_url: r.get(1)?,
        primary_color: r.get(2)?,
        accent_color: r.get(3)?,
        font_family: r.get(4)?,
        show_logo: r.get::<_, i64>(5)? != 0,
        show_item_col: r.get::<_, i64>(6)? != 0,
        show_qty_col: r.get::<_, i64>(7)? != 0,
        show_rate_col: r.get::<_, i64>(8)? != 0,
        show_tax_col: r.get::<_, i64>(9)? != 0,
        show_memo: r.get::<_, i64>(10)? != 0,
        show_qr_payment: r.get::<_, i64>(11)? != 0,
        header_title: r.get(12)?,
        footer_note: r.get(13)?,
        payment_instructions: r.get(14)?,
        updated_at: r.get(15)?,
    })
}

fn map_recurring_schedule_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RecurringBillingSchedule> {
    Ok(RecurringBillingSchedule {
        id: r.get(0)?,
        customer_id: r.get(1)?,
        customer_name: r.get(2)?,
        template_name: r.get(3)?,
        frequency: r.get(4)?,
        next_run_date: r.get(5)?,
        days_until_due: r.get(6)?,
        auto_send_email: r.get::<_, i64>(7)? != 0,
        active: r.get::<_, i64>(8)? != 0,
        lines_json: r.get(9)?,
        memo: r.get(10)?,
        last_run_at: r.get(11)?,
        total_runs: r.get(12)?,
        created_at: r.get(13)?,
    })
}

impl LedgerStorage {
    fn ensure_invoicing_automation_schema(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(INVOICING_AUTOMATION_DDL)
            .map_err(db_err)
    }

    fn record_automation_history(
        &self,
        job_type: &str,
        dry_run: bool,
        items_processed: i64,
        items_emailed: i64,
        summary: &str,
        details: &[AutomationBatchItemPreview],
    ) -> LedgerResult<String> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let details_json = serde_json::to_string(details).unwrap_or_else(|_| "[]".to_string());
        self.sqlite
            .execute(
                "INSERT INTO automation_run_history (
                    id, job_type, dry_run, items_processed, items_emailed, summary, details_json, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    job_type,
                    if dry_run { 1i64 } else { 0i64 },
                    items_processed,
                    items_emailed,
                    summary,
                    details_json,
                    now
                ],
            )
            .map_err(db_err)?;
        Ok(id)
    }

    // =========================================================================
    // 1. Visual Invoice / Estimate / Statement Template Designer
    // =========================================================================

    pub fn get_invoice_brand_template(
        &self,
        form_type: &str,
    ) -> LedgerResult<InvoiceBrandTemplate> {
        self.ensure_invoicing_automation_schema()?;
        let normalized = form_type.trim().to_uppercase();
        if normalized.is_empty() {
            return Err(LedgerError::Validation(
                "form_type cannot be empty".to_string(),
            ));
        }
        let row = self
            .sqlite
            .query_row(
                "SELECT form_type, logo_data_url, primary_color, accent_color, font_family,
                        show_logo, show_item_col, show_qty_col, show_rate_col, show_tax_col,
                        show_memo, show_qr_payment, header_title, footer_note,
                        payment_instructions, updated_at
                 FROM invoice_brand_templates
                 WHERE form_type = ?1",
                params![normalized],
                map_brand_template_row,
            )
            .optional()
            .map_err(db_err)?;
        Ok(row.unwrap_or_else(|| default_brand_template(&normalized)))
    }

    pub fn list_invoice_brand_templates(&self) -> LedgerResult<Vec<InvoiceBrandTemplate>> {
        self.ensure_invoicing_automation_schema()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT form_type, logo_data_url, primary_color, accent_color, font_family,
                        show_logo, show_item_col, show_qty_col, show_rate_col, show_tax_col,
                        show_memo, show_qr_payment, header_title, footer_note,
                        payment_instructions, updated_at
                 FROM invoice_brand_templates
                 ORDER BY form_type ASC",
            )
            .map_err(db_err)?;

        let saved: Vec<InvoiceBrandTemplate> = stmt
            .query_map([], map_brand_template_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut out = Vec::with_capacity(saved.len().max(DEFAULT_FORM_TYPES.len()));
        for ft in DEFAULT_FORM_TYPES {
            if let Some(existing) = saved.iter().find(|t| t.form_type == *ft) {
                out.push(existing.clone());
            } else {
                out.push(default_brand_template(ft));
            }
        }
        for t in saved {
            if !DEFAULT_FORM_TYPES.contains(&t.form_type.as_str()) {
                out.push(t);
            }
        }
        Ok(out)
    }

    pub fn save_invoice_brand_template(
        &mut self,
        input: InvoiceBrandTemplate,
    ) -> LedgerResult<InvoiceBrandTemplate> {
        self.ensure_invoicing_automation_schema()?;
        let form_type = input.form_type.trim().to_uppercase();
        if form_type.is_empty() {
            return Err(LedgerError::Validation(
                "form_type cannot be empty".to_string(),
            ));
        }
        let logo_data_url = validate_logo_data_url(&input.logo_data_url)?;
        let primary_color = if input.primary_color.trim().is_empty() {
            "#0f172a".to_string()
        } else {
            input.primary_color.trim().to_string()
        };
        if !is_valid_hex_color(&primary_color) {
            return Err(LedgerError::Validation(format!(
                "Invalid primary_color '{}'. Expected #RGB or #RRGGBB hex color",
                primary_color
            )));
        }
        let accent_color = if input.accent_color.trim().is_empty() {
            "#10b981".to_string()
        } else {
            input.accent_color.trim().to_string()
        };
        if !is_valid_hex_color(&accent_color) {
            return Err(LedgerError::Validation(format!(
                "Invalid accent_color '{}'. Expected #RGB or #RRGGBB hex color",
                accent_color
            )));
        }
        let font_family = if input.font_family.trim().is_empty() {
            "sans".to_string()
        } else {
            let norm = input.font_family.trim().to_lowercase();
            match norm.as_str() {
                "sans" | "serif" | "mono" => norm,
                other => {
                    return Err(LedgerError::Validation(format!(
                        "Unsupported font_family '{}'. Expected sans, serif, or mono",
                        other
                    )));
                }
            }
        };
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO invoice_brand_templates (
                    form_type, logo_data_url, primary_color, accent_color, font_family,
                    show_logo, show_item_col, show_qty_col, show_rate_col, show_tax_col,
                    show_memo, show_qr_payment, header_title, footer_note,
                    payment_instructions, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
                 ON CONFLICT(form_type) DO UPDATE SET
                    logo_data_url = excluded.logo_data_url,
                    primary_color = excluded.primary_color,
                    accent_color = excluded.accent_color,
                    font_family = excluded.font_family,
                    show_logo = excluded.show_logo,
                    show_item_col = excluded.show_item_col,
                    show_qty_col = excluded.show_qty_col,
                    show_rate_col = excluded.show_rate_col,
                    show_tax_col = excluded.show_tax_col,
                    show_memo = excluded.show_memo,
                    show_qr_payment = excluded.show_qr_payment,
                    header_title = excluded.header_title,
                    footer_note = excluded.footer_note,
                    payment_instructions = excluded.payment_instructions,
                    updated_at = excluded.updated_at",
                params![
                    form_type,
                    logo_data_url,
                    primary_color,
                    accent_color,
                    font_family,
                    if input.show_logo { 1i64 } else { 0i64 },
                    if input.show_item_col { 1i64 } else { 0i64 },
                    if input.show_qty_col { 1i64 } else { 0i64 },
                    if input.show_rate_col { 1i64 } else { 0i64 },
                    if input.show_tax_col { 1i64 } else { 0i64 },
                    if input.show_memo { 1i64 } else { 0i64 },
                    if input.show_qr_payment { 1i64 } else { 0i64 },
                    input.header_title.trim(),
                    input.footer_note.trim(),
                    input.payment_instructions.trim(),
                    now
                ],
            )
            .map_err(db_err)?;

        self.get_invoice_brand_template(&form_type)
    }

    // =========================================================================
    // 2. Pay-Now Links Settings & URL Builder
    // =========================================================================

    pub fn get_payment_link_settings(&self) -> LedgerResult<PaymentLinkSettings> {
        self.ensure_invoicing_automation_schema()?;
        let row = self
            .sqlite
            .query_row(
                "SELECT id, provider, stripe_payment_link_base, paypal_me_handle,
                        ach_bank_name, ach_routing_masked, ach_account_masked,
                        ach_instructions, custom_pay_url_template, enabled, updated_at
                 FROM payment_link_settings
                 WHERE id = 'default'",
                [],
                |r| {
                    Ok(PaymentLinkSettings {
                        id: r.get(0)?,
                        provider: r.get(1)?,
                        stripe_payment_link_base: r.get(2)?,
                        paypal_me_handle: r.get(3)?,
                        ach_bank_name: r.get(4)?,
                        ach_routing_masked: r.get(5)?,
                        ach_account_masked: r.get(6)?,
                        ach_instructions: r.get(7)?,
                        custom_pay_url_template: r.get(8)?,
                        enabled: r.get::<_, i64>(9)? != 0,
                        updated_at: r.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;
        Ok(row.unwrap_or_else(default_payment_link_settings))
    }

    pub fn save_payment_link_settings(
        &mut self,
        input: PaymentLinkSettings,
    ) -> LedgerResult<PaymentLinkSettings> {
        self.ensure_invoicing_automation_schema()?;
        let provider = input.provider.trim().to_uppercase();
        if !ALLOWED_PROVIDERS.contains(&provider.as_str()) {
            return Err(LedgerError::Validation(format!(
                "Unsupported payment link provider '{}'. Expected one of: {}",
                input.provider,
                ALLOWED_PROVIDERS.join(", ")
            )));
        }

        let stripe_base = if input.stripe_payment_link_base.trim().is_empty() {
            String::new()
        } else {
            validate_http_url(&input.stripe_payment_link_base, true)?
        };
        let paypal_handle = if input.paypal_me_handle.trim().is_empty() {
            String::new()
        } else {
            sanitize_paypal_handle(&input.paypal_me_handle)?
        };
        let custom_template = if input.custom_pay_url_template.trim().is_empty() {
            String::new()
        } else {
            validate_http_url(&input.custom_pay_url_template, false)?
        };
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO payment_link_settings (
                    id, provider, stripe_payment_link_base, paypal_me_handle,
                    ach_bank_name, ach_routing_masked, ach_account_masked,
                    ach_instructions, custom_pay_url_template, enabled, updated_at
                 ) VALUES ('default', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    provider = excluded.provider,
                    stripe_payment_link_base = excluded.stripe_payment_link_base,
                    paypal_me_handle = excluded.paypal_me_handle,
                    ach_bank_name = excluded.ach_bank_name,
                    ach_routing_masked = excluded.ach_routing_masked,
                    ach_account_masked = excluded.ach_account_masked,
                    ach_instructions = excluded.ach_instructions,
                    custom_pay_url_template = excluded.custom_pay_url_template,
                    enabled = excluded.enabled,
                    updated_at = excluded.updated_at",
                params![
                    provider,
                    stripe_base,
                    paypal_handle,
                    input.ach_bank_name.trim(),
                    input.ach_routing_masked.trim(),
                    input.ach_account_masked.trim(),
                    input.ach_instructions.trim(),
                    custom_template,
                    if input.enabled { 1i64 } else { 0i64 },
                    now
                ],
            )
            .map_err(db_err)?;

        self.get_payment_link_settings()
    }

    pub fn build_invoice_pay_link(
        &self,
        invoice_number: &str,
        amount_cents: i64,
        customer_name: &str,
        customer_email: Option<&str>,
    ) -> LedgerResult<ResolvedInvoicePayLink> {
        if amount_cents < 0 {
            return Err(LedgerError::Validation(
                "Invoice amount_cents cannot be negative".to_string(),
            ));
        }
        let settings = self.get_payment_link_settings()?;
        let provider = settings.provider.trim().to_uppercase();
        if !settings.enabled {
            return Ok(ResolvedInvoicePayLink {
                invoice_number: invoice_number.to_string(),
                amount_cents,
                pay_url: None,
                provider,
                ach_summary: None,
            });
        }

        let dollars = (amount_cents as f64) / 100.0;
        let encoded_inv = url_encode_component(invoice_number.trim());
        let encoded_customer = url_encode_component(customer_name.trim());
        let amount_str = format!("{:.2}", dollars);

        let (pay_url, ach_summary) = match provider.as_str() {
            "PAYPAL" => {
                let handle = sanitize_paypal_handle(&settings.paypal_me_handle)?;
                (
                    Some(format!("https://paypal.me/{}/{}", handle, amount_str)),
                    None,
                )
            }
            "STRIPE" => {
                let base = validate_http_url(&settings.stripe_payment_link_base, true)?;
                let sep = if base.contains('?') { '&' } else { '?' };
                let mut url = format!("{}{}client_reference_id={}", base, sep, encoded_inv);
                if let Some(email) = customer_email.map(str::trim).filter(|e| !e.is_empty()) {
                    url.push_str("&prefilled_email=");
                    url.push_str(&url_encode_component(email));
                }
                (Some(url), None)
            }
            "CUSTOM" => {
                let tpl = validate_http_url(&settings.custom_pay_url_template, false)?;
                let resolved = tpl
                    .replace("{invoice}", &encoded_inv)
                    .replace("{amount}", &amount_str)
                    .replace("{customer}", &encoded_customer);
                let validated = validate_http_url(&resolved, false)?;
                (Some(validated), None)
            }
            "ACH" => {
                let summary = build_ach_summary(&settings);
                let optional_url = if settings.custom_pay_url_template.trim().is_empty() {
                    None
                } else {
                    let tpl = validate_http_url(&settings.custom_pay_url_template, false)?;
                    let resolved = tpl
                        .replace("{invoice}", &encoded_inv)
                        .replace("{amount}", &amount_str)
                        .replace("{customer}", &encoded_customer);
                    Some(validate_http_url(&resolved, false)?)
                };
                (optional_url, summary)
            }
            other => {
                return Err(LedgerError::Validation(format!(
                    "Unsupported payment link provider '{}'",
                    other
                )));
            }
        };

        Ok(ResolvedInvoicePayLink {
            invoice_number: invoice_number.to_string(),
            amount_cents,
            pay_url,
            provider,
            ach_summary,
        })
    }

    // =========================================================================
    // 3. Automated Recurring Billing & Overdue Reminder Runner
    // =========================================================================

    pub fn list_recurring_billing_schedules(
        &self,
    ) -> LedgerResult<Vec<RecurringBillingSchedule>> {
        self.ensure_invoicing_automation_schema()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, customer_id, customer_name, template_name, frequency,
                        next_run_date, days_until_due, auto_send_email, active,
                        lines_json, memo, last_run_at, total_runs, created_at
                 FROM recurring_billing_schedules
                 ORDER BY active DESC, next_run_date ASC, template_name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], map_recurring_schedule_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn upsert_recurring_billing_schedule(
        &mut self,
        input: UpsertRecurringBillingScheduleInput,
    ) -> LedgerResult<RecurringBillingSchedule> {
        self.ensure_invoicing_automation_schema()?;
        let template_name = input.template_name.trim().to_string();
        if template_name.is_empty() {
            return Err(LedgerError::Validation(
                "Recurring schedule template_name cannot be empty".to_string(),
            ));
        }
        let customer_id = input.customer_id.trim().to_string();
        if customer_id.is_empty() {
            return Err(LedgerError::Validation(
                "Recurring schedule customer_id cannot be empty".to_string(),
            ));
        }
        let db_customer_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM customers WHERE id = ?1",
                params![customer_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Customer '{}' not found", customer_id)))?;

        let customer_name = if input.customer_name.trim().is_empty() {
            db_customer_name
        } else {
            input.customer_name.trim().to_string()
        };
        let frequency = normalize_frequency(&input.frequency)?;
        validate_iso_date(input.next_run_date.trim())?;
        if input.days_until_due < 0 {
            return Err(LedgerError::Validation(
                "days_until_due cannot be negative".to_string(),
            ));
        }
        // Validate lines_json eagerly so invalid schedules fail before save.
        parse_schedule_lines(&input.lines_json)?;

        let id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO recurring_billing_schedules (
                    id, customer_id, customer_name, template_name, frequency,
                    next_run_date, days_until_due, auto_send_email, active,
                    lines_json, memo, last_run_at, total_runs, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, 0, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                    customer_id = excluded.customer_id,
                    customer_name = excluded.customer_name,
                    template_name = excluded.template_name,
                    frequency = excluded.frequency,
                    next_run_date = excluded.next_run_date,
                    days_until_due = excluded.days_until_due,
                    auto_send_email = excluded.auto_send_email,
                    active = excluded.active,
                    lines_json = excluded.lines_json,
                    memo = excluded.memo",
                params![
                    id,
                    customer_id,
                    customer_name,
                    template_name,
                    frequency,
                    input.next_run_date.trim(),
                    input.days_until_due,
                    if input.auto_send_email { 1i64 } else { 0i64 },
                    if input.active { 1i64 } else { 0i64 },
                    input.lines_json.trim(),
                    input.memo.trim(),
                    now
                ],
            )
            .map_err(db_err)?;

        self.sqlite
            .query_row(
                "SELECT id, customer_id, customer_name, template_name, frequency,
                        next_run_date, days_until_due, auto_send_email, active,
                        lines_json, memo, last_run_at, total_runs, created_at
                 FROM recurring_billing_schedules
                 WHERE id = ?1",
                params![id],
                map_recurring_schedule_row,
            )
            .map_err(db_err)
    }

    pub fn delete_recurring_billing_schedule(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_invoicing_automation_schema()?;
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM recurring_billing_schedules WHERE id = ?1",
                params![id.trim()],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "Recurring billing schedule '{}' not found",
                id
            )));
        }
        Ok(())
    }

    pub fn get_automation_runner_settings(&self) -> LedgerResult<AutomationRunnerSettings> {
        self.ensure_invoicing_automation_schema()?;
        let row = self
            .sqlite
            .query_row(
                "SELECT id, recurring_enabled, reminders_enabled, reminder_buckets_csv,
                        auto_send_smtp, last_recurring_run_at, last_reminder_run_at, updated_at
                 FROM automation_runner_settings
                 WHERE id = 'default'",
                [],
                |r| {
                    Ok(AutomationRunnerSettings {
                        id: r.get(0)?,
                        recurring_enabled: r.get::<_, i64>(1)? != 0,
                        reminders_enabled: r.get::<_, i64>(2)? != 0,
                        reminder_buckets_csv: r.get(3)?,
                        auto_send_smtp: r.get::<_, i64>(4)? != 0,
                        last_recurring_run_at: r.get(5)?,
                        last_reminder_run_at: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;
        Ok(row.unwrap_or_else(default_automation_runner_settings))
    }

    pub fn save_automation_runner_settings(
        &mut self,
        input: AutomationRunnerSettings,
    ) -> LedgerResult<AutomationRunnerSettings> {
        self.ensure_invoicing_automation_schema()?;
        let parsed_buckets = parse_reminder_buckets_csv(&input.reminder_buckets_csv);
        if input.reminders_enabled && parsed_buckets.is_empty() {
            return Err(LedgerError::Validation(
                "reminder_buckets_csv must contain at least one positive day threshold (e.g. '30,60,90')"
                    .to_string(),
            ));
        }
        let normalized_csv = parsed_buckets
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO automation_runner_settings (
                    id, recurring_enabled, reminders_enabled, reminder_buckets_csv,
                    auto_send_smtp, last_recurring_run_at, last_reminder_run_at, updated_at
                 ) VALUES ('default', ?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                    recurring_enabled = excluded.recurring_enabled,
                    reminders_enabled = excluded.reminders_enabled,
                    reminder_buckets_csv = excluded.reminder_buckets_csv,
                    auto_send_smtp = excluded.auto_send_smtp,
                    updated_at = excluded.updated_at",
                params![
                    if input.recurring_enabled { 1i64 } else { 0i64 },
                    if input.reminders_enabled { 1i64 } else { 0i64 },
                    normalized_csv,
                    if input.auto_send_smtp { 1i64 } else { 0i64 },
                    input.last_recurring_run_at,
                    input.last_reminder_run_at,
                    now
                ],
            )
            .map_err(db_err)?;

        self.get_automation_runner_settings()
    }

    pub fn run_recurring_billing_batch(
        &mut self,
        as_of_date: &str,
        dry_run: bool,
    ) -> LedgerResult<AutomationBatchRunResult> {
        self.ensure_invoicing_automation_schema()?;
        let as_of = validate_iso_date(as_of_date)?;
        let runner_settings = self.get_automation_runner_settings()?;

        if !runner_settings.recurring_enabled {
            let summary = "Recurring billing runner is disabled.".to_string();
            return Ok(AutomationBatchRunResult {
                job_type: "RECURRING_BILLING".to_string(),
                dry_run,
                as_of_date: as_of_date.to_string(),
                items_processed: 0,
                items_emailed: 0,
                summary,
                history_id: None,
                items: Vec::new(),
            });
        }

        let due_schedules: Vec<(RecurringBillingSchedule, String)> = {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT s.id, s.customer_id, s.customer_name, s.template_name, s.frequency,
                            s.next_run_date, s.days_until_due, s.auto_send_email, s.active,
                            s.lines_json, s.memo, s.last_run_at, s.total_runs, s.created_at,
                            COALESCE(c.email, '')
                     FROM recurring_billing_schedules s
                     LEFT JOIN customers c ON c.id = s.customer_id
                     WHERE s.active = 1
                       AND s.next_run_date <= ?1
                     ORDER BY s.next_run_date ASC, s.template_name ASC",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![as_of_date], |r| {
                    Ok((map_recurring_schedule_row(r)?, r.get::<_, String>(14)?))
                })
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?;
            rows
        };

        let mut items = Vec::with_capacity(due_schedules.len());
        let mut items_processed = 0i64;
        let mut items_emailed = 0i64;
        let now = Utc::now().to_rfc3339();
        let delivery_method = if runner_settings.auto_send_smtp {
            "SMTP_AUTO"
        } else {
            "AUTO_QUEUE"
        };

        for (schedule, customer_email) in due_schedules {
            let (lines, total_cents) = parse_schedule_lines(&schedule.lines_json)?;
            let scheduled_date = validate_iso_date(&schedule.next_run_date)?;
            let next_run = advance_schedule_date(scheduled_date, &schedule.frequency)?
                .format("%Y-%m-%d")
                .to_string();
            let due_date = (as_of + Duration::days(schedule.days_until_due.max(0)))
                .format("%Y-%m-%d")
                .to_string();
            let email_trimmed = customer_email.trim().to_string();
            let would_email = schedule.auto_send_email && !email_trimmed.is_empty();

            if dry_run {
                let preview_pay_url = self
                    .build_invoice_pay_link(
                        "PREVIEW",
                        total_cents,
                        &schedule.customer_name,
                        if email_trimmed.is_empty() {
                            None
                        } else {
                            Some(email_trimmed.as_str())
                        },
                    )
                    .ok()
                    .and_then(|l| l.pay_url);

                items_processed += 1;
                if would_email {
                    items_emailed += 1;
                }
                items.push(AutomationBatchItemPreview {
                    entity_id: schedule.id,
                    label: schedule.template_name,
                    customer_name: schedule.customer_name,
                    customer_email: email_trimmed,
                    amount_cents: total_cents,
                    due_date,
                    bucket_days: None,
                    pay_url: preview_pay_url,
                    would_email,
                    created_doc_number: None,
                    next_run_date: Some(next_run.clone()),
                    status: "PREVIEW".to_string(),
                    note: format!("Would generate invoice and advance next run to {}", next_run),
                });
            } else {
                let memo = if schedule.memo.trim().is_empty() {
                    format!("Recurring billing: {}", schedule.template_name)
                } else {
                    schedule.memo.trim().to_string()
                };
                let inv = self.create_invoice(NewInvoiceInput {
                    invoice_number: None,
                    customer_id: schedule.customer_id.clone(),
                    invoice_date: as_of_date.to_string(),
                    due_date: due_date.clone(),
                    terms: format!("Net {}", schedule.days_until_due.max(0)),
                    ar_account_id: None,
                    memo,
                    customer_message: format!("Generated from schedule '{}'.", schedule.template_name),
                    tax_rate_bps: 0,
                    post_immediately: true,
                    lines,
                })?;

                let pay_url = self
                    .build_invoice_pay_link(
                        &inv.invoice_number,
                        inv.total_cents,
                        &inv.customer_name,
                        if email_trimmed.is_empty() {
                            None
                        } else {
                            Some(email_trimmed.as_str())
                        },
                    )
                    .ok()
                    .and_then(|l| l.pay_url);

                if would_email {
                    self.record_email_dispatch(RecordEmailDispatchInput {
                        doc_type: "INVOICE".to_string(),
                        doc_number: inv.invoice_number.clone(),
                        recipient_email: email_trimmed.clone(),
                        subject: format!(
                            "Invoice {} — {}",
                            inv.invoice_number, schedule.template_name
                        ),
                        delivery_method: delivery_method.to_string(),
                    })?;
                    items_emailed += 1;
                }

                self.sqlite
                    .execute(
                        "UPDATE recurring_billing_schedules
                         SET next_run_date = ?1, last_run_at = ?2, total_runs = total_runs + 1
                         WHERE id = ?3",
                        params![next_run, now, schedule.id],
                    )
                    .map_err(db_err)?;

                items_processed += 1;
                items.push(AutomationBatchItemPreview {
                    entity_id: schedule.id,
                    label: schedule.template_name,
                    customer_name: inv.customer_name,
                    customer_email: email_trimmed,
                    amount_cents: inv.total_cents,
                    due_date: inv.due_date,
                    bucket_days: None,
                    pay_url,
                    would_email,
                    created_doc_number: Some(inv.invoice_number.clone()),
                    next_run_date: Some(next_run.clone()),
                    status: "CREATED".to_string(),
                    note: format!("Created {} and advanced next run to {}", inv.invoice_number, next_run),
                });
            }
        }

        if !dry_run {
            self.sqlite
                .execute(
                    "INSERT INTO automation_runner_settings (
                        id, recurring_enabled, reminders_enabled, reminder_buckets_csv,
                        auto_send_smtp, last_recurring_run_at, last_reminder_run_at, updated_at
                     ) VALUES ('default', 1, 1, '30,60,90', 0, ?1, NULL, ?1)
                     ON CONFLICT(id) DO UPDATE SET
                        last_recurring_run_at = excluded.last_recurring_run_at,
                        updated_at = excluded.updated_at",
                    params![now],
                )
                .map_err(db_err)?;
        }

        let summary = if dry_run {
            format!(
                "Dry run: {} recurring invoice(s) due as of {} ({} would email).",
                items_processed, as_of_date, items_emailed
            )
        } else {
            format!(
                "Created {} recurring invoice(s) as of {} ({} email(s) queued).",
                items_processed, as_of_date, items_emailed
            )
        };
        let history_id = self.record_automation_history(
            "RECURRING_BILLING",
            dry_run,
            items_processed,
            items_emailed,
            &summary,
            &items,
        )?;

        Ok(AutomationBatchRunResult {
            job_type: "RECURRING_BILLING".to_string(),
            dry_run,
            as_of_date: as_of_date.to_string(),
            items_processed,
            items_emailed,
            summary,
            history_id: Some(history_id),
            items,
        })
    }

    pub fn run_overdue_reminders_batch(
        &mut self,
        as_of_date: &str,
        dry_run: bool,
    ) -> LedgerResult<AutomationBatchRunResult> {
        self.ensure_invoicing_automation_schema()?;
        validate_iso_date(as_of_date)?;
        let runner_settings = self.get_automation_runner_settings()?;

        if !runner_settings.reminders_enabled {
            return Ok(AutomationBatchRunResult {
                job_type: "OVERDUE_REMINDERS".to_string(),
                dry_run,
                as_of_date: as_of_date.to_string(),
                items_processed: 0,
                items_emailed: 0,
                summary: "Overdue reminder runner is disabled.".to_string(),
                history_id: None,
                items: Vec::new(),
            });
        }

        let buckets = parse_reminder_buckets_csv(&runner_settings.reminder_buckets_csv);
        let reminders = self.list_overdue_invoice_reminders(as_of_date)?;
        let delivery_method = if runner_settings.auto_send_smtp {
            "SMTP_AUTO"
        } else {
            "AUTO_QUEUE"
        };
        let now = Utc::now().to_rfc3339();

        let mut items = Vec::new();
        let mut items_processed = 0i64;
        let mut items_emailed = 0i64;

        for reminder in reminders {
            let matched_bucket = buckets
                .iter()
                .copied()
                .filter(|b| reminder.days_overdue >= *b)
                .max();
            let Some(bucket_days) = matched_bucket else {
                continue;
            };

            let email_trimmed = reminder.customer_email.trim().to_string();
            let pay_url = self
                .build_invoice_pay_link(
                    &reminder.invoice_number,
                    reminder.balance_due_cents,
                    &reminder.customer_name,
                    if email_trimmed.is_empty() {
                        None
                    } else {
                        Some(email_trimmed.as_str())
                    },
                )
                .ok()
                .and_then(|l| l.pay_url);

            let would_email = !email_trimmed.is_empty();
            items_processed += 1;

            if dry_run {
                if would_email {
                    items_emailed += 1;
                }
                let mut note = format!(
                    "{}-day bucket ({} days overdue)",
                    bucket_days, reminder.days_overdue
                );
                if let Some(ref url) = pay_url {
                    note.push_str(&format!(" · pay link: {}", url));
                } else if !would_email {
                    note.push_str(" · missing customer email");
                }
                items.push(AutomationBatchItemPreview {
                    entity_id: reminder.invoice_id,
                    label: reminder.invoice_number,
                    customer_name: reminder.customer_name,
                    customer_email: email_trimmed,
                    amount_cents: reminder.balance_due_cents,
                    due_date: reminder.due_date,
                    bucket_days: Some(bucket_days),
                    pay_url,
                    would_email,
                    created_doc_number: None,
                    next_run_date: None,
                    status: "PREVIEW".to_string(),
                    note,
                });
            } else if would_email {
                let subject = format!("[{}d Overdue] {}", bucket_days, reminder.suggested_subject);
                self.record_email_dispatch(RecordEmailDispatchInput {
                    doc_type: "REMINDER".to_string(),
                    doc_number: reminder.invoice_number.clone(),
                    recipient_email: email_trimmed.clone(),
                    subject: subject.clone(),
                    delivery_method: delivery_method.to_string(),
                })?;
                items_emailed += 1;
                items.push(AutomationBatchItemPreview {
                    entity_id: reminder.invoice_id,
                    label: reminder.invoice_number,
                    customer_name: reminder.customer_name,
                    customer_email: email_trimmed,
                    amount_cents: reminder.balance_due_cents,
                    due_date: reminder.due_date,
                    bucket_days: Some(bucket_days),
                    pay_url,
                    would_email: true,
                    created_doc_number: None,
                    next_run_date: None,
                    status: "REMINDED".to_string(),
                    note: subject,
                });
            } else {
                items.push(AutomationBatchItemPreview {
                    entity_id: reminder.invoice_id,
                    label: reminder.invoice_number,
                    customer_name: reminder.customer_name,
                    customer_email: String::new(),
                    amount_cents: reminder.balance_due_cents,
                    due_date: reminder.due_date,
                    bucket_days: Some(bucket_days),
                    pay_url,
                    would_email: false,
                    created_doc_number: None,
                    next_run_date: None,
                    status: "SKIPPED".to_string(),
                    note: "No customer email on file".to_string(),
                });
            }
        }

        if !dry_run {
            self.sqlite
                .execute(
                    "INSERT INTO automation_runner_settings (
                        id, recurring_enabled, reminders_enabled, reminder_buckets_csv,
                        auto_send_smtp, last_recurring_run_at, last_reminder_run_at, updated_at
                     ) VALUES ('default', 1, 1, '30,60,90', 0, NULL, ?1, ?1)
                     ON CONFLICT(id) DO UPDATE SET
                        last_reminder_run_at = excluded.last_reminder_run_at,
                        updated_at = excluded.updated_at",
                    params![now],
                )
                .map_err(db_err)?;
        }

        let summary = if dry_run {
            format!(
                "Dry run: {} overdue invoice(s) matched buckets [{}] as of {} ({} would email).",
                items_processed, runner_settings.reminder_buckets_csv, as_of_date, items_emailed
            )
        } else {
            format!(
                "Processed {} overdue reminder(s) as of {} ({} email(s) queued).",
                items_processed, as_of_date, items_emailed
            )
        };
        let history_id = self.record_automation_history(
            "OVERDUE_REMINDERS",
            dry_run,
            items_processed,
            items_emailed,
            &summary,
            &items,
        )?;

        Ok(AutomationBatchRunResult {
            job_type: "OVERDUE_REMINDERS".to_string(),
            dry_run,
            as_of_date: as_of_date.to_string(),
            items_processed,
            items_emailed,
            summary,
            history_id: Some(history_id),
            items,
        })
    }

    pub fn list_automation_run_history(
        &self,
        limit: usize,
    ) -> LedgerResult<Vec<AutomationRunHistoryEntry>> {
        self.ensure_invoicing_automation_schema()?;
        let capped = limit.clamp(1, 500) as i64;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, job_type, dry_run, items_processed, items_emailed,
                        summary, details_json, created_at
                 FROM automation_run_history
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![capped], |r| {
                Ok(AutomationRunHistoryEntry {
                    id: r.get(0)?,
                    job_type: r.get(1)?,
                    dry_run: r.get::<_, i64>(2)? != 0,
                    items_processed: r.get(3)?,
                    items_emailed: r.get(4)?,
                    summary: r.get(5)?,
                    details_json: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{ChartTemplate, NewCustomerInput};

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Acme Studio".to_string(),
                legal_name: "Acme Studio LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_brand_templates_crud_and_validation() {
        let mut storage = setup_storage();

        let defaults = storage.list_invoice_brand_templates().unwrap();
        assert_eq!(defaults.len(), 3);
        assert_eq!(defaults[0].form_type, "INVOICE");

        let saved = storage
            .save_invoice_brand_template(InvoiceBrandTemplate {
                form_type: "invoice".to_string(),
                logo_data_url: "data:image/png;base64,iVBORw0KGgo=".to_string(),
                primary_color: "#1e293b".to_string(),
                accent_color: "#059669".to_string(),
                font_family: "serif".to_string(),
                show_logo: true,
                show_item_col: true,
                show_qty_col: false,
                show_rate_col: true,
                show_tax_col: false,
                show_memo: true,
                show_qr_payment: true,
                header_title: "TAX INVOICE".to_string(),
                footer_note: "Net 30 — thank you!".to_string(),
                payment_instructions: "ACH preferred.".to_string(),
                updated_at: String::new(),
            })
            .unwrap();
        assert_eq!(saved.form_type, "INVOICE");
        assert_eq!(saved.font_family, "serif");
        assert!(!saved.show_qty_col);
        assert!(!saved.updated_at.is_empty());

        let loaded = storage.get_invoice_brand_template("INVOICE").unwrap();
        assert_eq!(loaded.header_title, "TAX INVOICE");

        // Unsafe logo scheme rejected
        let bad_logo = storage.save_invoice_brand_template(InvoiceBrandTemplate {
            logo_data_url: "javascript:alert(1)".to_string(),
            ..loaded
        });
        assert!(bad_logo.is_err());
    }

    #[test]
    fn test_pay_now_links_providers_and_scheme_rejection() {
        let mut storage = setup_storage();

        // Disabled by default
        let disabled = storage
            .build_invoice_pay_link("INV-1001", 125_00, "Northwind", Some("ap@northwind.test"))
            .unwrap();
        assert_eq!(disabled.pay_url, None);

        // STRIPE
        storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "STRIPE".to_string(),
                stripe_payment_link_base: "https://buy.stripe.com/test_abc123".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .unwrap();
        let stripe = storage
            .build_invoice_pay_link("INV-1001", 125_00, "Northwind", Some("ap@northwind.test"))
            .unwrap();
        assert_eq!(
            stripe.pay_url.as_deref(),
            Some("https://buy.stripe.com/test_abc123?client_reference_id=INV-1001&prefilled_email=ap%40northwind.test")
        );

        // Stripe rejects http://
        assert!(storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "STRIPE".to_string(),
                stripe_payment_link_base: "http://buy.stripe.com/insecure".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .is_err());

        // PAYPAL
        storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "PAYPAL".to_string(),
                paypal_me_handle: "@AcmeStudio".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .unwrap();
        let paypal = storage
            .build_invoice_pay_link("INV-1002", 49_95, "Contoso", None)
            .unwrap();
        assert_eq!(
            paypal.pay_url.as_deref(),
            Some("https://paypal.me/AcmeStudio/49.95")
        );

        // PayPal rejects javascript:/data:
        assert!(storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "PAYPAL".to_string(),
                paypal_me_handle: "javascript:alert(1)".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .is_err());
        assert!(storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "PAYPAL".to_string(),
                paypal_me_handle: "data:text/html,<script>".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .is_err());

        // CUSTOM
        storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "CUSTOM".to_string(),
                custom_pay_url_template:
                    "https://pay.acme.test/pay?inv={invoice}&amt={amount}&cust={customer}"
                        .to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .unwrap();
        let custom = storage
            .build_invoice_pay_link("INV 1003", 250_00, "Fabrikam Inc", None)
            .unwrap();
        assert_eq!(
            custom.pay_url.as_deref(),
            Some("https://pay.acme.test/pay?inv=INV%201003&amt=250.00&cust=Fabrikam%20Inc")
        );

        // Custom rejects javascript:
        assert!(storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "CUSTOM".to_string(),
                custom_pay_url_template: "javascript:void(0)".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .is_err());

        // ACH
        storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "ACH".to_string(),
                ach_bank_name: "First Republic".to_string(),
                ach_routing_masked: "****1234".to_string(),
                ach_account_masked: "****9876".to_string(),
                ach_instructions: "Reference invoice #".to_string(),
                custom_pay_url_template: "https://pay.acme.test/ach/{invoice}".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .unwrap();
        let ach = storage
            .build_invoice_pay_link("INV-1004", 500_00, "Woodgrove", None)
            .unwrap();
        assert_eq!(
            ach.pay_url.as_deref(),
            Some("https://pay.acme.test/ach/INV-1004")
        );
        let summary = ach.ach_summary.unwrap();
        assert!(summary.contains("First Republic"));
        assert!(summary.contains("****9876"));
    }

    #[test]
    fn test_recurring_billing_dry_run_live_and_date_advancement() {
        let mut storage = setup_storage();
        let customer = storage
            .create_customer(NewCustomerInput {
                name: "Retainer Co".to_string(),
                company_name: "Retainer Co".to_string(),
                parent_id: None,
                email: "billing@retainer.test".to_string(),
                phone: String::new(),
                billing_address: String::new(),
                terms: "Net 15".to_string(),
                credit_limit_cents: 0,
            })
            .unwrap();

        let monthly = storage
            .upsert_recurring_billing_schedule(UpsertRecurringBillingScheduleInput {
                id: None,
                customer_id: customer.id.clone(),
                customer_name: String::new(),
                template_name: "Monthly Retainer".to_string(),
                frequency: "MONTHLY".to_string(),
                next_run_date: "2026-01-31".to_string(),
                days_until_due: 15,
                auto_send_email: true,
                active: true,
                lines_json: r#"[{"item_name":"Consulting","description":"Retainer","quantity_hundredths":100,"unit_price_cents":150000,"amount_cents":150000,"is_taxable":false}]"#.to_string(),
                memo: "Jan retainer".to_string(),
            })
            .unwrap();
        assert_eq!(monthly.customer_name, "Retainer Co");

        // Dry run should NOT advance next_run_date or create outbox entries
        let dry = storage
            .run_recurring_billing_batch("2026-01-31", true)
            .unwrap();
        assert!(dry.dry_run);
        assert_eq!(dry.items_processed, 1);
        assert_eq!(dry.items_emailed, 1);
        assert_eq!(dry.items[0].next_run_date.as_deref(), Some("2026-02-28"));
        assert!(storage.list_email_outbox_logs(10).unwrap().is_empty());

        // Live run creates invoice, logs email outbox, advances Jan 31 -> Feb 28
        let live = storage
            .run_recurring_billing_batch("2026-01-31", false)
            .unwrap();
        assert!(!live.dry_run);
        assert_eq!(live.items_processed, 1);
        assert_eq!(live.items_emailed, 1);
        assert!(live.items[0].created_doc_number.is_some());

        let updated = storage.list_recurring_billing_schedules().unwrap();
        assert_eq!(updated[0].next_run_date, "2026-02-28");
        assert_eq!(updated[0].total_runs, 1);
        assert!(updated[0].last_run_at.is_some());
        assert_eq!(storage.list_email_outbox_logs(10).unwrap().len(), 1);

        // Date advancement helper check across frequencies
        let base = NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
        assert_eq!(
            advance_schedule_date(base, "WEEKLY").unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 22).unwrap()
        );
        assert_eq!(
            advance_schedule_date(base, "BIWEEKLY").unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 29).unwrap()
        );
        assert_eq!(
            advance_schedule_date(base, "QUARTERLY").unwrap(),
            NaiveDate::from_ymd_opt(2026, 4, 15).unwrap()
        );
        assert_eq!(
            advance_schedule_date(base, "YEARLY").unwrap(),
            NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()
        );

        storage
            .delete_recurring_billing_schedule(&monthly.id)
            .unwrap();
        assert!(storage.list_recurring_billing_schedules().unwrap().is_empty());
    }

    #[test]
    fn test_overdue_reminders_30_60_90_dry_run_live_and_history() {
        let mut storage = setup_storage();
        storage
            .save_payment_link_settings(PaymentLinkSettings {
                provider: "STRIPE".to_string(),
                stripe_payment_link_base: "https://buy.stripe.com/live_link".to_string(),
                enabled: true,
                ..default_payment_link_settings()
            })
            .unwrap();

        let customer = storage
            .create_customer(NewCustomerInput {
                name: "Slow Payer".to_string(),
                company_name: "Slow Payer LLC".to_string(),
                parent_id: None,
                email: "ap@slowpayer.test".to_string(),
                phone: String::new(),
                billing_address: String::new(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 0,
            })
            .unwrap();

        let line = |amt: i64| {
            vec![NewInvoiceLineInput {
                item_id: None,
                item_name: "Service".to_string(),
                description: "Work".to_string(),
                quantity_hundredths: 100,
                unit_price_cents: amt,
                amount_cents: amt,
                income_account_id: None,
                class_name: None,
                is_taxable: false,
            }]
        };

        // As of 2026-06-01:
        // Due 2026-05-20 => 12 days overdue (excluded from 30,60,90)
        // Due 2026-04-25 => 37 days overdue (bucket 30)
        // Due 2026-03-25 => 68 days overdue (bucket 60)
        // Due 2026-02-15 => 106 days overdue (bucket 90)
        for (inv_date, due_date, amt) in [
            ("2026-05-01", "2026-05-20", 10_000),
            ("2026-03-26", "2026-04-25", 20_000),
            ("2026-02-23", "2026-03-25", 30_000),
            ("2026-01-16", "2026-02-15", 40_000),
        ] {
            storage
                .create_invoice(NewInvoiceInput {
                    invoice_number: None,
                    customer_id: customer.id.clone(),
                    invoice_date: inv_date.to_string(),
                    due_date: due_date.to_string(),
                    terms: "Net 30".to_string(),
                    ar_account_id: None,
                    memo: String::new(),
                    customer_message: String::new(),
                    tax_rate_bps: 0,
                    post_immediately: true,
                    lines: line(amt),
                })
                .unwrap();
        }

        let dry = storage
            .run_overdue_reminders_batch("2026-06-01", true)
            .unwrap();
        assert_eq!(dry.items_processed, 3);
        assert_eq!(dry.items_emailed, 3);
        assert!(dry
            .items
            .iter()
            .all(|i| i.pay_url.as_deref().unwrap_or("").starts_with("https://buy.stripe.com/live_link")));
        let mut buckets: Vec<i64> = dry.items.iter().filter_map(|i| i.bucket_days).collect();
        buckets.sort_unstable();
        assert_eq!(buckets, vec![30, 60, 90]);
        assert!(storage.list_email_outbox_logs(10).unwrap().is_empty());

        let live = storage
            .run_overdue_reminders_batch("2026-06-01", false)
            .unwrap();
        assert_eq!(live.items_processed, 3);
        assert_eq!(live.items_emailed, 3);
        assert!(live.items.iter().all(|i| i.status == "REMINDED"));
        assert_eq!(storage.list_email_outbox_logs(10).unwrap().len(), 3);

        let history = storage.list_automation_run_history(10).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].job_type, "OVERDUE_REMINDERS");
        assert!(!history[0].dry_run);
        assert!(history[1].dry_run);
    }
}
