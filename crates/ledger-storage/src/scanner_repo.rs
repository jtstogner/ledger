use crate::{bank_sync::mask_secret, LedgerStorage};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{NaiveDate, Utc};
use flate2::read::ZlibDecoder;
use ledger_core::{AccountType, LedgerError, LedgerResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannerSettings {
    pub ai_provider: String, // "LOCAL", "GEMINI", "OPENAI"
    pub model_name: String,
    pub has_api_key: bool,
    pub api_key_masked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveScannerSettingsInput {
    pub ai_provider: String,
    pub api_key: String, // empty = keep existing unless cleared
    pub clear_api_key: bool,
    pub model_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReceiptInput {
    pub file_name: String,
    pub mime_type: String,
    pub content_base64: String,
    pub use_ai_if_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedReceiptDraft {
    pub file_name: String,
    pub extraction_method: String, // "LOCAL_TEXT", "LOCAL_PDF", "GEMINI_VISION", "OPENAI_VISION"
    pub confidence: String,        // "HIGH", "MEDIUM", "LOW"
    pub vendor_or_payee: String,
    pub transaction_date: String,
    pub doc_number: String,
    pub subtotal_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub suggested_account_id: Option<String>,
    pub suggested_account_name: Option<String>,
    pub memo: String,
    pub raw_text_excerpt: String,
    pub warnings: Vec<String>,
}

fn extract_text_from_pdf_bytes(bytes: &[u8]) -> String {
    let mut chunks: Vec<String> = Vec::new();
    // 1. Decompress FlateDecode / zlib streams
    let mut pos = 0usize;
    while let Some(idx) = find_subslice(&bytes[pos..], b"stream") {
        let stream_start = pos + idx + 6;
        let mut data_start = stream_start;
        if data_start < bytes.len() && bytes[data_start] == b'\r' {
            data_start += 1;
        }
        if data_start < bytes.len() && bytes[data_start] == b'\n' {
            data_start += 1;
        }
        if let Some(end_rel) = find_subslice(&bytes[data_start..], b"endstream") {
            let stream_data = &bytes[data_start..data_start + end_rel];
            let mut dec = ZlibDecoder::new(stream_data);
            let mut decompressed = Vec::new();
            if dec.read_to_end(&mut decompressed).is_ok() && !decompressed.is_empty() {
                collect_pdf_operators_text(&decompressed, &mut chunks);
            } else {
                collect_pdf_operators_text(stream_data, &mut chunks);
            }
            pos = data_start + end_rel + 9;
        } else {
            break;
        }
    }

    if chunks.is_empty() {
        collect_pdf_operators_text(bytes, &mut chunks);
    }
    chunks.join("\n")
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn collect_pdf_operators_text(data: &[u8], out: &mut Vec<String>) {
    let text = String::from_utf8_lossy(data);
    let mut in_paren = false;
    let mut escaped = false;
    let mut current = String::new();

    for ch in text.chars() {
        if in_paren {
            if escaped {
                match ch {
                    'n' => current.push('\n'),
                    'r' => current.push(' '),
                    't' => current.push(' '),
                    _ => current.push(ch),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == ')' {
                let cleaned = current.trim().to_string();
                if cleaned.chars().any(|c| c.is_ascii_alphanumeric()) && cleaned.len() >= 2 {
                    out.push(cleaned);
                }
                current.clear();
                in_paren = false;
            } else {
                current.push(ch);
            }
        } else if ch == '(' {
            in_paren = true;
        }
    }
}

fn parse_money_tokens_cents(line: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' || chars[i].is_ascii_digit() {
            let start = if chars[i] == '$' { i + 1 } else { i };
            let mut j = start;
            let mut num = String::new();
            let mut dots = 0;
            let mut post_dot_digits = 0;
            while j < chars.len() {
                let c = chars[j];
                if c.is_ascii_digit() {
                    num.push(c);
                    if dots == 1 {
                        post_dot_digits += 1;
                    }
                } else if c == ',' && dots == 0 {
                    // skip thousands separator
                } else if c == '.' && dots == 0 {
                    num.push('.');
                    dots += 1;
                } else {
                    break;
                }
                j += 1;
            }
            if dots == 1 && (1..=2).contains(&post_dot_digits) {
                if let Ok(val) = num.parse::<f64>() {
                    if val > 0.0 && val < 10_000_000.0 {
                        out.push((val * 100.0).round() as i64);
                    }
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

fn extract_date_iso(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let t = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '-' && c != '/');
        if t.len() == 10 && t.chars().nth(4) == Some('-') && t.chars().nth(7) == Some('-') {
            if NaiveDate::parse_from_str(t, "%Y-%m-%d").is_ok() {
                return Some(t.to_string());
            }
        }
        if t.contains('/') {
            let parts: Vec<&str> = t.split('/').collect();
            if parts.len() == 3 {
                if let (Ok(m), Ok(d), Ok(mut y)) = (
                    parts[0].parse::<u32>(),
                    parts[1].parse::<u32>(),
                    parts[2].parse::<i32>(),
                ) {
                    if y < 100 {
                        y += 2000;
                    }
                    if let Some(nd) = NaiveDate::from_ymd_opt(y, m, d) {
                        return Some(nd.format("%Y-%m-%d").to_string());
                    }
                }
            }
        }
    }
    None
}

fn parse_receipt_text_locally(text: &str, file_name: &str) -> (String, String, String, i64, i64, i64) {
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let fallback_vendor = file_name
        .split('.')
        .next()
        .unwrap_or("Receipt")
        .replace(['_', '-'], " ")
        .trim()
        .to_string();

    let vendor = lines
        .iter()
        .find(|l| {
            let lower = l.to_lowercase();
            !lower.starts_with("receipt")
                && !lower.starts_with("invoice")
                && !lower.starts_with("bill")
                && !lower.starts_with("date")
                && l.chars().any(|c| c.is_ascii_alphabetic())
                && l.len() >= 3
        })
        .cloned()
        .unwrap_or(fallback_vendor);

    let tx_date = extract_date_iso(text).unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());

    let mut doc_number = String::new();
    for line in &lines {
        let lower = line.to_lowercase();
        if lower.contains("inv") || lower.contains("receipt") || lower.contains('#') {
            for tok in line.split_whitespace() {
                let cleaned = tok.trim_start_matches('#').trim_matches(|c: char| {
                    !c.is_ascii_alphanumeric() && c != '-'
                });
                if cleaned.len() >= 3
                    && cleaned.chars().any(|c| c.is_ascii_digit())
                    && !cleaned.contains('$')
                    && !cleaned.contains('.')
                    && !cleaned.contains('/')
                {
                    doc_number = cleaned.to_string();
                    break;
                }
            }
        }
        if !doc_number.is_empty() {
            break;
        }
    }

    let mut total_cents = 0i64;
    let mut subtotal_cents = 0i64;
    let mut tax_cents = 0i64;
    let mut max_amount_cents = 0i64;

    for line in &lines {
        let lower = line.to_lowercase();
        let amts = parse_money_tokens_cents(line);
        if let Some(&last_amt) = amts.last() {
            max_amount_cents = max_amount_cents.max(last_amt);
            if lower.contains("subtotal") || lower.contains("sub-total") {
                subtotal_cents = last_amt;
            } else if lower.contains("tax") && !lower.contains("pretax") {
                tax_cents = last_amt;
            } else if lower.contains("total")
                || lower.contains("amount due")
                || lower.contains("balance due")
                || lower.contains("grand total")
            {
                total_cents = last_amt.max(total_cents);
            }
        }
    }

    if total_cents == 0 {
        total_cents = max_amount_cents;
    }
    if subtotal_cents == 0 && total_cents > 0 {
        subtotal_cents = (total_cents - tax_cents).max(0);
    }

    (vendor, tx_date, doc_number, subtotal_cents, tax_cents, total_cents)
}

impl LedgerStorage {
    pub fn get_scanner_settings(&self) -> LedgerResult<ScannerSettings> {
        let row = self
            .sqlite
            .query_row(
                "SELECT ai_provider, api_key, model_name FROM scanner_settings WHERE id = 'default'",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        match row {
            Some((provider, key, model)) => Ok(ScannerSettings {
                ai_provider: provider,
                model_name: model,
                has_api_key: !key.trim().is_empty(),
                api_key_masked: mask_secret(&key),
            }),
            None => Ok(ScannerSettings {
                ai_provider: "LOCAL".to_string(),
                model_name: "gemini-2.5-flash".to_string(),
                has_api_key: false,
                api_key_masked: "(none)".to_string(),
            }),
        }
    }

    pub fn save_scanner_settings(
        &mut self,
        input: SaveScannerSettingsInput,
    ) -> LedgerResult<ScannerSettings> {
        let existing_key: String = self
            .sqlite
            .query_row(
                "SELECT api_key FROM scanner_settings WHERE id = 'default'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .unwrap_or_default();

        let next_key = if input.clear_api_key {
            String::new()
        } else if !input.api_key.trim().is_empty() {
            input.api_key.trim().to_string()
        } else {
            existing_key
        };

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO scanner_settings (id, ai_provider, api_key, model_name, updated_at)
                 VALUES ('default', ?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                   ai_provider = excluded.ai_provider,
                   api_key = excluded.api_key,
                   model_name = excluded.model_name,
                   updated_at = excluded.updated_at",
                params![
                    input.ai_provider.trim().to_uppercase(),
                    next_key,
                    input.model_name.trim(),
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.get_scanner_settings()
    }

    fn suggest_expense_account(&self, context: &str) -> (Option<String>, Option<String>) {
        let lower = context.to_lowercase();
        let Ok(accounts) = self.list_accounts_with_balances(false, None) else {
            return (None, None);
        };
        let expense_accounts: Vec<_> = accounts
            .into_iter()
            .filter(|a| {
                matches!(
                    a.account.account_type,
                    AccountType::Expense
                )
            })
            .collect();

        let keywords: [(&[&str], &[&str]); 7] = [
            (&["aws", "cloud", "github", "adobe", "saas", "software", "hosting"], &["software", "cloud", "subscriptions", "tech"]),
            (&["grocery", "whole foods", "trader", "kroger", "aldi", "food", "restaurant", "cafe"], &["groceries", "dining", "meals", "food"]),
            (&["uber", "lyft", "shell", "chevron", "exxon", "fuel", "airline", "hotel", "delta"], &["travel", "auto", "transportation"]),
            (&["electric", "water", "comcast", "verizon", "att", "fiber", "internet", "utility"], &["utilities", "internet", "phone"]),
            (&["rent", "lease", "property"], &["rent", "housing", "lease"]),
            (&["home depot", "lowes", "staples", "office depot", "amazon", "supplies"], &["supplies", "office"]),
            (&["contractor", "consulting", "design", "legal", "cpa"], &["contractor", "professional", "legal"]),
        ];

        for (hay_keys, acct_keys) in keywords {
            if hay_keys.iter().any(|k| lower.contains(k)) {
                if let Some(found) = expense_accounts.iter().find(|a| {
                    let an = a.account.name.to_lowercase();
                    acct_keys.iter().any(|ak| an.contains(ak))
                }) {
                    return (Some(found.account.id.clone()), Some(found.account.name.clone()));
                }
            }
        }

        if let Some(first) = expense_accounts.first() {
            return (Some(first.account.id.clone()), Some(first.account.name.clone()));
        }
        (None, None)
    }

    fn try_ai_vision_extract(
        &self,
        provider: &str,
        api_key: &str,
        model: &str,
        mime_type: &str,
        clean_b64: &str,
    ) -> Option<(String, String, String, i64, i64, i64, String)> {
        let prompt = "Extract receipt/bill data and respond ONLY with raw JSON: {\"vendor\": string, \"date\": \"YYYY-MM-DD\", \"doc_number\": string, \"subtotal_cents\": integer, \"tax_cents\": integer, \"total_cents\": integer, \"memo\": string}";

        if provider == "GEMINI" {
            let mdl = if model.is_empty() {
                "gemini-2.5-flash"
            } else {
                model
            };
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{mdl}:generateContent?key={api_key}"
            );
            let payload = json!({
                "contents": [{
                    "parts": [
                        {"text": prompt},
                        {"inline_data": {"mime_type": mime_type, "data": clean_b64}}
                    ]
                }]
            });
            let resp = ureq::post(&url)
                .header("Content-Type", "application/json")
                .send(payload.to_string().as_str())
                .ok()?;
            let body = resp.into_body().read_to_string().ok()?;
            let val: Value = serde_json::from_str(&body).ok()?;
            let txt = val["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()?
                .trim();
            return parse_ai_json_block(txt);
        } else if provider == "OPENAI" {
            let mdl = if model.is_empty() { "gpt-4o-mini" } else { model };
            let data_url = format!("data:{mime_type};base64,{clean_b64}");
            let payload = json!({
                "model": mdl,
                "messages": [{
                    "role": "user",
                    "content": [
                        {"type": "text", "text": prompt},
                        {"type": "image_url", "image_url": {"url": data_url}}
                    ]
                }],
                "max_tokens": 350
            });
            let resp = ureq::post("https://api.openai.com/v1/chat/completions")
                .header("Content-Type", "application/json")
                .header("Authorization", &format!("Bearer {api_key}"))
                .send(payload.to_string().as_str())
                .ok()?;
            let body = resp.into_body().read_to_string().ok()?;
            let val: Value = serde_json::from_str(&body).ok()?;
            let txt = val["choices"][0]["message"]["content"].as_str()?.trim();
            return parse_ai_json_block(txt);
        }
        None
    }

    pub fn parse_receipt_content(
        &self,
        input: ScanReceiptInput,
    ) -> LedgerResult<ScannedReceiptDraft> {
        let clean_b64 = input
            .content_base64
            .split(',')
            .next_back()
            .unwrap_or(&input.content_base64)
            .trim();
        let bytes = BASE64
            .decode(clean_b64)
            .map_err(|e| LedgerError::Validation(format!("Invalid base64 attachment: {e}")))?;

        let mut warnings = Vec::new();

        // Check optional AI Vision extraction if user configured a key
        if input.use_ai_if_configured {
            if let Ok(Some((provider, api_key, model))) = self
                .sqlite
                .query_row(
                    "SELECT ai_provider, api_key, model_name FROM scanner_settings WHERE id = 'default'",
                    [],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
                )
                .optional()
            {
                if !api_key.trim().is_empty() && (provider == "GEMINI" || provider == "OPENAI") {
                    if let Some((vendor, date, doc_num, sub, tax, total, memo)) = self
                        .try_ai_vision_extract(
                            &provider,
                            &api_key,
                            &model,
                            &input.mime_type,
                            clean_b64,
                        )
                    {
                        let (acct_id, acct_name) =
                            self.suggest_expense_account(&format!("{} {}", vendor, memo));
                        return Ok(ScannedReceiptDraft {
                            file_name: input.file_name,
                            extraction_method: format!("{}_VISION", provider),
                            confidence: "HIGH".to_string(),
                            vendor_or_payee: vendor,
                            transaction_date: date,
                            doc_number: doc_num,
                            subtotal_cents: sub,
                            tax_cents: tax,
                            total_cents: total,
                            suggested_account_id: acct_id,
                            suggested_account_name: acct_name,
                            memo,
                            raw_text_excerpt: "Extracted via configured AI Vision OCR".to_string(),
                            warnings,
                        });
                    } else {
                        warnings.push(
                            "AI Vision OCR request failed or returned non-JSON; fell back to local extractor."
                                .to_string(),
                        );
                    }
                }
            }
        }

        // Local offline parser (supports PDF text streams + UTF-8 text/HTML/CSV/EML receipts)
        let is_pdf = input.file_name.to_lowercase().ends_with(".pdf")
            || input.mime_type.to_lowercase().contains("pdf")
            || bytes.starts_with(b"%PDF");

        let (method, text) = if is_pdf {
            ("LOCAL_PDF", extract_text_from_pdf_bytes(&bytes))
        } else if input.mime_type.starts_with("image/") {
            (
                "LOCAL_IMAGE_FALLBACK",
                String::new(),
            )
        } else {
            (
                "LOCAL_TEXT",
                String::from_utf8_lossy(&bytes).to_string(),
            )
        };

        if text.trim().is_empty() {
            warnings.push(
                if input.mime_type.starts_with("image/") {
                    "Raster image uploaded without an AI Vision API key — enter or verify amount/vendor manually (or add a Gemini/OpenAI key in OCR Settings).".to_string()
                } else {
                    "No selectable text layer found in PDF (scanned image PDF) — please verify amount & payee below.".to_string()
                }
            );
        }

        let (vendor, tx_date, doc_number, subtotal_cents, tax_cents, total_cents) =
            parse_receipt_text_locally(&text, &input.file_name);

        let (acct_id, acct_name) =
            self.suggest_expense_account(&format!("{} {}", vendor, text));

        let confidence = if total_cents > 0 && !text.trim().is_empty() {
            "HIGH"
        } else if !text.trim().is_empty() {
            "MEDIUM"
        } else {
            "LOW"
        };

        let excerpt: String = text.chars().take(400).collect();
        let memo = format!("Scanned from {}", input.file_name);

        Ok(ScannedReceiptDraft {
            file_name: input.file_name,
            extraction_method: method.to_string(),
            confidence: confidence.to_string(),
            vendor_or_payee: vendor,
            transaction_date: tx_date,
            doc_number,
            subtotal_cents,
            tax_cents,
            total_cents,
            suggested_account_id: acct_id,
            suggested_account_name: acct_name,
            memo,
            raw_text_excerpt: excerpt,
            warnings,
        })
    }
}

fn parse_ai_json_block(txt: &str) -> Option<(String, String, String, i64, i64, i64, String)> {
    let start = txt.find('{')?;
    let end = txt.rfind('}')?;
    let val: Value = serde_json::from_str(&txt[start..=end]).ok()?;
    let vendor = val["vendor"].as_str().unwrap_or("Vendor").to_string();
    let date = val["date"]
        .as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());
    let doc_number = val["doc_number"].as_str().unwrap_or("").to_string();
    let subtotal_cents = val["subtotal_cents"].as_i64().unwrap_or(0);
    let tax_cents = val["tax_cents"].as_i64().unwrap_or(0);
    let total_cents = val["total_cents"].as_i64().unwrap_or(subtotal_cents + tax_cents);
    let memo = val["memo"].as_str().unwrap_or("Scanned receipt").to_string();
    Some((
        vendor,
        date,
        doc_number,
        subtotal_cents,
        tax_cents,
        total_cents,
        memo,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_local_receipt_scanner_extracts_vendor_date_and_totals() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Scanner Co".to_string(),
                legal_name: "Scanner Co".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();

        let receipt = "AWS Cloud Services\nInvoice #INV-99812\nDate: 11/14/2026\nSubtotal $120.00\nTax $9.60\nGrand Total: $129.60\n";
        let draft = storage
            .parse_receipt_content(ScanReceiptInput {
                file_name: "aws_nov.txt".to_string(),
                mime_type: "text/plain".to_string(),
                content_base64: BASE64.encode(receipt.as_bytes()),
                use_ai_if_configured: false,
            })
            .unwrap();

        assert_eq!(draft.confidence, "HIGH");
        assert_eq!(draft.vendor_or_payee, "AWS Cloud Services");
        assert_eq!(draft.transaction_date, "2026-11-14");
        assert_eq!(draft.doc_number, "INV-99812");
        assert_eq!(draft.subtotal_cents, 12_000);
        assert_eq!(draft.tax_cents, 960);
        assert_eq!(draft.total_cents, 12_960);
        assert!(draft.suggested_account_id.is_some());
    }
}
