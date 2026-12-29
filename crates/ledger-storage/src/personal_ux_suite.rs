use crate::LedgerStorage;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{Duration, NaiveDate, Utc};
use ledger_core::{LedgerError, LedgerResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

// ===========================================================================
// 1. Unified Global Command Palette Search DTOs
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaletteSearchResult {
    pub entity_type: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub amount_cents: Option<i64>,
    pub target_tab: String,
}

// ===========================================================================
// 2. Receipt-to-Bank-Feed Auto-Matching DTOs
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptBankFeedMatch {
    pub attachment_id: String,
    pub attachment_file_name: String,
    pub attachment_entity_type: String,
    pub attachment_entity_id: String,
    pub attachment_created_at: String,
    pub extracted_date: Option<String>,
    pub extracted_amount_cents: Option<i64>,
    pub bank_feed_item_id: String,
    pub bank_posted_date: String,
    pub bank_payee_name: String,
    pub bank_memo: String,
    pub bank_amount_cents: i64,
    pub bank_status: String,
    pub matched_journal_entry_id: Option<String>,
    pub date_diff_days: Option<i64>,
    pub amount_diff_cents: Option<i64>,
    pub confidence: f64,
    pub match_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptMatchConfirmResult {
    pub match_id: String,
    pub attachment_id: String,
    pub bank_feed_item_id: String,
    pub journal_entry_id: Option<String>,
    pub linked_entity_type: String,
    pub linked_entity_id: String,
    pub confidence: f64,
    pub matched_at: String,
}

// ===========================================================================
// 3. Envelope / Zero-Based Budgeting DTOs
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertBudgetEnvelopeInput {
    pub id: Option<String>,
    pub name: String,
    pub category_account_id: Option<String>,
    pub monthly_target_cents: i64,
    pub rollover_enabled: bool,
    pub color: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetEnvelopeSummary {
    pub id: String,
    pub name: String,
    pub category_account_id: Option<String>,
    pub category_account_name: Option<String>,
    pub monthly_target_cents: i64,
    pub rollover_enabled: bool,
    pub color: String,
    pub sort_order: i64,
    pub rollover_cents: i64,
    pub assigned_cents: i64,
    pub spent_cents: i64,
    pub available_cents: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvelopeBudgetMonthReport {
    pub month_ym: String,
    pub inflow_cents: i64,
    pub total_assigned_cents: i64,
    pub total_spent_cents: i64,
    pub total_rollover_cents: i64,
    pub total_available_cents: i64,
    pub ready_to_assign_cents: i64,
    pub envelopes: Vec<BudgetEnvelopeSummary>,
}

// ===========================================================================
// 4. Recurring Subscription Detector & Price-Hike Alerts DTOs
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedSubscription {
    pub merchant_key: String,
    pub merchant_name: String,
    pub source_kind: String, // "JOURNAL" | "BANK_FEED" | "MIXED"
    pub cadence: String,     // "WEEKLY" | "MONTHLY" | "QUARTERLY" | "ANNUAL"
    pub avg_interval_days: f64,
    pub occurrence_count: usize,
    pub first_date: String,
    pub last_date: String,
    pub next_expected_date: String,
    pub previous_amount_cents: i64,
    pub latest_amount_cents: i64,
    pub monthly_equivalent_cents: i64,
    pub annual_cost_cents: i64,
    pub price_hike_detected: bool,
    pub price_hike_pct: f64,
    pub extra_annual_cost_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionAuditReport {
    pub lookback_days: i64,
    pub cutoff_date: String,
    pub total_subscriptions: usize,
    pub price_hike_count: usize,
    pub total_monthly_equivalent_cents: i64,
    pub total_annual_cost_cents: i64,
    pub total_extra_annual_cost_cents: i64,
    pub subscriptions: Vec<DetectedSubscription>,
}

// ===========================================================================
// 5. Retirement / FIRE Projection Simulator DTOs
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FireSimulationInput {
    pub current_age: u32,
    pub target_retirement_age: u32,
    pub current_portfolio_cents: i64,
    pub annual_contribution_cents: i64,
    pub annual_expenses_cents: i64,
    pub expected_annual_return_pct: f64,
    pub inflation_rate_pct: f64,
    pub safe_withdrawal_rate_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FireProjectionYear {
    pub year_index: u32,
    pub age: u32,
    pub starting_balance_cents: i64,
    pub contribution_cents: i64,
    pub investment_growth_cents: i64,
    pub ending_balance_cents: i64,
    pub fire_target_cents: i64,
    pub funded_pct: f64,
    pub reached_fire: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FireSimulationResult {
    pub fire_number_cents: i64,
    pub lean_fire_cents: i64,
    pub fat_fire_cents: i64,
    pub coast_fire_cents: i64,
    pub real_annual_return_pct: f64,
    pub projected_fire_age: Option<u32>,
    pub years_to_fire: Option<u32>,
    pub safe_monthly_withdrawal_at_target_cents: i64,
    pub projections: Vec<FireProjectionYear>,
}

// ===========================================================================
// Helpers
// ===========================================================================

fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn match_rank(query_lc: &str, title: &str, subtitle: &str) -> u8 {
    let title_lc = title.to_lowercase();
    let sub_lc = subtitle.to_lowercase();
    if title_lc == query_lc {
        0
    } else if title_lc.starts_with(query_lc) {
        1
    } else if title_lc.contains(query_lc) {
        2
    } else if sub_lc.contains(query_lc) {
        3
    } else {
        4
    }
}

fn validate_month_ym(month_ym: &str) -> LedgerResult<(i32, u32)> {
    let trimmed = month_ym.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[4] != b'-' {
        return Err(LedgerError::Validation(format!(
            "Invalid month '{}': expected YYYY-MM format",
            month_ym
        )));
    }
    let year: i32 = trimmed[0..4].parse().map_err(|_| {
        LedgerError::Validation(format!("Invalid year in month '{}'", month_ym))
    })?;
    let month: u32 = trimmed[5..7].parse().map_err(|_| {
        LedgerError::Validation(format!("Invalid month number in '{}'", month_ym))
    })?;
    if !(1..=12).contains(&month) || !(1900..=2200).contains(&year) {
        return Err(LedgerError::Validation(format!(
            "Month '{}' is out of valid range",
            month_ym
        )));
    }
    Ok((year, month))
}

fn month_date_bounds(year: i32, month: u32) -> (String, String) {
    let start = NaiveDate::from_ymd_opt(year, month, 1).expect("valid start date");
    let next_start = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("valid next month");
    let end = next_start.pred_opt().expect("valid end date");
    (
        start.format("%Y-%m-%d").to_string(),
        end.format("%Y-%m-%d").to_string(),
    )
}

fn parse_iso_date_prefix(s: &str) -> Option<NaiveDate> {
    let trimmed = s.trim();
    if trimmed.len() >= 10 {
        NaiveDate::parse_from_str(&trimmed[0..10], "%Y-%m-%d").ok()
    } else {
        None
    }
}

fn decode_attachment_text(mime_type: &str, content_base64: &str) -> Option<String> {
    let trimmed = content_base64.trim();
    if trimmed.is_empty() || trimmed.len() > 65_536 {
        return None;
    }
    let mime_lc = mime_type.trim().to_lowercase();
    let is_text_mime = mime_lc.is_empty()
        || mime_lc.starts_with("text/")
        || mime_lc == "application/json"
        || mime_lc == "application/xml"
        || mime_lc == "application/csv"
        || mime_lc == "application/octet-stream";
    if !is_text_mime {
        return None;
    }
    let b64_payload = match trimmed.find(";base64,") {
        Some(idx) => &trimmed[idx + 8..],
        None => trimmed,
    };
    let raw = BASE64.decode(b64_payload.trim()).ok()?;
    if raw.len() > 32_768 {
        return None;
    }
    let text = String::from_utf8(raw).ok()?;
    let printable = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\r' || *c == '\t')
        .count();
    if text.is_empty() || (printable as f64 / text.chars().count() as f64) < 0.85 {
        return None;
    }
    Some(text)
}

fn extract_date_hint(text: &str) -> Option<NaiveDate> {
    let bytes = text.as_bytes();
    let n = bytes.len();

    // 1. YYYY-MM-DD or YYYY_MM_DD or YYYY/MM/DD
    if n >= 10 {
        for i in 0..=(n - 10) {
            let sep1 = bytes[i + 4];
            let sep2 = bytes[i + 7];
            if (sep1 == b'-' || sep1 == b'_' || sep1 == b'/')
                && sep1 == sep2
                && bytes[i..i + 4].iter().all(|b| b.is_ascii_digit())
                && bytes[i + 5..i + 7].iter().all(|b| b.is_ascii_digit())
                && bytes[i + 8..i + 10].iter().all(|b| b.is_ascii_digit())
            {
                let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
                let after_ok = i + 10 == n || !bytes[i + 10].is_ascii_digit();
                if before_ok && after_ok {
                    if let (Ok(y), Ok(m), Ok(d)) = (
                        text[i..i + 4].parse::<i32>(),
                        text[i + 5..i + 7].parse::<u32>(),
                        text[i + 8..i + 10].parse::<u32>(),
                    ) {
                        if (2000..=2099).contains(&y) {
                            if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                                return Some(date);
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. MM/DD/YYYY or MM-DD-YYYY
    if n >= 10 {
        for i in 0..=(n - 10) {
            let sep1 = bytes[i + 2];
            let sep2 = bytes[i + 5];
            if (sep1 == b'/' || sep1 == b'-')
                && sep1 == sep2
                && bytes[i..i + 2].iter().all(|b| b.is_ascii_digit())
                && bytes[i + 3..i + 5].iter().all(|b| b.is_ascii_digit())
                && bytes[i + 6..i + 10].iter().all(|b| b.is_ascii_digit())
            {
                let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
                let after_ok = i + 10 == n || !bytes[i + 10].is_ascii_digit();
                if before_ok && after_ok {
                    if let (Ok(m), Ok(d), Ok(y)) = (
                        text[i..i + 2].parse::<u32>(),
                        text[i + 3..i + 5].parse::<u32>(),
                        text[i + 6..i + 10].parse::<i32>(),
                    ) {
                        if (2000..=2099).contains(&y) {
                            if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                                return Some(date);
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Compact YYYYMMDD
    if n >= 8 {
        for i in 0..=(n - 8) {
            if bytes[i..i + 8].iter().all(|b| b.is_ascii_digit()) {
                let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
                let after_ok = i + 8 == n || !bytes[i + 8].is_ascii_digit();
                if before_ok && after_ok {
                    if let (Ok(y), Ok(m), Ok(d)) = (
                        text[i..i + 4].parse::<i32>(),
                        text[i + 4..i + 6].parse::<u32>(),
                        text[i + 6..i + 8].parse::<u32>(),
                    ) {
                        if (2000..=2099).contains(&y) {
                            if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                                return Some(date);
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

fn parse_money_token_to_cents(token: &str) -> Option<i64> {
    let cleaned = token.replace(',', "");
    if cleaned.is_empty() {
        return None;
    }
    if let Some((whole_s, frac_s)) = cleaned.split_once('.') {
        if whole_s.is_empty() || !whole_s.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        if frac_s.len() != 2 || !frac_s.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let whole: i64 = whole_s.parse().ok()?;
        let frac: i64 = frac_s.parse().ok()?;
        let cents = whole.checked_mul(100)?.checked_add(frac)?;
        if cents > 0 && cents <= 100_000_000_00 {
            Some(cents)
        } else {
            None
        }
    } else if cleaned.chars().all(|c| c.is_ascii_digit()) {
        let whole: i64 = cleaned.parse().ok()?;
        let cents = whole.checked_mul(100)?;
        if cents > 0 && cents <= 100_000_000_00 {
            Some(cents)
        } else {
            None
        }
    } else {
        None
    }
}

/// Extracts candidate positive amounts (in cents) from receipt text, prioritizing
/// values prefixed with `$` or near keywords like `total`/`amount`/`paid`.
fn extract_amount_hints(text: &str) -> Vec<i64> {
    let mut prioritized: Vec<(u8, i64)> = Vec::new();
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let n = bytes.len();

    let mut i = 0;
    while i < n {
        let is_dollar = bytes[i] == b'$';
        if is_dollar || bytes[i].is_ascii_digit() {
            let start = if is_dollar { i + 1 } else { i };
            if !is_dollar && i > 0 && (bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'.') {
                i += 1;
                continue;
            }
            let mut end = start;
            while end < n
                && (bytes[end].is_ascii_digit() || bytes[end] == b',' || bytes[end] == b'.')
            {
                end += 1;
            }
            // Trim trailing punctuation like '.' or ','
            while end > start && (bytes[end - 1] == b'.' || bytes[end - 1] == b',') {
                end -= 1;
            }
            if end > start {
                let token = &text[start..end];
                let has_decimal = token.contains('.');
                let after_ok = end == n || !bytes[end].is_ascii_digit();
                if after_ok && (is_dollar || has_decimal) {
                    if let Some(cents) = parse_money_token_to_cents(token) {
                        let mut ctx_start = i.saturating_sub(24);
                        while ctx_start > 0 && !lower.is_char_boundary(ctx_start) {
                            ctx_start -= 1;
                        }
                        let mut ctx_end = i;
                        while ctx_end > ctx_start && !lower.is_char_boundary(ctx_end) {
                            ctx_end -= 1;
                        }
                        let ctx = &lower[ctx_start..ctx_end];
                        let near_total = ctx.contains("total")
                            || ctx.contains("amount")
                            || ctx.contains("amt")
                            || ctx.contains("paid")
                            || ctx.contains("due")
                            || ctx.contains("charge");
                        let prio = if near_total {
                            0
                        } else if is_dollar {
                            1
                        } else {
                            2
                        };
                        prioritized.push((prio, cents));
                    }
                }
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }

    prioritized.sort_by_key(|(p, _)| *p);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (_, cents) in prioritized {
        if seen.insert(cents) {
            out.push(cents);
        }
    }
    out
}

fn tokenize_keywords(s: &str) -> HashSet<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "from", "pdf", "jpg", "jpeg", "png", "txt", "csv", "doc",
        "receipt", "invoice", "bill", "scan", "scanned", "img", "image", "file", "total",
        "amount", "paid", "payment", "date", "usd", "com", "inc", "llc", "corp", "ltd", "pos",
        "ach", "debit", "credit", "card", "purchase", "store", "unlinked", "pending",
    ];
    let stop: HashSet<&str> = STOP.iter().copied().collect();
    s.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| tok.len() >= 3 && !tok.chars().all(|c| c.is_ascii_digit()) && !stop.contains(tok))
        .map(|tok| tok.to_string())
        .collect()
}

fn score_receipt_candidate(
    extracted_date: Option<NaiveDate>,
    fallback_date: Option<NaiveDate>,
    extracted_amounts: &[i64],
    attachment_tokens: &HashSet<String>,
    bank_date_str: &str,
    bank_payee: &str,
    bank_memo: &str,
    bank_amount_cents: i64,
    date_tolerance_days: i64,
    amount_tolerance_cents: i64,
) -> Option<(f64, Option<i64>, Option<i64>, Option<i64>, String)> {
    let bank_date = parse_iso_date_prefix(bank_date_str)?;
    let bank_abs = bank_amount_cents.abs();
    let date_tol = date_tolerance_days.max(0);
    let amt_tol = amount_tolerance_cents.max(0);

    let mut reasons: Vec<String> = Vec::new();
    let mut score = 0.0_f64;

    // Amount check
    let mut best_amount_hint: Option<i64> = None;
    let mut best_amount_diff: Option<i64> = None;
    if !extracted_amounts.is_empty() {
        let mut best_pair = (i64::MAX, extracted_amounts[0]);
        for &cand in extracted_amounts {
            let diff = (cand - bank_abs).abs();
            if diff < best_pair.0 {
                best_pair = (diff, cand);
            }
        }
        if best_pair.0 > amt_tol {
            return None;
        }
        best_amount_diff = Some(best_pair.0);
        best_amount_hint = Some(best_pair.1);
        if best_pair.0 == 0 {
            score += 0.50;
            reasons.push("exact amount".to_string());
        } else {
            let ratio = 1.0 - (best_pair.0 as f64 / (amt_tol + 1) as f64);
            score += 0.20 + 0.28 * ratio.clamp(0.0, 1.0);
            reasons.push(format!("amount ±{}¢", best_pair.0));
        }
    }

    // Date check
    let mut date_diff_out: Option<i64> = None;
    if let Some(hint_date) = extracted_date {
        let diff = (hint_date - bank_date).num_days().abs();
        if diff > date_tol {
            return None;
        }
        date_diff_out = Some(diff);
        if diff == 0 {
            score += 0.35;
            reasons.push("exact date".to_string());
        } else {
            let ratio = 1.0 - (diff as f64 / (date_tol + 1) as f64);
            score += 0.10 + 0.24 * ratio.clamp(0.0, 1.0);
            reasons.push(format!("date ±{}d", diff));
        }
    } else if let Some(fb_date) = fallback_date {
        let diff = (fb_date - bank_date).num_days().abs();
        date_diff_out = Some(diff);
        if diff <= date_tol {
            let ratio = 1.0 - (diff as f64 / (date_tol + 1) as f64);
            score += 0.05 + 0.10 * ratio.clamp(0.0, 1.0);
            reasons.push(format!("upload date ±{}d", diff));
        } else if extracted_amounts.is_empty() {
            return None;
        }
    }

    // Payee / keyword overlap
    let bank_tokens = tokenize_keywords(&format!("{} {}", bank_payee, bank_memo));
    let overlap_count = attachment_tokens.intersection(&bank_tokens).count();
    if overlap_count > 0 {
        let bonus = (0.08 * overlap_count as f64).min(0.15);
        score += bonus;
        reasons.push(format!("{} keyword match(es)", overlap_count));
    }

    // Require at least an amount hint, an explicit date hint, or a keyword hit
    if extracted_amounts.is_empty() && extracted_date.is_none() && overlap_count == 0 {
        return None;
    }

    // Cleanly boost if no explicit amount/date miss occurred and overlap is strong
    if extracted_amounts.is_empty() && extracted_date.is_some() && overlap_count > 0 {
        score += 0.15;
    }

    let clamped = (score.clamp(0.0, 1.0) * 10000.0).round() / 10000.0;
    if clamped < 0.25 {
        return None;
    }

    Some((
        clamped,
        best_amount_hint,
        date_diff_out,
        best_amount_diff,
        reasons.join(", "),
    ))
}

fn normalize_merchant_key(raw: &str) -> String {
    const NOISE: &[&str] = &[
        "autopay",
        "auto",
        "pay",
        "payment",
        "pmt",
        "subscription",
        "sub",
        "recurring",
        "monthly",
        "annual",
        "quarterly",
        "weekly",
        "charge",
        "billing",
        "bill",
        "pos",
        "ach",
        "debit",
        "credit",
        "card",
        "purchase",
        "llc",
        "inc",
        "corp",
        "ltd",
        "com",
    ];
    let noise: HashSet<&str> = NOISE.iter().copied().collect();
    let lower = raw.to_lowercase();
    let tokens: Vec<String> = lower
        .replace(".com", " ")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| {
            !t.is_empty()
                && !t.chars().all(|c| c.is_ascii_digit())
                && !noise.contains(t)
        })
        .map(|t| t.to_string())
        .collect();
    if tokens.is_empty() {
        lower
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        tokens.join(" ")
    }
}

struct RawOutflowEvent {
    merchant_name: String,
    date: NaiveDate,
    amount_cents: i64,
    is_bank_feed: bool,
}

// ===========================================================================
// Pure Function: Retirement / FIRE Projection Simulator
// ===========================================================================

pub fn simulate_fire_projection(input: FireSimulationInput) -> LedgerResult<FireSimulationResult> {
    if !input.safe_withdrawal_rate_pct.is_finite()
        || input.safe_withdrawal_rate_pct <= 0.0
        || input.safe_withdrawal_rate_pct > 25.0
    {
        return Err(LedgerError::Validation(
            "Safe withdrawal rate must be between 0 and 25%".to_string(),
        ));
    }
    if input.annual_expenses_cents <= 0 {
        return Err(LedgerError::Validation(
            "Annual expenses must be greater than zero".to_string(),
        ));
    }
    if input.target_retirement_age < input.current_age {
        return Err(LedgerError::Validation(
            "Target retirement age must be >= current age".to_string(),
        ));
    }
    if input.current_age > 110 || input.target_retirement_age > 120 {
        return Err(LedgerError::Validation(
            "Age values are out of supported range".to_string(),
        ));
    }
    if !input.expected_annual_return_pct.is_finite() || !input.inflation_rate_pct.is_finite() {
        return Err(LedgerError::Validation(
            "Return and inflation rates must be finite numbers".to_string(),
        ));
    }
    if input.inflation_rate_pct <= -99.0 {
        return Err(LedgerError::Validation(
            "Inflation rate must be greater than -99%".to_string(),
        ));
    }

    let swr = input.safe_withdrawal_rate_pct / 100.0;
    let nominal_r = input.expected_annual_return_pct / 100.0;
    let infl = input.inflation_rate_pct / 100.0;
    let real_r = ((1.0 + nominal_r) / (1.0 + infl)) - 1.0;
    let real_annual_return_pct = (real_r * 10000.0).round() / 100.0;

    let fire_number_cents = (input.annual_expenses_cents as f64 / swr).round() as i64;
    let lean_fire_cents = (fire_number_cents as f64 * 0.75).round() as i64;
    let fat_fire_cents = (fire_number_cents as f64 * 1.50).round() as i64;

    let years_to_target = (input.target_retirement_age - input.current_age) as i32;
    let coast_fire_cents = if real_r > 0.0 && years_to_target > 0 {
        (fire_number_cents as f64 / (1.0 + real_r).powi(years_to_target)).round() as i64
    } else {
        fire_number_cents
    };
    let safe_monthly_withdrawal_at_target_cents =
        ((fire_number_cents as f64 * swr) / 12.0).round() as i64;

    let horizon = ((input.target_retirement_age - input.current_age).max(50)).min(80);
    let mut balance = input.current_portfolio_cents as f64;
    let mut projected_fire_age: Option<u32> = None;
    let mut years_to_fire: Option<u32> = None;

    if input.current_portfolio_cents >= fire_number_cents {
        projected_fire_age = Some(input.current_age);
        years_to_fire = Some(0);
    }

    let mut projections = Vec::with_capacity(horizon as usize);
    for year_index in 1..=horizon {
        let age = input.current_age + year_index;
        let starting_f = balance;
        let growth_f = starting_f * real_r;
        let contrib_f = input.annual_contribution_cents as f64;
        let ending_f = (starting_f + growth_f + contrib_f).max(0.0);

        let starting_balance_cents = starting_f.round() as i64;
        let investment_growth_cents = growth_f.round() as i64;
        let ending_balance_cents = ending_f.round() as i64;
        let funded_pct = if fire_number_cents > 0 {
            ((ending_balance_cents as f64 / fire_number_cents as f64) * 10000.0).round() / 100.0
        } else {
            100.0
        };
        let reached_fire = ending_balance_cents >= fire_number_cents;

        if reached_fire && projected_fire_age.is_none() {
            projected_fire_age = Some(age);
            years_to_fire = Some(year_index);
        }

        projections.push(FireProjectionYear {
            year_index,
            age,
            starting_balance_cents,
            contribution_cents: input.annual_contribution_cents,
            investment_growth_cents,
            ending_balance_cents,
            fire_target_cents: fire_number_cents,
            funded_pct,
            reached_fire,
        });

        balance = ending_f;
    }

    Ok(FireSimulationResult {
        fire_number_cents,
        lean_fire_cents,
        fat_fire_cents,
        coast_fire_cents,
        real_annual_return_pct,
        projected_fire_age,
        years_to_fire,
        safe_monthly_withdrawal_at_target_cents,
        projections,
    })
}

// ===========================================================================
// LedgerStorage Implementation
// ===========================================================================

impl LedgerStorage {
    fn ensure_personal_ux_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS receipt_bank_matches (
                    id TEXT PRIMARY KEY,
                    attachment_id TEXT NOT NULL,
                    bank_feed_item_id TEXT NOT NULL,
                    journal_entry_id TEXT,
                    confidence REAL NOT NULL,
                    matched_at TEXT NOT NULL,
                    UNIQUE(attachment_id, bank_feed_item_id)
                );
                CREATE INDEX IF NOT EXISTS idx_receipt_bank_matches_attachment
                    ON receipt_bank_matches(attachment_id);
                CREATE INDEX IF NOT EXISTS idx_receipt_bank_matches_feed
                    ON receipt_bank_matches(bank_feed_item_id);

                CREATE TABLE IF NOT EXISTS budget_envelopes (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    category_account_id TEXT,
                    monthly_target_cents INTEGER NOT NULL DEFAULT 0,
                    rollover_enabled INTEGER NOT NULL DEFAULT 1,
                    color TEXT NOT NULL DEFAULT '#10b981',
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS budget_envelope_allocations (
                    id TEXT PRIMARY KEY,
                    envelope_id TEXT NOT NULL,
                    month_ym TEXT NOT NULL,
                    assigned_cents INTEGER NOT NULL DEFAULT 0,
                    note TEXT NOT NULL DEFAULT '',
                    updated_at TEXT NOT NULL,
                    UNIQUE(envelope_id, month_ym)
                );
                CREATE INDEX IF NOT EXISTS idx_budget_env_alloc_month
                    ON budget_envelope_allocations(month_ym);",
            )
            .map_err(db_err)?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 1. Unified Global Command Palette Search
    // -----------------------------------------------------------------------

    pub fn global_palette_search(
        &self,
        query: &str,
        limit: usize,
    ) -> LedgerResult<Vec<PaletteSearchResult>> {
        let trimmed = query.trim();
        if trimmed.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let query_lc = trimmed.to_lowercase();
        let pattern = format!("%{}%", escape_like(&query_lc));
        let per_table_limit = limit.max(10) as i64;

        let mut results: Vec<(u8, PaletteSearchResult)> = Vec::new();

        // Accounts
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT a.id, a.code, a.name, a.account_type, a.account_subtype, a.normal_balance,
                            a.opening_balance_cents,
                            COALESCE((
                                SELECT SUM(CASE WHEN a.normal_balance = 'DEBIT'
                                                THEN jl.debit_cents - jl.credit_cents
                                                ELSE jl.credit_cents - jl.debit_cents END)
                                FROM journal_lines jl
                                JOIN journal_entries je ON je.id = jl.journal_entry_id
                                WHERE jl.account_id = a.id AND je.status = 'POSTED'
                            ), 0)
                     FROM accounts a
                     WHERE LOWER(a.code) LIKE ?1 ESCAPE '\\'
                        OR LOWER(a.name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(a.account_type) LIKE ?1 ESCAPE '\\'
                        OR LOWER(a.account_subtype) LIKE ?1 ESCAPE '\\'
                        OR LOWER(a.description) LIKE ?1 ESCAPE '\\'
                     ORDER BY a.code ASC
                     LIMIT ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![pattern, per_table_limit], |r| {
                    let id: String = r.get(0)?;
                    let code: String = r.get(1)?;
                    let name: String = r.get(2)?;
                    let acct_type: String = r.get(3)?;
                    let acct_subtype: String = r.get(4)?;
                    let opening: i64 = r.get(6)?;
                    let delta: i64 = r.get(7)?;
                    Ok(PaletteSearchResult {
                        entity_type: "ACCOUNT".to_string(),
                        id,
                        title: format!("{} — {}", code, name),
                        subtitle: format!("{} · {}", acct_type, acct_subtype),
                        amount_cents: Some(opening + delta),
                        target_tab: "CHART_OF_ACCOUNTS".to_string(),
                    })
                })
                .map_err(db_err)?;
            for item in rows {
                let res = item.map_err(db_err)?;
                let rank = match_rank(&query_lc, &res.title, &res.subtitle);
                results.push((rank, res));
            }
        }

        // Customers
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, company_name, email, terms
                     FROM customers
                     WHERE LOWER(name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(company_name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(email) LIKE ?1 ESCAPE '\\'
                        OR LOWER(phone) LIKE ?1 ESCAPE '\\'
                     ORDER BY name ASC
                     LIMIT ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![pattern, per_table_limit], |r| {
                    let id: String = r.get(0)?;
                    let name: String = r.get(1)?;
                    let company: String = r.get(2)?;
                    let email: String = r.get(3)?;
                    let terms: String = r.get(4)?;
                    let subtitle = if !company.is_empty() {
                        company
                    } else if !email.is_empty() {
                        email
                    } else {
                        terms
                    };
                    Ok(PaletteSearchResult {
                        entity_type: "CUSTOMER".to_string(),
                        id,
                        title: name,
                        subtitle,
                        amount_cents: None,
                        target_tab: "CUSTOMERS_AR".to_string(),
                    })
                })
                .map_err(db_err)?;
            for item in rows {
                let res = item.map_err(db_err)?;
                let rank = match_rank(&query_lc, &res.title, &res.subtitle);
                results.push((rank, res));
            }
        }

        // Vendors
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, company_name, email, terms
                     FROM vendors
                     WHERE LOWER(name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(company_name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(email) LIKE ?1 ESCAPE '\\'
                        OR LOWER(phone) LIKE ?1 ESCAPE '\\'
                     ORDER BY name ASC
                     LIMIT ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![pattern, per_table_limit], |r| {
                    let id: String = r.get(0)?;
                    let name: String = r.get(1)?;
                    let company: String = r.get(2)?;
                    let email: String = r.get(3)?;
                    let terms: String = r.get(4)?;
                    let subtitle = if !company.is_empty() {
                        company
                    } else if !email.is_empty() {
                        email
                    } else {
                        terms
                    };
                    Ok(PaletteSearchResult {
                        entity_type: "VENDOR".to_string(),
                        id,
                        title: name,
                        subtitle,
                        amount_cents: None,
                        target_tab: "VENDORS_AP".to_string(),
                    })
                })
                .map_err(db_err)?;
            for item in rows {
                let res = item.map_err(db_err)?;
                let rank = match_rank(&query_lc, &res.title, &res.subtitle);
                results.push((rank, res));
            }
        }

        // Invoices
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, invoice_number, customer_name, invoice_date, due_date, status, total_cents
                     FROM invoices
                     WHERE LOWER(invoice_number) LIKE ?1 ESCAPE '\\'
                        OR LOWER(customer_name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(memo) LIKE ?1 ESCAPE '\\'
                        OR LOWER(status) LIKE ?1 ESCAPE '\\'
                        OR LOWER(invoice_date) LIKE ?1 ESCAPE '\\'
                     ORDER BY invoice_date DESC, invoice_number DESC
                     LIMIT ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![pattern, per_table_limit], |r| {
                    let id: String = r.get(0)?;
                    let num: String = r.get(1)?;
                    let customer: String = r.get(2)?;
                    let inv_date: String = r.get(3)?;
                    let due_date: String = r.get(4)?;
                    let status: String = r.get(5)?;
                    let total_cents: i64 = r.get(6)?;
                    Ok(PaletteSearchResult {
                        entity_type: "INVOICE".to_string(),
                        id,
                        title: format!("{} — {}", num, customer),
                        subtitle: format!("{} · Due {} · {}", inv_date, due_date, status),
                        amount_cents: Some(total_cents),
                        target_tab: "CUSTOMERS_AR".to_string(),
                    })
                })
                .map_err(db_err)?;
            for item in rows {
                let res = item.map_err(db_err)?;
                let rank = match_rank(&query_lc, &res.title, &res.subtitle);
                results.push((rank, res));
            }
        }

        // Vendor Bills
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, bill_number, vendor_name, bill_date, due_date, status, total_cents
                     FROM vendor_bills
                     WHERE LOWER(bill_number) LIKE ?1 ESCAPE '\\'
                        OR LOWER(vendor_name) LIKE ?1 ESCAPE '\\'
                        OR LOWER(ref_no) LIKE ?1 ESCAPE '\\'
                        OR LOWER(memo) LIKE ?1 ESCAPE '\\'
                        OR LOWER(status) LIKE ?1 ESCAPE '\\'
                        OR LOWER(bill_date) LIKE ?1 ESCAPE '\\'
                     ORDER BY bill_date DESC, bill_number DESC
                     LIMIT ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![pattern, per_table_limit], |r| {
                    let id: String = r.get(0)?;
                    let num: String = r.get(1)?;
                    let vendor: String = r.get(2)?;
                    let bill_date: String = r.get(3)?;
                    let due_date: String = r.get(4)?;
                    let status: String = r.get(5)?;
                    let total_cents: i64 = r.get(6)?;
                    Ok(PaletteSearchResult {
                        entity_type: "VENDOR_BILL".to_string(),
                        id,
                        title: format!("{} — {}", num, vendor),
                        subtitle: format!("{} · Due {} · {}", bill_date, due_date, status),
                        amount_cents: Some(total_cents),
                        target_tab: "VENDORS_AP".to_string(),
                    })
                })
                .map_err(db_err)?;
            for item in rows {
                let res = item.map_err(db_err)?;
                let rank = match_rank(&query_lc, &res.title, &res.subtitle);
                results.push((rank, res));
            }
        }

        // Journal Entries
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT je.id, je.entry_number, je.entry_date, je.memo, je.status, je.source_type,
                            COALESCE((SELECT SUM(jl.debit_cents) FROM journal_lines jl WHERE jl.journal_entry_id = je.id), 0)
                     FROM journal_entries je
                     WHERE LOWER(je.entry_number) LIKE ?1 ESCAPE '\\'
                        OR LOWER(je.memo) LIKE ?1 ESCAPE '\\'
                        OR LOWER(je.source_type) LIKE ?1 ESCAPE '\\'
                        OR LOWER(je.entry_date) LIKE ?1 ESCAPE '\\'
                        OR EXISTS (
                            SELECT 1 FROM journal_lines jl
                            WHERE jl.journal_entry_id = je.id
                              AND LOWER(jl.description) LIKE ?1 ESCAPE '\\'
                        )
                     ORDER BY je.entry_date DESC, je.entry_number DESC
                     LIMIT ?2",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![pattern, per_table_limit], |r| {
                    let id: String = r.get(0)?;
                    let num: String = r.get(1)?;
                    let entry_date: String = r.get(2)?;
                    let memo: String = r.get(3)?;
                    let status: String = r.get(4)?;
                    let source_type: String = r.get(5)?;
                    let total_debit: i64 = r.get(6)?;
                    let label = if memo.trim().is_empty() {
                        source_type.clone()
                    } else {
                        memo
                    };
                    Ok(PaletteSearchResult {
                        entity_type: "JOURNAL_ENTRY".to_string(),
                        id,
                        title: format!("{} — {}", num, label),
                        subtitle: format!("{} · {} · {}", entry_date, source_type, status),
                        amount_cents: Some(total_debit),
                        target_tab: "JOURNAL_ENTRIES".to_string(),
                    })
                })
                .map_err(db_err)?;
            for item in rows {
                let res = item.map_err(db_err)?;
                let rank = match_rank(&query_lc, &res.title, &res.subtitle);
                results.push((rank, res));
            }
        }

        results.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.entity_type.cmp(&b.1.entity_type))
                .then_with(|| a.1.title.cmp(&b.1.title))
        });

        Ok(results.into_iter().take(limit).map(|(_, r)| r).collect())
    }

    // -----------------------------------------------------------------------
    // 2. Receipt-to-Bank-Feed Auto-Matching
    // -----------------------------------------------------------------------

    pub fn find_receipt_bank_feed_matches(
        &self,
        date_tolerance_days: i64,
        amount_tolerance_cents: i64,
    ) -> LedgerResult<Vec<ReceiptBankFeedMatch>> {
        self.ensure_personal_ux_tables()?;

        struct UnlinkedAttachment {
            id: String,
            entity_type: String,
            entity_id: String,
            file_name: String,
            mime_type: String,
            content_base64: String,
            notes: String,
            created_at: String,
        }

        let mut att_stmt = self
            .sqlite
            .prepare(
                "SELECT d.id, d.entity_type, d.entity_id, d.file_name, d.mime_type,
                        d.content_base64, d.notes, d.created_at
                 FROM document_attachments d
                 WHERE NOT EXISTS (
                     SELECT 1 FROM receipt_bank_matches m WHERE m.attachment_id = d.id
                 )
                 AND UPPER(d.entity_type) NOT IN (
                     'JOURNAL_ENTRY', 'INVOICE', 'VENDOR_BILL', 'BANK_FEED',
                     'CHECK', 'PAYMENT', 'SALES_RECEIPT'
                 )
                 ORDER BY d.created_at DESC",
            )
            .map_err(db_err)?;

        let attachments: Vec<UnlinkedAttachment> = att_stmt
            .query_map([], |r| {
                Ok(UnlinkedAttachment {
                    id: r.get(0)?,
                    entity_type: r.get(1)?,
                    entity_id: r.get(2)?,
                    file_name: r.get(3)?,
                    mime_type: r.get(4)?,
                    content_base64: r.get(5)?,
                    notes: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        if attachments.is_empty() {
            return Ok(Vec::new());
        }

        struct FeedRow {
            id: String,
            posted_date: String,
            payee_name: String,
            memo: String,
            amount_cents: i64,
            status: String,
            matched_journal_entry_id: Option<String>,
        }

        let mut feed_stmt = self
            .sqlite
            .prepare(
                "SELECT id, posted_date, payee_name, memo, amount_cents, status, matched_journal_entry_id
                 FROM bank_feed_items
                 WHERE status IN ('FOR_REVIEW', 'MATCHED', 'ADDED')
                 ORDER BY posted_date DESC",
            )
            .map_err(db_err)?;

        let feed_items: Vec<FeedRow> = feed_stmt
            .query_map([], |r| {
                Ok(FeedRow {
                    id: r.get(0)?,
                    posted_date: r.get(1)?,
                    payee_name: r.get(2)?,
                    memo: r.get(3)?,
                    amount_cents: r.get(4)?,
                    status: r.get(5)?,
                    matched_journal_entry_id: r.get(6)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        if feed_items.is_empty() {
            return Ok(Vec::new());
        }

        let mut matches = Vec::new();
        for att in &attachments {
            let decoded = decode_attachment_text(&att.mime_type, &att.content_base64);
            let combined_text = match &decoded {
                Some(body) => format!(
                    "{} {} {} {}",
                    att.file_name, att.entity_id, att.notes, body
                ),
                None => format!("{} {} {}", att.file_name, att.entity_id, att.notes),
            };
            let extracted_date = extract_date_hint(&combined_text);
            let fallback_date = parse_iso_date_prefix(&att.created_at);
            let extracted_amounts = extract_amount_hints(&combined_text);
            let att_tokens = tokenize_keywords(&combined_text);

            for item in &feed_items {
                if let Some((confidence, matched_amt, date_diff, amt_diff, reason)) =
                    score_receipt_candidate(
                        extracted_date,
                        fallback_date,
                        &extracted_amounts,
                        &att_tokens,
                        &item.posted_date,
                        &item.payee_name,
                        &item.memo,
                        item.amount_cents,
                        date_tolerance_days,
                        amount_tolerance_cents,
                    )
                {
                    matches.push(ReceiptBankFeedMatch {
                        attachment_id: att.id.clone(),
                        attachment_file_name: att.file_name.clone(),
                        attachment_entity_type: att.entity_type.clone(),
                        attachment_entity_id: att.entity_id.clone(),
                        attachment_created_at: att.created_at.clone(),
                        extracted_date: extracted_date.map(|d| d.format("%Y-%m-%d").to_string()),
                        extracted_amount_cents: matched_amt
                            .or_else(|| extracted_amounts.first().copied()),
                        bank_feed_item_id: item.id.clone(),
                        bank_posted_date: item.posted_date.clone(),
                        bank_payee_name: item.payee_name.clone(),
                        bank_memo: item.memo.clone(),
                        bank_amount_cents: item.amount_cents,
                        bank_status: item.status.clone(),
                        matched_journal_entry_id: item.matched_journal_entry_id.clone(),
                        date_diff_days: date_diff,
                        amount_diff_cents: amt_diff,
                        confidence,
                        match_reason: reason,
                    });
                }
            }
        }

        matches.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.date_diff_days
                        .unwrap_or(i64::MAX)
                        .cmp(&b.date_diff_days.unwrap_or(i64::MAX))
                })
                .then_with(|| {
                    a.amount_diff_cents
                        .unwrap_or(i64::MAX)
                        .cmp(&b.amount_diff_cents.unwrap_or(i64::MAX))
                })
        });

        Ok(matches)
    }

    pub fn confirm_receipt_bank_match(
        &mut self,
        attachment_id: &str,
        bank_feed_item_id: &str,
    ) -> LedgerResult<ReceiptMatchConfirmResult> {
        self.ensure_personal_ux_tables()?;

        let (file_name, entity_id, mime_type, content_base64, notes, created_at): (
            String,
            String,
            String,
            String,
            String,
            String,
        ) = self
            .sqlite
            .query_row(
                "SELECT file_name, entity_id, mime_type, content_base64, notes, created_at
                 FROM document_attachments WHERE id = ?1",
                params![attachment_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Document attachment '{}' not found", attachment_id))
            })?;

        let (posted_date, payee_name, memo, amount_cents, matched_je_id): (
            String,
            String,
            String,
            i64,
            Option<String>,
        ) = self
            .sqlite
            .query_row(
                "SELECT posted_date, payee_name, memo, amount_cents, matched_journal_entry_id
                 FROM bank_feed_items WHERE id = ?1",
                params![bank_feed_item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Bank feed item '{}' not found", bank_feed_item_id))
            })?;

        let decoded = decode_attachment_text(&mime_type, &content_base64);
        let combined = match &decoded {
            Some(body) => format!("{} {} {} {}", file_name, entity_id, notes, body),
            None => format!("{} {} {}", file_name, entity_id, notes),
        };
        let confidence = score_receipt_candidate(
            extract_date_hint(&combined),
            parse_iso_date_prefix(&created_at),
            &extract_amount_hints(&combined),
            &tokenize_keywords(&combined),
            &posted_date,
            &payee_name,
            &memo,
            amount_cents,
            30,
            500,
        )
        .map(|(c, _, _, _, _)| c)
        .unwrap_or(1.0);

        let clean_je_id = matched_je_id.filter(|s| !s.trim().is_empty());
        let (linked_entity_type, linked_entity_id) = match &clean_je_id {
            Some(je_id) => ("JOURNAL_ENTRY".to_string(), je_id.clone()),
            None => ("BANK_FEED".to_string(), bank_feed_item_id.to_string()),
        };

        let now = Utc::now().to_rfc3339();
        let match_id = Uuid::new_v4().to_string();

        let tx = self.sqlite.transaction().map_err(db_err)?;
        tx.execute(
            "INSERT INTO receipt_bank_matches
             (id, attachment_id, bank_feed_item_id, journal_entry_id, confidence, matched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(attachment_id, bank_feed_item_id) DO UPDATE SET
               journal_entry_id = excluded.journal_entry_id,
               confidence = excluded.confidence,
               matched_at = excluded.matched_at",
            params![
                match_id,
                attachment_id,
                bank_feed_item_id,
                clean_je_id,
                confidence,
                now
            ],
        )
        .map_err(db_err)?;

        let final_match_id: String = tx
            .query_row(
                "SELECT id FROM receipt_bank_matches
                 WHERE attachment_id = ?1 AND bank_feed_item_id = ?2",
                params![attachment_id, bank_feed_item_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        tx.execute(
            "UPDATE document_attachments SET entity_type = ?1, entity_id = ?2 WHERE id = ?3",
            params![linked_entity_type, linked_entity_id, attachment_id],
        )
        .map_err(db_err)?;

        tx.commit().map_err(db_err)?;

        Ok(ReceiptMatchConfirmResult {
            match_id: final_match_id,
            attachment_id: attachment_id.to_string(),
            bank_feed_item_id: bank_feed_item_id.to_string(),
            journal_entry_id: clean_je_id,
            linked_entity_type,
            linked_entity_id,
            confidence,
            matched_at: now,
        })
    }

    // -----------------------------------------------------------------------
    // 3. Envelope / Zero-Based Budgeting (Personal Mode)
    // -----------------------------------------------------------------------

    pub fn get_envelope_budget_month(
        &self,
        month_ym: &str,
    ) -> LedgerResult<EnvelopeBudgetMonthReport> {
        self.ensure_personal_ux_tables()?;
        let (year, month) = validate_month_ym(month_ym)?;
        let canonical_ym = format!("{:04}-{:02}", year, month);
        let (start_date, end_date) = month_date_bounds(year, month);

        let inflow_cents: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(jl.credit_cents - jl.debit_cents), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED'
                   AND a.account_type = 'REVENUE'
                   AND je.entry_date >= ?1 AND je.entry_date <= ?2",
                params![start_date, end_date],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let mut env_stmt = self
            .sqlite
            .prepare(
                "SELECT e.id, e.name, e.category_account_id, a.name, e.monthly_target_cents,
                        e.rollover_enabled, e.color, e.sort_order, e.created_at
                 FROM budget_envelopes e
                 LEFT JOIN accounts a ON a.id = e.category_account_id
                 ORDER BY e.sort_order ASC, e.name ASC",
            )
            .map_err(db_err)?;

        let raw_envelopes: Vec<(
            String,
            String,
            Option<String>,
            Option<String>,
            i64,
            bool,
            String,
            i64,
            String,
        )> = env_stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, i64>(5)? != 0,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut total_assigned_cents = 0_i64;
        let mut total_spent_cents = 0_i64;
        let mut total_rollover_cents = 0_i64;
        let mut total_available_cents = 0_i64;
        let mut envelopes = Vec::with_capacity(raw_envelopes.len());

        for (
            id,
            name,
            category_account_id,
            category_account_name,
            monthly_target_cents,
            rollover_enabled,
            color,
            sort_order,
            created_at,
        ) in raw_envelopes
        {
            let assigned_cents: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(assigned_cents, 0)
                     FROM budget_envelope_allocations
                     WHERE envelope_id = ?1 AND month_ym = ?2",
                    params![id, canonical_ym],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .unwrap_or(0);

            let spent_cents: i64 = match &category_account_id {
                Some(acc_id) => self
                    .sqlite
                    .query_row(
                        "SELECT COALESCE(SUM(jl.debit_cents - jl.credit_cents), 0)
                         FROM journal_lines jl
                         JOIN journal_entries je ON je.id = jl.journal_entry_id
                         WHERE je.status = 'POSTED'
                           AND jl.account_id = ?1
                           AND je.entry_date >= ?2 AND je.entry_date <= ?3",
                        params![acc_id, start_date, end_date],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?,
                None => 0,
            };

            let rollover_cents: i64 = if rollover_enabled {
                let prior_assigned: i64 = self
                    .sqlite
                    .query_row(
                        "SELECT COALESCE(SUM(assigned_cents), 0)
                         FROM budget_envelope_allocations
                         WHERE envelope_id = ?1 AND month_ym < ?2",
                        params![id, canonical_ym],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;

                let prior_spent: i64 = match &category_account_id {
                    Some(acc_id) => self
                        .sqlite
                        .query_row(
                            "SELECT COALESCE(SUM(jl.debit_cents - jl.credit_cents), 0)
                             FROM journal_lines jl
                             JOIN journal_entries je ON je.id = jl.journal_entry_id
                             WHERE je.status = 'POSTED'
                               AND jl.account_id = ?1
                               AND je.entry_date < ?2",
                            params![acc_id, start_date],
                            |r| r.get(0),
                        )
                        .map_err(db_err)?,
                    None => 0,
                };
                prior_assigned - prior_spent
            } else {
                0
            };

            let available_cents = rollover_cents + assigned_cents - spent_cents;
            total_assigned_cents += assigned_cents;
            total_spent_cents += spent_cents;
            total_rollover_cents += rollover_cents;
            total_available_cents += available_cents;

            envelopes.push(BudgetEnvelopeSummary {
                id,
                name,
                category_account_id,
                category_account_name,
                monthly_target_cents,
                rollover_enabled,
                color,
                sort_order,
                rollover_cents,
                assigned_cents,
                spent_cents,
                available_cents,
                created_at,
            });
        }

        let ready_to_assign_cents = inflow_cents - total_assigned_cents;

        Ok(EnvelopeBudgetMonthReport {
            month_ym: canonical_ym,
            inflow_cents,
            total_assigned_cents,
            total_spent_cents,
            total_rollover_cents,
            total_available_cents,
            ready_to_assign_cents,
            envelopes,
        })
    }

    pub fn upsert_budget_envelope(
        &mut self,
        input: UpsertBudgetEnvelopeInput,
    ) -> LedgerResult<BudgetEnvelopeSummary> {
        self.ensure_personal_ux_tables()?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Envelope name cannot be empty".to_string(),
            ));
        }

        let category_account_id = input
            .category_account_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        if let Some(ref acc_id) = category_account_id {
            let exists: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM accounts WHERE id = ?1",
                    params![acc_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if exists.is_none() {
                return Err(LedgerError::NotFound(format!(
                    "Account '{}' not found",
                    acc_id
                )));
            }
        }

        let color = input
            .color
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "#10b981".to_string());
        let sort_order = match input.sort_order {
            Some(order) => order,
            None => {
                let max_order: i64 = self
                    .sqlite
                    .query_row(
                        "SELECT COALESCE(MAX(sort_order), -1) FROM budget_envelopes",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;
                max_order + 1
            }
        };
        let now = Utc::now().to_rfc3339();
        let envelope_id = input
            .id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        self.sqlite
            .execute(
                "INSERT INTO budget_envelopes
                 (id, name, category_account_id, monthly_target_cents, rollover_enabled, color, sort_order, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   category_account_id = excluded.category_account_id,
                   monthly_target_cents = excluded.monthly_target_cents,
                   rollover_enabled = excluded.rollover_enabled,
                   color = excluded.color,
                   sort_order = excluded.sort_order",
                params![
                    envelope_id,
                    name,
                    category_account_id,
                    input.monthly_target_cents,
                    if input.rollover_enabled { 1 } else { 0 },
                    color,
                    sort_order,
                    now
                ],
            )
            .map_err(db_err)?;

        let current_ym = Utc::now().format("%Y-%m").to_string();
        let report = self.get_envelope_budget_month(&current_ym)?;
        report
            .envelopes
            .into_iter()
            .find(|e| e.id == envelope_id)
            .ok_or_else(|| LedgerError::NotFound(format!("Envelope '{}' missing after save", envelope_id)))
    }

    pub fn delete_budget_envelope(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_personal_ux_tables()?;
        let tx = self.sqlite.transaction().map_err(db_err)?;
        tx.execute(
            "DELETE FROM budget_envelope_allocations WHERE envelope_id = ?1",
            params![id],
        )
        .map_err(db_err)?;
        let affected = tx
            .execute("DELETE FROM budget_envelopes WHERE id = ?1", params![id])
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "Budget envelope '{}' not found",
                id
            )));
        }
        tx.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn assign_envelope_funds(
        &mut self,
        envelope_id: &str,
        month_ym: &str,
        assigned_cents: i64,
    ) -> LedgerResult<EnvelopeBudgetMonthReport> {
        self.ensure_personal_ux_tables()?;
        let (year, month) = validate_month_ym(month_ym)?;
        let canonical_ym = format!("{:04}-{:02}", year, month);

        let exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM budget_envelopes WHERE id = ?1",
                params![envelope_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if exists.is_none() {
            return Err(LedgerError::NotFound(format!(
                "Budget envelope '{}' not found",
                envelope_id
            )));
        }

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO budget_envelope_allocations
                 (id, envelope_id, month_ym, assigned_cents, note, updated_at)
                 VALUES (?1, ?2, ?3, ?4, '', ?5)
                 ON CONFLICT(envelope_id, month_ym) DO UPDATE SET
                   assigned_cents = excluded.assigned_cents,
                   updated_at = excluded.updated_at",
                params![
                    Uuid::new_v4().to_string(),
                    envelope_id,
                    canonical_ym,
                    assigned_cents,
                    now
                ],
            )
            .map_err(db_err)?;

        self.get_envelope_budget_month(&canonical_ym)
    }

    pub fn move_envelope_funds(
        &mut self,
        from_envelope_id: &str,
        to_envelope_id: &str,
        month_ym: &str,
        amount_cents: i64,
    ) -> LedgerResult<EnvelopeBudgetMonthReport> {
        self.ensure_personal_ux_tables()?;
        let (year, month) = validate_month_ym(month_ym)?;
        let canonical_ym = format!("{:04}-{:02}", year, month);

        if amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Move amount must be greater than zero".to_string(),
            ));
        }
        if from_envelope_id == to_envelope_id {
            return Err(LedgerError::Validation(
                "Source and destination envelopes must be different".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339();
        let tx = self.sqlite.transaction().map_err(db_err)?;

        let from_exists: Option<String> = tx
            .query_row(
                "SELECT id FROM budget_envelopes WHERE id = ?1",
                params![from_envelope_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if from_exists.is_none() {
            return Err(LedgerError::NotFound(format!(
                "Source budget envelope '{}' not found",
                from_envelope_id
            )));
        }
        let to_exists: Option<String> = tx
            .query_row(
                "SELECT id FROM budget_envelopes WHERE id = ?1",
                params![to_envelope_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if to_exists.is_none() {
            return Err(LedgerError::NotFound(format!(
                "Destination budget envelope '{}' not found",
                to_envelope_id
            )));
        }

        let from_curr: i64 = tx
            .query_row(
                "SELECT COALESCE(assigned_cents, 0)
                 FROM budget_envelope_allocations
                 WHERE envelope_id = ?1 AND month_ym = ?2",
                params![from_envelope_id, canonical_ym],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .unwrap_or(0);

        let to_curr: i64 = tx
            .query_row(
                "SELECT COALESCE(assigned_cents, 0)
                 FROM budget_envelope_allocations
                 WHERE envelope_id = ?1 AND month_ym = ?2",
                params![to_envelope_id, canonical_ym],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .unwrap_or(0);

        tx.execute(
            "INSERT INTO budget_envelope_allocations
             (id, envelope_id, month_ym, assigned_cents, note, updated_at)
             VALUES (?1, ?2, ?3, ?4, '', ?5)
             ON CONFLICT(envelope_id, month_ym) DO UPDATE SET
               assigned_cents = excluded.assigned_cents,
               updated_at = excluded.updated_at",
            params![
                Uuid::new_v4().to_string(),
                from_envelope_id,
                canonical_ym,
                from_curr - amount_cents,
                now
            ],
        )
        .map_err(db_err)?;

        tx.execute(
            "INSERT INTO budget_envelope_allocations
             (id, envelope_id, month_ym, assigned_cents, note, updated_at)
             VALUES (?1, ?2, ?3, ?4, '', ?5)
             ON CONFLICT(envelope_id, month_ym) DO UPDATE SET
               assigned_cents = excluded.assigned_cents,
               updated_at = excluded.updated_at",
            params![
                Uuid::new_v4().to_string(),
                to_envelope_id,
                canonical_ym,
                to_curr + amount_cents,
                now
            ],
        )
        .map_err(db_err)?;

        tx.commit().map_err(db_err)?;
        self.get_envelope_budget_month(&canonical_ym)
    }

    // -----------------------------------------------------------------------
    // 4. Recurring Subscription Detector & Price-Hike Alerts
    // -----------------------------------------------------------------------

    pub fn detect_recurring_subscriptions(
        &self,
        lookback_days: i64,
    ) -> LedgerResult<SubscriptionAuditReport> {
        let effective_lookback = lookback_days.max(1);
        let today = Utc::now().date_naive();
        let cutoff = today - Duration::days(effective_lookback);
        let cutoff_str = cutoff.format("%Y-%m-%d").to_string();

        let mut seen_je_ids: HashSet<String> = HashSet::new();
        let mut grouped: HashMap<String, Vec<RawOutflowEvent>> = HashMap::new();

        // 1. Posted expense journal entries
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT je.id, je.entry_date, je.memo,
                            SUM(jl.debit_cents - jl.credit_cents) AS exp_cents
                     FROM journal_entries je
                     JOIN journal_lines jl ON jl.journal_entry_id = je.id
                     JOIN accounts a ON a.id = jl.account_id
                     WHERE je.status = 'POSTED'
                       AND a.account_type = 'EXPENSE'
                       AND je.entry_date >= ?1
                     GROUP BY je.id, je.entry_date, je.memo
                     HAVING exp_cents > 0",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![cutoff_str], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (je_id, date_str, memo, exp_cents) = row.map_err(db_err)?;
                seen_je_ids.insert(je_id);
                let merchant = memo.trim();
                if merchant.is_empty() {
                    continue;
                }
                let Some(date) = parse_iso_date_prefix(&date_str) else {
                    continue;
                };
                let key = normalize_merchant_key(merchant);
                if key.is_empty() {
                    continue;
                }
                grouped.entry(key).or_default().push(RawOutflowEvent {
                    merchant_name: merchant.to_string(),
                    date,
                    amount_cents: exp_cents,
                    is_bank_feed: false,
                });
            }
        }

        // 2. Bank feed outflows (excluding already-counted matched journal entries)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT posted_date, payee_name, memo, amount_cents, matched_journal_entry_id
                     FROM bank_feed_items
                     WHERE status != 'EXCLUDED'
                       AND amount_cents < 0
                       AND posted_date >= ?1",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![cutoff_str], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, Option<String>>(4)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (date_str, payee_name, memo, amt_cents, matched_je_id) = row.map_err(db_err)?;
                if let Some(ref je_id) = matched_je_id {
                    if seen_je_ids.contains(je_id) {
                        continue;
                    }
                }
                let raw_name = if !payee_name.trim().is_empty() {
                    payee_name.trim()
                } else {
                    memo.trim()
                };
                if raw_name.is_empty() {
                    continue;
                }
                let Some(date) = parse_iso_date_prefix(&date_str) else {
                    continue;
                };
                let key = normalize_merchant_key(raw_name);
                if key.is_empty() {
                    continue;
                }
                grouped.entry(key).or_default().push(RawOutflowEvent {
                    merchant_name: raw_name.to_string(),
                    date,
                    amount_cents: amt_cents.abs(),
                    is_bank_feed: true,
                });
            }
        }

        let mut subscriptions = Vec::new();
        for (merchant_key, mut events) in grouped {
            if events.len() < 2 {
                continue;
            }
            events.sort_by_key(|e| e.date);

            let gaps: Vec<i64> = events
                .windows(2)
                .map(|w| (w[1].date - w[0].date).num_days())
                .filter(|&d| d > 0)
                .collect();
            if gaps.is_empty() {
                continue;
            }
            let avg_interval_days =
                gaps.iter().sum::<i64>() as f64 / gaps.len() as f64;

            let (cadence, monthly_mult, annual_mult, next_step_days) =
                if (6.0..=8.0).contains(&avg_interval_days) {
                    ("WEEKLY", 52.0 / 12.0, 52.0, 7_i64)
                } else if (25.0..=35.0).contains(&avg_interval_days) {
                    ("MONTHLY", 1.0, 12.0, 30_i64)
                } else if (80.0..=100.0).contains(&avg_interval_days) {
                    ("QUARTERLY", 1.0 / 3.0, 4.0, 90_i64)
                } else if (350.0..=380.0).contains(&avg_interval_days) {
                    ("ANNUAL", 1.0 / 12.0, 1.0, 365_i64)
                } else {
                    continue;
                };

            let first = &events[0];
            let prev = &events[events.len() - 2];
            let latest = &events[events.len() - 1];

            let has_journal = events.iter().any(|e| !e.is_bank_feed);
            let has_bank = events.iter().any(|e| e.is_bank_feed);
            let source_kind = match (has_journal, has_bank) {
                (true, true) => "MIXED",
                (true, false) => "JOURNAL",
                _ => "BANK_FEED",
            }
            .to_string();

            let previous_amount_cents = prev.amount_cents;
            let latest_amount_cents = latest.amount_cents;
            let monthly_equivalent_cents =
                (latest_amount_cents as f64 * monthly_mult).round() as i64;
            let annual_cost_cents =
                (latest_amount_cents as f64 * annual_mult).round() as i64;

            let (price_hike_detected, price_hike_pct, extra_annual_cost_cents) =
                if latest_amount_cents > previous_amount_cents && previous_amount_cents > 0 {
                    let delta = latest_amount_cents - previous_amount_cents;
                    let pct = ((delta as f64 / previous_amount_cents as f64) * 10000.0).round()
                        / 100.0;
                    let extra_annual = (delta as f64 * annual_mult).round() as i64;
                    (true, pct, extra_annual)
                } else {
                    (false, 0.0, 0)
                };

            let next_expected = latest.date + Duration::days(next_step_days);
            let rounded_avg = (avg_interval_days * 100.0).round() / 100.0;

            subscriptions.push(DetectedSubscription {
                merchant_key,
                merchant_name: latest.merchant_name.clone(),
                source_kind,
                cadence: cadence.to_string(),
                avg_interval_days: rounded_avg,
                occurrence_count: events.len(),
                first_date: first.date.format("%Y-%m-%d").to_string(),
                last_date: latest.date.format("%Y-%m-%d").to_string(),
                next_expected_date: next_expected.format("%Y-%m-%d").to_string(),
                previous_amount_cents,
                latest_amount_cents,
                monthly_equivalent_cents,
                annual_cost_cents,
                price_hike_detected,
                price_hike_pct,
                extra_annual_cost_cents,
            });
        }

        subscriptions.sort_by(|a, b| {
            b.price_hike_detected
                .cmp(&a.price_hike_detected)
                .then_with(|| b.annual_cost_cents.cmp(&a.annual_cost_cents))
                .then_with(|| a.merchant_name.cmp(&b.merchant_name))
        });

        let total_subscriptions = subscriptions.len();
        let price_hike_count = subscriptions
            .iter()
            .filter(|s| s.price_hike_detected)
            .count();
        let total_monthly_equivalent_cents: i64 = subscriptions
            .iter()
            .map(|s| s.monthly_equivalent_cents)
            .sum();
        let total_annual_cost_cents: i64 =
            subscriptions.iter().map(|s| s.annual_cost_cents).sum();
        let total_extra_annual_cost_cents: i64 = subscriptions
            .iter()
            .map(|s| s.extra_annual_cost_cents)
            .sum();

        Ok(SubscriptionAuditReport {
            lookback_days: effective_lookback,
            cutoff_date: cutoff_str,
            total_subscriptions,
            price_hike_count,
            total_monthly_equivalent_cents,
            total_annual_cost_cents,
            total_extra_annual_cost_cents,
            subscriptions,
        })
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        AccountSubtype, AccountType, ChartTemplate, NewDocumentAttachmentInput,
        NewJournalEntryInput, NewJournalLineInput,
    };

    fn setup_personal_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Personal Test".into(),
                legal_name: "Personal Test".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::PersonalFinance,
                seed_sample_data: false,
            })
            .unwrap();
        storage
    }

    fn find_account_id(storage: &LedgerStorage, account_type: AccountType) -> String {
        storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.account_type == account_type)
            .unwrap()
            .account
            .id
    }

    fn find_account_id_by_code(storage: &LedgerStorage, code: &str) -> String {
        storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == code)
            .unwrap()
            .account
            .id
    }

    fn find_bank_id(storage: &LedgerStorage) -> String {
        storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.account_subtype == AccountSubtype::Bank)
            .unwrap()
            .account
            .id
    }

    #[test]
    fn test_global_palette_search_all_entities() {
        let mut storage = setup_personal_storage();
        let now = Utc::now().to_rfc3339();
        let ar_id = find_account_id(&storage, AccountType::Asset);
        let ap_id = find_account_id(&storage, AccountType::Liability);
        let rev_id = find_account_id(&storage, AccountType::Revenue);
        let bank_id = find_bank_id(&storage);

        storage
            .sqlite
            .execute(
                "INSERT INTO customers (id, name, company_name, email, terms, is_active, created_at)
                 VALUES ('cust-1', 'Zephyr Alpha Client', 'Zephyr Labs', 'alpha@zephyr.test', 'Net 30', 1, ?1)",
                params![now],
            )
            .unwrap();
        storage
            .sqlite
            .execute(
                "INSERT INTO vendors (id, name, company_name, email, terms, is_active, created_at)
                 VALUES ('vend-1', 'Zephyr Hosting', 'Zephyr Cloud Inc', 'billing@zephyr.test', 'Net 15', 1, ?1)",
                params![now],
            )
            .unwrap();
        storage
            .sqlite
            .execute(
                "INSERT INTO invoices (
                    id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                    terms, status, ar_account_id, memo, subtotal_cents, tax_cents, total_cents,
                    amount_paid_cents, balance_due_cents, created_at
                 ) VALUES (
                    'inv-1', 'INV-ZEP-01', 'cust-1', 'Zephyr Alpha Client', '2026-05-01', '2026-05-31',
                    'Net 30', 'OPEN', ?1, 'Zephyr Q2 work', 150000, 0, 150000, 0, 150000, ?2
                 )",
                params![ar_id, now],
            )
            .unwrap();
        storage
            .sqlite
            .execute(
                "INSERT INTO vendor_bills (
                    id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date,
                    terms, status, ap_account_id, memo, total_cents, amount_paid_cents,
                    balance_due_cents, created_at
                 ) VALUES (
                    'bill-1', 'BILL-ZEP-09', 'vend-1', 'Zephyr Hosting', 'REF-Z', '2026-05-02', '2026-05-17',
                    'Net 15', 'OPEN', ?1, 'Zephyr server', 42000, 0, 42000, ?2
                 )",
                params![ap_id, now],
            )
            .unwrap();

        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-ZEP-1".into()),
                entry_date: "2026-05-03".into(),
                memo: "Zephyr retainer payment".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: bank_id,
                        description: "Deposit".into(),
                        debit_cents: 80000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev_id,
                        description: "Income".into(),
                        debit_cents: 0,
                        credit_cents: 80000,
                    },
                ],
            })
            .unwrap();

        let hits = storage.global_palette_search("zephyr", 20).unwrap();
        let types: HashSet<&str> = hits.iter().map(|h| h.entity_type.as_str()).collect();
        assert!(types.contains("CUSTOMER"));
        assert!(types.contains("VENDOR"));
        assert!(types.contains("INVOICE"));
        assert!(types.contains("VENDOR_BILL"));
        assert!(types.contains("JOURNAL_ENTRY"));

        // Account code search is also supported
        let acct_hits = storage.global_palette_search("checking", 10).unwrap();
        assert!(acct_hits.iter().any(|h| h.entity_type == "ACCOUNT"));

        // Case-insensitive + limit enforcement + empty query
        let limited = storage.global_palette_search("ZEPHYR", 2).unwrap();
        assert_eq!(limited.len(), 2);
        assert!(storage.global_palette_search("   ", 10).unwrap().is_empty());
    }

    #[test]
    fn test_receipt_bank_feed_match_and_confirm() {
        let mut storage = setup_personal_storage();
        let bank_id = find_bank_id(&storage);
        let rev_id = find_account_id(&storage, AccountType::Revenue);
        let now = Utc::now().to_rfc3339();

        let je = storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-MATCH-1".into()),
                entry_date: "2026-06-10".into(),
                memo: "Coffee shop receipt".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: bank_id.clone(),
                        description: "Cash".into(),
                        debit_cents: 1250,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev_id,
                        description: "Offset".into(),
                        debit_cents: 0,
                        credit_cents: 1250,
                    },
                ],
            })
            .unwrap();

        storage
            .sqlite
            .execute(
                "INSERT INTO bank_feed_items (
                    id, bank_account_id, fit_id, posted_date, payee_name, memo,
                    amount_cents, trn_type, status, matched_journal_entry_id, created_at
                 ) VALUES
                 ('bf-1', ?1, 'FIT-1', '2026-06-10', 'Blue Bottle Coffee', 'Card purchase', -1250, 'DEBIT', 'MATCHED', ?2, ?3),
                 ('bf-2', ?1, 'FIT-2', '2026-06-12', 'Trader Joes', 'Weekly groceries', -8475, 'DEBIT', 'FOR_REVIEW', NULL, ?3)",
                params![bank_id, je.id, now],
            )
            .unwrap();

        // Attachment with hints in filename
        let att1 = storage
            .add_document_attachment(NewDocumentAttachmentInput {
                entity_type: "RECEIPT".into(),
                entity_id: "inbox".into(),
                file_name: "2026-06-10_blue_bottle_12.50.jpg".into(),
                mime_type: "image/jpeg".into(),
                content_base64: "AAAA".into(),
                notes: "".into(),
            })
            .unwrap();

        // Attachment with hints inside text payload
        let receipt_txt = BASE64.encode("Trader Joes\nDate: 2026-06-11\nTOTAL: $84.75\nThank you!");
        let att2 = storage
            .add_document_attachment(NewDocumentAttachmentInput {
                entity_type: "UNLINKED".into(),
                entity_id: "".into(),
                file_name: "scan001.txt".into(),
                mime_type: "text/plain".into(),
                content_base64: receipt_txt,
                notes: "".into(),
            })
            .unwrap();

        let matches = storage.find_receipt_bank_feed_matches(3, 10).unwrap();
        assert_eq!(matches.len(), 2);
        // Exact date + exact amount + payee match should be ranked #1
        assert_eq!(matches[0].attachment_id, att1.id);
        assert_eq!(matches[0].bank_feed_item_id, "bf-1");
        assert!(matches[0].confidence >= 0.90);

        // Confirm posted match -> links to JOURNAL_ENTRY
        let c1 = storage
            .confirm_receipt_bank_match(&att1.id, "bf-1")
            .unwrap();
        assert_eq!(c1.linked_entity_type, "JOURNAL_ENTRY");
        assert_eq!(c1.linked_entity_id, je.id);

        // Confirm FOR_REVIEW match -> links to BANK_FEED
        let c2 = storage
            .confirm_receipt_bank_match(&att2.id, "bf-2")
            .unwrap();
        assert_eq!(c2.linked_entity_type, "BANK_FEED");
        assert_eq!(c2.linked_entity_id, "bf-2");

        // Confirmed attachments no longer show up as unlinked candidates
        assert!(storage
            .find_receipt_bank_feed_matches(3, 10)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn test_envelope_budget_rollover_and_move_funds() {
        let mut storage = setup_personal_storage();
        let bank_id = find_bank_id(&storage);
        let rev_id = find_account_id(&storage, AccountType::Revenue);
        let groceries_id = find_account_id_by_code(&storage, "6100");
        let dining_id = find_account_id_by_code(&storage, "6200");

        // Month 1 (2026-01): $4,000 income, $350 groceries spent
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-ENV-1".into()),
                entry_date: "2026-01-05".into(),
                memo: "January Paycheck".into(),
                post_immediately: true,
                source_type: Some("PERSONAL_INCOME".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: bank_id.clone(),
                        description: "Paycheck".into(),
                        debit_cents: 400_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev_id.clone(),
                        description: "Salary".into(),
                        debit_cents: 0,
                        credit_cents: 400_000,
                    },
                ],
            })
            .unwrap();

        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-ENV-2".into()),
                entry_date: "2026-01-12".into(),
                memo: "January Groceries".into(),
                post_immediately: true,
                source_type: Some("PERSONAL_EXPENSE".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: groceries_id.clone(),
                        description: "Food".into(),
                        debit_cents: 35_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: bank_id.clone(),
                        description: "Paid".into(),
                        debit_cents: 0,
                        credit_cents: 35_000,
                    },
                ],
            })
            .unwrap();

        // Month 2 (2026-02): $4,000 income, $420 groceries spent
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-ENV-3".into()),
                entry_date: "2026-02-05".into(),
                memo: "February Paycheck".into(),
                post_immediately: true,
                source_type: Some("PERSONAL_INCOME".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: bank_id.clone(),
                        description: "Paycheck".into(),
                        debit_cents: 400_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev_id,
                        description: "Salary".into(),
                        debit_cents: 0,
                        credit_cents: 400_000,
                    },
                ],
            })
            .unwrap();

        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-ENV-4".into()),
                entry_date: "2026-02-14".into(),
                memo: "February Groceries".into(),
                post_immediately: true,
                source_type: Some("PERSONAL_EXPENSE".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: groceries_id.clone(),
                        description: "Food".into(),
                        debit_cents: 42_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: bank_id,
                        description: "Paid".into(),
                        debit_cents: 0,
                        credit_cents: 42_000,
                    },
                ],
            })
            .unwrap();

        let groc = storage
            .upsert_budget_envelope(UpsertBudgetEnvelopeInput {
                id: None,
                name: "Groceries".into(),
                category_account_id: Some(groceries_id),
                monthly_target_cents: 50_000,
                rollover_enabled: true,
                color: Some("#10b981".into()),
                sort_order: Some(0),
            })
            .unwrap();

        let dining = storage
            .upsert_budget_envelope(UpsertBudgetEnvelopeInput {
                id: None,
                name: "Dining Out".into(),
                category_account_id: Some(dining_id),
                monthly_target_cents: 20_000,
                rollover_enabled: false,
                color: None,
                sort_order: Some(1),
            })
            .unwrap();

        // Assign Jan: $500 Groceries, $200 Dining
        storage.assign_envelope_funds(&groc.id, "2026-01", 50_000).unwrap();
        let jan = storage.assign_envelope_funds(&dining.id, "2026-01", 20_000).unwrap();
        assert_eq!(jan.inflow_cents, 400_000);
        assert_eq!(jan.total_assigned_cents, 70_000);
        assert_eq!(jan.ready_to_assign_cents, 330_000);
        let jan_groc = jan.envelopes.iter().find(|e| e.id == groc.id).unwrap();
        assert_eq!(jan_groc.available_cents, 15_000); // 500 - 350

        // Assign Feb: $500 Groceries, $200 Dining
        storage.assign_envelope_funds(&groc.id, "2026-02", 50_000).unwrap();
        storage.assign_envelope_funds(&dining.id, "2026-02", 20_000).unwrap();

        // Move $50 from Groceries -> Dining in Feb
        let feb = storage
            .move_envelope_funds(&groc.id, &dining.id, "2026-02", 5_000)
            .unwrap();

        let feb_groc = feb.envelopes.iter().find(|e| e.id == groc.id).unwrap();
        assert_eq!(feb_groc.rollover_cents, 15_000); // rolled from Jan
        assert_eq!(feb_groc.assigned_cents, 45_000); // 500 - 50
        assert_eq!(feb_groc.spent_cents, 42_000);
        assert_eq!(feb_groc.available_cents, 18_000); // 150 + 450 - 420

        let feb_dining = feb.envelopes.iter().find(|e| e.id == dining.id).unwrap();
        assert_eq!(feb_dining.rollover_cents, 0); // rollover disabled
        assert_eq!(feb_dining.assigned_cents, 25_000); // 200 + 50
        assert_eq!(feb_dining.available_cents, 25_000);

        storage.delete_budget_envelope(&dining.id).unwrap();
        let after_del = storage.get_envelope_budget_month("2026-02").unwrap();
        assert_eq!(after_del.envelopes.len(), 1);
    }

    #[test]
    fn test_recurring_subscriptions_and_price_hike_detection() {
        let mut storage = setup_personal_storage();
        let bank_id = find_bank_id(&storage);
        let sub_exp_id = find_account_id_by_code(&storage, "6600");
        let today = Utc::now().date_naive();
        let now = Utc::now().to_rfc3339();

        // Monthly streaming subscription with price hike: $15.00 -> $18.00 (+20%, +$36/yr)
        let d1 = (today - Duration::days(60)).format("%Y-%m-%d").to_string();
        let d2 = (today - Duration::days(30)).format("%Y-%m-%d").to_string();
        let d3 = today.format("%Y-%m-%d").to_string();

        for (idx, (dt, amt)) in [(d1, 1_500), (d2, 1_500), (d3, 1_800)].iter().enumerate() {
            storage
                .create_journal_entry(NewJournalEntryInput {
                    entry_number: Some(format!("JE-SUB-{}", idx + 1)),
                    entry_date: dt.clone(),
                    memo: "StreamFlix Subscription".into(),
                    post_immediately: true,
                    source_type: Some("PERSONAL_EXPENSE".into()),
                    lines: vec![
                        NewJournalLineInput {
                            account_id: sub_exp_id.clone(),
                            description: "Streaming".into(),
                            debit_cents: *amt,
                            credit_cents: 0,
                        },
                        NewJournalLineInput {
                            account_id: bank_id.clone(),
                            description: "Card".into(),
                            debit_cents: 0,
                            credit_cents: *amt,
                        },
                    ],
                })
                .unwrap();
        }

        // Weekly bank feed subscription (no hike): $10.00/wk -> $520/yr
        let w1 = (today - Duration::days(14)).format("%Y-%m-%d").to_string();
        let w2 = (today - Duration::days(7)).format("%Y-%m-%d").to_string();
        let w3 = today.format("%Y-%m-%d").to_string();
        for (idx, dt) in [w1, w2, w3].iter().enumerate() {
            storage
                .sqlite
                .execute(
                    "INSERT INTO bank_feed_items (
                        id, bank_account_id, fit_id, posted_date, payee_name, memo,
                        amount_cents, trn_type, status, created_at
                     ) VALUES (?1, ?2, ?3, ?4, 'CloudMeal Prep', 'Weekly box', -1000, 'DEBIT', 'FOR_REVIEW', ?5)",
                    params![format!("bf-wk-{idx}"), bank_id, format!("FIT-WK-{idx}"), dt, now],
                )
                .unwrap();
        }

        let report = storage.detect_recurring_subscriptions(120).unwrap();
        assert_eq!(report.total_subscriptions, 2);
        assert_eq!(report.price_hike_count, 1);

        let streamflix = report
            .subscriptions
            .iter()
            .find(|s| s.merchant_key.contains("streamflix"))
            .unwrap();
        assert_eq!(streamflix.cadence, "MONTHLY");
        assert_eq!(streamflix.previous_amount_cents, 1_500);
        assert_eq!(streamflix.latest_amount_cents, 1_800);
        assert_eq!(streamflix.annual_cost_cents, 21_600);
        assert!(streamflix.price_hike_detected);
        assert!((streamflix.price_hike_pct - 20.0).abs() < 0.01);
        assert_eq!(streamflix.extra_annual_cost_cents, 3_600);

        let meal = report
            .subscriptions
            .iter()
            .find(|s| s.merchant_key.contains("cloudmeal"))
            .unwrap();
        assert_eq!(meal.cadence, "WEEKLY");
        assert_eq!(meal.annual_cost_cents, 52_000);
        assert!(!meal.price_hike_detected);
        assert_eq!(report.total_annual_cost_cents, 73_600);
        assert_eq!(report.total_extra_annual_cost_cents, 3_600);
    }

    #[test]
    fn test_simulate_fire_projection_math() {
        let res = simulate_fire_projection(FireSimulationInput {
            current_age: 30,
            target_retirement_age: 55,
            current_portfolio_cents: 10_000_000, // $100,000
            annual_contribution_cents: 2_000_000, // $20,000/yr
            annual_expenses_cents: 4_000_000,     // $40,000/yr
            expected_annual_return_pct: 7.0,
            inflation_rate_pct: 2.0,
            safe_withdrawal_rate_pct: 4.0,
        })
        .unwrap();

        assert_eq!(res.fire_number_cents, 100_000_000); // $1,000,000
        assert_eq!(res.lean_fire_cents, 75_000_000);    // $750,000
        assert_eq!(res.fat_fire_cents, 150_000_000);    // $1,500,000
        assert_eq!(res.safe_monthly_withdrawal_at_target_cents, 333_333); // $3,333.33
        assert!(res.coast_fire_cents > 29_000_000 && res.coast_fire_cents < 32_000_000);
        assert!(res.years_to_fire.is_some());
        // With Fisher real return ((1.07 / 1.02) - 1 ≈ 4.902%) and end-of-year $20k contributions:
        // year 21 is ~$979k (< $1M) and year 22 is ~$1.047M (>= $1M).
        let ytf = res.years_to_fire.unwrap();
        assert_eq!(ytf, 22);
        assert!(res.projections[20].ending_balance_cents < 100_000_000);
        assert!(res.projections[21].ending_balance_cents >= 100_000_000);
        assert_eq!(res.projected_fire_age, Some(30 + ytf));
        assert!(res.projections.len() >= 50);

        // Already at FIRE
        let done = simulate_fire_projection(FireSimulationInput {
            current_age: 40,
            target_retirement_age: 65,
            current_portfolio_cents: 120_000_000,
            annual_contribution_cents: 0,
            annual_expenses_cents: 4_000_000,
            expected_annual_return_pct: 6.0,
            inflation_rate_pct: 2.0,
            safe_withdrawal_rate_pct: 4.0,
        })
        .unwrap();
        assert_eq!(done.years_to_fire, Some(0));
        assert_eq!(done.projected_fire_age, Some(40));

        // Validation error on zero SWR
        assert!(simulate_fire_projection(FireSimulationInput {
            current_age: 30,
            target_retirement_age: 65,
            current_portfolio_cents: 0,
            annual_contribution_cents: 1_000_000,
            annual_expenses_cents: 4_000_000,
            expected_annual_return_pct: 7.0,
            inflation_rate_pct: 2.0,
            safe_withdrawal_rate_pct: 0.0,
        })
        .is_err());
    }
}
