use crate::bank_sync::mask_secret;
use crate::scanner_repo::ScanReceiptInput;
use crate::LedgerStorage;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::{NaiveDate, Utc};
use flate2::read::ZlibDecoder;
use ledger_core::{
    validate_iso_date, AcceptBankFeedItemInput, AccountingBasis, AccountSubtype, AccountType,
    LedgerError, LedgerResult, NewBankFeedRuleInput, NewCustomerInput, NewInvoiceInput,
    NewInvoiceLineInput, NewJournalEntryInput, NewJournalLineInput, NewVendorBillInput,
    NewVendorBillLineInput, NewVendorInput, ReportEngine,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

const DEFAULT_CONFIG_ID: &str = "default";
const DEFAULT_PROVIDER: &str = "gemini";
const DEFAULT_PERSONA: &str = "BOOKKEEPER";
const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
const HTTP_TIMEOUT_SECS: u64 = 45;

// ============================================================================
// Public DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmProviderConfigSummary {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key_masked: String,
    pub has_api_key: bool,
    pub temperature: f64,
    pub privacy_redact_pii: bool,
    pub local_only_lock: bool,
    pub offline_mode: bool,
    pub default_persona: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveLlmProviderConfigInput {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub temperature: f64,
    pub privacy_redact_pii: bool,
    pub local_only_lock: bool,
    pub offline_mode: bool,
    pub default_persona: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConnectionTestResult {
    pub ok: bool,
    pub provider: String,
    pub model: String,
    pub message: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LlmModelOption {
    pub id: String,
    pub display_name: String,
    pub provider: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ListLlmModelsInput {
    pub provider: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub local_only_lock: Option<bool>,
    pub offline_mode: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListLlmModelsResult {
    pub provider: String,
    pub endpoint: String,
    pub models: Vec<LlmModelOption>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSessionSummary {
    pub id: String,
    pub title: String,
    pub persona: String,
    pub message_count: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMessageRecord {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub tool_calls_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProposal {
    pub id: String,
    pub session_id: Option<String>,
    pub proposal_type: String,
    pub title: String,
    pub summary: String,
    pub confidence: f64,
    pub payload_json: String,
    pub status: String,
    pub review_note: Option<String>,
    pub created_at: String,
    pub reviewed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmProviderVaultEntry {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key_masked: String,
    pub has_api_key: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentChatAttachment {
    pub file_name: String,
    pub mime_type: String,
    #[serde(default)]
    pub text_content: Option<String>,
    #[serde(default)]
    pub base64_data: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentChatInput {
    pub session_id: Option<String>,
    pub persona: Option<String>,
    pub message: String,
    pub include_live_context: bool,
    #[serde(default)]
    pub enable_tool_loop: Option<bool>,
    #[serde(default)]
    pub attachments: Option<Vec<AgentChatAttachment>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentChatResponse {
    pub session_id: String,
    pub assistant_message: AgentMessageRecord,
    pub tools_used: Vec<String>,
    pub proposals_created: Vec<AgentProposal>,
    pub used_offline_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthEndAuditFinding {
    pub severity: String,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub suggested_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthEndAuditReport {
    pub as_of_date: String,
    pub health_score: i64,
    pub findings: Vec<MonthEndAuditFinding>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCustomPrompt {
    pub id: String,
    pub title: String,
    pub persona: String,
    pub prompt_text: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveAgentPromptInput {
    pub id: Option<String>,
    pub title: String,
    pub persona: String,
    pub prompt_text: String,
}

#[derive(Debug, Clone)]
struct LlmProviderConfigInternal {
    provider: String,
    base_url: String,
    model: String,
    api_key: String,
    temperature: f64,
    privacy_redact_pii: bool,
    local_only_lock: bool,
    offline_mode: bool,
    default_persona: String,
}

#[derive(Debug, Clone)]
pub struct PreparedLlmCall {
    cfg: LlmProviderConfigInternal,
    system_prompt: String,
    user_prompt: String,
    image: Option<(String, String)>, // (mime_type, clean_base64)
}

#[derive(Debug, Clone)]
pub struct PreparedAgentChatTurn {
    pub session_id: String,
    pub persona: String,
    pub msg: String,
    pub tools_used: Vec<String>,
    pub context_snapshot: Value,
    pub audit_report_opt: Option<MonthEndAuditReport>,
    pub remote_call: Option<PreparedLlmCall>,
}

#[derive(Debug, Clone)]
pub struct PreparedListLlmModels {
    early_result: Option<ListLlmModelsResult>,
    provider: String,
    endpoint: String,
    api_key: String,
}

#[derive(Debug, Clone)]
pub struct PreparedConnectionTest {
    early_result: Option<LlmConnectionTestResult>,
    provider: String,
    model: String,
    endpoint: String,
    pub call: Option<PreparedLlmCall>,
}

#[derive(Debug, Clone)]
pub struct PreparedBankFeedCategorization {
    items: Vec<ledger_core::BankFeedItem>,
    accounts: Vec<ledger_core::AccountWithBalance>,
    pub remote_call: Option<PreparedLlmCall>,
}

#[derive(Debug, Clone)]
pub struct PreparedReceiptVisionExtraction {
    file_name: String,
    mime_type: String,
    clean_b64: String,
    today: String,
    provider_name: String,
    accounts: Vec<ledger_core::AccountWithBalance>,
    pub remote_call: Option<PreparedLlmCall>,
}

// ============================================================================
// Public Security & Privacy Helpers
// ============================================================================

/// Returns `true` only when `url` uses `http://` or `https://` and targets
/// `localhost`, `127.0.0.1`, or `[::1]`.
pub fn is_local_endpoint_url(url: &str) -> bool {
    let trimmed = url.trim();
    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else {
        // Case-insensitive scheme check
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("http://") {
            &trimmed[7..]
        } else if lower.starts_with("https://") {
            &trimmed[8..]
        } else {
            return false;
        }
    };

    // Strip path/query/fragment to isolate authority
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];

    // Reject userinfo bypasses like http://localhost@evil.com
    if authority.contains('@') {
        return false;
    }

    if let Some(after_bracket) = authority.strip_prefix("[::1]") {
        return after_bracket.is_empty()
            || after_bracket
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    }

    let (host, port_opt) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };

    if let Some(port) = port_opt {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
    }

    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}

/// Redacts SSNs, EINs, 13–19 digit account/card numbers, and email addresses
/// from text before sending prompts or context to cloud LLM providers.
pub fn redact_pii(text: &str) -> String {
    let s1 = redact_emails(text);
    let s2 = redact_ssns(&s1);
    let s3 = redact_eins(&s2);
    redact_card_or_account_numbers(&s3)
}

fn is_email_local_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-')
}

fn is_email_domain_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '-')
}

fn redact_emails(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        if bytes[i].is_ascii() && is_email_local_char(bytes[i] as char) {
            // Check boundary before local part
            let prev_is_email = i > 0 && is_email_local_char(bytes[i - 1] as char);
            if !prev_is_email {
                let start = i;
                let mut j = i;
                while j < len && bytes[j].is_ascii() && is_email_local_char(bytes[j] as char) {
                    j += 1;
                }
                if j > start && j < len && bytes[j] == b'@' {
                    let mut k = j + 1;
                    while k < len && bytes[k].is_ascii() && is_email_domain_char(bytes[k] as char) {
                        k += 1;
                    }
                    let domain = &input[j + 1..k];
                    if let Some(dot_pos) = domain.rfind('.') {
                        let tld = &domain[dot_pos + 1..];
                        let label_ok = dot_pos > 0
                            && !domain.starts_with('.')
                            && !domain.contains("..")
                            && tld.len() >= 2
                            && tld.len() <= 24
                            && tld.chars().all(|c| c.is_ascii_alphabetic());
                        let next_ok = k == len || !bytes[k].is_ascii_alphanumeric();
                        if label_ok && next_ok {
                            out.push_str("[REDACTED_EMAIL]");
                            i = k;
                            continue;
                        }
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn is_digit_or_alnum_boundary(bytes: &[u8], idx: usize) -> bool {
    idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric()
}

fn is_end_boundary(bytes: &[u8], idx: usize) -> bool {
    idx >= bytes.len() || !bytes[idx].is_ascii_alphanumeric()
}

fn all_ascii_digits(slice: &[u8]) -> bool {
    slice.iter().all(|b| b.is_ascii_digit())
}

fn redact_ssns(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        // XXX-XX-XXXX (11 bytes)
        if i + 11 <= len
            && is_digit_or_alnum_boundary(bytes, i)
            && is_end_boundary(bytes, i + 11)
            && bytes[i + 3] == b'-'
            && bytes[i + 6] == b'-'
            && all_ascii_digits(&bytes[i..i + 3])
            && all_ascii_digits(&bytes[i + 4..i + 6])
            && all_ascii_digits(&bytes[i + 7..i + 11])
            && !(i + 12 <= len && bytes[i + 11] == b'-')
            && !(i > 0 && bytes[i - 1] == b'-')
        {
            out.push_str("[REDACTED_SSN]");
            i += 11;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn redact_eins(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        // XX-XXXXXXX (10 bytes)
        if i + 10 <= len
            && is_digit_or_alnum_boundary(bytes, i)
            && is_end_boundary(bytes, i + 10)
            && bytes[i + 2] == b'-'
            && all_ascii_digits(&bytes[i..i + 2])
            && all_ascii_digits(&bytes[i + 3..i + 10])
            && !(i + 11 <= len && bytes[i + 10] == b'-')
            && !(i > 0 && bytes[i - 1] == b'-')
        {
            out.push_str("[REDACTED_EIN]");
            i += 10;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn redact_card_or_account_numbers(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        if bytes[i].is_ascii_digit() && is_digit_or_alnum_boundary(bytes, i) {
            let mut j = i;
            let mut digits = 0usize;
            while j < len {
                if bytes[j].is_ascii_digit() {
                    digits += 1;
                    j += 1;
                } else if (bytes[j] == b' ' || bytes[j] == b'-')
                    && j + 1 < len
                    && bytes[j + 1].is_ascii_digit()
                {
                    j += 1;
                } else {
                    break;
                }
            }
            if (13..=19).contains(&digits) && is_end_boundary(bytes, j) {
                out.push_str("[REDACTED_ACCOUNT]");
                i = j;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

// ============================================================================
// Provider & Formatting Helpers
// ============================================================================

fn default_base_url_for_provider(provider: &str) -> Option<&'static str> {
    match provider {
        "gemini" => Some("https://generativelanguage.googleapis.com"),
        "openai" => Some("https://api.openai.com/v1"),
        "anthropic" => Some("https://api.anthropic.com/v1"),
        "bedrock" => Some("https://bedrock-runtime.us-east-1.amazonaws.com"),
        "xai" => Some("https://api.x.ai/v1"),
        "openrouter" => Some("https://openrouter.ai/api/v1"),
        "groq" => Some("https://api.groq.com/openai/v1"),
        "mistral" => Some("https://api.mistral.ai/v1"),
        "deepseek" => Some("https://api.deepseek.com/v1"),
        "together" => Some("https://api.together.xyz/v1"),
        "fireworks" => Some("https://api.fireworks.ai/inference/v1"),
        "cohere" => Some("https://api.cohere.com/compatibility/v1"),
        "cerebras" => Some("https://api.cerebras.ai/v1"),
        "huggingface" => Some("https://router.huggingface.co/v1"),
        "ollama" => Some(DEFAULT_OLLAMA_URL),
        "lmstudio" => Some("http://localhost:1234/v1"),
        "llamacpp" => Some("http://localhost:8080/v1"),
        "openai_compatible" => None,
        _ => None,
    }
}

fn normalize_bedrock_base_url(base_url: &str) -> String {
    let trimmed = base_url.trim();
    if trimmed.is_empty() {
        return "https://bedrock-runtime.us-east-1.amazonaws.com".to_string();
    }
    if !trimmed.contains("://")
        && !trimmed.contains(['/', ' '])
        && trimmed
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && trimmed.matches('-').count() >= 2
    {
        return format!("https://bedrock-runtime.{trimmed}.amazonaws.com");
    }
    normalize_base_url(
        trimmed,
        "https://bedrock-runtime.us-east-1.amazonaws.com",
        &["/chat/completions", "/models", "/foundation-models"],
    )
}

fn is_bedrock_openai_compat_url(base: &str) -> bool {
    let lower = base.to_ascii_lowercase();
    lower.contains("bedrock-mantle.") || lower.ends_with("/openai/v1") || lower.ends_with("/v1")
}

fn bedrock_control_plane_base(runtime_base: &str) -> String {
    if let Some(rest) = runtime_base.strip_prefix("https://bedrock-runtime.") {
        format!("https://bedrock.{rest}")
    } else if let Some(rest) = runtime_base.strip_prefix("http://bedrock-runtime.") {
        format!("http://bedrock.{rest}")
    } else {
        runtime_base.to_string()
    }
}

fn encode_bedrock_model_segment(model: &str) -> String {
    model
        .trim()
        .replace(':', "%3A")
        .replace('/', "%2F")
        .replace(' ', "%20")
}

fn bedrock_image_format_from_mime(mime: &str) -> &'static str {
    let lower = mime.to_ascii_lowercase();
    if lower.contains("jpeg") || lower.contains("jpg") {
        "jpeg"
    } else if lower.contains("gif") {
        "gif"
    } else if lower.contains("webp") {
        "webp"
    } else {
        "png"
    }
}

fn is_openai_chat_provider(provider: &str) -> bool {
    matches!(
        provider,
        "openai"
            | "xai"
            | "openrouter"
            | "groq"
            | "mistral"
            | "deepseek"
            | "together"
            | "fireworks"
            | "cohere"
            | "cerebras"
            | "huggingface"
            | "lmstudio"
            | "llamacpp"
            | "openai_compatible"
    )
}

fn normalize_provider(raw: &str) -> LedgerResult<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "gemini" | "google" => Ok("gemini".to_string()),
        "openai" => Ok("openai".to_string()),
        "anthropic" | "claude" => Ok("anthropic".to_string()),
        "bedrock" | "amazon_bedrock" | "amazon-bedrock" | "aws_bedrock" | "aws-bedrock"
        | "aws" => Ok("bedrock".to_string()),
        "xai" | "x.ai" | "grok" => Ok("xai".to_string()),
        "openrouter" | "open-router" => Ok("openrouter".to_string()),
        "groq" => Ok("groq".to_string()),
        "mistral" | "mistralai" => Ok("mistral".to_string()),
        "deepseek" => Ok("deepseek".to_string()),
        "together" | "togetherai" | "together_ai" => Ok("together".to_string()),
        "fireworks" | "fireworksai" | "fireworks_ai" => Ok("fireworks".to_string()),
        "cohere" => Ok("cohere".to_string()),
        "cerebras" => Ok("cerebras".to_string()),
        "huggingface" | "hf" | "hugging-face" => Ok("huggingface".to_string()),
        "ollama" => Ok("ollama".to_string()),
        "lmstudio" | "lm-studio" | "lm_studio" => Ok("lmstudio".to_string()),
        "llamacpp" | "llama.cpp" | "llama-cpp" | "localai" => Ok("llamacpp".to_string()),
        "openai_compatible" | "openai-compatible" | "compatible" | "vllm" | "azure" | "custom" => {
            Ok("openai_compatible".to_string())
        }
        other => Err(LedgerError::Validation(format!(
            "Unsupported LLM provider '{}'. Supported: gemini, openai, anthropic, bedrock, xai, openrouter, groq, mistral, deepseek, together, fireworks, cohere, cerebras, huggingface, ollama, lmstudio, llamacpp, openai_compatible",
            other
        ))),
    }
}

const NO_MODEL_SELECTED_MSG: &str =
    "No LLM model selected. Open Providers & Privacy Settings to fetch and select an available model from your provider.";
const MODELS_HTTP_TIMEOUT_SECS: u64 = 15;

fn normalize_base_url(base_url: &str, default_base: &str, suffixes: &[&str]) -> String {
    let mut base = if base_url.trim().is_empty() {
        default_base
    } else {
        base_url.trim()
    }
    .trim_end_matches('/')
    .to_string();
    loop {
        let mut stripped = false;
        for suffix in suffixes {
            if let Some(rest) = base.strip_suffix(suffix) {
                base = rest.trim_end_matches('/').to_string();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    base
}

fn format_ctx_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        if tokens % 1_000_000 == 0 {
            format!("{}M ctx", tokens / 1_000_000)
        } else {
            format!("{:.1}M ctx", tokens as f64 / 1_000_000.0)
        }
    } else if tokens >= 1_000 {
        format!("{}k ctx", (tokens + 500) / 1_000)
    } else {
        format!("{tokens} ctx")
    }
}

fn format_byte_size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", bytes as f64 / 1_000_000.0)
    } else if bytes >= 1_000 {
        format!("{:.0} KB", bytes as f64 / 1_000.0)
    } else {
        format!("{bytes} B")
    }
}

fn resolve_provider_models_endpoint(provider: &str, base_url: &str) -> LedgerResult<Option<String>> {
    match provider {
        "gemini" => {
            let base = normalize_base_url(
                base_url,
                default_base_url_for_provider("gemini").unwrap_or_default(),
                &["/v1beta/models", "/v1beta"],
            );
            Ok(Some(format!("{base}/v1beta/models?pageSize=100")))
        }
        "anthropic" => {
            let base = normalize_base_url(
                base_url,
                default_base_url_for_provider("anthropic").unwrap_or_default(),
                &["/messages", "/models"],
            );
            Ok(Some(format!("{base}/models?limit=100")))
        }
        "bedrock" => {
            let base = normalize_bedrock_base_url(base_url);
            if is_bedrock_openai_compat_url(&base) {
                Ok(Some(format!("{base}/models")))
            } else {
                Ok(Some(format!(
                    "{}/foundation-models?byOutputModality=TEXT",
                    bedrock_control_plane_base(&base)
                )))
            }
        }
        "ollama" => {
            let base = normalize_base_url(
                base_url,
                default_base_url_for_provider("ollama").unwrap_or(DEFAULT_OLLAMA_URL),
                &["/api/chat", "/api/tags"],
            );
            Ok(Some(format!("{base}/api/tags")))
        }
        p if is_openai_chat_provider(p) => {
            let default_base = default_base_url_for_provider(p).unwrap_or("");
            let base = normalize_base_url(base_url, default_base, &["/chat/completions", "/models"]);
            if base.is_empty() {
                Ok(None)
            } else {
                Ok(Some(format!("{base}/models")))
            }
        }
        other => Err(LedgerError::Validation(format!(
            "Unsupported LLM provider '{other}'"
        ))),
    }
}

fn parse_openai_compatible_models(prov: &str, body: &Value) -> Vec<LlmModelOption> {
    let arr = body
        .get("data")
        .or_else(|| body.get("models"))
        .and_then(Value::as_array)
        .or_else(|| body.as_array());
    let Some(arr) = arr else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut raw = Vec::new();
    let mut has_created = false;
    for item in arr {
        let id_raw = item
            .get("id")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str);
        let Some(id_raw) = id_raw else {
            continue;
        };
        let id = id_raw.trim().to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let is_chat = match prov {
            "together" => match item.get("type").and_then(Value::as_str) {
                None => true,
                Some(t) => matches!(t.trim().to_ascii_lowercase().as_str(), "chat" | "language"),
            },
            "fireworks" => item.get("supports_chat").and_then(Value::as_bool) != Some(false),
            "mistral" => {
                item.get("capabilities")
                    .and_then(|c| c.get("completion_chat"))
                    .and_then(Value::as_bool)
                    != Some(false)
            }
            _ => true,
        };
        let display_name = item
            .get("display_name")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&id)
            .to_string();
        let created = item.get("created").and_then(Value::as_i64).unwrap_or(0);
        if created > 0 {
            has_created = true;
        }
        let mut detail_parts = Vec::new();
        if let Some(owner) = item
            .get("owned_by")
            .or_else(|| item.get("organization"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            detail_parts.push(owner.to_string());
        }
        if let Some(ctx) = item
            .get("context_length")
            .or_else(|| item.get("max_context_length"))
            .and_then(Value::as_u64)
        {
            if ctx > 0 {
                detail_parts.push(format_ctx_tokens(ctx));
            }
        }
        if created > 0 {
            if let Some(dt) = chrono::DateTime::from_timestamp(created, 0) {
                detail_parts.push(dt.format("%Y-%m").to_string());
            }
        }
        raw.push((
            is_chat,
            created,
            LlmModelOption {
                id,
                display_name,
                provider: prov.to_string(),
                detail: detail_parts.join(" · "),
            },
        ));
    }
    let filtered: Vec<_> = raw.iter().filter(|(chat, _, _)| *chat).cloned().collect();
    let mut final_list = if !filtered.is_empty() { filtered } else { raw };
    if has_created {
        final_list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.id.cmp(&b.2.id)));
    } else {
        final_list.sort_by(|a, b| a.2.id.cmp(&b.2.id));
    }
    final_list.into_iter().map(|(_, _, m)| m).collect()
}

/// Parses a provider's live model-list JSON response into normalized `LlmModelOption`s.
pub fn parse_provider_models_response(provider: &str, body: &Value) -> Vec<LlmModelOption> {
    let prov = normalize_provider(provider).unwrap_or_else(|_| provider.trim().to_ascii_lowercase());
    match prov.as_str() {
        "bedrock" => {
            if let Some(arr) = body.get("modelSummaries").and_then(Value::as_array) {
                let mut seen = HashSet::new();
                let mut raw = Vec::new();
                for item in arr {
                    if let Some(mods) = item.get("outputModalities").and_then(Value::as_array) {
                        if !mods.is_empty() && !mods.iter().any(|m| m.as_str() == Some("TEXT")) {
                            continue;
                        }
                    }
                    let Some(id_raw) = item.get("modelId").and_then(Value::as_str) else {
                        continue;
                    };
                    let id = id_raw.trim().to_string();
                    if id.is_empty() || !seen.insert(id.clone()) {
                        continue;
                    }
                    let is_legacy = item
                        .get("modelLifecycle")
                        .and_then(|l| l.get("status"))
                        .and_then(Value::as_str)
                        .is_some_and(|s| s.eq_ignore_ascii_case("LEGACY"));
                    let display_name = item
                        .get("modelName")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&id)
                        .to_string();
                    let mut detail_parts = Vec::new();
                    if let Some(pn) = item
                        .get("providerName")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        detail_parts.push(pn.to_string());
                    }
                    if let Some(inf) = item
                        .get("inferenceTypesSupported")
                        .and_then(Value::as_array)
                    {
                        let tags: Vec<&str> = inf.iter().filter_map(Value::as_str).collect();
                        if !tags.is_empty() {
                            detail_parts.push(tags.join("/"));
                        }
                    }
                    raw.push((
                        !is_legacy,
                        LlmModelOption {
                            id,
                            display_name,
                            provider: "bedrock".to_string(),
                            detail: detail_parts.join(" · "),
                        },
                    ));
                }
                let active: Vec<_> = raw.iter().filter(|(ok, _)| *ok).cloned().collect();
                let mut list = if !active.is_empty() { active } else { raw };
                list.sort_by(|a, b| {
                    a.1.display_name
                        .to_ascii_lowercase()
                        .cmp(&b.1.display_name.to_ascii_lowercase())
                        .then_with(|| a.1.id.cmp(&b.1.id))
                });
                return list.into_iter().map(|(_, m)| m).collect();
            }
            parse_openai_compatible_models("bedrock", body)
        }
        "gemini" => {
            let Some(arr) = body.get("models").and_then(Value::as_array) else {
                return Vec::new();
            };
            let mut seen = HashSet::new();
            let mut models = Vec::new();
            for item in arr {
                if let Some(methods) = item
                    .get("supportedGenerationMethods")
                    .and_then(Value::as_array)
                {
                    if !methods.is_empty()
                        && !methods
                            .iter()
                            .any(|m| m.as_str() == Some("generateContent"))
                    {
                        continue;
                    }
                }
                let Some(raw_name) = item.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let id = raw_name.trim().trim_start_matches("models/").to_string();
                if id.is_empty() || !seen.insert(id.clone()) {
                    continue;
                }
                let display_name = item
                    .get("displayName")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&id)
                    .to_string();
                let mut detail_parts = Vec::new();
                if let Some(ver) = item
                    .get("version")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    detail_parts.push(ver.to_string());
                }
                if let Some(ctx) = item.get("inputTokenLimit").and_then(Value::as_u64) {
                    if ctx > 0 {
                        detail_parts.push(format_ctx_tokens(ctx));
                    }
                }
                models.push(LlmModelOption {
                    id,
                    display_name,
                    provider: "gemini".to_string(),
                    detail: detail_parts.join(" · "),
                });
            }
            models.sort_by(|a, b| {
                let a_gem = a.id.starts_with("gemini-");
                let b_gem = b.id.starts_with("gemini-");
                b_gem.cmp(&a_gem).then_with(|| {
                    if a_gem {
                        b.id.cmp(&a.id)
                    } else {
                        a.id.cmp(&b.id)
                    }
                })
            });
            models
        }
        "openai" => {
            let Some(arr) = body.get("data").and_then(Value::as_array) else {
                return Vec::new();
            };
            let utility_prefixes = [
                "text-embedding-",
                "whisper-",
                "tts-",
                "dall-e-",
                "omni-moderation-",
                "text-moderation-",
                "babbage-",
                "davinci-",
                "ft:",
            ];
            let mut seen = HashSet::new();
            let mut raw = Vec::new();
            for item in arr {
                let Some(id_raw) = item.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let id = id_raw.trim().to_string();
                if id.is_empty() || !seen.insert(id.clone()) {
                    continue;
                }
                let created = item.get("created").and_then(Value::as_i64).unwrap_or(0);
                let mut detail_parts = Vec::new();
                if let Some(owner) = item
                    .get("owned_by")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    detail_parts.push(owner.to_string());
                }
                if created > 0 {
                    if let Some(dt) = chrono::DateTime::from_timestamp(created, 0) {
                        detail_parts.push(dt.format("%Y-%m").to_string());
                    }
                }
                raw.push((
                    created,
                    LlmModelOption {
                        display_name: id.clone(),
                        id,
                        provider: "openai".to_string(),
                        detail: detail_parts.join(" · "),
                    },
                ));
            }
            let filtered: Vec<_> = raw
                .iter()
                .filter(|(_, m)| !utility_prefixes.iter().any(|p| m.id.starts_with(p)))
                .cloned()
                .collect();
            let mut final_list = if !filtered.is_empty() { filtered } else { raw };
            final_list.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
            final_list.into_iter().map(|(_, m)| m).collect()
        }
        "anthropic" => {
            let Some(arr) = body.get("data").and_then(Value::as_array) else {
                return Vec::new();
            };
            let mut seen = HashSet::new();
            let mut raw = Vec::new();
            let mut has_created_at = false;
            for item in arr {
                let Some(id_raw) = item.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let id = id_raw.trim().to_string();
                if id.is_empty() || !seen.insert(id.clone()) {
                    continue;
                }
                let display_name = item
                    .get("display_name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&id)
                    .to_string();
                let created_at = item
                    .get("created_at")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("")
                    .to_string();
                if !created_at.is_empty() {
                    has_created_at = true;
                }
                let detail = if created_at.len() >= 10 {
                    created_at[..10].to_string()
                } else {
                    created_at.clone()
                };
                raw.push((
                    created_at,
                    LlmModelOption {
                        id,
                        display_name,
                        provider: "anthropic".to_string(),
                        detail,
                    },
                ));
            }
            if has_created_at {
                raw.sort_by(|a, b| b.0.cmp(&a.0));
            }
            raw.into_iter().map(|(_, m)| m).collect()
        }
        "ollama" => {
            let Some(arr) = body.get("models").and_then(Value::as_array) else {
                return Vec::new();
            };
            let mut seen = HashSet::new();
            let mut models = Vec::new();
            for item in arr {
                let id_raw = item
                    .get("name")
                    .or_else(|| item.get("model"))
                    .and_then(Value::as_str);
                let Some(id_raw) = id_raw else {
                    continue;
                };
                let id = id_raw.trim().to_string();
                if id.is_empty() || !seen.insert(id.clone()) {
                    continue;
                }
                let mut detail_parts = Vec::new();
                if let Some(details) = item.get("details") {
                    for key in ["parameter_size", "quantization_level", "family"] {
                        if let Some(v) = details
                            .get(key)
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            detail_parts.push(v.to_string());
                        }
                    }
                }
                if let Some(size) = item.get("size").and_then(Value::as_u64) {
                    if size > 0 {
                        detail_parts.push(format_byte_size(size));
                    }
                }
                models.push(LlmModelOption {
                    display_name: id.clone(),
                    id,
                    provider: "ollama".to_string(),
                    detail: detail_parts.join(" · "),
                });
            }
            models.sort_by(|a, b| a.id.cmp(&b.id));
            models
        }
        _ => parse_openai_compatible_models(&prov, body),
    }
}

fn normalize_persona(raw: &str) -> String {
    match raw.trim().to_ascii_uppercase().as_str() {
        "CFO_ANALYST" | "CFO" | "ANALYST" => "CFO_ANALYST".to_string(),
        "CPA_REVIEWER" | "CPA" | "REVIEWER" | "AUDITOR" => "CPA_REVIEWER".to_string(),
        "PERSONAL_COACH" | "PERSONAL" | "COACH" => "PERSONAL_COACH".to_string(),
        _ => "BOOKKEEPER".to_string(),
    }
}

fn persona_system_prompt(persona: &str) -> &'static str {
    match persona {
        "CFO_ANALYST" => {
            "You are a strategic CFO & Financial Analyst embedded in a double-entry accounting ledger. \
             Analyze margins, cash runway, AR/AP working capital, burn rate, and variance trends with concrete dollar figures."
        }
        "CPA_REVIEWER" => {
            "You are a meticulous CPA & Audit Reviewer. Verify trial balance equilibrium, spot duplicate bills, \
             uncategorized expenses, unreconciled accounts, stale Undeposited Funds, and unbalanced drafts."
        }
        "PERSONAL_COACH" => {
            "You are a friendly Personal Finance Coach helping track net worth, savings rate, debt payoff, \
             cash flow, and spending habits clearly and practically."
        }
        _ => {
            "You are a senior Bookkeeper specializing in strict double-entry accrual accounting. \
             Help classify transactions, draft balanced journal entries (debits == credits), and keep the books clean."
        }
    }
}

fn is_masked_or_blank_secret(raw: Option<&str>) -> bool {
    match raw {
        None => true,
        Some(s) => {
            let t = s.trim();
            t.is_empty() || t == "(none)" || t == "(configured)" || t.starts_with("••••")
        }
    }
}

fn resolve_provider_endpoint(cfg: &LlmProviderConfigInternal) -> LedgerResult<String> {
    let url = match cfg.provider.as_str() {
        "gemini" => {
            let base = normalize_base_url(
                &cfg.base_url,
                default_base_url_for_provider("gemini").unwrap_or_default(),
                &["/v1beta/models", "/v1beta"],
            );
            if cfg.local_only_lock && !is_local_endpoint_url(&base) {
                return Err(LedgerError::Validation(format!(
                    "Local-only lock is enabled: refusing to contact non-local endpoint '{base}'"
                )));
            }
            let model = cfg.model.trim();
            if model.is_empty() {
                return Err(LedgerError::Validation(NO_MODEL_SELECTED_MSG.to_string()));
            }
            let clean_model = model.trim_start_matches("models/");
            format!("{base}/v1beta/models/{clean_model}:generateContent")
        }
        "anthropic" => {
            let base = normalize_base_url(
                &cfg.base_url,
                default_base_url_for_provider("anthropic").unwrap_or_default(),
                &["/messages", "/models"],
            );
            format!("{base}/messages")
        }
        "bedrock" => {
            let base = normalize_bedrock_base_url(&cfg.base_url);
            if cfg.local_only_lock && !is_local_endpoint_url(&base) {
                return Err(LedgerError::Validation(format!(
                    "Local-only lock is enabled: refusing to contact non-local endpoint '{base}'"
                )));
            }
            let model = cfg.model.trim();
            if model.is_empty() {
                return Err(LedgerError::Validation(NO_MODEL_SELECTED_MSG.to_string()));
            }
            if is_bedrock_openai_compat_url(&base) {
                format!("{base}/chat/completions")
            } else {
                format!(
                    "{base}/model/{}/converse",
                    encode_bedrock_model_segment(model)
                )
            }
        }
        "ollama" => {
            let base = normalize_base_url(
                &cfg.base_url,
                default_base_url_for_provider("ollama").unwrap_or(DEFAULT_OLLAMA_URL),
                &["/api/chat", "/api/tags"],
            );
            format!("{base}/api/chat")
        }
        p if is_openai_chat_provider(p) => {
            let default_base = default_base_url_for_provider(p).unwrap_or("");
            let base = normalize_base_url(&cfg.base_url, default_base, &["/chat/completions", "/models"]);
            if base.is_empty() {
                return Err(LedgerError::Validation(
                    "base_url is required for openai_compatible provider".to_string(),
                ));
            }
            format!("{base}/chat/completions")
        }
        other => {
            return Err(LedgerError::Validation(format!(
                "Unsupported LLM provider '{other}'"
            )));
        }
    };

    if cfg.local_only_lock && !is_local_endpoint_url(&url) {
        return Err(LedgerError::Validation(format!(
            "Local-only lock is enabled: refusing to contact non-local endpoint '{url}'"
        )));
    }

    if cfg.model.trim().is_empty() {
        return Err(LedgerError::Validation(NO_MODEL_SELECTED_MSG.to_string()));
    }

    Ok(url)
}

fn provider_requires_api_key(provider: &str) -> bool {
    !matches!(provider, "ollama" | "lmstudio" | "llamacpp" | "openai_compatible")
}

fn provider_ready_for_remote_call(cfg: &LlmProviderConfigInternal) -> bool {
    if cfg.offline_mode {
        return false;
    }
    if cfg.model.trim().is_empty() {
        return false;
    }
    if provider_requires_api_key(&cfg.provider) && cfg.api_key.trim().is_empty() {
        return false;
    }
    if cfg.provider == "openai_compatible" && cfg.base_url.trim().is_empty() {
        return false;
    }
    true
}

fn build_http_agent_with_timeout(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(secs)))
        .build()
        .new_agent()
}

fn build_http_agent() -> ureq::Agent {
    build_http_agent_with_timeout(HTTP_TIMEOUT_SECS)
}

fn fmt_money(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}${}.{:02}", abs / 100, abs % 100)
}

fn parse_money_to_cents(val: &Value) -> i64 {
    if let Some(n) = val.as_i64() {
        return n;
    }
    if let Some(f) = val.as_f64() {
        return (f * 100.0).round() as i64;
    }
    if let Some(s) = val.as_str() {
        let cleaned = s.trim().replace(['$', ','], "");
        if let Ok(f) = cleaned.parse::<f64>() {
            return (f * 100.0).round() as i64;
        }
    }
    0
}

fn extract_json_block(text: &str) -> Option<String> {
    if let Some(start) = text.find("```json") {
        let rest = &text[start + 7..];
        if let Some(end) = rest.find("```") {
            return Some(rest[..end].trim().to_string());
        }
    }
    if let Some(start) = text.find("```") {
        let rest = &text[start + 3..];
        if let Some(end) = rest.find("```") {
            let inner = rest[..end].trim();
            if inner.starts_with('{') || inner.starts_with('[') {
                return Some(inner.to_string());
            }
        }
    }
    let obj_start = text.find('{');
    let obj_end = text.rfind('}');
    if let (Some(s), Some(e)) = (obj_start, obj_end) {
        if e > s {
            return Some(text[s..=e].trim().to_string());
        }
    }
    let arr_start = text.find('[');
    let arr_end = text.rfind(']');
    if let (Some(s), Some(e)) = (arr_start, arr_end) {
        if e > s {
            return Some(text[s..=e].trim().to_string());
        }
    }
    None
}

const ALLOWED_TOOL_LOOP_TOOLS: &[&str] = &[
    "get_company_overview",
    "get_trial_balance",
    "get_pnl",
    "get_balance_sheet",
    "get_ar_aging",
    "get_ap_aging",
    "search_transactions",
    "run_readonly_sql",
];
const MAX_TEXT_ATTACHMENT_BYTES: usize = 24 * 1024;
const MAX_PDF_TEXT_BYTES: usize = 16 * 1024;
const STREAM_HTTP_TIMEOUT_SECS: u64 = 120;

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn push_pdf_literal_text(raw: &[u8], out: &mut String) {
    let mut i = 0;
    let mut cur = String::new();
    while i < raw.len() {
        if raw[i] == b'(' {
            i += 1;
            let mut depth = 1usize;
            cur.clear();
            while i < raw.len() && depth > 0 {
                let b = raw[i];
                if b == b'\\' && i + 1 < raw.len() {
                    let next = raw[i + 1];
                    match next {
                        b'n' => cur.push('\n'),
                        b'r' => cur.push('\r'),
                        b't' => cur.push('\t'),
                        b'(' | b')' | b'\\' => cur.push(next as char),
                        _ => {}
                    }
                    i += 2;
                    continue;
                }
                if b == b'(' {
                    depth += 1;
                    cur.push('(');
                } else if b == b')' {
                    depth -= 1;
                    if depth > 0 {
                        cur.push(')');
                    }
                } else if b.is_ascii_graphic() || b == b' ' {
                    cur.push(b as char);
                }
                i += 1;
            }
            let trimmed = cur.trim();
            if !trimmed.is_empty()
                && trimmed
                    .chars()
                    .any(|c| c.is_ascii_alphanumeric())
            {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(trimmed);
                if out.len() >= MAX_PDF_TEXT_BYTES {
                    return;
                }
            }
        } else {
            i += 1;
        }
    }
}

/// Lightweight pure-Rust PDF text extractor (raw literals + FlateDecode streams, capped at 16 KB).
pub fn extract_pdf_text_preview(bytes: &[u8]) -> String {
    let mut out = String::new();

    // Try decompressing FlateDecode streams first (most real-world PDFs)
    let mut cursor = 0usize;
    let stream_tag = b"stream";
    let endstream_tag = b"endstream";
    while cursor < bytes.len() && out.len() < MAX_PDF_TEXT_BYTES {
        let Some(pos) = bytes[cursor..]
            .windows(stream_tag.len())
            .position(|w| w == stream_tag)
        else {
            break;
        };
        let mut start = cursor + pos + stream_tag.len();
        if start < bytes.len() && bytes[start] == b'\r' {
            start += 1;
        }
        if start < bytes.len() && bytes[start] == b'\n' {
            start += 1;
        }
        let Some(end_rel) = bytes[start..]
            .windows(endstream_tag.len())
            .position(|w| w == endstream_tag)
        else {
            break;
        };
        let raw_stream = &bytes[start..start + end_rel];
        let trimmed = raw_stream
            .strip_suffix(b"\r\n")
            .or_else(|| raw_stream.strip_suffix(b"\n"))
            .unwrap_or(raw_stream);
        let mut decoder = ZlibDecoder::new(trimmed);
        let mut decompressed = Vec::new();
        if decoder.read_to_end(&mut decompressed).is_ok() && !decompressed.is_empty() {
            push_pdf_literal_text(&decompressed, &mut out);
        }
        cursor = start + end_rel + endstream_tag.len();
    }

    // Fallback to scanning uncompressed bytes directly
    if out.trim().is_empty() {
        push_pdf_literal_text(bytes, &mut out);
    }

    truncate_utf8_bytes(out.trim(), MAX_PDF_TEXT_BYTES).to_string()
}

/// Parses a single SSE or NDJSON streaming line into its text delta for `provider`.
pub fn parse_sse_stream_delta(provider: &str, line: &str) -> Option<String> {
    let prov = normalize_provider(provider).unwrap_or_else(|_| provider.trim().to_ascii_lowercase());
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    if prov == "ollama" {
        let val: Value = serde_json::from_str(trimmed).ok()?;
        return val
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }

    let data = trimmed.strip_prefix("data:")?.trim();
    if data.is_empty() || data == "[DONE]" {
        return None;
    }
    let val: Value = serde_json::from_str(data).ok()?;

    match prov.as_str() {
        "anthropic" => {
            if val.get("type").and_then(Value::as_str) == Some("content_block_delta") {
                val.get("delta")
                    .and_then(|d| d.get("text"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            } else {
                None
            }
        }
        "gemini" => val["candidates"][0]["content"]["parts"]
            .as_array()
            .and_then(|arr| {
                let s = arr
                    .iter()
                    .filter_map(|p| p["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("");
                if s.is_empty() {
                    None
                } else {
                    Some(s)
                }
            }),
        _ => {
            // OpenAI / OpenAI-compatible / Bedrock Mantle
            val["choices"][0]["delta"]["content"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        }
    }
}

/// Executes a prepared LLM call with true token-by-token streaming (SSE/NDJSON) and cooperative cancellation.
/// Returns `(accumulated_text, was_cancelled)`.
pub fn execute_prepared_llm_call_streaming<F: FnMut(&str)>(
    call: &PreparedLlmCall,
    cancel: &AtomicBool,
    mut on_chunk: F,
) -> LedgerResult<(String, bool)> {
    if cancel.load(Ordering::Relaxed) {
        return Ok((String::new(), true));
    }

    let cfg = &call.cfg;
    let img = call.image.as_ref().map(|(m, b)| (m.as_str(), b.as_str()));
    let mut endpoint = resolve_provider_endpoint(cfg)?;
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err(LedgerError::Validation(NO_MODEL_SELECTED_MSG.to_string()));
    }

    // Native Bedrock Converse uses non-streaming JSON endpoint
    if cfg.provider == "bedrock"
        && !is_bedrock_openai_compat_url(&normalize_bedrock_base_url(&cfg.base_url))
    {
        let text = call_llm_text(cfg, &call.system_prompt, &call.user_prompt, img)?;
        if cancel.load(Ordering::Relaxed) {
            return Ok((String::new(), true));
        }
        on_chunk(&text);
        return Ok((text, false));
    }

    let should_redact = cfg.privacy_redact_pii && !is_local_endpoint_url(&endpoint);
    let sys_text = if should_redact {
        redact_pii(&call.system_prompt)
    } else {
        call.system_prompt.clone()
    };
    let usr_text = if should_redact {
        redact_pii(&call.user_prompt)
    } else {
        call.user_prompt.clone()
    };

    let agent = build_http_agent_with_timeout(STREAM_HTTP_TIMEOUT_SECS);
    let temp = cfg.temperature.clamp(0.0, 2.0);

    let (body_json, req_builder) = match cfg.provider.as_str() {
        "gemini" => {
            if let Some(base_ep) = endpoint.strip_suffix(":generateContent") {
                endpoint = format!("{base_ep}:streamGenerateContent?alt=sse");
            }
            let mut parts = vec![json!({ "text": usr_text })];
            if let Some((mime, b64)) = img {
                parts.push(json!({
                    "inline_data": { "mime_type": mime, "data": b64 }
                }));
            }
            let payload = json!({
                "system_instruction": { "parts": [{ "text": sys_text }] },
                "contents": [{ "role": "user", "parts": parts }],
                "generationConfig": { "temperature": temp }
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("Accept", "text/event-stream")
                .header("x-goog-api-key", cfg.api_key.trim());
            (payload, req)
        }
        "anthropic" => {
            let content = if let Some((mime, b64)) = img {
                json!([
                    { "type": "image", "source": { "type": "base64", "media_type": mime, "data": b64 } },
                    { "type": "text", "text": usr_text }
                ])
            } else {
                json!(usr_text)
            };
            let payload = json!({
                "model": model,
                "max_tokens": 2048,
                "temperature": temp,
                "stream": true,
                "system": sys_text,
                "messages": [{ "role": "user", "content": content }]
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("Accept", "text/event-stream")
                .header("x-api-key", cfg.api_key.trim())
                .header("anthropic-version", "2023-06-01");
            (payload, req)
        }
        "ollama" => {
            let mut user_msg = json!({ "role": "user", "content": usr_text });
            if let Some((_, b64)) = img {
                user_msg["images"] = json!([b64]);
            }
            let payload = json!({
                "model": model,
                "stream": true,
                "options": { "temperature": temp },
                "messages": [
                    { "role": "system", "content": sys_text },
                    user_msg
                ]
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json");
            (payload, req)
        }
        "bedrock" => {
            // Mantle OpenAI-compatible streaming
            let user_content = if let Some((mime, b64)) = img {
                json!([
                    { "type": "text", "text": usr_text },
                    { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{b64}") } }
                ])
            } else {
                json!(usr_text)
            };
            let payload = json!({
                "model": model,
                "temperature": temp,
                "stream": true,
                "messages": [
                    { "role": "system", "content": sys_text },
                    { "role": "user", "content": user_content }
                ]
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("Accept", "text/event-stream")
                .header("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
            (payload, req)
        }
        p if is_openai_chat_provider(p) => {
            let user_content = if let Some((mime, b64)) = img {
                json!([
                    { "type": "text", "text": usr_text },
                    { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{b64}") } }
                ])
            } else {
                json!(usr_text)
            };
            let payload = json!({
                "model": model,
                "temperature": temp,
                "stream": true,
                "messages": [
                    { "role": "system", "content": sys_text },
                    { "role": "user", "content": user_content }
                ]
            });
            let mut req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("Accept", "text/event-stream");
            if !cfg.api_key.trim().is_empty() {
                req = req.header("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
            }
            if p == "openrouter" {
                req = req.header("X-Title", "Ledger Accounting");
            }
            (payload, req)
        }
        other => {
            return Err(LedgerError::Validation(format!(
                "Unsupported LLM provider '{other}'"
            )));
        }
    };

    let body_str = serde_json::to_string(&body_json).map_err(db_err)?;
    let resp = req_builder
        .send(body_str.as_str())
        .map_err(|e| LedgerError::Storage(format!("LLM stream request to {endpoint} failed: {e}")))?;

    let mut reader = BufReader::new(resp.into_body().into_reader());
    let mut line = String::new();
    let mut accumulated = String::new();
    let mut cancelled = false;

    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| LedgerError::Storage(format!("Failed reading LLM stream: {e}")))?;
        if n == 0 {
            break;
        }
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }

        if cfg.provider == "ollama" {
            if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                if let Some(delta) = parse_sse_stream_delta("ollama", &line) {
                    accumulated.push_str(&delta);
                    on_chunk(&delta);
                }
                if v.get("done").and_then(Value::as_bool) == Some(true) {
                    break;
                }
            }
            continue;
        }

        if let Some(delta) = parse_sse_stream_delta(&cfg.provider, &line) {
            accumulated.push_str(&delta);
            on_chunk(&delta);
        }
    }

    Ok((accumulated.trim().to_string(), cancelled))
}

/// Extracts a single read-only `TOOL_CALL: {"tool": "...", "args": {...}}` request from an LLM reply.
/// Strictly restricts tool names to `ALLOWED_TOOL_LOOP_TOOLS`.
pub fn extract_agent_tool_call(text: &str) -> Option<(String, Value)> {
    let marker = "TOOL_CALL:";
    let pos = text.find(marker)?;
    let tail = text[pos + marker.len()..].trim();
    let json_str = extract_json_block(tail)?;
    let parsed: Value = serde_json::from_str(&json_str).ok()?;
    let tool = parsed.get("tool").and_then(Value::as_str)?.trim();
    if !ALLOWED_TOOL_LOOP_TOOLS.contains(&tool) {
        return None;
    }
    let args = parsed.get("args").cloned().unwrap_or_else(|| json!({}));
    Some((tool.to_string(), args))
}

/// Builds a follow-up `PreparedLlmCall` appending the assistant's tool request and the tool's JSON output.
pub fn build_followup_tool_call(
    base: &PreparedLlmCall,
    assistant_reply: &str,
    tool_name: &str,
    tool_output: &Value,
) -> PreparedLlmCall {
    let tool_json = serde_json::to_string_pretty(tool_output).unwrap_or_else(|_| "{}".to_string());
    let capped_json = truncate_utf8_bytes(&tool_json, 24_000);
    let follow_prompt = format!(
        "{}\n\n[Previous Assistant Tool Request]\n{}\n\n[Read-Only Tool Result: {}]\n{}\n\n\
         Now either request another read-only tool via `TOOL_CALL: {{\"tool\":\"...\",\"args\":{{...}}}}` \
         or provide your final answer directly to the user.",
        base.user_prompt,
        assistant_reply.trim(),
        tool_name,
        capped_json
    );
    PreparedLlmCall {
        cfg: base.cfg.clone(),
        system_prompt: base.system_prompt.clone(),
        user_prompt: follow_prompt,
        image: base.image.clone(),
    }
}

pub fn execute_prepared_llm_call(call: &PreparedLlmCall) -> LedgerResult<String> {
    let img = call
        .image
        .as_ref()
        .map(|(m, b)| (m.as_str(), b.as_str()));
    call_llm_text(&call.cfg, &call.system_prompt, &call.user_prompt, img)
}

pub fn execute_prepared_list_llm_models(prepared: PreparedListLlmModels) -> ListLlmModelsResult {
    if let Some(early) = prepared.early_result {
        return early;
    }

    let provider = prepared.provider;
    let endpoint = prepared.endpoint;
    let api_key = prepared.api_key;

    let agent = build_http_agent_with_timeout(MODELS_HTTP_TIMEOUT_SECS);
    let mut req = agent.get(&endpoint).header("Accept", "application/json");
    match provider.as_str() {
        "gemini" => {
            req = req.header("x-goog-api-key", &api_key);
        }
        "anthropic" => {
            req = req
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01");
        }
        "bedrock" => {
            req = req.header("Authorization", &format!("Bearer {api_key}"));
        }
        p if is_openai_chat_provider(p) => {
            if !api_key.is_empty() {
                req = req.header("Authorization", &format!("Bearer {api_key}"));
            }
            if p == "openrouter" {
                req = req.header("X-Title", "Ledger Accounting");
            }
        }
        "ollama" => {}
        _ => {}
    }

    let sanitize_err = |msg: String| -> String {
        if api_key.is_empty() {
            msg
        } else {
            msg.replace(&api_key, "[REDACTED]")
        }
    };

    let resp = match req.call() {
        Ok(r) => r,
        Err(e) => {
            return ListLlmModelsResult {
                provider,
                endpoint,
                models: Vec::new(),
                error: Some(sanitize_err(format!("Failed to reach provider: {e}"))),
            };
        }
    };

    let text = match resp.into_body().read_to_string() {
        Ok(t) => t,
        Err(e) => {
            return ListLlmModelsResult {
                provider,
                endpoint,
                models: Vec::new(),
                error: Some(sanitize_err(format!("Failed reading model list response: {e}"))),
            };
        }
    };

    let body: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            return ListLlmModelsResult {
                provider,
                endpoint,
                models: Vec::new(),
                error: Some(sanitize_err(format!("Provider returned invalid JSON: {e}"))),
            };
        }
    };

    let models = parse_provider_models_response(&provider, &body);
    let error = if models.is_empty() {
        Some("Provider returned no compatible chat models.".to_string())
    } else {
        None
    };

    ListLlmModelsResult {
        provider,
        endpoint,
        models,
        error,
    }
}

pub fn execute_prepared_connection_test(
    prepared: PreparedConnectionTest,
) -> LlmConnectionTestResult {
    if let Some(early) = prepared.early_result {
        return early;
    }
    let started = Instant::now();
    let Some(call) = prepared.call else {
        return LlmConnectionTestResult {
            ok: false,
            provider: prepared.provider,
            model: prepared.model,
            message: "Connection test was not prepared with an outbound request.".to_string(),
            latency_ms: started.elapsed().as_millis() as u64,
        };
    };

    match execute_prepared_llm_call(&call) {
        Ok(reply) => {
            let snippet: String = reply.chars().take(80).collect();
            LlmConnectionTestResult {
                ok: true,
                provider: prepared.provider,
                model: prepared.model,
                message: format!("Connected to {}: {snippet}", prepared.endpoint),
                latency_ms: started.elapsed().as_millis() as u64,
            }
        }
        Err(err) => LlmConnectionTestResult {
            ok: false,
            provider: prepared.provider,
            model: prepared.model,
            message: err.to_string(),
            latency_ms: started.elapsed().as_millis() as u64,
        },
    }
}

fn call_llm_text(
    cfg: &LlmProviderConfigInternal,
    system_prompt: &str,
    user_prompt: &str,
    image_opt: Option<(&str, &str)>, // (mime_type, clean_base64)
) -> LedgerResult<String> {
    let endpoint = resolve_provider_endpoint(cfg)?;
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err(LedgerError::Validation(NO_MODEL_SELECTED_MSG.to_string()));
    }
    let should_redact = cfg.privacy_redact_pii && !is_local_endpoint_url(&endpoint);
    let sys_text = if should_redact {
        redact_pii(system_prompt)
    } else {
        system_prompt.to_string()
    };
    let usr_text = if should_redact {
        redact_pii(user_prompt)
    } else {
        user_prompt.to_string()
    };

    let agent = build_http_agent();
    let temp = cfg.temperature.clamp(0.0, 2.0);

    let (body_json, req_builder) = match cfg.provider.as_str() {
        "gemini" => {
            let mut parts = vec![json!({ "text": usr_text })];
            if let Some((mime, b64)) = image_opt {
                parts.push(json!({
                    "inline_data": {
                        "mime_type": mime,
                        "data": b64
                    }
                }));
            }
            let payload = json!({
                "system_instruction": { "parts": [{ "text": sys_text }] },
                "contents": [{ "role": "user", "parts": parts }],
                "generationConfig": { "temperature": temp }
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("x-goog-api-key", cfg.api_key.trim());
            (payload, req)
        }
        "anthropic" => {
            let content = if let Some((mime, b64)) = image_opt {
                json!([
                    {
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "media_type": mime,
                            "data": b64
                        }
                    },
                    { "type": "text", "text": usr_text }
                ])
            } else {
                json!(usr_text)
            };
            let payload = json!({
                "model": model,
                "max_tokens": 2048,
                "temperature": temp,
                "system": sys_text,
                "messages": [{ "role": "user", "content": content }]
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("x-api-key", cfg.api_key.trim())
                .header("anthropic-version", "2023-06-01");
            (payload, req)
        }
        "ollama" => {
            let mut user_msg = json!({
                "role": "user",
                "content": usr_text
            });
            if let Some((_, b64)) = image_opt {
                user_msg["images"] = json!([b64]);
            }
            let payload = json!({
                "model": model,
                "stream": false,
                "options": { "temperature": temp },
                "messages": [
                    { "role": "system", "content": sys_text },
                    user_msg
                ]
            });
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json");
            (payload, req)
        }
        "bedrock" => {
            let base = normalize_bedrock_base_url(&cfg.base_url);
            let req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json")
                .header("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
            if is_bedrock_openai_compat_url(&base) {
                let user_content = if let Some((mime, b64)) = image_opt {
                    json!([
                        { "type": "text", "text": usr_text },
                        {
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:{mime};base64,{b64}")
                            }
                        }
                    ])
                } else {
                    json!(usr_text)
                };
                let payload = json!({
                    "model": model,
                    "temperature": temp,
                    "messages": [
                        { "role": "system", "content": sys_text },
                        { "role": "user", "content": user_content }
                    ]
                });
                (payload, req)
            } else {
                let mut content_blocks = vec![json!({ "text": usr_text })];
                if let Some((mime, b64)) = image_opt {
                    content_blocks.push(json!({
                        "image": {
                            "format": bedrock_image_format_from_mime(mime),
                            "source": { "bytes": b64 }
                        }
                    }));
                }
                let payload = json!({
                    "system": [{ "text": sys_text }],
                    "messages": [{ "role": "user", "content": content_blocks }],
                    "inferenceConfig": {
                        "maxTokens": 2048,
                        "temperature": temp
                    }
                });
                (payload, req)
            }
        }
        p if is_openai_chat_provider(p) => {
            let user_content = if let Some((mime, b64)) = image_opt {
                json!([
                    { "type": "text", "text": usr_text },
                    {
                        "type": "image_url",
                        "image_url": {
                            "url": format!("data:{mime};base64,{b64}")
                        }
                    }
                ])
            } else {
                json!(usr_text)
            };
            let payload = json!({
                "model": model,
                "temperature": temp,
                "messages": [
                    { "role": "system", "content": sys_text },
                    { "role": "user", "content": user_content }
                ]
            });
            let mut req = agent
                .post(&endpoint)
                .header("Content-Type", "application/json");
            if !cfg.api_key.trim().is_empty() {
                req = req.header("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
            }
            if p == "openrouter" {
                req = req.header("X-Title", "Ledger Accounting");
            }
            (payload, req)
        }
        other => {
            return Err(LedgerError::Validation(format!(
                "Unsupported LLM provider '{other}'"
            )));
        }
    };

    let body_str = serde_json::to_string(&body_json).map_err(db_err)?;
    let resp = req_builder
        .send(body_str.as_str())
        .map_err(|e| LedgerError::Storage(format!("LLM request to {endpoint} failed: {e}")))?;
    let resp_text = resp
        .into_body()
        .read_to_string()
        .map_err(|e| LedgerError::Storage(format!("Failed reading LLM response body: {e}")))?;
    let val: Value = serde_json::from_str(&resp_text)
        .map_err(|e| LedgerError::Storage(format!("Invalid JSON from LLM provider: {e}")))?;

    let extracted = match cfg.provider.as_str() {
        "gemini" => val["candidates"][0]["content"]["parts"]
            .as_array()
            .and_then(|arr| {
                let s = arr
                    .iter()
                    .filter_map(|p| p["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                if s.is_empty() {
                    None
                } else {
                    Some(s)
                }
            }),
        "anthropic" => val["content"].as_array().and_then(|arr| {
            let s = arr
                .iter()
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n");
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        }),
        "ollama" => val["message"]["content"].as_str().map(str::to_string),
        "bedrock" => {
            if is_bedrock_openai_compat_url(&normalize_bedrock_base_url(&cfg.base_url)) {
                val["choices"][0]["message"]["content"]
                    .as_str()
                    .map(str::to_string)
            } else {
                val["output"]["message"]["content"]
                    .as_array()
                    .and_then(|arr| {
                        let s = arr
                            .iter()
                            .filter_map(|p| p["text"].as_str())
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n");
                        if s.is_empty() {
                            None
                        } else {
                            Some(s)
                        }
                    })
            }
        }
        p if is_openai_chat_provider(p) => val["choices"][0]["message"]["content"]
            .as_str()
            .map(str::to_string),
        _ => None,
    };

    extracted
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            LedgerError::Storage("LLM provider returned an empty response payload".to_string())
        })
}

// ============================================================================
// Storage Implementation
// ============================================================================

impl LedgerStorage {
    fn ensure_llm_agent_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS llm_provider_config (
                    id TEXT PRIMARY KEY,
                    provider TEXT NOT NULL DEFAULT 'gemini',
                    base_url TEXT NOT NULL DEFAULT '',
                    model TEXT NOT NULL DEFAULT '',
                    api_key TEXT NOT NULL DEFAULT '',
                    temperature REAL NOT NULL DEFAULT 0.2,
                    privacy_redact_pii INTEGER NOT NULL DEFAULT 1,
                    local_only_lock INTEGER NOT NULL DEFAULT 0,
                    offline_mode INTEGER NOT NULL DEFAULT 1,
                    default_persona TEXT NOT NULL DEFAULT 'BOOKKEEPER',
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS llm_agent_sessions (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    persona TEXT NOT NULL DEFAULT 'BOOKKEEPER',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS llm_agent_messages (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL REFERENCES llm_agent_sessions(id) ON DELETE CASCADE,
                    role TEXT NOT NULL,
                    content TEXT NOT NULL,
                    tool_calls_json TEXT,
                    created_at TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_llm_agent_messages_session
                    ON llm_agent_messages(session_id);

                CREATE TABLE IF NOT EXISTS llm_agent_proposals (
                    id TEXT PRIMARY KEY,
                    session_id TEXT,
                    proposal_type TEXT NOT NULL,
                    title TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    confidence REAL NOT NULL DEFAULT 0.0,
                    payload_json TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'PENDING',
                    review_note TEXT,
                    created_at TEXT NOT NULL,
                    reviewed_at TEXT
                );

                CREATE INDEX IF NOT EXISTS idx_llm_agent_proposals_status
                    ON llm_agent_proposals(status);

                CREATE TABLE IF NOT EXISTS llm_custom_prompts (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    persona TEXT NOT NULL,
                    prompt_text TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS llm_provider_vault (
                    provider TEXT PRIMARY KEY,
                    base_url TEXT NOT NULL DEFAULT '',
                    model TEXT NOT NULL DEFAULT '',
                    api_key TEXT NOT NULL DEFAULT '',
                    updated_at TEXT NOT NULL
                );
                "#,
            )
            .map_err(db_err)
    }

    fn load_llm_provider_config_internal(&self) -> LedgerResult<LlmProviderConfigInternal> {
        self.ensure_llm_agent_tables()?;
        let row = self
            .sqlite
            .query_row(
                "SELECT provider, base_url, model, api_key, temperature,
                        privacy_redact_pii, local_only_lock, offline_mode, default_persona
                 FROM llm_provider_config
                 WHERE id = ?1",
                params![DEFAULT_CONFIG_ID],
                |r| {
                    Ok(LlmProviderConfigInternal {
                        provider: r.get(0)?,
                        base_url: r.get(1)?,
                        model: r.get(2)?,
                        api_key: r.get(3)?,
                        temperature: r.get(4)?,
                        privacy_redact_pii: r.get::<_, i64>(5)? != 0,
                        local_only_lock: r.get::<_, i64>(6)? != 0,
                        offline_mode: r.get::<_, i64>(7)? != 0,
                        default_persona: r.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;

        Ok(row.unwrap_or(LlmProviderConfigInternal {
            provider: DEFAULT_PROVIDER.to_string(),
            base_url: String::new(),
            model: String::new(),
            api_key: String::new(),
            temperature: 0.2,
            privacy_redact_pii: true,
            local_only_lock: false,
            offline_mode: true,
            default_persona: DEFAULT_PERSONA.to_string(),
        }))
    }

    fn config_to_summary(cfg: &LlmProviderConfigInternal) -> LlmProviderConfigSummary {
        let has_key = !cfg.api_key.trim().is_empty();
        LlmProviderConfigSummary {
            provider: cfg.provider.clone(),
            base_url: cfg.base_url.clone(),
            model: cfg.model.clone(),
            api_key_masked: mask_secret(&cfg.api_key),
            has_api_key: has_key,
            temperature: cfg.temperature,
            privacy_redact_pii: cfg.privacy_redact_pii,
            local_only_lock: cfg.local_only_lock,
            offline_mode: cfg.offline_mode,
            default_persona: cfg.default_persona.clone(),
        }
    }

    pub fn get_llm_provider_config(&self) -> LedgerResult<LlmProviderConfigSummary> {
        let cfg = self.load_llm_provider_config_internal()?;
        Ok(Self::config_to_summary(&cfg))
    }

    fn lookup_vault_row(&self, provider: &str) -> LedgerResult<Option<(String, String, String)>> {
        self.ensure_llm_agent_tables()?;
        self.sqlite
            .query_row(
                "SELECT base_url, model, api_key FROM llm_provider_vault WHERE provider = ?1",
                params![provider],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)
    }

    pub fn list_llm_provider_vault(&self) -> LedgerResult<Vec<LlmProviderVaultEntry>> {
        self.ensure_llm_agent_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT provider, base_url, model, api_key, updated_at
                 FROM llm_provider_vault
                 ORDER BY updated_at DESC, provider ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                let api_key: String = r.get(3)?;
                let has_api_key = !api_key.trim().is_empty();
                Ok(LlmProviderVaultEntry {
                    provider: r.get(0)?,
                    base_url: r.get(1)?,
                    model: r.get(2)?,
                    api_key_masked: mask_secret(&api_key),
                    has_api_key,
                    updated_at: r.get(4)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn delete_llm_provider_vault_key(
        &mut self,
        provider: &str,
    ) -> LedgerResult<Vec<LlmProviderVaultEntry>> {
        self.ensure_llm_agent_tables()?;
        let canonical = normalize_provider(provider)?;
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "UPDATE llm_provider_vault SET api_key = '', updated_at = ?1 WHERE provider = ?2",
                params![now, canonical],
            )
            .map_err(db_err)?;
        self.sqlite
            .execute(
                "UPDATE llm_provider_config SET api_key = '', updated_at = ?1 WHERE id = ?2 AND provider = ?3",
                params![now, DEFAULT_CONFIG_ID, canonical],
            )
            .map_err(db_err)?;
        Self::record_audit(
            &self.sqlite,
            "DELETE_LLM_VAULT_KEY",
            "LLM_VAULT",
            &canonical,
            &format!("Cleared vaulted API key for provider '{canonical}'"),
        )?;
        self.list_llm_provider_vault()
    }

    pub fn save_llm_provider_config(
        &mut self,
        input: SaveLlmProviderConfigInput,
    ) -> LedgerResult<LlmProviderConfigSummary> {
        self.ensure_llm_agent_tables()?;
        let existing = self.load_llm_provider_config_internal()?;
        let provider = normalize_provider(&input.provider)?;
        let vault_existing = self.lookup_vault_row(&provider)?;
        let base_url = input.base_url.trim().to_string();
        let model = input.model.trim().to_string();
        let api_key = if is_masked_or_blank_secret(input.api_key.as_deref()) {
            // Restore ONLY this provider's own vaulted key (or existing active key if same provider).
            if let Some((_, _, vkey)) = vault_existing {
                if !vkey.trim().is_empty() {
                    vkey
                } else if provider == existing.provider {
                    existing.api_key
                } else {
                    String::new()
                }
            } else if provider == existing.provider {
                existing.api_key
            } else {
                String::new()
            }
        } else {
            input.api_key.unwrap_or_default().trim().to_string()
        };
        let temperature = input.temperature.clamp(0.0, 2.0);
        let default_persona = normalize_persona(&input.default_persona);
        let now = Utc::now().to_rfc3339();

        // Upsert into per-provider vault
        self.sqlite
            .execute(
                "INSERT INTO llm_provider_vault (provider, base_url, model, api_key, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(provider) DO UPDATE SET
                     base_url = excluded.base_url,
                     model = excluded.model,
                     api_key = excluded.api_key,
                     updated_at = excluded.updated_at",
                params![provider, base_url, model, api_key, now],
            )
            .map_err(db_err)?;

        self.sqlite
            .execute(
                "INSERT INTO llm_provider_config (
                    id, provider, base_url, model, api_key, temperature,
                    privacy_redact_pii, local_only_lock, offline_mode, default_persona, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(id) DO UPDATE SET
                    provider = excluded.provider,
                    base_url = excluded.base_url,
                    model = excluded.model,
                    api_key = excluded.api_key,
                    temperature = excluded.temperature,
                    privacy_redact_pii = excluded.privacy_redact_pii,
                    local_only_lock = excluded.local_only_lock,
                    offline_mode = excluded.offline_mode,
                    default_persona = excluded.default_persona,
                    updated_at = excluded.updated_at",
                params![
                    DEFAULT_CONFIG_ID,
                    provider,
                    base_url,
                    model,
                    api_key,
                    temperature,
                    if input.privacy_redact_pii { 1 } else { 0 },
                    if input.local_only_lock { 1 } else { 0 },
                    if input.offline_mode { 1 } else { 0 },
                    default_persona,
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "SAVE_LLM_CONFIG",
            "LLM_CONFIG",
            DEFAULT_CONFIG_ID,
            &format!(
                "Updated LLM provider config ({}, offline={}, local_only_lock={})",
                provider, input.offline_mode, input.local_only_lock
            ),
        )?;

        self.get_llm_provider_config()
    }

    pub fn prepare_list_llm_models(
        &self,
        input: Option<ListLlmModelsInput>,
    ) -> LedgerResult<PreparedListLlmModels> {
        let existing = self.load_llm_provider_config_internal()?;
        let inp = input.unwrap_or_default();

        let provider = match inp.provider.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(p) => normalize_provider(p)?,
            None => existing.provider.clone(),
        };
        let same_provider = provider == existing.provider;
        let vault_row = self.lookup_vault_row(&provider)?;

        let base_url = match inp.base_url {
            Some(u) => u.trim().to_string(),
            None if same_provider => existing.base_url.clone(),
            None => vault_row
                .as_ref()
                .map(|(bu, _, _)| bu.clone())
                .unwrap_or_default(),
        };

        // Never leak a saved API key across different providers — only check this provider's vault row or active config if same provider.
        let api_key = if !is_masked_or_blank_secret(inp.api_key.as_deref()) {
            inp.api_key.unwrap_or_default().trim().to_string()
        } else if let Some((_, _, vkey)) = vault_row {
            if !vkey.trim().is_empty() {
                vkey
            } else if same_provider {
                existing.api_key.clone()
            } else {
                String::new()
            }
        } else if same_provider {
            existing.api_key.clone()
        } else {
            String::new()
        };

        let local_only_lock = inp.local_only_lock.unwrap_or(existing.local_only_lock);
        let offline_mode = inp.offline_mode.unwrap_or(existing.offline_mode);

        if offline_mode {
            return Ok(PreparedListLlmModels {
                early_result: Some(ListLlmModelsResult {
                    provider,
                    endpoint: String::new(),
                    models: Vec::new(),
                    error: Some(
                        "Offline Mode is enabled. Disable Offline Mode to fetch live models from your provider."
                            .to_string(),
                    ),
                }),
                provider: String::new(),
                endpoint: String::new(),
                api_key: String::new(),
            });
        }

        let Some(endpoint) = resolve_provider_models_endpoint(&provider, &base_url)? else {
            return Ok(PreparedListLlmModels {
                early_result: Some(ListLlmModelsResult {
                    provider,
                    endpoint: String::new(),
                    models: Vec::new(),
                    error: Some(
                        "Enter a Base URL (e.g. https://openrouter.ai/api/v1 or http://localhost:1234/v1) to load available models."
                            .to_string(),
                    ),
                }),
                provider: String::new(),
                endpoint: String::new(),
                api_key: String::new(),
            });
        };

        if local_only_lock && !is_local_endpoint_url(&endpoint) {
            return Err(LedgerError::Validation(format!(
                "Local-only lock is enabled: refusing to contact non-local endpoint '{endpoint}'"
            )));
        }

        if provider_requires_api_key(&provider) && api_key.is_empty() {
            return Ok(PreparedListLlmModels {
                early_result: Some(ListLlmModelsResult {
                    provider,
                    endpoint,
                    models: Vec::new(),
                    error: Some("Enter an API key to load available models from this provider.".to_string()),
                }),
                provider: String::new(),
                endpoint: String::new(),
                api_key: String::new(),
            });
        }

        Ok(PreparedListLlmModels {
            early_result: None,
            provider,
            endpoint,
            api_key,
        })
    }

    pub fn list_llm_provider_models(
        &self,
        input: Option<ListLlmModelsInput>,
    ) -> LedgerResult<ListLlmModelsResult> {
        let prepared = self.prepare_list_llm_models(input)?;
        Ok(execute_prepared_list_llm_models(prepared))
    }

    pub fn prepare_llm_connection_test(&self) -> LedgerResult<PreparedConnectionTest> {
        let cfg = self.load_llm_provider_config_internal()?;

        if cfg.offline_mode {
            return Ok(PreparedConnectionTest {
                early_result: Some(LlmConnectionTestResult {
                    ok: true,
                    provider: cfg.provider,
                    model: cfg.model,
                    message: "Offline mode is active; deterministic local accounting assistant is ready."
                        .to_string(),
                    latency_ms: 0,
                }),
                provider: String::new(),
                model: String::new(),
                endpoint: String::new(),
                call: None,
            });
        }

        // Enforce local_only_lock before any network check
        let endpoint = resolve_provider_endpoint(&cfg)?;

        if provider_requires_api_key(&cfg.provider) && cfg.api_key.trim().is_empty() {
            return Ok(PreparedConnectionTest {
                early_result: Some(LlmConnectionTestResult {
                    ok: false,
                    provider: cfg.provider,
                    model: cfg.model,
                    message: "API key is missing. Provide a key or enable Offline Mode.".to_string(),
                    latency_ms: 0,
                }),
                provider: String::new(),
                model: String::new(),
                endpoint: String::new(),
                call: None,
            });
        }

        Ok(PreparedConnectionTest {
            early_result: None,
            provider: cfg.provider.clone(),
            model: cfg.model.clone(),
            endpoint,
            call: Some(PreparedLlmCall {
                cfg,
                system_prompt: "Respond briefly with 'OK' to confirm connectivity.".to_string(),
                user_prompt: "Ping".to_string(),
                image: None,
            }),
        })
    }

    pub fn test_llm_provider_connection(&self) -> LedgerResult<LlmConnectionTestResult> {
        let prepared = self.prepare_llm_connection_test()?;
        Ok(execute_prepared_connection_test(prepared))
    }

    // ========================================================================
    // Read-Only Agent Tools
    // ========================================================================

    pub fn execute_agent_readonly_tool(
        &self,
        tool_name: &str,
        args: &Value,
    ) -> LedgerResult<Value> {
        self.ensure_llm_agent_tables()?;
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let fy_start = format!("{}-01-01", &today[..4]);

        match tool_name.trim() {
            "get_company_overview" => {
                let meta = self.get_company_metadata()?;
                let accounts = self.list_accounts_with_balances(false, Some(&today))?;
                let cash_cents: i64 = accounts
                    .iter()
                    .filter(|a| a.account.account_subtype == AccountSubtype::Bank)
                    .map(|a| a.balance_cents)
                    .sum();
                let ar_balance_cents: i64 = accounts
                    .iter()
                    .filter(|a| a.account.account_subtype == AccountSubtype::AccountsReceivable)
                    .map(|a| a.balance_cents)
                    .sum();
                let ap_balance_cents: i64 = accounts
                    .iter()
                    .filter(|a| a.account.account_subtype == AccountSubtype::AccountsPayable)
                    .map(|a| a.balance_cents)
                    .sum();
                let pnl = self.get_profit_and_loss(
                    &fy_start,
                    &today,
                    AccountingBasis::Accrual,
                    ReportEngine::Sqlite,
                )?;
                let unmatched_bank_count: i64 = self
                    .sqlite
                    .query_row(
                        "SELECT COUNT(*) FROM bank_feed_items WHERE status = 'FOR_REVIEW'",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;
                let pending_proposals_count: i64 = self
                    .sqlite
                    .query_row(
                        "SELECT COUNT(*) FROM llm_agent_proposals WHERE status = 'PENDING'",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(db_err)?;

                Ok(json!({
                    "as_of_date": today,
                    "company": meta,
                    "active_account_count": accounts.len(),
                    "cash_balance_cents": cash_cents,
                    "ar_balance_cents": ar_balance_cents,
                    "ap_balance_cents": ap_balance_cents,
                    "ytd_income_cents": pnl.total_income_cents,
                    "ytd_expense_cents": pnl.total_expense_cents + pnl.total_cogs_cents,
                    "ytd_net_income_cents": pnl.net_income_cents,
                    "unmatched_bank_feed_count": unmatched_bank_count,
                    "pending_proposals_count": pending_proposals_count
                }))
            }
            "list_accounts" => {
                let include_inactive = args
                    .get("include_inactive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let as_of = args.get("as_of_date").and_then(Value::as_str);
                let rows = self.list_accounts_with_balances(include_inactive, as_of)?;
                serde_json::to_value(rows).map_err(db_err)
            }
            "get_trial_balance" => {
                let as_of = args
                    .get("as_of_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today);
                let tb = self.get_trial_balance(as_of, ReportEngine::Sqlite)?;
                serde_json::to_value(tb).map_err(db_err)
            }
            "get_profit_and_loss" | "get_pnl" => {
                let start = args
                    .get("start_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&fy_start);
                let end = args
                    .get("end_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today);
                let basis = match args
                    .get("basis")
                    .and_then(Value::as_str)
                    .unwrap_or("ACCRUAL")
                    .to_ascii_uppercase()
                    .as_str()
                {
                    "CASH" => AccountingBasis::Cash,
                    _ => AccountingBasis::Accrual,
                };
                let pnl = self.get_profit_and_loss(start, end, basis, ReportEngine::Sqlite)?;
                serde_json::to_value(pnl).map_err(db_err)
            }
            "get_balance_sheet" => {
                let as_of = args
                    .get("as_of_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today);
                let basis = match args
                    .get("basis")
                    .and_then(Value::as_str)
                    .unwrap_or("ACCRUAL")
                    .to_ascii_uppercase()
                    .as_str()
                {
                    "CASH" => AccountingBasis::Cash,
                    _ => AccountingBasis::Accrual,
                };
                let bs = self.get_balance_sheet(as_of, basis, ReportEngine::Sqlite)?;
                serde_json::to_value(bs).map_err(db_err)
            }
            "get_ar_aging" => {
                let as_of = args
                    .get("as_of_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today);
                let ar = self.get_ar_aging_report(as_of, ReportEngine::Sqlite)?;
                serde_json::to_value(ar).map_err(db_err)
            }
            "get_ap_aging" => {
                let as_of = args
                    .get("as_of_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today);
                let ap = self.get_ap_aging_report(as_of, ReportEngine::Sqlite)?;
                serde_json::to_value(ap).map_err(db_err)
            }
            "list_unmatched_bank_feed" => {
                let acct_id = args.get("bank_account_id").and_then(Value::as_str);
                let items: Vec<_> = self
                    .list_bank_feed_items(acct_id)?
                    .into_iter()
                    .filter(|i| i.status == "FOR_REVIEW")
                    .collect();
                serde_json::to_value(items).map_err(db_err)
            }
            "search_transactions" => {
                let q = args
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let start_date = args
                    .get("start_date")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("0000-01-01");
                let end_date = args
                    .get("end_date")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("9999-12-31");
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(25)
                    .clamp(1, 100) as usize;
                let like = format!("%{q}%");

                let mut je_stmt = self
                    .sqlite
                    .prepare(
                        "SELECT je.id, je.entry_number, je.entry_date, je.memo,
                                COALESCE(SUM(jl.debit_cents), 0) AS total_dr
                         FROM journal_entries je
                         LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
                         LEFT JOIN accounts a ON a.id = jl.account_id
                         WHERE je.status = 'POSTED'
                           AND je.entry_date >= ?1 AND je.entry_date <= ?2
                           AND (?3 = '%%'
                                OR lower(je.entry_number) LIKE ?3
                                OR lower(je.memo) LIKE ?3
                                OR lower(COALESCE(jl.description, '')) LIKE ?3
                                OR lower(COALESCE(a.name, '')) LIKE ?3)
                         GROUP BY je.id
                         ORDER BY je.entry_date DESC
                         LIMIT ?4",
                    )
                    .map_err(db_err)?;
                let journal_matches: Vec<Value> = je_stmt
                    .query_map(params![start_date, end_date, like, limit as i64], |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "entry_number": r.get::<_, String>(1)?,
                            "entry_date": r.get::<_, String>(2)?,
                            "memo": r.get::<_, String>(3)?,
                            "amount_cents": r.get::<_, i64>(4)?
                        }))
                    })
                    .map_err(db_err)?
                    .filter_map(Result::ok)
                    .collect();

                let mut bill_stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, bill_number, vendor_name, bill_date, total_cents, balance_due_cents, status, memo
                         FROM vendor_bills
                         WHERE status != 'VOIDED'
                           AND bill_date >= ?1 AND bill_date <= ?2
                           AND (?3 = '%%'
                                OR lower(bill_number) LIKE ?3
                                OR lower(vendor_name) LIKE ?3
                                OR lower(ref_no) LIKE ?3
                                OR lower(memo) LIKE ?3)
                         ORDER BY bill_date DESC
                         LIMIT ?4",
                    )
                    .map_err(db_err)?;
                let bill_matches: Vec<Value> = bill_stmt
                    .query_map(params![start_date, end_date, like, limit as i64], |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "bill_number": r.get::<_, String>(1)?,
                            "vendor_name": r.get::<_, String>(2)?,
                            "bill_date": r.get::<_, String>(3)?,
                            "total_cents": r.get::<_, i64>(4)?,
                            "balance_due_cents": r.get::<_, i64>(5)?,
                            "status": r.get::<_, String>(6)?,
                            "memo": r.get::<_, String>(7)?
                        }))
                    })
                    .map_err(db_err)?
                    .filter_map(Result::ok)
                    .collect();

                let mut inv_stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, invoice_number, customer_name, invoice_date, total_cents, balance_due_cents, status, memo
                         FROM invoices
                         WHERE status != 'VOIDED'
                           AND invoice_date >= ?1 AND invoice_date <= ?2
                           AND (?3 = '%%'
                                OR lower(invoice_number) LIKE ?3
                                OR lower(customer_name) LIKE ?3
                                OR lower(memo) LIKE ?3)
                         ORDER BY invoice_date DESC
                         LIMIT ?4",
                    )
                    .map_err(db_err)?;
                let invoice_matches: Vec<Value> = inv_stmt
                    .query_map(params![start_date, end_date, like, limit as i64], |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "invoice_number": r.get::<_, String>(1)?,
                            "customer_name": r.get::<_, String>(2)?,
                            "invoice_date": r.get::<_, String>(3)?,
                            "total_cents": r.get::<_, i64>(4)?,
                            "balance_due_cents": r.get::<_, i64>(5)?,
                            "status": r.get::<_, String>(6)?,
                            "memo": r.get::<_, String>(7)?
                        }))
                    })
                    .map_err(db_err)?
                    .filter_map(Result::ok)
                    .collect();

                Ok(json!({
                    "query": q,
                    "journal_entries": journal_matches,
                    "vendor_bills": bill_matches,
                    "invoices": invoice_matches
                }))
            }
            "run_readonly_sql" => {
                let sql = args
                    .get("sql")
                    .and_then(Value::as_str)
                    .ok_or_else(|| LedgerError::Validation("Missing required 'sql' argument".into()))?;
                let res = self.run_readonly_widget_sql(sql)?;
                serde_json::to_value(res).map_err(db_err)
            }
            other => Err(LedgerError::Validation(format!(
                "Unknown agent read-only tool '{other}'"
            ))),
        }
    }

    // ========================================================================
    // Sessions & Chat
    // ========================================================================

    pub fn list_agent_sessions(&self) -> LedgerResult<Vec<AgentSessionSummary>> {
        self.ensure_llm_agent_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT s.id, s.title, s.persona, COUNT(m.id) AS msg_count, s.updated_at
                 FROM llm_agent_sessions s
                 LEFT JOIN llm_agent_messages m ON m.session_id = s.id
                 GROUP BY s.id
                 ORDER BY s.updated_at DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AgentSessionSummary {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    persona: r.get(2)?,
                    message_count: r.get::<_, i64>(3)? as usize,
                    updated_at: r.get(4)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn get_agent_session_messages(
        &self,
        session_id: &str,
    ) -> LedgerResult<Vec<AgentMessageRecord>> {
        self.ensure_llm_agent_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, session_id, role, content, tool_calls_json, created_at
                 FROM llm_agent_messages
                 WHERE session_id = ?1
                 ORDER BY created_at ASC, rowid ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![session_id], |r| {
                Ok(AgentMessageRecord {
                    id: r.get(0)?,
                    session_id: r.get(1)?,
                    role: r.get(2)?,
                    content: r.get(3)?,
                    tool_calls_json: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    fn insert_agent_proposal(
        &self,
        session_id: Option<&str>,
        proposal_type: &str,
        title: &str,
        summary: &str,
        confidence: f64,
        payload_json: &str,
    ) -> LedgerResult<AgentProposal> {
        self.ensure_llm_agent_tables()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conf = confidence.clamp(0.0, 1.0);
        self.sqlite
            .execute(
                "INSERT INTO llm_agent_proposals (
                    id, session_id, proposal_type, title, summary, confidence,
                    payload_json, status, review_note, created_at, reviewed_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'PENDING', NULL, ?8, NULL)",
                params![id, session_id, proposal_type, title, summary, conf, payload_json, now],
            )
            .map_err(db_err)?;

        Ok(AgentProposal {
            id,
            session_id: session_id.map(str::to_string),
            proposal_type: proposal_type.to_string(),
            title: title.to_string(),
            summary: summary.to_string(),
            confidence: conf,
            payload_json: payload_json.to_string(),
            status: "PENDING".to_string(),
            review_note: None,
            created_at: now,
            reviewed_at: None,
        })
    }

    fn stage_proposals_from_llm_text(
        &self,
        session_id: &str,
        text: &str,
    ) -> LedgerResult<Vec<AgentProposal>> {
        let Some(marker_pos) = text.find("PROPOSALS_JSON:") else {
            return Ok(Vec::new());
        };
        let tail = &text[marker_pos + "PROPOSALS_JSON:".len()..];
        let Some(json_str) = extract_json_block(tail) else {
            return Ok(Vec::new());
        };
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&json_str) else {
            return Ok(Vec::new());
        };

        let mut created = Vec::new();
        let allowed = [
            "CREATE_JOURNAL_ENTRY",
            "CREATE_INVOICE",
            "CREATE_VENDOR_BILL",
            "CATEGORIZE_BANK_FEED",
            "CREATE_BANK_RULE",
        ];
        for item in items {
            let ptype = item
                .get("proposal_type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            if !allowed.contains(&ptype.as_str()) {
                continue;
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Proposed action")
                .trim();
            let summary = item
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or(title)
                .trim();
            let confidence = item
                .get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.75);
            let payload_val = item.get("payload").cloned().unwrap_or_else(|| json!({}));
            let payload_json = serde_json::to_string(&payload_val).map_err(db_err)?;
            created.push(self.insert_agent_proposal(
                Some(session_id),
                &ptype,
                title,
                summary,
                confidence,
                &payload_json,
            )?);
        }
        Ok(created)
    }

    fn build_offline_assistant_reply(
        &self,
        persona: &str,
        message: &str,
        context_snapshot: &Value,
        audit_summary_opt: Option<&MonthEndAuditReport>,
    ) -> String {
        let lower = message.to_ascii_lowercase();
        let ov = &context_snapshot["get_company_overview"];
        let cash = ov["cash_balance_cents"].as_i64().unwrap_or(0);
        let ar = ov["ar_balance_cents"].as_i64().unwrap_or(0);
        let ap = ov["ap_balance_cents"].as_i64().unwrap_or(0);
        let inc = ov["ytd_income_cents"].as_i64().unwrap_or(0);
        let exp = ov["ytd_expense_cents"].as_i64().unwrap_or(0);
        let net = ov["ytd_net_income_cents"].as_i64().unwrap_or(0);
        let unmatched = ov["unmatched_bank_feed_count"].as_i64().unwrap_or(0);
        let pending = ov["pending_proposals_count"].as_i64().unwrap_or(0);

        let mut lines = Vec::new();
        lines.push(format!(
            "[Offline {persona} Assistant] Live ledger snapshot as of {}:",
            ov["as_of_date"].as_str().unwrap_or("today")
        ));
        lines.push(format!(
            "• Cash: {} | A/R: {} | A/P: {}",
            fmt_money(cash),
            fmt_money(ar),
            fmt_money(ap)
        ));
        lines.push(format!(
            "• YTD Revenue: {} | Expenses & COGS: {} | Net Income: {}",
            fmt_money(inc),
            fmt_money(exp),
            fmt_money(net)
        ));
        if unmatched > 0 || pending > 0 {
            lines.push(format!(
                "• Queue: {unmatched} unmatched bank feed item(s), {pending} pending agent proposal(s)."
            ));
        }

        if let Some(tb) = context_snapshot.get("get_trial_balance") {
            let dr = tb["total_debit_cents"].as_i64().unwrap_or(0);
            let cr = tb["total_credit_cents"].as_i64().unwrap_or(0);
            let balanced = tb["is_balanced"].as_bool().unwrap_or(true);
            lines.push(format!(
                "• Trial Balance: Debits {} vs Credits {} ({})",
                fmt_money(dr),
                fmt_money(cr),
                if balanced { "BALANCED" } else { "OUT OF BALANCE" }
            ));
        }

        if let Some(ar_rep) = context_snapshot.get("get_ar_aging") {
            let gt = ar_rep["grand_total_cents"].as_i64().unwrap_or(0);
            let over90 = ar_rep["total_over_90_cents"].as_i64().unwrap_or(0);
            lines.push(format!(
                "• A/R Aging: {} open ({} over 90 days).",
                fmt_money(gt),
                fmt_money(over90)
            ));
        }

        if let Some(ap_rep) = context_snapshot.get("get_ap_aging") {
            let gt = ap_rep["grand_total_cents"].as_i64().unwrap_or(0);
            let over90 = ap_rep["total_over_90_cents"].as_i64().unwrap_or(0);
            lines.push(format!(
                "• A/P Aging: {} open ({} over 90 days).",
                fmt_money(gt),
                fmt_money(over90)
            ));
        }

        if let Some(audit) = audit_summary_opt {
            lines.push(format!(
                "• Month-End Audit Health Score: {}/100 ({} finding(s)). {}",
                audit.health_score,
                audit.findings.len(),
                audit.summary
            ));
        }

        if lower.contains("bank") && unmatched > 0 {
            lines.push(
                "Tip: Run AI Bank Feed Categorization to stage reviewable categorization proposals."
                    .to_string(),
            );
        } else if lower.contains("journal") || lower.contains("entry") {
            lines.push(
                "All write actions are staged as PENDING proposals for your review before posting."
                    .to_string(),
            );
        } else if inc > 0 && persona == "CFO_ANALYST" {
            let margin_pct = (net as f64 / inc as f64) * 100.0;
            lines.push(format!(
                "• Net profit margin stands at {margin_pct:.1}% YTD."
            ));
        } else if persona == "PERSONAL_COACH" && inc > 0 {
            let savings_rate = ((inc - exp) as f64 / inc as f64) * 100.0;
            lines.push(format!(
                "• Estimated YTD savings rate: {savings_rate:.1}%."
            ));
        }

        let wants_chart = ["chart", "graph", "plot", "visual", "pie", "bar", "trend"]
            .iter()
            .any(|kw| lower.contains(kw));
        if wants_chart {
            let has_bs = context_snapshot.get("get_balance_sheet").is_some();
            if has_bs {
                let bs = &context_snapshot["get_balance_sheet"];
                let assets = bs["total_assets_cents"].as_i64().unwrap_or(0) as f64 / 100.0;
                let liabs = bs["total_liabilities_cents"].as_i64().unwrap_or(0) as f64 / 100.0;
                let equity = bs["total_equity_cents"].as_i64().unwrap_or(0) as f64 / 100.0;
                let chart_type = if lower.contains("pie") || lower.contains("donut") {
                    "donut"
                } else {
                    "bar"
                };
                let chart = json!({
                    "type": chart_type,
                    "title": "Balance Sheet Snapshot",
                    "valueFormat": "currency",
                    "xKey": "label",
                    "series": [{ "key": "amount", "label": "Amount" }],
                    "data": [
                        { "label": "Assets", "amount": assets },
                        { "label": "Liabilities", "amount": liabs },
                        { "label": "Equity", "amount": equity }
                    ]
                });
                lines.push(String::new());
                lines.push("| Category | Amount |".to_string());
                lines.push("| :--- | ---: |".to_string());
                lines.push(format!("| Assets | {} |", fmt_money((assets * 100.0).round() as i64)));
                lines.push(format!("| Liabilities | {} |", fmt_money((liabs * 100.0).round() as i64)));
                lines.push(format!("| Equity | {} |", fmt_money((equity * 100.0).round() as i64)));
                lines.push(String::new());
                lines.push(format!(
                    "```chart\n{}\n```",
                    serde_json::to_string_pretty(&chart).unwrap_or_default()
                ));
            } else if inc != 0 || exp != 0 || net != 0 {
                let chart_type = if lower.contains("pie") {
                    "pie"
                } else if lower.contains("donut") {
                    "donut"
                } else if lower.contains("line") || lower.contains("trend") {
                    "line"
                } else if lower.contains("area") {
                    "area"
                } else {
                    "bar"
                };
                let chart = json!({
                    "type": chart_type,
                    "title": "YTD Revenue vs Expenses & Net Income",
                    "valueFormat": "currency",
                    "xKey": "label",
                    "series": [{ "key": "amount", "label": "Amount" }],
                    "data": [
                        { "label": "Revenue", "amount": inc as f64 / 100.0 },
                        { "label": "Expenses", "amount": exp as f64 / 100.0 },
                        { "label": "Net Income", "amount": net as f64 / 100.0 }
                    ]
                });
                lines.push(String::new());
                lines.push("| Metric | YTD Amount |".to_string());
                lines.push("| :--- | ---: |".to_string());
                lines.push(format!("| Revenue | {} |", fmt_money(inc)));
                lines.push(format!("| Expenses & COGS | {} |", fmt_money(exp)));
                lines.push(format!("| Net Income | {} |", fmt_money(net)));
                lines.push(String::new());
                lines.push(format!(
                    "```chart\n{}\n```",
                    serde_json::to_string_pretty(&chart).unwrap_or_default()
                ));
            }
        }

        lines.join("\n")
    }

    pub fn prepare_agent_chat_turn(
        &mut self,
        input: AgentChatInput,
    ) -> LedgerResult<PreparedAgentChatTurn> {
        self.ensure_llm_agent_tables()?;
        let msg = input.message.trim().to_string();
        if msg.is_empty() {
            return Err(LedgerError::Validation(
                "Agent chat message cannot be empty".to_string(),
            ));
        }

        let cfg = self.load_llm_provider_config_internal()?;
        let persona = input
            .persona
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(normalize_persona)
            .unwrap_or_else(|| cfg.default_persona.clone());
        let now = Utc::now().to_rfc3339();
        let today = Utc::now().format("%Y-%m-%d").to_string();

        // Ensure or create session
        let session_id = match input
            .session_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(sid) => {
                let exists: bool = self
                    .sqlite
                    .query_row(
                        "SELECT 1 FROM llm_agent_sessions WHERE id = ?1",
                        params![sid],
                        |_| Ok(true),
                    )
                    .optional()
                    .map_err(db_err)?
                    .unwrap_or(false);
                if !exists {
                    return Err(LedgerError::NotFound(format!(
                        "Agent session '{sid}' not found"
                    )));
                }
                sid.to_string()
            }
            None => {
                let sid = Uuid::new_v4().to_string();
                let title: String = msg.chars().take(60).collect();
                self.sqlite
                    .execute(
                        "INSERT INTO llm_agent_sessions (id, title, persona, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![sid, title, persona, now, now],
                    )
                    .map_err(db_err)?;
                sid
            }
        };

        // Persist user message
        self.sqlite
            .execute(
                "INSERT INTO llm_agent_messages (id, session_id, role, content, tool_calls_json, created_at)
                 VALUES (?1, ?2, 'user', ?3, NULL, ?4)",
                params![Uuid::new_v4().to_string(), session_id, msg, now],
            )
            .map_err(db_err)?;

        // Gather live context via read-only tools
        let mut tools_used = Vec::new();
        let mut context_map = serde_json::Map::new();
        let mut audit_report_opt = None;
        let lower = msg.to_ascii_lowercase();

        if input.include_live_context {
            let overview = self.execute_agent_readonly_tool("get_company_overview", &json!({}))?;
            context_map.insert("get_company_overview".to_string(), overview);
            tools_used.push("get_company_overview".to_string());

            if lower.contains("trial balance") || lower.contains("balanced") || lower.contains("audit") {
                if let Ok(v) = self.execute_agent_readonly_tool("get_trial_balance", &json!({})) {
                    context_map.insert("get_trial_balance".to_string(), v);
                    tools_used.push("get_trial_balance".to_string());
                }
            }
            if lower.contains("p&l")
                || lower.contains("profit")
                || lower.contains("income")
                || lower.contains("margin")
                || lower.contains("expense")
                || lower.contains("revenue")
                || lower.contains("chart")
            {
                if let Ok(v) = self.execute_agent_readonly_tool("get_profit_and_loss", &json!({})) {
                    context_map.insert("get_profit_and_loss".to_string(), v);
                    tools_used.push("get_profit_and_loss".to_string());
                }
            }
            if lower.contains("balance sheet") || lower.contains("equity") || lower.contains("asset") {
                if let Ok(v) = self.execute_agent_readonly_tool("get_balance_sheet", &json!({})) {
                    context_map.insert("get_balance_sheet".to_string(), v);
                    tools_used.push("get_balance_sheet".to_string());
                }
            }
            if lower.contains("ar")
                || lower.contains("receivable")
                || lower.contains("invoice")
                || lower.contains("customer")
            {
                if let Ok(v) = self.execute_agent_readonly_tool("get_ar_aging", &json!({})) {
                    context_map.insert("get_ar_aging".to_string(), v);
                    tools_used.push("get_ar_aging".to_string());
                }
            }
            if lower.contains("ap")
                || lower.contains("payable")
                || lower.contains("bill")
                || lower.contains("vendor")
            {
                if let Ok(v) = self.execute_agent_readonly_tool("get_ap_aging", &json!({})) {
                    context_map.insert("get_ap_aging".to_string(), v);
                    tools_used.push("get_ap_aging".to_string());
                }
            }
            if lower.contains("bank") || lower.contains("feed") || lower.contains("unmatched") {
                if let Ok(v) =
                    self.execute_agent_readonly_tool("list_unmatched_bank_feed", &json!({}))
                {
                    context_map.insert("list_unmatched_bank_feed".to_string(), v);
                    tools_used.push("list_unmatched_bank_feed".to_string());
                }
            }
            if lower.contains("account") || lower.contains("coa") || lower.contains("chart") {
                if let Ok(v) = self.execute_agent_readonly_tool("list_accounts", &json!({})) {
                    context_map.insert("list_accounts".to_string(), v);
                    tools_used.push("list_accounts".to_string());
                }
            }
            if lower.contains("audit")
                || lower.contains("anomaly")
                || lower.contains("month-end")
                || lower.contains("month end")
            {
                if let Ok(rep) = self.run_month_end_anomaly_audit(&today) {
                    audit_report_opt = Some(rep);
                }
            }
        }

        let context_snapshot = Value::Object(context_map);

        // Enforce local_only_lock whenever NOT in offline mode
        if !cfg.offline_mode && cfg.local_only_lock {
            let _ = resolve_provider_endpoint(&cfg)?;
        }

        let remote_call = if provider_ready_for_remote_call(&cfg) {
            let tool_loop_enabled = input.enable_tool_loop.unwrap_or(true) && input.include_live_context;
            let tool_loop_instructions = if tool_loop_enabled {
                "\n\nAutonomous Read-Only Tool Loop: If you need more live accounting data before answering, \
                 reply ONLY with `TOOL_CALL: {\"tool\":\"<name>\",\"args\":{...}}` using one of: \
                 `get_company_overview`, `get_trial_balance`, `get_pnl`, `get_balance_sheet`, \
                 `get_ar_aging`, `get_ap_aging`, `search_transactions` ({query, start_date?, end_date?, limit?}), \
                 or `run_readonly_sql` ({sql})."
            } else {
                ""
            };
            let system_prompt = format!(
                "{}\n\nSafety rule: NEVER claim to have posted or mutated the ledger. \
                 To suggest write actions (CREATE_JOURNAL_ENTRY, CREATE_INVOICE, CREATE_VENDOR_BILL, \
                 CATEGORIZE_BANK_FEED, CREATE_BANK_RULE), append a section starting with `PROPOSALS_JSON:` \
                 followed by a JSON array of objects with keys `proposal_type`, `title`, `summary`, \
                 `confidence`, and `payload`.\n\n\
                 Formatting capabilities: The UI natively renders:\n\
                 - Full **GitHub-flavored Markdown** (headings, tables, lists, bold/italic, code blocks)\n\
                 - **Interactive inline charts** via fenced ```chart JSON blocks using schema: \
                   {{\"type\":\"bar\"|\"line\"|\"area\"|\"pie\"|\"donut\",\"title\":\"...\",\"valueFormat\":\"currency\"|\"percent\"|\"number\",\"xKey\":\"label\",\"series\":[{{\"key\":\"amount\",\"label\":\"Amount\"}}],\"data\":[{{\"label\":\"...\",\"amount\":1234}}]}}\n\
                 - **Sandboxed inline HTML/SVG previews** via fenced ```html or ```svg blocks for custom visual reports/cards.{tool_loop_instructions}",
                persona_system_prompt(&persona)
            );
            let ctx_json = serde_json::to_string_pretty(&context_snapshot).unwrap_or_default();
            let mut user_prompt = if input.include_live_context {
                format!("Live Financial Context (JSON):\n{ctx_json}\n\nUser Question:\n{msg}")
            } else {
                msg.clone()
            };

            // Process optional drag-and-drop chat attachments (text, PDF, first image)
            let mut attached_image: Option<(String, String)> = None;
            if let Some(atts) = input.attachments.as_ref() {
                for att in atts {
                    let fname = att.file_name.trim();
                    let mime = att.mime_type.trim();
                    let lower_mime = mime.to_ascii_lowercase();
                    let lower_name = fname.to_ascii_lowercase();
                    if let Some(txt) = att.text_content.as_deref().filter(|s| !s.trim().is_empty()) {
                        let snippet = truncate_utf8_bytes(txt, MAX_TEXT_ATTACHMENT_BYTES);
                        user_prompt.push_str(&format!(
                            "\n\n[Attached File: {fname} ({mime})]\n{snippet}"
                        ));
                    } else if lower_mime.starts_with("image/") {
                        if attached_image.is_none() {
                            if let Some(b64) = att.base64_data.as_deref() {
                                let clean = b64.split(',').next_back().unwrap_or(b64).trim();
                                if !clean.is_empty() {
                                    attached_image = Some((mime.to_string(), clean.to_string()));
                                    user_prompt.push_str(&format!(
                                        "\n\n[Attached Image: {fname} ({mime})]"
                                    ));
                                }
                            }
                        }
                    } else if lower_mime == "application/pdf" || lower_name.ends_with(".pdf") {
                        if let Some(b64) = att.base64_data.as_deref() {
                            let clean = b64.split(',').next_back().unwrap_or(b64).trim();
                            if let Ok(pdf_bytes) = BASE64.decode(clean.as_bytes()) {
                                let preview = extract_pdf_text_preview(&pdf_bytes);
                                if !preview.is_empty() {
                                    user_prompt.push_str(&format!(
                                        "\n\n[Attached PDF Text Preview: {fname}]\n{preview}"
                                    ));
                                } else {
                                    user_prompt.push_str(&format!(
                                        "\n\n[Attached PDF: {fname} — no extractable text found]"
                                    ));
                                }
                            }
                        }
                    }
                }
            }

            Some(PreparedLlmCall {
                cfg,
                system_prompt,
                user_prompt,
                image: attached_image,
            })
        } else {
            None
        };

        Ok(PreparedAgentChatTurn {
            session_id,
            persona,
            msg,
            tools_used,
            context_snapshot,
            audit_report_opt,
            remote_call,
        })
    }

    pub fn finalize_agent_chat_turn(
        &mut self,
        prepared: PreparedAgentChatTurn,
        remote_result: Option<Result<String, String>>,
    ) -> LedgerResult<AgentChatResponse> {
        let mut proposals_created = Vec::new();
        let mut used_offline_fallback = false;

        let assistant_text = match remote_result {
            Some(Ok(reply)) => {
                proposals_created =
                    self.stage_proposals_from_llm_text(&prepared.session_id, &reply)?;
                reply
            }
            Some(Err(err)) => {
                used_offline_fallback = true;
                let fallback = self.build_offline_assistant_reply(
                    &prepared.persona,
                    &prepared.msg,
                    &prepared.context_snapshot,
                    prepared.audit_report_opt.as_ref(),
                );
                format!(
                    "(Remote LLM unavailable: {err}. Showing local offline analysis.)\n\n{fallback}"
                )
            }
            None => {
                used_offline_fallback = true;
                self.build_offline_assistant_reply(
                    &prepared.persona,
                    &prepared.msg,
                    &prepared.context_snapshot,
                    prepared.audit_report_opt.as_ref(),
                )
            }
        };

        let tool_calls_json = if prepared.tools_used.is_empty() {
            None
        } else {
            Some(serde_json::to_string(&prepared.tools_used).map_err(db_err)?)
        };
        let asst_id = Uuid::new_v4().to_string();
        let asst_now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO llm_agent_messages (id, session_id, role, content, tool_calls_json, created_at)
                 VALUES (?1, ?2, 'assistant', ?3, ?4, ?5)",
                params![
                    asst_id,
                    prepared.session_id,
                    assistant_text,
                    tool_calls_json,
                    asst_now
                ],
            )
            .map_err(db_err)?;

        self.sqlite
            .execute(
                "UPDATE llm_agent_sessions SET updated_at = ?1, persona = ?2 WHERE id = ?3",
                params![asst_now, prepared.persona, prepared.session_id],
            )
            .map_err(db_err)?;

        let assistant_message = AgentMessageRecord {
            id: asst_id,
            session_id: prepared.session_id.clone(),
            role: "assistant".to_string(),
            content: assistant_text,
            tool_calls_json,
            created_at: asst_now,
        };

        Ok(AgentChatResponse {
            session_id: prepared.session_id,
            assistant_message,
            tools_used: prepared.tools_used,
            proposals_created,
            used_offline_fallback,
        })
    }

    pub fn run_agent_chat_turn(&mut self, input: AgentChatInput) -> LedgerResult<AgentChatResponse> {
        let prepared = self.prepare_agent_chat_turn(input)?;
        let remote_result = prepared
            .remote_call
            .as_ref()
            .map(|call| execute_prepared_llm_call(call).map_err(|e| e.to_string()));
        self.finalize_agent_chat_turn(prepared, remote_result)
    }

    // ========================================================================
    // Proposals Workflow (Human-in-the-Loop)
    // ========================================================================

    pub fn list_agent_proposals(
        &self,
        status_filter: Option<&str>,
    ) -> LedgerResult<Vec<AgentProposal>> {
        self.ensure_llm_agent_tables()?;
        let filter = status_filter
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());

        let sql = if filter.is_some() {
            "SELECT id, session_id, proposal_type, title, summary, confidence,
                    payload_json, status, review_note, created_at, reviewed_at
             FROM llm_agent_proposals
             WHERE status = ?1
             ORDER BY created_at DESC"
        } else {
            "SELECT id, session_id, proposal_type, title, summary, confidence,
                    payload_json, status, review_note, created_at, reviewed_at
             FROM llm_agent_proposals
             ORDER BY created_at DESC"
        };

        let mut stmt = self.sqlite.prepare(sql).map_err(db_err)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<AgentProposal> {
            Ok(AgentProposal {
                id: r.get(0)?,
                session_id: r.get(1)?,
                proposal_type: r.get(2)?,
                title: r.get(3)?,
                summary: r.get(4)?,
                confidence: r.get(5)?,
                payload_json: r.get(6)?,
                status: r.get(7)?,
                review_note: r.get(8)?,
                created_at: r.get(9)?,
                reviewed_at: r.get(10)?,
            })
        };

        let rows = if let Some(st) = filter {
            stmt.query_map(params![st], map_row)
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?
        } else {
            stmt.query_map([], map_row)
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?
        };
        Ok(rows)
    }

    fn get_agent_proposal(&self, proposal_id: &str) -> LedgerResult<AgentProposal> {
        self.ensure_llm_agent_tables()?;
        self.sqlite
            .query_row(
                "SELECT id, session_id, proposal_type, title, summary, confidence,
                        payload_json, status, review_note, created_at, reviewed_at
                 FROM llm_agent_proposals
                 WHERE id = ?1",
                params![proposal_id],
                |r| {
                    Ok(AgentProposal {
                        id: r.get(0)?,
                        session_id: r.get(1)?,
                        proposal_type: r.get(2)?,
                        title: r.get(3)?,
                        summary: r.get(4)?,
                        confidence: r.get(5)?,
                        payload_json: r.get(6)?,
                        status: r.get(7)?,
                        review_note: r.get(8)?,
                        created_at: r.get(9)?,
                        reviewed_at: r.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Agent proposal '{proposal_id}' not found")))
    }

    fn resolve_account_id_from_value(
        &self,
        id_val: Option<&str>,
        code_val: Option<&str>,
    ) -> LedgerResult<String> {
        if let Some(id) = id_val.map(str::trim).filter(|s| !s.is_empty()) {
            let exists: bool = self
                .sqlite
                .query_row("SELECT 1 FROM accounts WHERE id = ?1", params![id], |_| {
                    Ok(true)
                })
                .optional()
                .map_err(db_err)?
                .unwrap_or(false);
            if exists {
                return Ok(id.to_string());
            }
        }
        if let Some(code) = code_val.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(found) = self
                .sqlite
                .query_row(
                    "SELECT id FROM accounts WHERE code = ?1 LIMIT 1",
                    params![code],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(db_err)?
            {
                return Ok(found);
            }
        }
        Err(LedgerError::Validation(
            "Unable to resolve target account from proposal payload".to_string(),
        ))
    }

    fn find_or_create_vendor_id(&mut self, vendor_name: &str) -> LedgerResult<String> {
        let trimmed = vendor_name.trim();
        let name = if trimmed.is_empty() {
            "Scanned Receipt Vendor"
        } else {
            trimmed
        };
        if let Some(id) = self
            .sqlite
            .query_row(
                "SELECT id FROM vendors WHERE lower(name) = lower(?1) LIMIT 1",
                params![name],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(db_err)?
        {
            return Ok(id);
        }
        let v = self.create_vendor(NewVendorInput {
            name: name.to_string(),
            company_name: name.to_string(),
            email: String::new(),
            phone: String::new(),
            address: String::new(),
            terms: "Net 30".to_string(),
            tax_id: String::new(),
            is_1099_eligible: false,
        })?;
        Ok(v.id)
    }

    fn find_or_create_customer_id(&mut self, customer_name: &str) -> LedgerResult<String> {
        let trimmed = customer_name.trim();
        let name = if trimmed.is_empty() {
            "General Customer"
        } else {
            trimmed
        };
        if let Some(id) = self
            .sqlite
            .query_row(
                "SELECT id FROM customers WHERE lower(name) = lower(?1) LIMIT 1",
                params![name],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(db_err)?
        {
            return Ok(id);
        }
        let c = self.create_customer(NewCustomerInput {
            name: name.to_string(),
            company_name: name.to_string(),
            parent_id: None,
            email: String::new(),
            phone: String::new(),
            billing_address: String::new(),
            terms: "Net 30".to_string(),
            credit_limit_cents: 0,
        })?;
        Ok(c.id)
    }

    pub fn approve_agent_proposal(&mut self, proposal_id: &str) -> LedgerResult<AgentProposal> {
        let proposal = self.get_agent_proposal(proposal_id)?;
        if proposal.status != "PENDING" {
            return Err(LedgerError::Conflict(format!(
                "Proposal '{proposal_id}' is already {}",
                proposal.status
            )));
        }

        let payload: Value = serde_json::from_str(&proposal.payload_json).map_err(|e| {
            LedgerError::Validation(format!("Invalid proposal payload JSON: {e}"))
        })?;
        let today = Utc::now().format("%Y-%m-%d").to_string();

        let execution_summary = match proposal.proposal_type.as_str() {
            "CREATE_JOURNAL_ENTRY" => {
                let entry_date = payload
                    .get("entry_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today)
                    .to_string();
                let memo = payload
                    .get("memo")
                    .and_then(Value::as_str)
                    .unwrap_or(&proposal.title)
                    .to_string();
                let post_immediately = payload
                    .get("post_immediately")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let raw_lines = payload
                    .get("lines")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        LedgerError::Validation("Journal entry proposal is missing 'lines'".into())
                    })?;
                if raw_lines.len() < 2 {
                    return Err(LedgerError::InsufficientLines(raw_lines.len()));
                }

                let mut lines = Vec::with_capacity(raw_lines.len());
                let mut total_dr = 0i64;
                let mut total_cr = 0i64;
                for l in raw_lines {
                    let acct_id = self.resolve_account_id_from_value(
                        l.get("account_id").and_then(Value::as_str),
                        l.get("account_code").and_then(Value::as_str),
                    )?;
                    let dr = l.get("debit_cents").map(parse_money_to_cents).unwrap_or(0);
                    let cr = l.get("credit_cents").map(parse_money_to_cents).unwrap_or(0);
                    total_dr += dr;
                    total_cr += cr;
                    lines.push(NewJournalLineInput {
                        account_id: acct_id,
                        description: l
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        debit_cents: dr,
                        credit_cents: cr,
                    });
                }

                if total_dr != total_cr {
                    return Err(LedgerError::UnbalancedEntry {
                        debits_cents: total_dr,
                        credits_cents: total_cr,
                    });
                }

                let je = self.create_journal_entry(NewJournalEntryInput {
                    entry_number: payload
                        .get("entry_number")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    entry_date,
                    memo,
                    post_immediately,
                    source_type: Some("AGENT_PROPOSAL".to_string()),
                    lines,
                })?;
                format!("Created Journal Entry {}", je.entry_number)
            }
            "CREATE_INVOICE" => {
                let customer_id = if let Some(cid) = payload
                    .get("customer_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    cid.to_string()
                } else {
                    let cname = payload
                        .get("customer_name")
                        .and_then(Value::as_str)
                        .unwrap_or("General Customer");
                    self.find_or_create_customer_id(cname)?
                };
                let invoice_date = payload
                    .get("invoice_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today)
                    .to_string();
                let due_date = payload
                    .get("due_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&invoice_date)
                    .to_string();
                let raw_lines = payload
                    .get("lines")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        LedgerError::Validation("Invoice proposal is missing 'lines'".into())
                    })?;
                let mut lines = Vec::with_capacity(raw_lines.len());
                for l in raw_lines {
                    let qty = l
                        .get("quantity_hundredths")
                        .and_then(Value::as_i64)
                        .unwrap_or(100);
                    let amt = l.get("amount_cents").map(parse_money_to_cents).unwrap_or(0);
                    let unit = l
                        .get("unit_price_cents")
                        .map(parse_money_to_cents)
                        .unwrap_or(amt);
                    let income_account_id = self
                        .resolve_account_id_from_value(
                            l.get("income_account_id").and_then(Value::as_str),
                            l.get("account_code").and_then(Value::as_str),
                        )
                        .ok();
                    lines.push(NewInvoiceLineInput {
                        item_id: l.get("item_id").and_then(Value::as_str).map(str::to_string),
                        item_name: l
                            .get("item_name")
                            .and_then(Value::as_str)
                            .unwrap_or("Services")
                            .to_string(),
                        description: l
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        quantity_hundredths: qty,
                        unit_price_cents: unit,
                        amount_cents: if amt > 0 { amt } else { (qty * unit) / 100 },
                        income_account_id,
                        class_name: l
                            .get("class_name")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        is_taxable: l
                            .get("is_taxable")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    });
                }
                let inv = self.create_invoice(NewInvoiceInput {
                    invoice_number: payload
                        .get("invoice_number")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    customer_id,
                    invoice_date,
                    due_date,
                    terms: payload
                        .get("terms")
                        .and_then(Value::as_str)
                        .unwrap_or("Net 30")
                        .to_string(),
                    ar_account_id: payload
                        .get("ar_account_id")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    memo: payload
                        .get("memo")
                        .and_then(Value::as_str)
                        .unwrap_or(&proposal.title)
                        .to_string(),
                    customer_message: payload
                        .get("customer_message")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    tax_rate_bps: payload
                        .get("tax_rate_bps")
                        .and_then(Value::as_i64)
                        .unwrap_or(0),
                    post_immediately: payload
                        .get("post_immediately")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                    lines,
                })?;
                format!("Created Invoice {}", inv.invoice_number)
            }
            "CREATE_VENDOR_BILL" => {
                let vendor_id = if let Some(vid) = payload
                    .get("vendor_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    vid.to_string()
                } else {
                    let vname = payload
                        .get("vendor_name")
                        .and_then(Value::as_str)
                        .unwrap_or("Scanned Receipt Vendor");
                    self.find_or_create_vendor_id(vname)?
                };
                let bill_date = payload
                    .get("bill_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&today)
                    .to_string();
                let due_date = payload
                    .get("due_date")
                    .and_then(Value::as_str)
                    .unwrap_or(&bill_date)
                    .to_string();
                let raw_lines = payload
                    .get("lines")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        LedgerError::Validation("Vendor bill proposal is missing 'lines'".into())
                    })?;
                let mut lines = Vec::with_capacity(raw_lines.len());
                for l in raw_lines {
                    let acct_id = self.resolve_account_id_from_value(
                        l.get("expense_account_id")
                            .or_else(|| l.get("account_id"))
                            .and_then(Value::as_str),
                        l.get("account_code").and_then(Value::as_str),
                    )?;
                    lines.push(NewVendorBillLineInput {
                        expense_account_id: acct_id,
                        item_id: l.get("item_id").and_then(Value::as_str).map(str::to_string),
                        item_name: l
                            .get("item_name")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        description: l
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        amount_cents: l.get("amount_cents").map(parse_money_to_cents).unwrap_or(0),
                        customer_job_id: l
                            .get("customer_job_id")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        is_billable: l
                            .get("is_billable")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        class_name: l
                            .get("class_name")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    });
                }
                let bill = self.create_vendor_bill(NewVendorBillInput {
                    bill_number: payload
                        .get("bill_number")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    vendor_id,
                    ref_no: payload
                        .get("ref_no")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    bill_date,
                    due_date,
                    terms: payload
                        .get("terms")
                        .and_then(Value::as_str)
                        .unwrap_or("Net 30")
                        .to_string(),
                    ap_account_id: payload
                        .get("ap_account_id")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    memo: payload
                        .get("memo")
                        .and_then(Value::as_str)
                        .unwrap_or(&proposal.title)
                        .to_string(),
                    lines,
                })?;
                format!("Created Vendor Bill {}", bill.bill_number)
            }
            "CATEGORIZE_BANK_FEED" => {
                let feed_item_id = payload
                    .get("feed_item_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        LedgerError::Validation(
                            "Bank feed proposal is missing 'feed_item_id'".into(),
                        )
                    })?
                    .to_string();
                let action = payload
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or("ADD_NEW")
                    .to_string();
                let target_account_id = if action.eq_ignore_ascii_case("ADD_NEW") {
                    Some(self.resolve_account_id_from_value(
                        payload.get("target_account_id").and_then(Value::as_str),
                        payload.get("target_account_code").and_then(Value::as_str),
                    )?)
                } else {
                    payload
                        .get("target_account_id")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                };
                let accepted = self.accept_bank_feed_item(AcceptBankFeedItemInput {
                    feed_item_id,
                    action,
                    target_account_id,
                    payee_name: payload
                        .get("payee_name")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    memo: payload
                        .get("memo")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    class_name: payload
                        .get("class_name")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    matched_journal_entry_id: payload
                        .get("matched_journal_entry_id")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                })?;
                format!("Categorized bank feed item {} ({})", accepted.payee_name, accepted.status)
            }
            "CREATE_BANK_RULE" => {
                let target_account_id = self.resolve_account_id_from_value(
                    payload.get("target_account_id").and_then(Value::as_str),
                    payload.get("target_account_code").and_then(Value::as_str),
                )?;
                let rule = self.create_bank_feed_rule(NewBankFeedRuleInput {
                    rule_name: payload
                        .get("rule_name")
                        .and_then(Value::as_str)
                        .unwrap_or(&proposal.title)
                        .to_string(),
                    match_text: payload
                        .get("match_text")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            LedgerError::Validation(
                                "Bank rule proposal is missing 'match_text'".into(),
                            )
                        })?
                        .to_string(),
                    direction: payload
                        .get("direction")
                        .and_then(Value::as_str)
                        .unwrap_or("ANY")
                        .to_string(),
                    assign_payee: payload
                        .get("assign_payee")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    target_account_id,
                    class_name: payload
                        .get("class_name")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    auto_clear: payload
                        .get("auto_clear")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                    priority: payload
                        .get("priority")
                        .and_then(Value::as_i64)
                        .unwrap_or(10) as i32,
                })?;
                format!("Created Bank Rule '{}'", rule.rule_name)
            }
            other => {
                return Err(LedgerError::Validation(format!(
                    "Unsupported proposal type '{other}'"
                )));
            }
        };

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "UPDATE llm_agent_proposals
                 SET status = 'APPROVED', review_note = ?1, reviewed_at = ?2
                 WHERE id = ?3",
                params![execution_summary, now, proposal_id],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "APPROVE_AGENT_PROPOSAL",
            "AGENT_PROPOSAL",
            proposal_id,
            &format!("Approved {}: {}", proposal.proposal_type, execution_summary),
        )?;

        self.get_agent_proposal(proposal_id)
    }

    pub fn reject_agent_proposal(
        &mut self,
        proposal_id: &str,
        reason: Option<&str>,
    ) -> LedgerResult<AgentProposal> {
        let proposal = self.get_agent_proposal(proposal_id)?;
        if proposal.status != "PENDING" {
            return Err(LedgerError::Conflict(format!(
                "Proposal '{proposal_id}' is already {}",
                proposal.status
            )));
        }
        let now = Utc::now().to_rfc3339();
        let note = reason
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Rejected by reviewer")
            .to_string();
        self.sqlite
            .execute(
                "UPDATE llm_agent_proposals
                 SET status = 'REJECTED', review_note = ?1, reviewed_at = ?2
                 WHERE id = ?3",
                params![note, now, proposal_id],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "REJECT_AGENT_PROPOSAL",
            "AGENT_PROPOSAL",
            proposal_id,
            &format!("Rejected {}: {}", proposal.proposal_type, note),
        )?;

        self.get_agent_proposal(proposal_id)
    }

    // ========================================================================
    // AI Bank Feed Categorization
    // ========================================================================

    pub fn prepare_bank_feed_categorization(
        &self,
        max_items: usize,
    ) -> LedgerResult<PreparedBankFeedCategorization> {
        self.ensure_llm_agent_tables()?;
        let cfg = self.load_llm_provider_config_internal()?;
        if !cfg.offline_mode && cfg.local_only_lock {
            let _ = resolve_provider_endpoint(&cfg)?;
        }

        let limit = max_items.clamp(1, 100);
        let feed_items: Vec<_> = self
            .list_bank_feed_items(None)?
            .into_iter()
            .filter(|i| i.status == "FOR_REVIEW")
            .take(limit)
            .collect();

        if feed_items.is_empty() {
            return Ok(PreparedBankFeedCategorization {
                items: Vec::new(),
                accounts: Vec::new(),
                remote_call: None,
            });
        }

        // Skip items that already have a PENDING categorization proposal
        let existing_pending_feed_ids: HashSet<String> = self
            .list_agent_proposals(Some("PENDING"))?
            .into_iter()
            .filter(|p| p.proposal_type == "CATEGORIZE_BANK_FEED")
            .filter_map(|p| {
                serde_json::from_str::<Value>(&p.payload_json)
                    .ok()
                    .and_then(|v| v.get("feed_item_id").and_then(Value::as_str).map(str::to_string))
            })
            .collect();

        let items_to_process: Vec<_> = feed_items
            .into_iter()
            .filter(|i| !existing_pending_feed_ids.contains(&i.id))
            .collect();
        if items_to_process.is_empty() {
            return Ok(PreparedBankFeedCategorization {
                items: Vec::new(),
                accounts: Vec::new(),
                remote_call: None,
            });
        }

        let accounts = self.list_accounts_with_balances(false, None)?;
        let remote_call = if provider_ready_for_remote_call(&cfg) {
            let coa_list: Vec<Value> = accounts
                .iter()
                .filter(|a| {
                    matches!(
                        a.account.account_type,
                        AccountType::Expense | AccountType::Revenue
                    )
                })
                .map(|a| {
                    json!({
                        "id": a.account.id,
                        "code": a.account.code,
                        "name": a.account.name,
                        "type": a.account.account_type.as_str()
                    })
                })
                .collect();
            let feed_list: Vec<Value> = items_to_process
                .iter()
                .map(|i| {
                    json!({
                        "feed_item_id": i.id,
                        "date": i.posted_date,
                        "payee": i.payee_name,
                        "memo": i.memo,
                        "amount_cents": i.amount_cents
                    })
                })
                .collect();
            let prompt = format!(
                "Categorize each bank feed item using the best account from COA.\n\
                 COA: {}\n\
                 Items: {}\n\
                 Respond ONLY with a JSON array of objects: \
                 [{{\"feed_item_id\":\"...\",\"account_id\":\"...\",\"confidence\":0.0-1.0,\"reason\":\"...\"}}]",
                serde_json::to_string(&coa_list).unwrap_or_default(),
                serde_json::to_string(&feed_list).unwrap_or_default()
            );
            Some(PreparedLlmCall {
                cfg,
                system_prompt:
                    "You are an expert bookkeeper categorizing bank transactions. Output JSON only."
                        .to_string(),
                user_prompt: prompt,
                image: None,
            })
        } else {
            None
        };

        Ok(PreparedBankFeedCategorization {
            items: items_to_process,
            accounts,
            remote_call,
        })
    }

    pub fn finalize_bank_feed_categorization(
        &mut self,
        prepared: PreparedBankFeedCategorization,
        remote_result: Option<Result<String, String>>,
    ) -> LedgerResult<Vec<AgentProposal>> {
        if prepared.items.is_empty() {
            return Ok(Vec::new());
        }

        let mut llm_suggestions: HashMap<String, (String, f64, String)> = HashMap::new();
        if let Some(Ok(reply)) = remote_result {
            if let Some(json_str) = extract_json_block(&reply) {
                if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&json_str) {
                    for entry in arr {
                        let fid = entry.get("feed_item_id").and_then(Value::as_str);
                        let aid = entry.get("account_id").and_then(Value::as_str);
                        let conf = entry.get("confidence").and_then(Value::as_f64).unwrap_or(0.8);
                        let reason = entry
                            .get("reason")
                            .and_then(Value::as_str)
                            .unwrap_or("LLM classification");
                        if let (Some(fid), Some(aid)) = (fid, aid) {
                            if prepared.accounts.iter().any(|a| a.account.id == aid) {
                                llm_suggestions.insert(
                                    fid.to_string(),
                                    (aid.to_string(), conf.clamp(0.0, 1.0), reason.to_string()),
                                );
                            }
                        }
                    }
                }
            }
        }

        // Load historical payee -> account mappings from prior posted direct disbursements
        let mut payee_history: HashMap<String, String> = HashMap::new();
        let mut hstmt = self
            .sqlite
            .prepare(
                "SELECT lower(dd.payee_name), ddl.expense_account_id
                 FROM direct_disbursements dd
                 JOIN direct_disbursement_lines ddl ON ddl.disbursement_id = dd.id
                 ORDER BY dd.disbursement_date DESC
                 LIMIT 200",
            )
            .map_err(db_err)?;
        let hrows = hstmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(db_err)?;
        for hr in hrows.flatten() {
            payee_history.entry(hr.0).or_insert(hr.1);
        }
        drop(hstmt);

        let mut proposals = Vec::new();
        for item in &prepared.items {
            let (acct_id, confidence, reason) = if let Some(s) = llm_suggestions.get(&item.id) {
                s.clone()
            } else if let Some(rule_acct_id) = item.suggested_account_id.clone() {
                (
                    rule_acct_id,
                    0.95,
                    format!(
                        "Matched bank rule '{}'",
                        item.suggested_rule_name.as_deref().unwrap_or("rule")
                    ),
                )
            } else if let Some(hist_id) = payee_history.get(&item.payee_name.to_ascii_lowercase()) {
                (hist_id.clone(), 0.88, "Matched historical payee categorization".to_string())
            } else {
                let (id, conf, rsn) = match_account_by_keywords(
                    &prepared.accounts,
                    &item.payee_name,
                    &item.memo,
                    item.amount_cents,
                )?;
                (id, conf, rsn)
            };

            let acct_label = prepared
                .accounts
                .iter()
                .find(|a| a.account.id == acct_id)
                .map(|a| format!("{} · {}", a.account.code, a.account.name))
                .unwrap_or_else(|| acct_id.clone());

            let payload = json!({
                "feed_item_id": item.id,
                "action": "ADD_NEW",
                "target_account_id": acct_id,
                "payee_name": item.payee_name,
                "memo": item.memo,
                "amount_cents": item.amount_cents
            });
            let title = format!("Categorize '{}' -> {}", item.payee_name, acct_label);
            let summary = format!(
                "{} on {} ({}). {}",
                fmt_money(item.amount_cents),
                item.posted_date,
                item.memo,
                reason
            );
            proposals.push(self.insert_agent_proposal(
                None,
                "CATEGORIZE_BANK_FEED",
                &title,
                &summary,
                confidence,
                &serde_json::to_string(&payload).map_err(db_err)?,
            )?);
        }

        Ok(proposals)
    }

    pub fn categorize_bank_feed_with_agent(
        &mut self,
        max_items: usize,
    ) -> LedgerResult<Vec<AgentProposal>> {
        let prepared = self.prepare_bank_feed_categorization(max_items)?;
        let remote_result = prepared
            .remote_call
            .as_ref()
            .map(|call| execute_prepared_llm_call(call).map_err(|e| e.to_string()));
        self.finalize_bank_feed_categorization(prepared, remote_result)
    }

    // ========================================================================
    // Vision LLM Receipt Extraction
    // ========================================================================

    pub fn prepare_receipt_vision_extraction(
        &self,
        file_name: &str,
        mime_type: &str,
        base64_data: &str,
    ) -> LedgerResult<PreparedReceiptVisionExtraction> {
        self.ensure_llm_agent_tables()?;
        let cfg = self.load_llm_provider_config_internal()?;
        if !cfg.offline_mode && cfg.local_only_lock {
            let _ = resolve_provider_endpoint(&cfg)?;
        }

        let clean_b64 = base64_data
            .split(',')
            .next_back()
            .unwrap_or(base64_data)
            .trim()
            .to_string();
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let accounts = self.list_accounts_with_balances(false, None)?;
        let provider_name = cfg.provider.clone();

        let remote_call = if provider_ready_for_remote_call(&cfg) {
            let prompt = "Extract this receipt/invoice into strict JSON ONLY:\n\
                {\"vendor_name\":\"...\",\"bill_date\":\"YYYY-MM-DD\",\"ref_no\":\"...\",\
                \"total_cents\":1234,\"memo\":\"...\",\"confidence\":0.9}"
                .to_string();
            Some(PreparedLlmCall {
                cfg,
                system_prompt: "You are an OCR accounting assistant. Return JSON only.".to_string(),
                user_prompt: prompt,
                image: Some((mime_type.to_string(), clean_b64.clone())),
            })
        } else {
            None
        };

        Ok(PreparedReceiptVisionExtraction {
            file_name: file_name.to_string(),
            mime_type: mime_type.to_string(),
            clean_b64,
            today,
            provider_name,
            accounts,
            remote_call,
        })
    }

    pub fn finalize_receipt_vision_extraction(
        &mut self,
        prepared: PreparedReceiptVisionExtraction,
        remote_result: Option<Result<String, String>>,
    ) -> LedgerResult<AgentProposal> {
        let mut vision_result: Option<(String, String, String, i64, String, f64, String)> = None;

        if let Some(Ok(reply)) = remote_result {
            if let Some(json_str) = extract_json_block(&reply) {
                if let Ok(v) = serde_json::from_str::<Value>(&json_str) {
                    let vendor = v["vendor_name"]
                        .as_str()
                        .unwrap_or("Scanned Receipt Vendor")
                        .trim()
                        .to_string();
                    let bdate = v["bill_date"]
                        .as_str()
                        .filter(|d| validate_iso_date(d).is_ok())
                        .unwrap_or(&prepared.today)
                        .to_string();
                    let ref_no = v["ref_no"].as_str().unwrap_or("").trim().to_string();
                    let total_cents = v
                        .get("total_cents")
                        .map(parse_money_to_cents)
                        .unwrap_or(0)
                        .max(0);
                    let memo = v["memo"]
                        .as_str()
                        .unwrap_or(&prepared.file_name)
                        .trim()
                        .to_string();
                    let conf = v["confidence"].as_f64().unwrap_or(0.9).clamp(0.0, 1.0);
                    if total_cents > 0 {
                        vision_result = Some((
                            vendor,
                            bdate,
                            ref_no,
                            total_cents,
                            memo,
                            conf,
                            format!("Extracted via {} vision LLM", prepared.provider_name),
                        ));
                    }
                }
            }
        }

        let (vendor_name, bill_date, ref_no, total_cents, memo, confidence, source_note) =
            if let Some(vr) = vision_result {
                vr
            } else {
                let draft = self.parse_receipt_content(ScanReceiptInput {
                    file_name: prepared.file_name.clone(),
                    mime_type: prepared.mime_type.clone(),
                    content_base64: prepared.clean_b64.clone(),
                    use_ai_if_configured: false,
                })?;
                let conf = match draft.confidence.as_str() {
                    "HIGH" => 0.85,
                    "MEDIUM" => 0.65,
                    _ => 0.45,
                };
                let amt = draft.total_cents.max(100);
                (
                    draft.vendor_or_payee,
                    draft.transaction_date,
                    draft.doc_number,
                    amt,
                    draft.memo,
                    conf,
                    format!("Extracted via local fallback parser ({})", draft.extraction_method),
                )
            };

        let (exp_acct_id, _, _) =
            match_account_by_keywords(&prepared.accounts, &vendor_name, &memo, -total_cents)?;
        let payload = json!({
            "vendor_name": vendor_name,
            "ref_no": ref_no,
            "bill_date": bill_date,
            "due_date": bill_date,
            "terms": "Net 30",
            "memo": format!("{} ({})", memo, prepared.file_name),
            "lines": [{
                "expense_account_id": exp_acct_id,
                "description": memo,
                "amount_cents": total_cents,
                "is_billable": false
            }]
        });

        let title = format!("Receipt Bill: {} ({})", vendor_name, fmt_money(total_cents));
        let summary = format!("{source_note} from '{}' dated {bill_date}.", prepared.file_name);

        self.insert_agent_proposal(
            None,
            "CREATE_VENDOR_BILL",
            &title,
            &summary,
            confidence,
            &serde_json::to_string(&payload).map_err(db_err)?,
        )
    }

    pub fn extract_receipt_with_vision_llm(
        &mut self,
        file_name: &str,
        mime_type: &str,
        base64_data: &str,
    ) -> LedgerResult<AgentProposal> {
        let prepared = self.prepare_receipt_vision_extraction(file_name, mime_type, base64_data)?;
        let remote_result = prepared
            .remote_call
            .as_ref()
            .map(|call| execute_prepared_llm_call(call).map_err(|e| e.to_string()));
        self.finalize_receipt_vision_extraction(prepared, remote_result)
    }

    // ========================================================================
    // Month-End Anomaly Audit
    // ========================================================================

    pub fn run_month_end_anomaly_audit(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<MonthEndAuditReport> {
        let target_date = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date)?;
            as_of_date.trim().to_string()
        };
        let as_of = NaiveDate::parse_from_str(&target_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Utc::now().date_naive());

        let mut findings = Vec::new();

        // 1. Duplicate vendor bills (same vendor + total + bill_date, OR same vendor + non-empty ref_no)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT vendor_name, bill_date, total_cents, COUNT(*) AS cnt
                     FROM vendor_bills
                     WHERE status != 'VOIDED' AND bill_date <= ?1
                     GROUP BY vendor_id, bill_date, total_cents
                     HAVING cnt > 1",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_err)?;
            for r in rows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "HIGH".to_string(),
                    category: "DUPLICATE_BILLS".to_string(),
                    title: format!("Potential duplicate bill for {}", r.0),
                    detail: format!(
                        "{} bills for {} dated {} share identical amount {}.",
                        r.3,
                        r.0,
                        r.1,
                        fmt_money(r.2)
                    ),
                    suggested_action: "Review vendor bills and void any unintended duplicate."
                        .to_string(),
                });
            }

            let mut rstmt = self
                .sqlite
                .prepare(
                    "SELECT vendor_name, ref_no, COUNT(*) AS cnt
                     FROM vendor_bills
                     WHERE status != 'VOIDED' AND trim(ref_no) != '' AND bill_date <= ?1
                     GROUP BY vendor_id, lower(trim(ref_no))
                     HAVING cnt > 1",
                )
                .map_err(db_err)?;
            let rrows = rstmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            for r in rrows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "HIGH".to_string(),
                    category: "DUPLICATE_BILLS".to_string(),
                    title: format!("Duplicate bill reference '{}' for {}", r.1, r.0),
                    detail: format!("{} bills share reference number '{}'.", r.2, r.1),
                    suggested_action: "Verify whether the vendor invoice was entered twice."
                        .to_string(),
                });
            }
        }

        // 2. Uncategorized expenses / suspense accounts with nonzero activity
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT a.code, a.name,
                            COALESCE(SUM(jl.debit_cents - jl.credit_cents), 0) AS net_dr,
                            COUNT(jl.id) AS line_cnt
                     FROM accounts a
                     JOIN journal_lines jl ON jl.account_id = a.id
                     JOIN journal_entries je ON je.id = jl.journal_entry_id
                     WHERE je.status = 'POSTED'
                       AND je.entry_date <= ?1
                       AND (lower(a.name) LIKE '%uncategorized%'
                            OR lower(a.name) LIKE '%ask my accountant%'
                            OR lower(a.name) LIKE '%suspense%')
                     GROUP BY a.id
                     HAVING net_dr != 0 OR line_cnt > 0",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_err)?;
            for r in rows.flatten() {
                if r.2 != 0 {
                    findings.push(MonthEndAuditFinding {
                        severity: "MEDIUM".to_string(),
                        category: "UNCATEGORIZED_EXPENSES".to_string(),
                        title: format!("Non-zero balance in {} · {}", r.0, r.1),
                        detail: format!(
                            "{} line(s) leave a net balance of {}.",
                            r.3,
                            fmt_money(r.2)
                        ),
                        suggested_action: "Reclassify entries into specific income/expense accounts."
                            .to_string(),
                    });
                }
            }
        }

        // 3. Negative inventory quantities
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT i.name, s.quantity_on_hand
                     FROM inventory_item_stock s
                     JOIN items i ON i.id = s.item_id
                     WHERE s.quantity_on_hand < 0",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .map_err(db_err)?;
            for r in rows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "HIGH".to_string(),
                    category: "NEGATIVE_INVENTORY".to_string(),
                    title: format!("Negative inventory for '{}'", r.0),
                    detail: format!("Quantity on hand is {} units.", r.1),
                    suggested_action: "Post an inventory adjustment or record missing vendor receipts."
                        .to_string(),
                });
            }
        }

        // 4. Unreconciled bank accounts with posted activity
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT a.id, a.code, a.name,
                            (SELECT MAX(br.statement_date) FROM bank_reconciliations br WHERE br.account_id = a.id) AS last_rec,
                            (SELECT COUNT(jl.id) FROM journal_lines jl
                             JOIN journal_entries je ON je.id = jl.journal_entry_id
                             WHERE jl.account_id = a.id AND je.status = 'POSTED' AND je.entry_date <= ?1) AS tx_cnt
                     FROM accounts a
                     WHERE a.is_active = 1 AND a.account_subtype = 'BANK'",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                })
                .map_err(db_err)?;
            for (_id, code, name, last_rec, tx_cnt) in rows.flatten() {
                if tx_cnt == 0 {
                    continue;
                }
                let stale = match last_rec {
                    None => true,
                    Some(ref d) => NaiveDate::parse_from_str(d, "%Y-%m-%d")
                        .map(|rd| (as_of - rd).num_days() > 45)
                        .unwrap_or(true),
                };
                if stale {
                    findings.push(MonthEndAuditFinding {
                        severity: "MEDIUM".to_string(),
                        category: "UNRECONCILED_BANK".to_string(),
                        title: format!("Unreconciled bank account {} · {}", code, name),
                        detail: format!(
                            "Account has {} posted transaction(s); last reconciliation: {}.",
                            tx_cnt,
                            last_rec.as_deref().unwrap_or("Never")
                        ),
                        suggested_action: "Complete a bank reconciliation against the latest statement."
                            .to_string(),
                    });
                }
            }
        }

        // 5. Stale Undeposited Funds
        {
            let stale_cutoff = (as_of - chrono::Duration::days(7))
                .format("%Y-%m-%d")
                .to_string();
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT cp.payment_number, cp.customer_name, cp.payment_date, cp.total_amount_cents
                     FROM customer_payments cp
                     JOIN accounts a ON a.id = cp.deposit_to_account_id
                     WHERE cp.bank_deposit_id IS NULL
                       AND cp.payment_date <= ?1
                       AND (a.code = '1200' OR lower(a.name) LIKE '%undeposited%')",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![stale_cutoff], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_err)?;
            for (pnum, cname, pdate, amt) in rows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "MEDIUM".to_string(),
                    category: "STALE_UNDEPOSITED_FUNDS".to_string(),
                    title: format!("Stale undeposited payment {} ({})", pnum, cname),
                    detail: format!(
                        "Payment of {} received on {} has not been batched into a bank deposit.",
                        fmt_money(amt),
                        pdate
                    ),
                    suggested_action: "Create a Bank Deposit to clear Undeposited Funds into Checking."
                        .to_string(),
                });
            }
        }

        // 6. Unapplied customer / vendor payments
        {
            let mut cstmt = self
                .sqlite
                .prepare(
                    "SELECT cp.payment_number, cp.customer_name, cp.total_amount_cents,
                            COALESCE(SUM(pa.amount_cents), 0) AS applied
                     FROM customer_payments cp
                     LEFT JOIN payment_allocations pa ON pa.payment_id = cp.id
                     WHERE cp.payment_date <= ?1
                     GROUP BY cp.id
                     HAVING cp.total_amount_cents > applied",
                )
                .map_err(db_err)?;
            let crows = cstmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_err)?;
            for (pnum, cname, total, applied) in crows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "LOW".to_string(),
                    category: "UNAPPLIED_PAYMENT".to_string(),
                    title: format!("Unapplied customer payment {} ({})", pnum, cname),
                    detail: format!(
                        "{} of {} remains unallocated to open invoices.",
                        fmt_money(total - applied),
                        fmt_money(total)
                    ),
                    suggested_action: "Apply the remaining credit to an open invoice or issue a refund."
                        .to_string(),
                });
            }

            let mut vstmt = self
                .sqlite
                .prepare(
                    "SELECT vp.payment_number, vp.total_amount_cents,
                            COALESCE(SUM(bpa.applied_cents), 0) AS applied
                     FROM vendor_bill_payments vp
                     LEFT JOIN bill_payment_allocations bpa ON bpa.bill_payment_id = vp.id
                     WHERE vp.payment_date <= ?1
                     GROUP BY vp.id
                     HAVING vp.total_amount_cents > applied",
                )
                .map_err(db_err)?;
            let vrows = vstmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            for (pnum, total, applied) in vrows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "LOW".to_string(),
                    category: "UNAPPLIED_PAYMENT".to_string(),
                    title: format!("Unapplied vendor bill payment {}", pnum),
                    detail: format!(
                        "{} of {} remains unallocated to vendor bills.",
                        fmt_money(total - applied),
                        fmt_money(total)
                    ),
                    suggested_action: "Allocate the remaining payment to an open vendor bill."
                        .to_string(),
                });
            }
        }

        // 7. Unbalanced DRAFT journal entries
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT je.entry_number,
                            COALESCE(SUM(jl.debit_cents), 0) AS dr,
                            COALESCE(SUM(jl.credit_cents), 0) AS cr
                     FROM journal_entries je
                     LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
                     WHERE je.status = 'DRAFT' AND je.entry_date <= ?1
                     GROUP BY je.id
                     HAVING dr != cr",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![target_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?;
            for (enum_str, dr, cr) in rows.flatten() {
                findings.push(MonthEndAuditFinding {
                    severity: "CRITICAL".to_string(),
                    category: "UNBALANCED_DRAFT".to_string(),
                    title: format!("Unbalanced draft entry {}", enum_str),
                    detail: format!(
                        "Draft debits ({}) do not equal credits ({}).",
                        fmt_money(dr),
                        fmt_money(cr)
                    ),
                    suggested_action: "Balance or delete the draft before closing the period."
                        .to_string(),
                });
            }
        }

        let penalty: i64 = findings
            .iter()
            .map(|f| match f.severity.as_str() {
                "CRITICAL" => 20,
                "HIGH" => 15,
                "MEDIUM" => 8,
                _ => 3,
            })
            .sum();
        let health_score = (100 - penalty).clamp(0, 100);
        let summary = if findings.is_empty() {
            "Clean books — no month-end anomalies detected.".to_string()
        } else {
            format!(
                "Detected {} finding(s) as of {} (health score {}/100).",
                findings.len(),
                target_date,
                health_score
            )
        };

        Ok(MonthEndAuditReport {
            as_of_date: target_date,
            health_score,
            findings,
            summary,
        })
    }

    // ========================================================================
    // Custom Prompt Library CRUD
    // ========================================================================

    pub fn list_agent_prompts(&self) -> LedgerResult<Vec<AgentCustomPrompt>> {
        self.ensure_llm_agent_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, title, persona, prompt_text, created_at
                 FROM llm_custom_prompts
                 ORDER BY created_at DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AgentCustomPrompt {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    persona: r.get(2)?,
                    prompt_text: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn save_agent_prompt(
        &mut self,
        input: SaveAgentPromptInput,
    ) -> LedgerResult<AgentCustomPrompt> {
        self.ensure_llm_agent_tables()?;
        let title = input.title.trim();
        let prompt_text = input.prompt_text.trim();
        if title.is_empty() || prompt_text.is_empty() {
            return Err(LedgerError::Validation(
                "Prompt title and prompt_text cannot be empty".to_string(),
            ));
        }
        let persona = normalize_persona(&input.persona);
        let now = Utc::now().to_rfc3339();

        let id = if let Some(existing_id) = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let updated = self
                .sqlite
                .execute(
                    "UPDATE llm_custom_prompts
                     SET title = ?1, persona = ?2, prompt_text = ?3
                     WHERE id = ?4",
                    params![title, persona, prompt_text, existing_id],
                )
                .map_err(db_err)?;
            if updated == 0 {
                self.sqlite
                    .execute(
                        "INSERT INTO llm_custom_prompts (id, title, persona, prompt_text, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![existing_id, title, persona, prompt_text, now],
                    )
                    .map_err(db_err)?;
            }
            existing_id.to_string()
        } else {
            let new_id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO llm_custom_prompts (id, title, persona, prompt_text, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![new_id, title, persona, prompt_text, now],
                )
                .map_err(db_err)?;
            new_id
        };

        self.sqlite
            .query_row(
                "SELECT id, title, persona, prompt_text, created_at
                 FROM llm_custom_prompts WHERE id = ?1",
                params![id],
                |r| {
                    Ok(AgentCustomPrompt {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        persona: r.get(2)?,
                        prompt_text: r.get(3)?,
                        created_at: r.get(4)?,
                    })
                },
            )
            .map_err(db_err)
    }

    pub fn delete_agent_prompt(&mut self, prompt_id: &str) -> LedgerResult<()> {
        self.ensure_llm_agent_tables()?;
        self.sqlite
            .execute(
                "DELETE FROM llm_custom_prompts WHERE id = ?1",
                params![prompt_id],
            )
            .map_err(db_err)?;
        Ok(())
    }
}

// ============================================================================
// Deterministic COA Keyword Matcher (Offline Fallback)
// ============================================================================

fn match_account_by_keywords(
    accounts: &[ledger_core::AccountWithBalance],
    payee: &str,
    memo: &str,
    amount_cents: i64,
) -> LedgerResult<(String, f64, String)> {
    let hay = format!("{} {}", payee, memo).to_ascii_lowercase();
    let is_inflow = amount_cents > 0;

    let desired_type = if is_inflow {
        AccountType::Revenue
    } else {
        AccountType::Expense
    };

    let rules: &[(&[&str], &[&str], &str)] = if is_inflow {
        &[
            (&["stripe", "square", "paypal", "deposit", "invoice", "client", "consulting"], &["sales", "service", "revenue", "income"], "Matched revenue keyword"),
            (&["interest", "dividend"], &["interest", "other income"], "Matched interest/dividend keyword"),
        ]
    } else {
        &[
            (&["aws", "amazon web", "gcp", "google cloud", "azure", "heroku", "vercel", "github", "cloudflare", "slack", "notion", "saas", "software", "figma"], &["software", "subscription", "cloud", "computer", "technology", "saas"], "Matched software/cloud keyword"),
            (&["rent", "lease", "wework", "landlord"], &["rent", "lease", "office"], "Matched rent/lease keyword"),
            (&["electric", "water", "gas", "internet", "comcast", "verizon", "at&t", "utility", "utilities"], &["utilities", "internet", "phone"], "Matched utilities keyword"),
            (&["uber", "lyft", "delta", "united", "hotel", "airbnb", "airline", "flight", "travel"], &["travel"], "Matched travel keyword"),
            (&["restaurant", "coffee", "starbucks", "lunch", "dinner", "cafe", "dining", "doordash"], &["meals", "dining", "food", "groceries"], "Matched meals/dining keyword"),
            (&["trader joe", "whole foods", "grocery", "groceries", "safeway", "kroger"], &["groceries", "meals"], "Matched groceries keyword"),
            (&["gusto", "adp", "payroll", "paycheck", "salary"], &["payroll", "salaries", "wages"], "Matched payroll keyword"),
            (&["staples", "office depot", "supplies", "paper", "toner"], &["office supplies", "supplies"], "Matched office supplies keyword"),
            (&["insurance", "geico", "progressive", "state farm"], &["insurance"], "Matched insurance keyword"),
            (&["legal", "attorney", "cpa", "accounting", "audit", "contractor"], &["professional", "legal", "accounting", "contractor"], "Matched professional services keyword"),
            (&["facebook", "meta ads", "google ads", "marketing", "advertising"], &["marketing", "advertising"], "Matched marketing keyword"),
        ]
    };

    for (hay_words, acct_words, reason) in rules {
        if hay_words.iter().any(|w| hay.contains(w)) {
            if let Some(found) = accounts.iter().find(|a| {
                a.account.account_type == desired_type
                    && acct_words
                        .iter()
                        .any(|aw| a.account.name.to_ascii_lowercase().contains(aw))
            }) {
                return Ok((found.account.id.clone(), 0.78, (*reason).to_string()));
            }
        }
    }

    // Fallback to first matching-type account
    if let Some(fallback) = accounts
        .iter()
        .find(|a| a.account.account_type == desired_type)
        .or_else(|| accounts.first())
    {
        Ok((
            fallback.account.id.clone(),
            0.45,
            "Default COA fallback (no specific keyword match)".to_string(),
        ))
    } else {
        Err(LedgerError::NotFound(
            "No accounts exist in Chart of Accounts to categorize against".to_string(),
        ))
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use ledger_core::{ChartTemplate, ImportBankFeedInput};

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Agent Test Co".into(),
                legal_name: "Agent Test Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_config_masking_and_secret_preservation() {
        let mut storage = setup_storage();
        let def = storage.get_llm_provider_config().unwrap();
        assert_eq!(def.provider, "gemini");
        assert!(def.offline_mode);
        assert!(!def.has_api_key);

        let saved = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "gpt-4o-mini".into(),
                api_key: Some("sk-test-secret-1234567890".into()),
                temperature: 0.3,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "CFO_ANALYST".into(),
            })
            .unwrap();
        assert!(saved.has_api_key);
        assert!(saved.api_key_masked.contains("••••"));
        assert!(saved.api_key_masked.ends_with("7890"));
        assert_eq!(saved.default_persona, "CFO_ANALYST");

        // Passing masked value preserves existing key
        let resaved = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "gpt-4o".into(),
                api_key: Some(saved.api_key_masked.clone()),
                temperature: 0.1,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert!(resaved.has_api_key);
        assert_eq!(resaved.api_key_masked, saved.api_key_masked);
        assert_eq!(resaved.model, "gpt-4o");

        // Passing None preserves existing key
        let resaved_none = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "gpt-4o".into(),
                api_key: None,
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert!(resaved_none.has_api_key);
    }

    #[test]
    fn test_redact_pii() {
        let raw = "Contact jane.doe+biz@example.com about SSN 123-45-6789, EIN 12-3456789, \
                   card 4111-2222-3333-4444, acct 9876543210123456, date 2026-10-15, total $1234.56.";
        let redacted = redact_pii(raw);
        assert!(!redacted.contains("jane.doe+biz@example.com"));
        assert!(!redacted.contains("123-45-6789"));
        assert!(!redacted.contains("12-3456789"));
        assert!(!redacted.contains("4111-2222-3333-4444"));
        assert!(!redacted.contains("9876543210123456"));
        assert!(redacted.contains("[REDACTED_EMAIL]"));
        assert!(redacted.contains("[REDACTED_SSN]"));
        assert!(redacted.contains("[REDACTED_EIN]"));
        assert!(redacted.contains("[REDACTED_ACCOUNT]"));
        assert!(redacted.contains("2026-10-15"));
        assert!(redacted.contains("$1234.56"));
    }

    #[test]
    fn test_is_local_endpoint_and_local_only_lock() {
        assert!(is_local_endpoint_url("http://localhost:11434/api/chat"));
        assert!(is_local_endpoint_url("http://127.0.0.1:8080/v1/chat/completions"));
        assert!(is_local_endpoint_url("http://[::1]:11434/api/chat"));
        assert!(is_local_endpoint_url("https://LOCALHOST/v1"));
        assert!(!is_local_endpoint_url("https://api.openai.com/v1/chat/completions"));
        assert!(!is_local_endpoint_url("http://localhost.evil.com/api"));
        assert!(!is_local_endpoint_url("http://localhost@evil.com/api"));
        assert!(!is_local_endpoint_url("http://192.168.1.50:11434/api/chat"));
        assert!(!is_local_endpoint_url("file:///etc/passwd"));

        let mut storage = setup_storage();
        storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "gpt-4o-mini".into(),
                api_key: Some("sk-fake-key-12345".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: true,
                offline_mode: false,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();

        assert!(storage.test_llm_provider_connection().is_err());
        assert!(storage
            .run_agent_chat_turn(AgentChatInput {
                session_id: None,
                persona: None,
                message: "What is our cash?".into(),
                include_live_context: true,
                enable_tool_loop: None,
                attachments: None,
            })
            .is_err());
    }

    #[test]
    fn test_offline_chat_and_readonly_tools() {
        let mut storage = setup_storage();

        let ov = storage
            .execute_agent_readonly_tool("get_company_overview", &json!({}))
            .unwrap();
        assert!(ov["active_account_count"].as_u64().unwrap() > 0);

        let sql_ok = storage
            .execute_agent_readonly_tool(
                "run_readonly_sql",
                &json!({ "sql": "SELECT code, name FROM accounts LIMIT 3" }),
            )
            .unwrap();
        assert_eq!(sql_ok["row_count"].as_u64().unwrap(), 3);

        assert!(storage
            .execute_agent_readonly_tool(
                "run_readonly_sql",
                &json!({ "sql": "DELETE FROM accounts" })
            )
            .is_err());

        let resp = storage
            .run_agent_chat_turn(AgentChatInput {
                session_id: None,
                persona: Some("CFO_ANALYST".into()),
                message: "Show profit, trial balance, and AR aging summary".into(),
                include_live_context: true,
                enable_tool_loop: None,
                attachments: None,
            })
            .unwrap();
        assert!(resp.used_offline_fallback);
        assert!(resp.tools_used.contains(&"get_company_overview".to_string()));
        assert!(resp.tools_used.contains(&"get_trial_balance".to_string()));
        assert!(resp.tools_used.contains(&"get_ar_aging".to_string()));

        let sessions = storage.list_agent_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].message_count, 2);

        let msgs = storage.get_agent_session_messages(&resp.session_id).unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "user");
        assert_eq!(msgs[1].role, "assistant");
    }

    #[test]
    fn test_proposal_approve_reject_and_balance_enforcement() {
        let mut storage = setup_storage();
        let accounts = storage.list_accounts_with_balances(false, None).unwrap();
        let cash = accounts
            .iter()
            .find(|a| a.account.code == "1000")
            .unwrap()
            .account
            .id
            .clone();
        let exp = accounts
            .iter()
            .find(|a| a.account.account_type == AccountType::Expense)
            .unwrap()
            .account
            .id
            .clone();

        // Unbalanced JE proposal must be rejected on approval
        let bad_payload = json!({
            "entry_date": "2026-11-01",
            "memo": "Unbalanced test",
            "lines": [
                { "account_id": exp, "debit_cents": 5000, "credit_cents": 0 },
                { "account_id": cash, "debit_cents": 0, "credit_cents": 4000 }
            ]
        });
        let bad = storage
            .insert_agent_proposal(
                None,
                "CREATE_JOURNAL_ENTRY",
                "Bad JE",
                "Should fail",
                0.5,
                &bad_payload.to_string(),
            )
            .unwrap();
        assert!(matches!(
            storage.approve_agent_proposal(&bad.id),
            Err(LedgerError::UnbalancedEntry { .. })
        ));

        // Reject works
        let rejected = storage
            .reject_agent_proposal(&bad.id, Some("Out of balance"))
            .unwrap();
        assert_eq!(rejected.status, "REJECTED");
        assert_eq!(rejected.review_note.as_deref(), Some("Out of balance"));

        // Balanced JE proposal succeeds
        let good_payload = json!({
            "entry_date": "2026-11-01",
            "memo": "Balanced agent JE",
            "lines": [
                { "account_id": exp, "debit_cents": 5000, "credit_cents": 0 },
                { "account_id": cash, "debit_cents": 0, "credit_cents": 5000 }
            ]
        });
        let good = storage
            .insert_agent_proposal(
                None,
                "CREATE_JOURNAL_ENTRY",
                "Good JE",
                "Balanced entry",
                0.95,
                &good_payload.to_string(),
            )
            .unwrap();
        let approved = storage.approve_agent_proposal(&good.id).unwrap();
        assert_eq!(approved.status, "APPROVED");

        // Create bank rule proposal
        let rule_prop = storage
            .insert_agent_proposal(
                None,
                "CREATE_BANK_RULE",
                "AWS Rule",
                "Categorize AWS",
                0.9,
                &json!({
                    "rule_name": "AWS Hosting",
                    "match_text": "AWS",
                    "direction": "OUTFLOW",
                    "assign_payee": "Amazon Web Services",
                    "target_account_id": exp,
                    "auto_clear": true,
                    "priority": 5
                })
                .to_string(),
            )
            .unwrap();
        let rule_approved = storage.approve_agent_proposal(&rule_prop.id).unwrap();
        assert_eq!(rule_approved.status, "APPROVED");
        assert!(!storage.list_bank_feed_rules().unwrap().is_empty());
    }

    #[test]
    fn test_categorize_bank_feed_and_receipt_vision_fallback() {
        let mut storage = setup_storage();
        let accounts = storage.list_accounts_with_balances(false, None).unwrap();
        let bank_id = accounts
            .iter()
            .find(|a| a.account.account_subtype == AccountSubtype::Bank)
            .unwrap()
            .account
            .id
            .clone();

        let csv = "Date,Description,Amount\n2026-11-05,AWS Cloud Hosting,-125.00\n2026-11-06,Client Stripe Deposit,2500.00\n";
        let imported = storage
            .import_bank_feed(ImportBankFeedInput {
                bank_account_id: bank_id,
                file_name: "nov.csv".into(),
                content: csv.into(),
            })
            .unwrap();
        assert!(imported
            .iter()
            .any(|i| i.payee_name.contains("AWS Cloud Hosting")));
        assert!(imported
            .iter()
            .any(|i| i.payee_name.contains("Client Stripe Deposit")));

        let expected_for_review = storage
            .list_bank_feed_items(None)
            .unwrap()
            .into_iter()
            .filter(|i| i.status == "FOR_REVIEW")
            .count();
        assert!(expected_for_review >= 2);

        let proposals = storage.categorize_bank_feed_with_agent(25).unwrap();
        assert_eq!(proposals.len(), expected_for_review);
        assert!(proposals.iter().all(|p| p.status == "PENDING"));

        // Running again does not duplicate already-PENDING proposals
        let dup = storage.categorize_bank_feed_with_agent(25).unwrap();
        assert!(dup.is_empty());

        // Vision LLM falls back to local receipt parser when offline
        let receipt_txt = "Acme Office Supplies\nDate: 2026-11-07\nInvoice #: INV-999\nTotal: $89.50\n";
        let b64 = STANDARD.encode(receipt_txt.as_bytes());
        let bill_prop = storage
            .extract_receipt_with_vision_llm("receipt.txt", "text/plain", &b64)
            .unwrap();
        assert_eq!(bill_prop.proposal_type, "CREATE_VENDOR_BILL");
        assert_eq!(bill_prop.status, "PENDING");
    }

    #[test]
    fn test_month_end_anomaly_audit_and_custom_prompts_crud() {
        let mut storage = setup_storage();
        let accounts = storage.list_accounts_with_balances(false, None).unwrap();
        let cash_id = accounts
            .iter()
            .find(|a| a.account.code == "1000")
            .unwrap()
            .account
            .id
            .clone();
        let exp_id = accounts
            .iter()
            .find(|a| a.account.account_type == AccountType::Expense)
            .unwrap()
            .account
            .id
            .clone();

        // Insert a duplicate vendor bill
        let vendor = storage
            .create_vendor(NewVendorInput {
                name: "Dup Vendor".into(),
                company_name: "Dup Vendor Inc".into(),
                email: "".into(),
                phone: "".into(),
                address: "".into(),
                terms: "Net 30".into(),
                tax_id: "".into(),
                is_1099_eligible: false,
            })
            .unwrap();
        for _ in 0..2 {
            storage
                .create_vendor_bill(NewVendorBillInput {
                    bill_number: None,
                    vendor_id: vendor.id.clone(),
                    ref_no: "REF-DUP-1".into(),
                    bill_date: "2026-11-01".into(),
                    due_date: "2026-12-01".into(),
                    terms: "Net 30".into(),
                    ap_account_id: None,
                    memo: "Hosting".into(),
                    lines: vec![NewVendorBillLineInput {
                        expense_account_id: exp_id.clone(),
                        item_id: None,
                        item_name: None,
                        description: "Monthly hosting".into(),
                        amount_cents: 15_000,
                        customer_job_id: None,
                        is_billable: false,
                        class_name: None,
                    }],
                })
                .unwrap();
        }

        // Insert an unbalanced DRAFT journal entry directly to verify detector
        storage
            .sqlite
            .execute(
                "INSERT INTO journal_entries (id, entry_number, entry_date, memo, status, source_type, created_at)
                 VALUES ('draft-bad', 'JE-BAD-DRAFT', '2026-11-02', 'Bad draft', 'DRAFT', 'GENERAL_JOURNAL', '2026-11-02T00:00:00Z')",
                [],
            )
            .unwrap();
        storage
            .sqlite
            .execute(
                "INSERT INTO journal_lines (id, journal_entry_id, line_number, account_id, description, debit_cents, credit_cents)
                 VALUES ('dl-1', 'draft-bad', 1, ?1, 'Only debit', 1000, 0)",
                params![cash_id],
            )
            .unwrap();

        let report = storage.run_month_end_anomaly_audit("2026-11-30").unwrap();
        assert!(report.health_score < 100);
        assert!(report.findings.iter().any(|f| f.category == "DUPLICATE_BILLS"));
        assert!(report.findings.iter().any(|f| f.category == "UNBALANCED_DRAFT"));
        assert!(report.findings.iter().any(|f| f.category == "UNRECONCILED_BANK"));

        // Custom prompt CRUD
        let p = storage
            .save_agent_prompt(SaveAgentPromptInput {
                id: None,
                title: "Cash Runway".into(),
                persona: "CFO_ANALYST".into(),
                prompt_text: "Calculate months of cash runway.".into(),
            })
            .unwrap();
        assert_eq!(storage.list_agent_prompts().unwrap().len(), 1);

        let p_upd = storage
            .save_agent_prompt(SaveAgentPromptInput {
                id: Some(p.id.clone()),
                title: "Cash Runway v2".into(),
                persona: "CFO_ANALYST".into(),
                prompt_text: "Estimate cash runway with AR collection.".into(),
            })
            .unwrap();
        assert_eq!(p_upd.title, "Cash Runway v2");

        storage.delete_agent_prompt(&p.id).unwrap();
        assert!(storage.list_agent_prompts().unwrap().is_empty());
    }

    #[test]
    fn test_parse_provider_models_response_all_providers() {
        // Gemini: strips models/ prefix, filters supportedGenerationMethods, formats ctx, sorts gemini-* desc
        let gemini_body = json!({
            "models": [
                {
                    "name": "models/text-embedding-004",
                    "displayName": "Text Embedding",
                    "supportedGenerationMethods": ["embedContent"]
                },
                {
                    "name": "models/gemini-2.0-flash",
                    "displayName": "Gemini 2.0 Flash",
                    "version": "2.0",
                    "inputTokenLimit": 1000000,
                    "supportedGenerationMethods": ["generateContent"]
                },
                {
                    "name": "models/gemini-2.5-pro",
                    "displayName": "Gemini 2.5 Pro",
                    "version": "2.5",
                    "inputTokenLimit": 2000000,
                    "supportedGenerationMethods": ["generateContent", "countTokens"]
                },
                {
                    "name": "models/gemini-2.5-pro",
                    "displayName": "Duplicate Gemini 2.5 Pro",
                    "supportedGenerationMethods": ["generateContent"]
                },
                {
                    "name": "models/aqa",
                    "displayName": "AQA"
                }
            ]
        });
        let g = parse_provider_models_response("gemini", &gemini_body);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].id, "gemini-2.5-pro");
        assert_eq!(g[0].display_name, "Gemini 2.5 Pro");
        assert!(g[0].detail.contains("2.5") && g[0].detail.contains("2M ctx"));
        assert_eq!(g[1].id, "gemini-2.0-flash");
        assert_eq!(g[2].id, "aqa");

        // OpenAI: filters utility prefixes and sorts by created desc
        let openai_body = json!({
            "data": [
                { "id": "text-embedding-3-large", "owned_by": "openai", "created": 1700000000 },
                { "id": "whisper-1", "owned_by": "openai", "created": 1700000000 },
                { "id": "gpt-4o-mini", "owned_by": "system", "created": 1721174400 },
                { "id": "gpt-4.1", "owned_by": "openai", "created": 1744588800 }
            ]
        });
        let o = parse_provider_models_response("openai", &openai_body);
        assert_eq!(o.len(), 2);
        assert_eq!(o[0].id, "gpt-4.1");
        assert_eq!(o[1].id, "gpt-4o-mini");
        assert!(o[0].detail.contains("openai"));

        // OpenAI fallback when all models are utility models
        let openai_only_util = json!({
            "data": [{ "id": "text-embedding-3-small", "owned_by": "openai", "created": 1700000000 }]
        });
        assert_eq!(parse_provider_models_response("openai", &openai_only_util).len(), 1);

        // Anthropic: display_name + YYYY-MM-DD detail + created_at desc
        let anthropic_body = json!({
            "data": [
                { "id": "claude-3-5-haiku-20241022", "display_name": "Claude 3.5 Haiku", "created_at": "2024-10-22T00:00:00Z" },
                { "id": "claude-sonnet-4-20250514", "display_name": "Claude Sonnet 4", "created_at": "2025-05-14T00:00:00Z" }
            ]
        });
        let a = parse_provider_models_response("anthropic", &anthropic_body);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].id, "claude-sonnet-4-20250514");
        assert_eq!(a[0].display_name, "Claude Sonnet 4");
        assert_eq!(a[0].detail, "2025-05-14");

        // Ollama: parameter_size, quantization_level, family, size, sorted alphabetically
        let ollama_body = json!({
            "models": [
                {
                    "name": "qwen2.5:7b",
                    "size": 4_700_000_000u64,
                    "details": { "parameter_size": "7B", "quantization_level": "Q4_K_M", "family": "qwen2" }
                },
                {
                    "model": "llama3.2:latest",
                    "size": 2_000_000_000u64,
                    "details": { "parameter_size": "3B", "quantization_level": "Q4_0", "family": "llama" }
                }
            ]
        });
        let ol = parse_provider_models_response("ollama", &ollama_body);
        assert_eq!(ol.len(), 2);
        assert_eq!(ol[0].id, "llama3.2:latest");
        assert!(ol[1].detail.contains("7B") && ol[1].detail.contains("Q4_K_M") && ol[1].detail.contains("GB"));

        // OpenAI-compatible: supports both data[] and models[] fallback
        let compat_data = json!({
            "data": [
                { "id": "meta-llama/llama-3.3-70b", "name": "Llama 3.3 70B", "owned_by": "meta", "context_length": 131072, "created": 1733000000 }
            ]
        });
        let c1 = parse_provider_models_response("openai_compatible", &compat_data);
        assert_eq!(c1.len(), 1);
        assert_eq!(c1[0].display_name, "Llama 3.3 70B");
        assert!(c1[0].detail.contains("meta") && c1[0].detail.contains("131k ctx"));

        let compat_models = json!({
            "models": [
                { "name": "mistral-small-local" }
            ]
        });
        let c2 = parse_provider_models_response("openai_compatible", &compat_models);
        assert_eq!(c2.len(), 1);
        assert_eq!(c2[0].id, "mistral-small-local");
    }

    #[test]
    fn test_list_llm_provider_models_security_guards() {
        let mut storage = setup_storage();

        // Default model starts empty (no hardcoded static fallback)
        let def = storage.get_llm_provider_config().unwrap();
        assert!(def.model.is_empty());

        // Offline mode skips network call
        let off = storage.list_llm_provider_models(None).unwrap();
        assert!(off.models.is_empty());
        assert!(off.error.as_deref().unwrap_or("").contains("Offline Mode"));

        // Save Gemini config with a key
        storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "gemini".into(),
                base_url: "".into(),
                model: "".into(),
                api_key: Some("AIza-secret-gemini-key".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: false,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();

        // Empty model is refused cleanly in resolve_provider_endpoint
        assert!(storage.test_llm_provider_connection().is_err());

        // Switching provider to openai without passing a new key must NOT reuse saved Gemini key
        let switched = storage
            .list_llm_provider_models(Some(ListLlmModelsInput {
                provider: Some("openai".into()),
                base_url: Some("".into()),
                api_key: None,
                local_only_lock: Some(false),
                offline_mode: Some(false),
            }))
            .unwrap();
        assert_eq!(switched.provider, "openai");
        assert!(switched.models.is_empty());
        assert!(switched
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Enter an API key"));

        // local_only_lock blocks non-local endpoint BEFORE any network call
        let blocked = storage.list_llm_provider_models(Some(ListLlmModelsInput {
            provider: Some("openai".into()),
            base_url: None,
            api_key: Some("sk-test".into()),
            local_only_lock: Some(true),
            offline_mode: Some(false),
        }));
        assert!(blocked.is_err());

        // Empty base_url for openai_compatible returns graceful guidance without HTTP call
        let compat_empty = storage
            .list_llm_provider_models(Some(ListLlmModelsInput {
                provider: Some("openai_compatible".into()),
                base_url: Some("".into()),
                api_key: None,
                local_only_lock: Some(false),
                offline_mode: Some(false),
            }))
            .unwrap();
        assert!(compat_empty.endpoint.is_empty());
        assert!(compat_empty.models.is_empty());
        assert!(compat_empty
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Base URL"));
    }

    #[test]
    fn test_all_17_providers_aliases_endpoints_and_key_isolation() {
        let canonical = [
            "gemini",
            "openai",
            "anthropic",
            "xai",
            "openrouter",
            "groq",
            "mistral",
            "deepseek",
            "together",
            "fireworks",
            "cohere",
            "cerebras",
            "huggingface",
            "ollama",
            "lmstudio",
            "llamacpp",
            "openai_compatible",
        ];

        for p in canonical {
            assert_eq!(normalize_provider(p).unwrap(), p);
            if p == "openai_compatible" {
                assert_eq!(resolve_provider_models_endpoint(p, "").unwrap(), None);
                assert_eq!(
                    resolve_provider_models_endpoint(p, "https://my-gateway.example/v1")
                        .unwrap()
                        .as_deref(),
                    Some("https://my-gateway.example/v1/models")
                );
            } else {
                let models_ep = resolve_provider_models_endpoint(p, "").unwrap();
                assert!(models_ep.is_some(), "missing models endpoint for {p}");
                let cfg = LlmProviderConfigInternal {
                    provider: p.to_string(),
                    base_url: String::new(),
                    model: "test-model".to_string(),
                    api_key: "sk-test".to_string(),
                    temperature: 0.2,
                    privacy_redact_pii: true,
                    local_only_lock: false,
                    offline_mode: false,
                    default_persona: "BOOKKEEPER".to_string(),
                };
                assert!(resolve_provider_endpoint(&cfg).is_ok(), "failed chat endpoint for {p}");
            }
        }

        // Aliases
        assert_eq!(normalize_provider("google").unwrap(), "gemini");
        assert_eq!(normalize_provider("claude").unwrap(), "anthropic");
        assert_eq!(normalize_provider("grok").unwrap(), "xai");
        assert_eq!(normalize_provider("x.ai").unwrap(), "xai");
        assert_eq!(normalize_provider("open-router").unwrap(), "openrouter");
        assert_eq!(normalize_provider("mistralai").unwrap(), "mistral");
        assert_eq!(normalize_provider("togetherai").unwrap(), "together");
        assert_eq!(normalize_provider("fireworks_ai").unwrap(), "fireworks");
        assert_eq!(normalize_provider("hf").unwrap(), "huggingface");
        assert_eq!(normalize_provider("hugging-face").unwrap(), "huggingface");
        assert_eq!(normalize_provider("lm-studio").unwrap(), "lmstudio");
        assert_eq!(normalize_provider("llama.cpp").unwrap(), "llamacpp");
        assert_eq!(normalize_provider("localai").unwrap(), "llamacpp");
        assert_eq!(normalize_provider("custom").unwrap(), "openai_compatible");
        assert_eq!(normalize_provider("vllm").unwrap(), "openai_compatible");
        assert_eq!(normalize_provider("azure").unwrap(), "openai_compatible");

        // local_only_lock allows local default endpoints
        for local_p in ["ollama", "lmstudio", "llamacpp"] {
            assert!(!provider_requires_api_key(local_p));
            let cfg = LlmProviderConfigInternal {
                provider: local_p.to_string(),
                base_url: String::new(),
                model: "local-model".to_string(),
                api_key: String::new(),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: true,
                offline_mode: false,
                default_persona: "BOOKKEEPER".to_string(),
            };
            assert!(
                resolve_provider_endpoint(&cfg).is_ok(),
                "local_only_lock should allow {local_p}"
            );
        }

        // local_only_lock blocks all cloud providers
        for cloud_p in [
            "gemini",
            "openai",
            "anthropic",
            "xai",
            "openrouter",
            "groq",
            "mistral",
            "deepseek",
            "together",
            "fireworks",
            "cohere",
            "cerebras",
            "huggingface",
        ] {
            assert!(provider_requires_api_key(cloud_p));
            let cfg = LlmProviderConfigInternal {
                provider: cloud_p.to_string(),
                base_url: String::new(),
                model: "cloud-model".to_string(),
                api_key: "sk-test".to_string(),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: true,
                offline_mode: false,
                default_persona: "BOOKKEEPER".to_string(),
            };
            assert!(
                resolve_provider_endpoint(&cfg).is_err(),
                "local_only_lock must block {cloud_p}"
            );
        }

        // save_llm_provider_config must clear saved key when switching providers with blank/masked key
        let mut storage = setup_storage();
        let openai_saved = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "m1".into(),
                api_key: Some("sk-openai-only-12345".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert!(openai_saved.has_api_key);

        let groq_switched = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "groq".into(),
                base_url: "".into(),
                model: "m2".into(),
                api_key: Some("".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert_eq!(groq_switched.provider, "groq");
        assert!(!groq_switched.has_api_key);
    }

    #[test]
    fn test_parse_models_new_provider_quirks() {
        // Together AI: top-level array, filters out embedding/image
        let together_body = json!([
            { "id": "togethercomputer/embed-model", "type": "embedding", "organization": "together" },
            { "id": "black-forest-labs/FLUX.1", "type": "image", "organization": "bfl" },
            { "id": "meta-llama/Chat-Model", "display_name": "Llama Chat", "type": "chat", "organization": "meta", "context_length": 131072 },
            { "id": "qwen/Lang-Model", "type": "language", "organization": "qwen", "context_length": 32768 }
        ]);
        let tg = parse_provider_models_response("together", &together_body);
        assert_eq!(tg.len(), 2);
        assert!(tg.iter().all(|m| m.provider == "together"));
        assert!(tg.iter().any(|m| m.display_name == "Llama Chat" && m.detail.contains("131k ctx")));

        // Mistral: max_context_length + capabilities.completion_chat filter
        let mistral_body = json!({
            "data": [
                { "id": "embed-only", "owned_by": "mistralai", "max_context_length": 8192, "capabilities": { "completion_chat": false } },
                { "id": "chat-ok", "owned_by": "mistralai", "max_context_length": 128000, "capabilities": { "completion_chat": true } }
            ]
        });
        let ms = parse_provider_models_response("mistral", &mistral_body);
        assert_eq!(ms.len(), 1);
        assert_eq!(ms[0].id, "chat-ok");
        assert_eq!(ms[0].provider, "mistral");
        assert!(ms[0].detail.contains("128k ctx"));

        // Fireworks: supports_chat filter
        let fw_body = json!({
            "data": [
                { "id": "accounts/fireworks/models/embed-x", "supports_chat": false },
                { "id": "accounts/fireworks/models/chat-y", "supports_chat": true, "context_length": 65536 }
            ]
        });
        let fw = parse_provider_models_response("fireworks", &fw_body);
        assert_eq!(fw.len(), 1);
        assert_eq!(fw[0].provider, "fireworks");
        assert!(fw[0].detail.contains("66k ctx"));

        // OpenRouter: name + context_length
        let or_body = json!({
            "data": [
                { "id": "vendor/or-model", "name": "OR Display", "context_length": 200000 }
            ]
        });
        let or_res = parse_provider_models_response("openrouter", &or_body);
        assert_eq!(or_res.len(), 1);
        assert_eq!(or_res[0].provider, "openrouter");
        assert_eq!(or_res[0].display_name, "OR Display");
        assert!(or_res[0].detail.contains("200k ctx"));

        // LM Studio: provider == "lmstudio"
        let lms_body = json!({
            "data": [{ "id": "local-gguf", "owned_by": "organization_owner" }]
        });
        let lms = parse_provider_models_response("lmstudio", &lms_body);
        assert_eq!(lms.len(), 1);
        assert_eq!(lms[0].provider, "lmstudio");
    }

    #[test]
    fn test_prepare_finalize_chat_turn_and_offline_chart_block() {
        let mut storage = setup_storage();
        let prepared = storage
            .prepare_agent_chat_turn(AgentChatInput {
                session_id: None,
                persona: Some("CFO_ANALYST".into()),
                message: "Show me a bar chart of revenue and expenses".into(),
                include_live_context: true,
                enable_tool_loop: None,
                attachments: None,
            })
            .unwrap();
        assert!(prepared.remote_call.is_none());

        let resp = storage.finalize_agent_chat_turn(prepared, None).unwrap();
        assert!(resp.used_offline_fallback);

        let content = &resp.assistant_message.content;
        let start = content
            .find("```chart\n")
            .expect("expected fenced ```chart block in offline reply");
        let after = &content[start + "```chart\n".len()..];
        let end = after.find("\n```").expect("expected closing fence");
        let chart_json = &after[..end];
        let parsed: Value = serde_json::from_str(chart_json).expect("chart block must be valid JSON");
        assert_eq!(parsed["type"], "bar");
        assert_eq!(parsed["valueFormat"], "currency");
        assert_eq!(parsed["xKey"], "label");
        assert!(parsed["series"].is_array());
        assert!(parsed["data"].as_array().unwrap().len() >= 2);
    }

    #[test]
    fn test_prepare_list_models_and_connection_test_split() {
        fn assert_send<T: Send>() {}
        assert_send::<PreparedLlmCall>();
        assert_send::<PreparedAgentChatTurn>();
        assert_send::<PreparedListLlmModels>();
        assert_send::<PreparedConnectionTest>();
        assert_send::<PreparedBankFeedCategorization>();
        assert_send::<PreparedReceiptVisionExtraction>();

        let mut storage = setup_storage();

        // Offline list models split
        let prep_list = storage.prepare_list_llm_models(None).unwrap();
        let list_res = execute_prepared_list_llm_models(prep_list);
        assert!(list_res.models.is_empty());
        assert!(list_res.error.as_deref().unwrap_or("").contains("Offline Mode"));

        // Offline connection test split
        let prep_conn = storage.prepare_llm_connection_test().unwrap();
        assert!(prep_conn.call.is_none());
        let conn_res = execute_prepared_connection_test(prep_conn);
        assert!(conn_res.ok);

        // local_only_lock enforced during prepare phase (before releasing/network)
        storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "test-model".into(),
                api_key: Some("sk-fake-123".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: true,
                offline_mode: false,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert!(storage.prepare_llm_connection_test().is_err());
        assert!(storage
            .prepare_list_llm_models(Some(ListLlmModelsInput {
                provider: Some("openai".into()),
                base_url: None,
                api_key: None,
                local_only_lock: Some(true),
                offline_mode: Some(false),
            }))
            .is_err());
        assert!(storage
            .prepare_bank_feed_categorization(5)
            .is_err());
        assert!(storage
            .prepare_receipt_vision_extraction("r.txt", "text/plain", "aGVsbG8=")
            .is_err());
    }

    #[test]
    fn test_amazon_bedrock_provider_endpoints_parsing_and_guards() {
        // Aliases
        for alias in [
            "bedrock",
            "amazon_bedrock",
            "amazon-bedrock",
            "aws_bedrock",
            "aws-bedrock",
            "aws",
        ] {
            assert_eq!(normalize_provider(alias).unwrap(), "bedrock");
        }
        assert!(provider_requires_api_key("bedrock"));

        // Models endpoint: default us-east-1, bare region, full runtime URL, and Mantle OpenAI-compat URL
        assert_eq!(
            resolve_provider_models_endpoint("bedrock", "")
                .unwrap()
                .as_deref(),
            Some("https://bedrock.us-east-1.amazonaws.com/foundation-models?byOutputModality=TEXT")
        );
        assert_eq!(
            resolve_provider_models_endpoint("bedrock", "us-west-2")
                .unwrap()
                .as_deref(),
            Some("https://bedrock.us-west-2.amazonaws.com/foundation-models?byOutputModality=TEXT")
        );
        assert_eq!(
            resolve_provider_models_endpoint(
                "bedrock",
                "https://bedrock-runtime.eu-central-1.amazonaws.com"
            )
            .unwrap()
            .as_deref(),
            Some(
                "https://bedrock.eu-central-1.amazonaws.com/foundation-models?byOutputModality=TEXT"
            )
        );
        assert_eq!(
            resolve_provider_models_endpoint(
                "bedrock",
                "https://bedrock-mantle.us-east-1.api.aws/v1"
            )
            .unwrap()
            .as_deref(),
            Some("https://bedrock-mantle.us-east-1.api.aws/v1/models")
        );

        // Chat endpoint: native Converse percent-encoding + Mantle chat/completions
        let native_cfg = LlmProviderConfigInternal {
            provider: "bedrock".to_string(),
            base_url: "us-west-2".to_string(),
            model: "us.anthropic.claude-sonnet:0".to_string(),
            api_key: "bedrock-key".to_string(),
            temperature: 0.2,
            privacy_redact_pii: true,
            local_only_lock: false,
            offline_mode: false,
            default_persona: "BOOKKEEPER".to_string(),
        };
        assert_eq!(
            resolve_provider_endpoint(&native_cfg).unwrap(),
            "https://bedrock-runtime.us-west-2.amazonaws.com/model/us.anthropic.claude-sonnet%3A0/converse"
        );

        let mantle_cfg = LlmProviderConfigInternal {
            base_url: "https://bedrock-mantle.us-east-1.api.aws/v1".to_string(),
            model: "openai.gpt-oss-120b".to_string(),
            ..native_cfg.clone()
        };
        assert_eq!(
            resolve_provider_endpoint(&mantle_cfg).unwrap(),
            "https://bedrock-mantle.us-east-1.api.aws/v1/chat/completions"
        );

        // Parsing: native modelSummaries filters non-TEXT and prefers ACTIVE over LEGACY
        let native_body = json!({
            "modelSummaries": [
                {
                    "modelId": "stability.image-v1",
                    "modelName": "Image Only",
                    "providerName": "Stability",
                    "outputModalities": ["IMAGE"],
                    "modelLifecycle": { "status": "ACTIVE" }
                },
                {
                    "modelId": "legacy.text-v1",
                    "modelName": "Legacy Text",
                    "providerName": "Old",
                    "outputModalities": ["TEXT"],
                    "modelLifecycle": { "status": "LEGACY" }
                },
                {
                    "modelId": "amazon.nova-pro-v1:0",
                    "modelName": "Nova Pro",
                    "providerName": "Amazon",
                    "outputModalities": ["TEXT"],
                    "inferenceTypesSupported": ["ON_DEMAND"],
                    "modelLifecycle": { "status": "ACTIVE" }
                }
            ]
        });
        let parsed_native = parse_provider_models_response("bedrock", &native_body);
        assert_eq!(parsed_native.len(), 1);
        assert_eq!(parsed_native[0].id, "amazon.nova-pro-v1:0");
        assert_eq!(parsed_native[0].provider, "bedrock");
        assert!(
            parsed_native[0].detail.contains("Amazon")
                && parsed_native[0].detail.contains("ON_DEMAND")
        );

        // Parsing: Mantle OpenAI-compatible data[] fallback
        let mantle_body = json!({
            "data": [{ "id": "bedrock-mantle-model", "owned_by": "aws", "context_length": 128000 }]
        });
        let parsed_mantle = parse_provider_models_response("bedrock", &mantle_body);
        assert_eq!(parsed_mantle.len(), 1);
        assert_eq!(parsed_mantle[0].provider, "bedrock");
        assert!(
            parsed_mantle[0].detail.contains("aws")
                && parsed_mantle[0].detail.contains("128k ctx")
        );

        // Guards: local_only_lock blocks Bedrock BEFORE empty-model check
        let locked_cfg = LlmProviderConfigInternal {
            base_url: String::new(),
            model: String::new(),
            local_only_lock: true,
            ..native_cfg
        };
        let lock_err = resolve_provider_endpoint(&locked_cfg)
            .unwrap_err()
            .to_string();
        assert!(lock_err.contains("Local-only lock"));

        // Missing API key returns graceful guidance in prepare_list_llm_models
        let storage = setup_storage();
        let prep = storage
            .prepare_list_llm_models(Some(ListLlmModelsInput {
                provider: Some("bedrock".into()),
                base_url: Some("us-east-1".into()),
                api_key: None,
                local_only_lock: Some(false),
                offline_mode: Some(false),
            }))
            .unwrap();
        let res = execute_prepared_list_llm_models(prep);
        assert_eq!(res.provider, "bedrock");
        assert!(res.models.is_empty());
        assert!(res
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Enter an API key"));
    }

    #[test]
    fn test_wave3_vault_streaming_parser_tool_loop_search_and_attachments() {
        let mut storage = setup_storage();

        // 1. Per-provider API key vault: remember each provider's own key across switches
        storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "m-openai".into(),
                api_key: Some("sk-openai-vault-1111".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "gemini".into(),
                base_url: "".into(),
                model: "m-gemini".into(),
                api_key: Some("AIza-gemini-vault-2222".into()),
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();

        let vault = storage.list_llm_provider_vault().unwrap();
        assert_eq!(vault.len(), 2);

        // Switching back to OpenAI with blank key restores OpenAI's own vaulted key!
        let restored = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "m-openai".into(),
                api_key: None,
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert!(restored.has_api_key);
        assert!(restored.api_key_masked.ends_with("1111"));

        // Switching to Groq (no vaulted key) yields has_api_key == false
        let groq = storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "groq".into(),
                base_url: "".into(),
                model: "m-groq".into(),
                api_key: None,
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: true,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        assert!(!groq.has_api_key);

        // Deleting Gemini key clears it cleanly in vault
        let after_del = storage.delete_llm_provider_vault_key("gemini").unwrap();
        let gem_entry = after_del.iter().find(|e| e.provider == "gemini").unwrap();
        assert!(!gem_entry.has_api_key);

        // 2. SSE / NDJSON streaming parser across OpenAI, Anthropic, Gemini, Ollama
        assert_eq!(
            parse_sse_stream_delta("openai", r#"data: {"choices":[{"delta":{"content":"Hello"}}]}"#),
            Some("Hello".to_string())
        );
        assert_eq!(parse_sse_stream_delta("openai", "data: [DONE]"), None);
        assert_eq!(
            parse_sse_stream_delta(
                "anthropic",
                r#"data: {"type":"content_block_delta","delta":{"text":" world"}}"#
            ),
            Some(" world".to_string())
        );
        assert_eq!(
            parse_sse_stream_delta("anthropic", r#"data: {"type":"message_start"}"#),
            None
        );
        assert_eq!(
            parse_sse_stream_delta(
                "gemini",
                r#"data: {"candidates":[{"content":{"parts":[{"text":"Hi"}]}}]}"#
            ),
            Some("Hi".to_string())
        );
        assert_eq!(
            parse_sse_stream_delta("ollama", r#"{"message":{"content":"Yo"},"done":false}"#),
            Some("Yo".to_string())
        );

        // 3. Autonomous read-only tool call extraction (strict allowlist)
        let ok_tc = extract_agent_tool_call(
            r#"Let me check. TOOL_CALL: {"tool":"search_transactions","args":{"query":"Acme"}}"#,
        )
        .unwrap();
        assert_eq!(ok_tc.0, "search_transactions");
        assert_eq!(ok_tc.1["query"], "Acme");
        assert!(
            extract_agent_tool_call(r#"TOOL_CALL: {"tool":"delete_everything","args":{}}"#).is_none()
        );

        // 4. search_transactions read-only tool
        let search_res = storage
            .execute_agent_readonly_tool("search_transactions", &json!({ "query": "Acme" }))
            .unwrap();
        assert!(search_res["journal_entries"].is_array());
        assert!(search_res["vendor_bills"].is_array());
        assert!(search_res["invoices"].is_array());

        // 5. Attachment handling (text + PDF text preview)
        let fake_pdf = b"%PDF-1.4\nBT /F1 12 Tf (Acme Invoice Total 425.00) Tj ET\n%%EOF";
        let pdf_text = extract_pdf_text_preview(fake_pdf);
        assert!(pdf_text.contains("Acme Invoice Total 425.00"));

        storage
            .save_llm_provider_config(SaveLlmProviderConfigInput {
                provider: "openai".into(),
                base_url: "".into(),
                model: "test-model".into(),
                api_key: None,
                temperature: 0.2,
                privacy_redact_pii: true,
                local_only_lock: false,
                offline_mode: false,
                default_persona: "BOOKKEEPER".into(),
            })
            .unwrap();
        let prep_att = storage
            .prepare_agent_chat_turn(AgentChatInput {
                session_id: None,
                persona: None,
                message: "Summarize attachments".into(),
                include_live_context: true,
                enable_tool_loop: Some(true),
                attachments: Some(vec![
                    AgentChatAttachment {
                        file_name: "notes.csv".into(),
                        mime_type: "text/csv".into(),
                        text_content: Some("Vendor,Amount\nAWS,125.00".into()),
                        base64_data: None,
                    },
                    AgentChatAttachment {
                        file_name: "inv.pdf".into(),
                        mime_type: "application/pdf".into(),
                        text_content: None,
                        base64_data: Some(BASE64.encode(fake_pdf)),
                    },
                ]),
            })
            .unwrap();
        let rc = prep_att.remote_call.as_ref().unwrap();
        assert!(rc.system_prompt.contains("TOOL_CALL:"));
        assert!(rc.user_prompt.contains("notes.csv") && rc.user_prompt.contains("AWS,125.00"));
        assert!(rc.user_prompt.contains("inv.pdf") && rc.user_prompt.contains("Acme Invoice Total 425.00"));
        let follow = build_followup_tool_call(rc, "TOOL_CALL: ...", "search_transactions", &search_res);
        assert!(follow.user_prompt.contains("[Read-Only Tool Result: search_transactions]"));
    }
}
