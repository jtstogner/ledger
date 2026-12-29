use crate::{qbb_crypto, LedgerStorage};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use ledger_core::{validate_iso_date, CompanyMetadata, LedgerError, LedgerResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use uuid::Uuid;

pub const ARCHIVE_FORMAT: &str = "ledger-archive";
pub const ARCHIVE_SCHEMA_VERSION: u32 = 1;
const ENC_MAGIC: &[u8; 8] = b"LDGRENC1";
const ENC_PREFIX: &str = "LDGRENC1:";
const ENC_SALT_LEN: usize = 16;
const ENC_IV_LEN: usize = 16;
const ENC_TAG_LEN: usize = 32;
const ENC_HEADER_LEN: usize = ENC_MAGIC.len() + ENC_SALT_LEN + ENC_IV_LEN;
const PBKDF2_ITERATIONS: u32 = 10_000;
const MAX_DECOMPRESS_BYTES: u64 = 64 * 1024 * 1024;

// ============================================================================
// Public API Structs
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LedgerExportFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub adjusting_only: bool,
    pub include_inactive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerArchivePreview {
    pub schema_version: u32,
    pub company_name: String,
    pub exported_at: String,
    pub encrypted: bool,
    pub checksum_valid: bool,
    pub accounts_count: usize,
    pub customers_count: usize,
    pub vendors_count: usize,
    pub employees_count: usize,
    pub items_count: usize,
    pub journal_entries_count: usize,
    pub invoices_count: usize,
    pub bills_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerArchiveImportResult {
    pub imported_accounts: usize,
    pub imported_customers: usize,
    pub imported_vendors: usize,
    pub imported_items: usize,
    pub imported_journal_entries: usize,
    pub skipped_duplicates: usize,
    pub warnings: Vec<String>,
}

// ============================================================================
// Internal Archive Envelope & Payload Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LedgerArchiveEnvelope {
    format: String,
    schema_version: u32,
    exported_at: String,
    sha256: String,
    payload: LedgerArchivePayload,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LedgerArchivePayload {
    company: Option<CompanyMetadata>,
    #[serde(default)]
    accounts: Vec<ArchivedAccount>,
    #[serde(default)]
    classes: Vec<ArchivedClass>,
    #[serde(default)]
    customers: Vec<ArchivedCustomer>,
    #[serde(default)]
    vendors: Vec<ArchivedVendor>,
    #[serde(default)]
    employees: Vec<ArchivedEmployee>,
    #[serde(default)]
    items: Vec<ArchivedItem>,
    #[serde(default)]
    journal_entries: Vec<ArchivedJournalEntry>,
    #[serde(default)]
    invoices: Vec<ArchivedInvoice>,
    #[serde(default)]
    bills: Vec<ArchivedBill>,
    #[serde(default)]
    tax_mappings: Vec<ArchivedTaxMapping>,
    #[serde(default)]
    budgets: Vec<ArchivedBudget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedAccount {
    id: String,
    code: String,
    name: String,
    account_type: String,
    account_subtype: String,
    normal_balance: String,
    parent_id: Option<String>,
    parent_code: Option<String>,
    description: String,
    is_active: bool,
    is_system: bool,
    opening_balance_cents: i64,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedClass {
    id: String,
    name: String,
    parent_id: Option<String>,
    parent_name: Option<String>,
    is_active: bool,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedCustomer {
    id: String,
    name: String,
    company_name: String,
    parent_id: Option<String>,
    parent_name: Option<String>,
    email: String,
    phone: String,
    billing_address: String,
    terms: String,
    credit_limit_cents: i64,
    is_active: bool,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedVendor {
    id: String,
    name: String,
    company_name: String,
    email: String,
    phone: String,
    address: String,
    terms: String,
    tax_id: String,
    is_1099_eligible: bool,
    default_expense_account_id: Option<String>,
    default_expense_account_code: Option<String>,
    is_active: bool,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedEmployee {
    id: String,
    name: String,
    email: String,
    phone: String,
    role_title: String,
    compensation_type: String,
    hourly_rate_cents: i64,
    annual_salary_cents: i64,
    filing_status: String,
    allowances: i64,
    bank_routing_masked: String,
    is_active: bool,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedItem {
    id: String,
    name: String,
    item_type: String,
    description: String,
    sales_price_cents: i64,
    purchase_cost_cents: i64,
    income_account_id: Option<String>,
    income_account_code: Option<String>,
    expense_account_id: Option<String>,
    expense_account_code: Option<String>,
    asset_account_id: Option<String>,
    asset_account_code: Option<String>,
    is_taxable: bool,
    is_active: bool,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedJournalLine {
    id: String,
    line_number: i64,
    account_id: String,
    account_code: String,
    account_name: String,
    description: String,
    debit_cents: i64,
    credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedJournalEntry {
    id: String,
    entry_number: String,
    entry_date: String,
    memo: String,
    status: String,
    source_type: String,
    source_id: Option<String>,
    reversed_by_id: Option<String>,
    created_at: String,
    posted_at: Option<String>,
    #[serde(default)]
    lines: Vec<ArchivedJournalLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedInvoiceLine {
    id: String,
    line_number: i64,
    item_id: Option<String>,
    item_name: String,
    description: String,
    quantity_hundredths: i64,
    unit_price_cents: i64,
    amount_cents: i64,
    income_account_id: String,
    income_account_code: Option<String>,
    class_name: Option<String>,
    is_taxable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedInvoice {
    id: String,
    invoice_number: String,
    customer_id: String,
    customer_name: String,
    invoice_date: String,
    due_date: String,
    terms: String,
    status: String,
    ar_account_id: String,
    ar_account_code: Option<String>,
    memo: String,
    customer_message: String,
    subtotal_cents: i64,
    tax_rate_bps: i64,
    tax_cents: i64,
    total_cents: i64,
    amount_paid_cents: i64,
    balance_due_cents: i64,
    journal_entry_id: Option<String>,
    created_at: String,
    #[serde(default)]
    lines: Vec<ArchivedInvoiceLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedBillLine {
    id: String,
    line_number: i64,
    expense_account_id: String,
    expense_account_code: Option<String>,
    item_id: Option<String>,
    item_name: Option<String>,
    description: String,
    amount_cents: i64,
    customer_job_id: Option<String>,
    customer_job_name: Option<String>,
    is_billable: bool,
    class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedBill {
    id: String,
    bill_number: String,
    vendor_id: String,
    vendor_name: String,
    ref_no: String,
    bill_date: String,
    due_date: String,
    terms: String,
    status: String,
    ap_account_id: String,
    ap_account_code: Option<String>,
    memo: String,
    total_cents: i64,
    amount_paid_cents: i64,
    balance_due_cents: i64,
    journal_entry_id: Option<String>,
    created_at: String,
    #[serde(default)]
    lines: Vec<ArchivedBillLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedTaxMapping {
    account_id: String,
    account_code: Option<String>,
    tax_form: String,
    tax_line_code: String,
    tax_line_label: String,
    txf_code: i64,
    updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivedBudget {
    fiscal_year: i64,
    account_id: String,
    account_code: Option<String>,
    m01_cents: i64,
    m02_cents: i64,
    m03_cents: i64,
    m04_cents: i64,
    m05_cents: i64,
    m06_cents: i64,
    m07_cents: i64,
    m08_cents: i64,
    m09_cents: i64,
    m10_cents: i64,
    m11_cents: i64,
    m12_cents: i64,
    annual_cents: i64,
}

// ============================================================================
// Pure Helper Functions
// ============================================================================

fn compute_payload_sha256(payload: &LedgerArchivePayload) -> LedgerResult<String> {
    let canonical = serde_json::to_string(payload)
        .map_err(|e| LedgerError::Storage(format!("Failed to serialize archive payload: {e}")))?;
    let digest = Sha256::digest(canonical.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{:02x}", byte);
    }
    Ok(hex)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn derive_keys(password: &str, salt: &[u8; ENC_SALT_LEN]) -> ([u8; 32], [u8; 32]) {
    let mut derived = [0u8; 64];
    qbb_crypto::pbkdf2_hmac_sha256(password.as_bytes(), salt, PBKDF2_ITERATIONS, &mut derived);
    let mut enc_key = [0u8; 32];
    let mut mac_key = [0u8; 32];
    enc_key.copy_from_slice(&derived[0..32]);
    mac_key.copy_from_slice(&derived[32..64]);
    (enc_key, mac_key)
}

fn encrypt_json_payload(json: &str, password: &str) -> LedgerResult<String> {
    let clean_pw = password.trim();
    if clean_pw.is_empty() {
        return Err(LedgerError::Validation(
            "Password cannot be empty for encrypted .ledger.enc export".to_string(),
        ));
    }

    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(json.as_bytes())
        .map_err(|e| LedgerError::Storage(format!("Failed to compress archive: {e}")))?;
    let compressed = encoder.finish().map_err(|e| {
        LedgerError::Storage(format!("Failed to finalize archive compression: {e}"))
    })?;

    let salt: [u8; ENC_SALT_LEN] = *Uuid::new_v4().as_bytes();
    let iv: [u8; ENC_IV_LEN] = *Uuid::new_v4().as_bytes();
    let (enc_key, mac_key) = derive_keys(clean_pw, &salt);

    let ciphertext = qbb_crypto::aes256_ctr_xor(&enc_key, &iv, &compressed);

    let mut container = Vec::with_capacity(ENC_HEADER_LEN + ciphertext.len() + ENC_TAG_LEN);
    container.extend_from_slice(ENC_MAGIC);
    container.extend_from_slice(&salt);
    container.extend_from_slice(&iv);
    container.extend_from_slice(&ciphertext);

    let tag = qbb_crypto::hmac_sha256(&mac_key, &container);
    container.extend_from_slice(&tag);

    Ok(format!("{}{}", ENC_PREFIX, BASE64.encode(&container)))
}

fn try_decode_encrypted_bytes(content: &str) -> Result<Option<Vec<u8>>, LedgerError> {
    let trimmed = content.trim();
    if let Some(rest) = trimmed.strip_prefix(ENC_PREFIX) {
        let compact: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = BASE64.decode(compact.as_bytes()).map_err(|e| {
            LedgerError::Validation(format!("Invalid base64 in encrypted archive: {e}"))
        })?;
        return Ok(Some(bytes));
    }

    if trimmed.starts_with('{') {
        return Ok(None);
    }

    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return Err(LedgerError::Validation(
            "Archive content is empty".to_string(),
        ));
    }

    if let Ok(bytes) = BASE64.decode(compact.as_bytes()) {
        if bytes.len() >= ENC_MAGIC.len() && &bytes[0..ENC_MAGIC.len()] == ENC_MAGIC {
            return Ok(Some(bytes));
        }
    }

    Ok(None)
}

fn decrypt_container(container: &[u8], password: Option<&str>) -> LedgerResult<String> {
    if container.len() < ENC_HEADER_LEN + ENC_TAG_LEN || &container[0..ENC_MAGIC.len()] != ENC_MAGIC
    {
        return Err(LedgerError::Validation(
            "Invalid or truncated LDGRENC1 encrypted archive container".to_string(),
        ));
    }

    let clean_pw = password
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .ok_or_else(|| {
            LedgerError::Validation(
                "Password is required to decrypt .ledger.enc archive".to_string(),
            )
        })?;

    let mut salt = [0u8; ENC_SALT_LEN];
    salt.copy_from_slice(&container[ENC_MAGIC.len()..ENC_MAGIC.len() + ENC_SALT_LEN]);
    let mut iv = [0u8; ENC_IV_LEN];
    iv.copy_from_slice(&container[ENC_MAGIC.len() + ENC_SALT_LEN..ENC_HEADER_LEN]);

    let tag_start = container.len() - ENC_TAG_LEN;
    let body = &container[0..tag_start];
    let ciphertext = &container[ENC_HEADER_LEN..tag_start];
    let expected_tag = &container[tag_start..];

    let (enc_key, mac_key) = derive_keys(clean_pw, &salt);
    let actual_tag = qbb_crypto::hmac_sha256(&mac_key, body);

    if !ct_eq(&actual_tag, expected_tag) {
        return Err(LedgerError::Validation(
            "Invalid password or tampered encrypted archive (HMAC verification failed)".to_string(),
        ));
    }

    let compressed = qbb_crypto::aes256_ctr_xor(&enc_key, &iv, ciphertext);
    let mut decoder = DeflateDecoder::new(&compressed[..]).take(MAX_DECOMPRESS_BYTES);
    let mut json_bytes = Vec::new();
    decoder.read_to_end(&mut json_bytes).map_err(|e| {
        LedgerError::Validation(format!("Failed to decompress decrypted archive: {e}"))
    })?;

    String::from_utf8(json_bytes)
        .map_err(|e| LedgerError::Validation(format!("Decrypted archive is not valid UTF-8: {e}")))
}

fn decode_and_verify_archive(
    content: &str,
    password: Option<&str>,
) -> LedgerResult<(LedgerArchiveEnvelope, bool, bool, Vec<String>)> {
    let (json_text, encrypted) = match try_decode_encrypted_bytes(content)? {
        Some(container) => (decrypt_container(&container, password)?, true),
        None => (content.trim().to_string(), false),
    };

    if json_text.is_empty() {
        return Err(LedgerError::Validation(
            "Archive content is empty".to_string(),
        ));
    }

    let envelope: LedgerArchiveEnvelope = serde_json::from_str(&json_text)
        .map_err(|e| LedgerError::Validation(format!("Invalid ledger archive JSON: {e}")))?;

    if envelope.format != ARCHIVE_FORMAT {
        return Err(LedgerError::Validation(format!(
            "Unsupported archive format '{}' (expected '{}')",
            envelope.format, ARCHIVE_FORMAT
        )));
    }

    let mut warnings = Vec::new();
    if envelope.schema_version == 0 || envelope.schema_version > ARCHIVE_SCHEMA_VERSION {
        return Err(LedgerError::Validation(format!(
            "Unsupported archive schema_version {} (supported: 1..={})",
            envelope.schema_version, ARCHIVE_SCHEMA_VERSION
        )));
    }

    let computed_sha256 = compute_payload_sha256(&envelope.payload)?;
    let checksum_valid = envelope
        .sha256
        .trim()
        .eq_ignore_ascii_case(&computed_sha256);
    if !checksum_valid {
        warnings.push(format!(
            "SHA-256 checksum mismatch: expected {}, computed {}",
            envelope.sha256, computed_sha256
        ));
    }

    Ok((envelope, encrypted, checksum_valid, warnings))
}

fn normalize_opt_date(date: &Option<String>) -> LedgerResult<Option<String>> {
    match date {
        Some(raw) if !raw.trim().is_empty() => {
            validate_iso_date(raw)?;
            Ok(Some(raw.trim().to_string()))
        }
        _ => Ok(None),
    }
}

fn date_in_range(date: &str, from: Option<&str>, to: Option<&str>) -> bool {
    if let Some(f) = from {
        if date < f {
            return false;
        }
    }
    if let Some(t) = to {
        if date > t {
            return false;
        }
    }
    true
}

fn is_adjusting_entry(source_type: &str, memo: &str) -> bool {
    let st = source_type.trim().to_uppercase();
    let m = memo.trim().to_uppercase();
    st.contains("ADJUST")
        || st.contains("CLOSE")
        || st.contains("CLOSING")
        || st.contains("DEPRECIATION")
        || st.contains("RECLASS")
        || m.contains("[ADJ]")
        || m.contains("ADJUSTING")
}

fn make_unique_code(base: &str, used: &HashSet<String>) -> String {
    if !used.contains(base) {
        return base.to_string();
    }
    let candidate = format!("{base}-IMP");
    if !used.contains(&candidate) {
        return candidate;
    }
    let mut n = 2usize;
    loop {
        let next = format!("{base}-IMP{n}");
        if !used.contains(&next) {
            return next;
        }
        n += 1;
    }
}

fn make_unique_name(base: &str, used: &HashSet<String>) -> String {
    if !used.contains(base) {
        return base.to_string();
    }
    let candidate = format!("{base} (Imported)");
    if !used.contains(&candidate) {
        return candidate;
    }
    let mut n = 2usize;
    loop {
        let next = format!("{base} (Imported {n})");
        if !used.contains(&next) {
            return next;
        }
        n += 1;
    }
}

// ============================================================================
// LedgerStorage Implementation
// ============================================================================

impl LedgerStorage {
    /// Exports company metadata, master records, transactions, tax mappings, and budgets
    /// into a versioned, SHA-256 checksummed JSON archive (`format: "ledger-archive"`).
    pub fn export_company_to_ledger_json(
        &self,
        filter: Option<LedgerExportFilter>,
    ) -> LedgerResult<String> {
        let filter = filter.unwrap_or_default();
        let date_from = normalize_opt_date(&filter.date_from)?;
        let date_to = normalize_opt_date(&filter.date_to)?;
        if let (Some(f), Some(t)) = (date_from.as_deref(), date_to.as_deref()) {
            if f > t {
                return Err(LedgerError::Validation(format!(
                    "date_from '{}' cannot be after date_to '{}'",
                    f, t
                )));
            }
        }
        let include_inactive_int = if filter.include_inactive { 1 } else { 0 };

        let company = self.get_company_metadata()?;

        // Build complete account id -> code map (including inactive) for FK references
        let mut all_account_id_to_code: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare("SELECT id, code FROM accounts")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (id, code) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                all_account_id_to_code.insert(id, code);
            }
        }

        // Accounts
        let mut accounts = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, code, name, account_type, account_subtype, normal_balance,
                            parent_id, description, is_active, is_system, opening_balance_cents, created_at
                     FROM accounts
                     WHERE (?1 = 1 OR is_active = 1)
                     ORDER BY code ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![include_inactive_int], |row| {
                    let parent_id: Option<String> = row.get(6)?;
                    Ok(ArchivedAccount {
                        id: row.get(0)?,
                        code: row.get(1)?,
                        name: row.get(2)?,
                        account_type: row.get(3)?,
                        account_subtype: row.get(4)?,
                        normal_balance: row.get(5)?,
                        parent_code: parent_id
                            .as_ref()
                            .and_then(|pid| all_account_id_to_code.get(pid).cloned()),
                        parent_id,
                        description: row.get(7)?,
                        is_active: row.get::<_, i64>(8)? != 0,
                        is_system: row.get::<_, i64>(9)? != 0,
                        opening_balance_cents: row.get(10)?,
                        created_at: row.get(11)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                accounts.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Classes (build complete id -> name map first)
        let mut all_class_id_to_name: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare("SELECT id, name FROM classes")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (id, name) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                all_class_id_to_name.insert(id, name);
            }
        }
        let mut classes = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, parent_id, is_active, created_at
                     FROM classes
                     WHERE (?1 = 1 OR is_active = 1)
                     ORDER BY name ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![include_inactive_int], |row| {
                    let parent_id: Option<String> = row.get(2)?;
                    Ok(ArchivedClass {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        parent_name: parent_id
                            .as_ref()
                            .and_then(|pid| all_class_id_to_name.get(pid).cloned()),
                        parent_id,
                        is_active: row.get::<_, i64>(3)? != 0,
                        created_at: row.get(4)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                classes.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Customers (build complete id -> name map first)
        let mut all_customer_id_to_name: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = self
                .sqlite
                .prepare("SELECT id, name FROM customers")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (id, name) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                all_customer_id_to_name.insert(id, name);
            }
        }
        let mut customers = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, company_name, parent_id, email, phone, billing_address,
                            terms, credit_limit_cents, is_active, created_at
                     FROM customers
                     WHERE (?1 = 1 OR is_active = 1)
                     ORDER BY name ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![include_inactive_int], |row| {
                    let parent_id: Option<String> = row.get(3)?;
                    Ok(ArchivedCustomer {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        company_name: row.get(2)?,
                        parent_name: parent_id
                            .as_ref()
                            .and_then(|pid| all_customer_id_to_name.get(pid).cloned()),
                        parent_id,
                        email: row.get(4)?,
                        phone: row.get(5)?,
                        billing_address: row.get(6)?,
                        terms: row.get(7)?,
                        credit_limit_cents: row.get(8)?,
                        is_active: row.get::<_, i64>(9)? != 0,
                        created_at: row.get(10)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                customers.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Vendors
        let mut vendors = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, company_name, email, phone, address, terms, tax_id,
                            is_1099_eligible, default_expense_account_id, is_active, created_at
                     FROM vendors
                     WHERE (?1 = 1 OR is_active = 1)
                     ORDER BY name ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![include_inactive_int], |row| {
                    let default_acc_id: Option<String> = row.get(9)?;
                    Ok(ArchivedVendor {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        company_name: row.get(2)?,
                        email: row.get(3)?,
                        phone: row.get(4)?,
                        address: row.get(5)?,
                        terms: row.get(6)?,
                        tax_id: row.get(7)?,
                        is_1099_eligible: row.get::<_, i64>(8)? != 0,
                        default_expense_account_code: default_acc_id
                            .as_ref()
                            .and_then(|id| all_account_id_to_code.get(id).cloned()),
                        default_expense_account_id: default_acc_id,
                        is_active: row.get::<_, i64>(10)? != 0,
                        created_at: row.get(11)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                vendors.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Employees
        let mut employees = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, email, phone, role_title, compensation_type,
                            hourly_rate_cents, annual_salary_cents, filing_status, allowances,
                            bank_routing_masked, is_active, created_at
                     FROM employees
                     WHERE (?1 = 1 OR is_active = 1)
                     ORDER BY name ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![include_inactive_int], |row| {
                    Ok(ArchivedEmployee {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        email: row.get(2)?,
                        phone: row.get(3)?,
                        role_title: row.get(4)?,
                        compensation_type: row.get(5)?,
                        hourly_rate_cents: row.get(6)?,
                        annual_salary_cents: row.get(7)?,
                        filing_status: row.get(8)?,
                        allowances: row.get(9)?,
                        bank_routing_masked: row.get(10)?,
                        is_active: row.get::<_, i64>(11)? != 0,
                        created_at: row.get(12)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                employees.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Items
        let mut items = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, name, item_type, description, sales_price_cents, purchase_cost_cents,
                            income_account_id, expense_account_id, asset_account_id,
                            is_taxable, is_active, created_at
                     FROM items
                     WHERE (?1 = 1 OR is_active = 1)
                     ORDER BY name ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![include_inactive_int], |row| {
                    let inc_id: Option<String> = row.get(6)?;
                    let exp_id: Option<String> = row.get(7)?;
                    let ast_id: Option<String> = row.get(8)?;
                    Ok(ArchivedItem {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        item_type: row.get(2)?,
                        description: row.get(3)?,
                        sales_price_cents: row.get(4)?,
                        purchase_cost_cents: row.get(5)?,
                        income_account_code: inc_id
                            .as_ref()
                            .and_then(|id| all_account_id_to_code.get(id).cloned()),
                        income_account_id: inc_id,
                        expense_account_code: exp_id
                            .as_ref()
                            .and_then(|id| all_account_id_to_code.get(id).cloned()),
                        expense_account_id: exp_id,
                        asset_account_code: ast_id
                            .as_ref()
                            .and_then(|id| all_account_id_to_code.get(id).cloned()),
                        asset_account_id: ast_id,
                        is_taxable: row.get::<_, i64>(9)? != 0,
                        is_active: row.get::<_, i64>(10)? != 0,
                        created_at: row.get(11)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                items.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Journal entries with lines
        let mut journal_entries = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, entry_number, entry_date, memo, status, source_type,
                            source_id, reversed_by_id, created_at, posted_at
                     FROM journal_entries
                     ORDER BY entry_date ASC, entry_number ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ArchivedJournalEntry {
                        id: row.get(0)?,
                        entry_number: row.get(1)?,
                        entry_date: row.get(2)?,
                        memo: row.get(3)?,
                        status: row.get(4)?,
                        source_type: row.get(5)?,
                        source_id: row.get(6)?,
                        reversed_by_id: row.get(7)?,
                        created_at: row.get(8)?,
                        posted_at: row.get(9)?,
                        lines: Vec::new(),
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let entry = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                if !date_in_range(&entry.entry_date, date_from.as_deref(), date_to.as_deref()) {
                    continue;
                }
                if filter.adjusting_only && !is_adjusting_entry(&entry.source_type, &entry.memo) {
                    continue;
                }
                journal_entries.push(entry);
            }
        }
        if !journal_entries.is_empty() {
            let mut line_stmt = self
                .sqlite
                .prepare(
                    "SELECT jl.id, jl.line_number, jl.account_id, a.code, a.name,
                            jl.description, jl.debit_cents, jl.credit_cents
                     FROM journal_lines jl
                     JOIN accounts a ON a.id = jl.account_id
                     WHERE jl.journal_entry_id = ?1
                     ORDER BY jl.line_number ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for entry in &mut journal_entries {
                let lines = line_stmt
                    .query_map(params![entry.id], |row| {
                        Ok(ArchivedJournalLine {
                            id: row.get(0)?,
                            line_number: row.get(1)?,
                            account_id: row.get(2)?,
                            account_code: row.get(3)?,
                            account_name: row.get(4)?,
                            description: row.get(5)?,
                            debit_cents: row.get(6)?,
                            credit_cents: row.get(7)?,
                        })
                    })
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                for l in lines {
                    entry
                        .lines
                        .push(l.map_err(|e| LedgerError::Storage(e.to_string()))?);
                }
            }
        }

        // Invoices with lines (omitted when adjusting_only; filtered by date range)
        let mut invoices = Vec::new();
        if !filter.adjusting_only {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                            terms, status, ar_account_id, memo, customer_message,
                            subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                            amount_paid_cents, balance_due_cents, journal_entry_id, created_at
                     FROM invoices
                     ORDER BY invoice_date ASC, invoice_number ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let ar_acc_id: String = row.get(8)?;
                    Ok(ArchivedInvoice {
                        id: row.get(0)?,
                        invoice_number: row.get(1)?,
                        customer_id: row.get(2)?,
                        customer_name: row.get(3)?,
                        invoice_date: row.get(4)?,
                        due_date: row.get(5)?,
                        terms: row.get(6)?,
                        status: row.get(7)?,
                        ar_account_code: all_account_id_to_code.get(&ar_acc_id).cloned(),
                        ar_account_id: ar_acc_id,
                        memo: row.get(9)?,
                        customer_message: row.get(10)?,
                        subtotal_cents: row.get(11)?,
                        tax_rate_bps: row.get(12)?,
                        tax_cents: row.get(13)?,
                        total_cents: row.get(14)?,
                        amount_paid_cents: row.get(15)?,
                        balance_due_cents: row.get(16)?,
                        journal_entry_id: row.get(17)?,
                        created_at: row.get(18)?,
                        lines: Vec::new(),
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let inv = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                if !date_in_range(&inv.invoice_date, date_from.as_deref(), date_to.as_deref()) {
                    continue;
                }
                invoices.push(inv);
            }
            if !invoices.is_empty() {
                let mut line_stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, line_number, item_id, item_name, description,
                                quantity_hundredths, unit_price_cents, amount_cents,
                                income_account_id, class_name, is_taxable
                         FROM invoice_lines
                         WHERE invoice_id = ?1
                         ORDER BY line_number ASC",
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                for inv in &mut invoices {
                    let lines = line_stmt
                        .query_map(params![inv.id], |row| {
                            let inc_acc_id: String = row.get(8)?;
                            Ok(ArchivedInvoiceLine {
                                id: row.get(0)?,
                                line_number: row.get(1)?,
                                item_id: row.get(2)?,
                                item_name: row.get(3)?,
                                description: row.get(4)?,
                                quantity_hundredths: row.get(5)?,
                                unit_price_cents: row.get(6)?,
                                amount_cents: row.get(7)?,
                                income_account_code: all_account_id_to_code
                                    .get(&inc_acc_id)
                                    .cloned(),
                                income_account_id: inc_acc_id,
                                class_name: row.get(9)?,
                                is_taxable: row.get::<_, i64>(10)? != 0,
                            })
                        })
                        .map_err(|e| LedgerError::Storage(e.to_string()))?;
                    for l in lines {
                        inv.lines
                            .push(l.map_err(|e| LedgerError::Storage(e.to_string()))?);
                    }
                }
            }
        }

        // Vendor bills with lines (omitted when adjusting_only; filtered by date range)
        let mut bills = Vec::new();
        if !filter.adjusting_only {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date,
                            terms, status, ap_account_id, memo, total_cents,
                            amount_paid_cents, balance_due_cents, journal_entry_id, created_at
                     FROM vendor_bills
                     ORDER BY bill_date ASC, bill_number ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let ap_acc_id: String = row.get(9)?;
                    Ok(ArchivedBill {
                        id: row.get(0)?,
                        bill_number: row.get(1)?,
                        vendor_id: row.get(2)?,
                        vendor_name: row.get(3)?,
                        ref_no: row.get(4)?,
                        bill_date: row.get(5)?,
                        due_date: row.get(6)?,
                        terms: row.get(7)?,
                        status: row.get(8)?,
                        ap_account_code: all_account_id_to_code.get(&ap_acc_id).cloned(),
                        ap_account_id: ap_acc_id,
                        memo: row.get(10)?,
                        total_cents: row.get(11)?,
                        amount_paid_cents: row.get(12)?,
                        balance_due_cents: row.get(13)?,
                        journal_entry_id: row.get(14)?,
                        created_at: row.get(15)?,
                        lines: Vec::new(),
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let bill = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                if !date_in_range(&bill.bill_date, date_from.as_deref(), date_to.as_deref()) {
                    continue;
                }
                bills.push(bill);
            }
            if !bills.is_empty() {
                let mut line_stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id, line_number, expense_account_id, item_id, item_name,
                                description, amount_cents, customer_job_id, customer_job_name,
                                is_billable, class_name
                         FROM vendor_bill_lines
                         WHERE bill_id = ?1
                         ORDER BY line_number ASC",
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                for bill in &mut bills {
                    let lines = line_stmt
                        .query_map(params![bill.id], |row| {
                            let exp_acc_id: String = row.get(2)?;
                            Ok(ArchivedBillLine {
                                id: row.get(0)?,
                                line_number: row.get(1)?,
                                expense_account_code: all_account_id_to_code
                                    .get(&exp_acc_id)
                                    .cloned(),
                                expense_account_id: exp_acc_id,
                                item_id: row.get(3)?,
                                item_name: row.get(4)?,
                                description: row.get(5)?,
                                amount_cents: row.get(6)?,
                                customer_job_id: row.get(7)?,
                                customer_job_name: row.get(8)?,
                                is_billable: row.get::<_, i64>(9)? != 0,
                                class_name: row.get(10)?,
                            })
                        })
                        .map_err(|e| LedgerError::Storage(e.to_string()))?;
                    for l in lines {
                        bill.lines
                            .push(l.map_err(|e| LedgerError::Storage(e.to_string()))?);
                    }
                }
            }
        }

        // Tax mappings
        let mut tax_mappings = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT account_id, tax_form, tax_line_code, tax_line_label, txf_code, updated_at
                     FROM account_tax_mappings
                     ORDER BY tax_form ASC, tax_line_code ASC, account_id ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let acc_id: String = row.get(0)?;
                    Ok(ArchivedTaxMapping {
                        account_code: all_account_id_to_code.get(&acc_id).cloned(),
                        account_id: acc_id,
                        tax_form: row.get(1)?,
                        tax_line_code: row.get(2)?,
                        tax_line_label: row.get(3)?,
                        txf_code: row.get(4)?,
                        updated_at: row.get(5)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                tax_mappings.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        // Budgets
        let mut budgets = Vec::new();
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT fiscal_year, account_id,
                            m01_cents, m02_cents, m03_cents, m04_cents,
                            m05_cents, m06_cents, m07_cents, m08_cents,
                            m09_cents, m10_cents, m11_cents, m12_cents, annual_cents
                     FROM account_budgets
                     ORDER BY fiscal_year ASC, account_id ASC",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let acc_id: String = row.get(1)?;
                    Ok(ArchivedBudget {
                        fiscal_year: row.get(0)?,
                        account_code: all_account_id_to_code.get(&acc_id).cloned(),
                        account_id: acc_id,
                        m01_cents: row.get(2)?,
                        m02_cents: row.get(3)?,
                        m03_cents: row.get(4)?,
                        m04_cents: row.get(5)?,
                        m05_cents: row.get(6)?,
                        m06_cents: row.get(7)?,
                        m07_cents: row.get(8)?,
                        m08_cents: row.get(9)?,
                        m09_cents: row.get(10)?,
                        m10_cents: row.get(11)?,
                        m11_cents: row.get(12)?,
                        m12_cents: row.get(13)?,
                        annual_cents: row.get(14)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                budgets.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        let payload = LedgerArchivePayload {
            company,
            accounts,
            classes,
            customers,
            vendors,
            employees,
            items,
            journal_entries,
            invoices,
            bills,
            tax_mappings,
            budgets,
        };
        let sha256 = compute_payload_sha256(&payload)?;
        let envelope = LedgerArchiveEnvelope {
            format: ARCHIVE_FORMAT.to_string(),
            schema_version: ARCHIVE_SCHEMA_VERSION,
            exported_at: Utc::now().to_rfc3339(),
            sha256,
            payload,
        };

        serde_json::to_string_pretty(&envelope)
            .map_err(|e| LedgerError::Storage(format!("Failed to serialize ledger archive: {e}")))
    }

    /// Exports the company archive as a deflate-compressed, AES-256-CTR encrypted,
    /// HMAC-SHA256 authenticated `LDGRENC1` base64 container (`.ledger.enc`).
    pub fn export_company_to_ledger_enc(
        &self,
        password: &str,
        filter: Option<LedgerExportFilter>,
    ) -> LedgerResult<String> {
        if password.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Password cannot be empty for encrypted .ledger.enc export".to_string(),
            ));
        }
        let json = self.export_company_to_ledger_json(filter)?;
        encrypt_json_payload(&json, password)
    }

    /// Parses, optionally decrypts, and validates a `.ledger.json` or `.ledger.enc` archive,
    /// returning record counts, checksum status, and any warnings without mutating the database.
    pub fn preview_ledger_archive(
        &self,
        content: &str,
        password: Option<&str>,
    ) -> LedgerResult<LedgerArchivePreview> {
        let (envelope, encrypted, checksum_valid, warnings) =
            decode_and_verify_archive(content, password)?;
        let p = &envelope.payload;
        let company_name = p
            .company
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unknown Company".to_string());

        Ok(LedgerArchivePreview {
            schema_version: envelope.schema_version,
            company_name,
            exported_at: envelope.exported_at,
            encrypted,
            checksum_valid,
            accounts_count: p.accounts.len(),
            customers_count: p.customers.len(),
            vendors_count: p.vendors.len(),
            employees_count: p.employees.len(),
            items_count: p.items.len(),
            journal_entries_count: p.journal_entries.len(),
            invoices_count: p.invoices.len(),
            bills_count: p.bills.len(),
            warnings,
        })
    }

    /// Strictly verifies decryption and SHA-256 integrity, then imports accounts, classes,
    /// customers, vendors, items, and journal entries (with lines) into the active company.
    ///
    /// When `duplicate_policy` is `"SKIP"` (case-insensitive), matching account codes,
    /// entity names, and `(entry_number, entry_date)` journal entries are skipped.
    /// Otherwise, duplicates are imported as new records with uniquified codes/names/entry numbers.
    pub fn import_ledger_archive(
        &mut self,
        content: &str,
        password: Option<&str>,
        duplicate_policy: &str,
    ) -> LedgerResult<LedgerArchiveImportResult> {
        let (envelope, _encrypted, checksum_valid, mut warnings) =
            decode_and_verify_archive(content, password)?;
        if !checksum_valid {
            return Err(LedgerError::Validation(
                "Archive checksum verification failed; refusing to import tampered archive"
                    .to_string(),
            ));
        }

        let skip_duplicates = duplicate_policy.trim().eq_ignore_ascii_case("SKIP");
        let payload = envelope.payload;

        let mut imported_accounts = 0usize;
        let mut imported_customers = 0usize;
        let mut imported_vendors = 0usize;
        let mut imported_items = 0usize;
        let mut imported_journal_entries = 0usize;
        let mut skipped_duplicates = 0usize;

        let tx = self
            .sqlite
            .transaction()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        // Track existing PKs to avoid collisions if importing across copies
        let mut used_ids: HashSet<String> = HashSet::new();
        for table in [
            "accounts",
            "classes",
            "customers",
            "vendors",
            "items",
            "journal_entries",
        ] {
            let sql = format!("SELECT id FROM {table}");
            let mut stmt = tx
                .prepare(&sql)
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                used_ids.insert(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }
        let alloc_id = |preferred: &str, used: &mut HashSet<String>| -> String {
            if !preferred.trim().is_empty() && !used.contains(preferred) {
                used.insert(preferred.to_string());
                preferred.to_string()
            } else {
                let id = Uuid::new_v4().to_string();
                used.insert(id.clone());
                id
            }
        };

        // ---- 1. Accounts ----
        let mut existing_acc_code_to_id: HashMap<String, String> = HashMap::new();
        let mut used_acc_codes: HashSet<String> = HashSet::new();
        {
            let mut stmt = tx
                .prepare("SELECT id, code FROM accounts")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (id, code) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                used_acc_codes.insert(code.clone());
                existing_acc_code_to_id.insert(code, id);
            }
        }

        let mut old_acc_id_to_new_id: HashMap<String, String> = HashMap::new();
        let mut src_acc_code_to_new_id: HashMap<String, String> = existing_acc_code_to_id.clone();
        let mut acc_parents_to_wire: Vec<(String, Option<String>, Option<String>)> = Vec::new();

        for acc in &payload.accounts {
            if let Some(existing_id) = existing_acc_code_to_id.get(&acc.code) {
                if skip_duplicates {
                    old_acc_id_to_new_id.insert(acc.id.clone(), existing_id.clone());
                    src_acc_code_to_new_id.insert(acc.code.clone(), existing_id.clone());
                    skipped_duplicates += 1;
                    continue;
                }
            }

            let target_code = make_unique_code(&acc.code, &used_acc_codes);
            if target_code != acc.code {
                warnings.push(format!(
                    "Imported duplicate account '{}' with code '{}'",
                    acc.code, target_code
                ));
            }
            let acc_type = acc.account_type.trim().to_uppercase();
            let normal_bal = acc.normal_balance.trim().to_uppercase();
            let valid_type = matches!(
                acc_type.as_str(),
                "ASSET" | "LIABILITY" | "EQUITY" | "REVENUE" | "EXPENSE"
            );
            let valid_norm = matches!(normal_bal.as_str(), "DEBIT" | "CREDIT");
            if !valid_type || !valid_norm {
                warnings.push(format!(
                    "Skipped account '{}' due to invalid account_type/normal_balance ({}/{})",
                    acc.code, acc.account_type, acc.normal_balance
                ));
                continue;
            }

            let new_id = alloc_id(&acc.id, &mut used_ids);
            tx.execute(
                "INSERT INTO accounts (
                    id, code, name, account_type, account_subtype, normal_balance,
                    parent_id, description, is_active, is_system, opening_balance_cents, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9, ?10, ?11)",
                params![
                    new_id,
                    target_code,
                    acc.name,
                    acc_type,
                    acc.account_subtype,
                    normal_bal,
                    acc.description,
                    if acc.is_active { 1 } else { 0 },
                    if acc.is_system { 1 } else { 0 },
                    acc.opening_balance_cents,
                    acc.created_at,
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!("Failed to import account '{}': {e}", target_code))
            })?;

            used_acc_codes.insert(target_code);
            old_acc_id_to_new_id.insert(acc.id.clone(), new_id.clone());
            src_acc_code_to_new_id.insert(acc.code.clone(), new_id.clone());
            if acc.parent_code.is_some() || acc.parent_id.is_some() {
                acc_parents_to_wire.push((new_id, acc.parent_code.clone(), acc.parent_id.clone()));
            }
            imported_accounts += 1;
        }

        for (child_id, parent_code, parent_old_id) in acc_parents_to_wire {
            let resolved_parent = parent_code
                .as_ref()
                .and_then(|c| src_acc_code_to_new_id.get(c).cloned())
                .or_else(|| {
                    parent_old_id
                        .as_ref()
                        .and_then(|pid| old_acc_id_to_new_id.get(pid).cloned())
                });
            if let Some(pid) = resolved_parent {
                if pid != child_id {
                    tx.execute(
                        "UPDATE accounts SET parent_id = ?1 WHERE id = ?2",
                        params![pid, child_id],
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                }
            }
        }

        let resolve_account_id = |code: Option<&str>, old_id: Option<&str>| -> Option<String> {
            code.and_then(|c| src_acc_code_to_new_id.get(c).cloned())
                .or_else(|| old_id.and_then(|id| old_acc_id_to_new_id.get(id).cloned()))
        };

        // ---- 2. Classes ----
        let mut existing_class_name_to_id: HashMap<String, String> = HashMap::new();
        let mut used_class_names: HashSet<String> = HashSet::new();
        {
            let mut stmt = tx
                .prepare("SELECT id, name FROM classes")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (id, name) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                used_class_names.insert(name.clone());
                existing_class_name_to_id.insert(name, id);
            }
        }
        let mut old_class_id_to_new_id: HashMap<String, String> = HashMap::new();
        let mut src_class_name_to_new_id: HashMap<String, String> =
            existing_class_name_to_id.clone();
        let mut class_parents_to_wire: Vec<(String, Option<String>, Option<String>)> = Vec::new();

        for cls in &payload.classes {
            if let Some(existing_id) = existing_class_name_to_id.get(&cls.name) {
                if skip_duplicates {
                    old_class_id_to_new_id.insert(cls.id.clone(), existing_id.clone());
                    src_class_name_to_new_id.insert(cls.name.clone(), existing_id.clone());
                    skipped_duplicates += 1;
                    continue;
                }
            }

            let target_name = make_unique_name(&cls.name, &used_class_names);
            let new_id = alloc_id(&cls.id, &mut used_ids);
            tx.execute(
                "INSERT INTO classes (id, name, parent_id, is_active, created_at)
                 VALUES (?1, ?2, NULL, ?3, ?4)",
                params![
                    new_id,
                    target_name,
                    if cls.is_active { 1 } else { 0 },
                    cls.created_at,
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!("Failed to import class '{}': {e}", target_name))
            })?;

            used_class_names.insert(target_name);
            old_class_id_to_new_id.insert(cls.id.clone(), new_id.clone());
            src_class_name_to_new_id.insert(cls.name.clone(), new_id.clone());
            if cls.parent_name.is_some() || cls.parent_id.is_some() {
                class_parents_to_wire.push((
                    new_id,
                    cls.parent_name.clone(),
                    cls.parent_id.clone(),
                ));
            }
        }
        for (child_id, parent_name, parent_old_id) in class_parents_to_wire {
            let resolved_parent = parent_name
                .as_ref()
                .and_then(|n| src_class_name_to_new_id.get(n).cloned())
                .or_else(|| {
                    parent_old_id
                        .as_ref()
                        .and_then(|pid| old_class_id_to_new_id.get(pid).cloned())
                });
            if let Some(pid) = resolved_parent {
                if pid != child_id {
                    tx.execute(
                        "UPDATE classes SET parent_id = ?1 WHERE id = ?2",
                        params![pid, child_id],
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                }
            }
        }

        // ---- 3. Customers ----
        let mut existing_cust_name_to_id: HashMap<String, String> = HashMap::new();
        let mut used_cust_names: HashSet<String> = HashSet::new();
        {
            let mut stmt = tx
                .prepare("SELECT id, name FROM customers")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (id, name) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                used_cust_names.insert(name.clone());
                existing_cust_name_to_id.insert(name, id);
            }
        }
        let mut old_cust_id_to_new_id: HashMap<String, String> = HashMap::new();
        let mut src_cust_name_to_new_id: HashMap<String, String> = existing_cust_name_to_id.clone();
        let mut cust_parents_to_wire: Vec<(String, Option<String>, Option<String>)> = Vec::new();

        for cust in &payload.customers {
            if let Some(existing_id) = existing_cust_name_to_id.get(&cust.name) {
                if skip_duplicates {
                    old_cust_id_to_new_id.insert(cust.id.clone(), existing_id.clone());
                    src_cust_name_to_new_id.insert(cust.name.clone(), existing_id.clone());
                    skipped_duplicates += 1;
                    continue;
                }
            }

            let target_name = make_unique_name(&cust.name, &used_cust_names);
            if target_name != cust.name {
                warnings.push(format!(
                    "Imported duplicate customer '{}' as '{}'",
                    cust.name, target_name
                ));
            }
            let new_id = alloc_id(&cust.id, &mut used_ids);
            tx.execute(
                "INSERT INTO customers (
                    id, name, company_name, parent_id, email, phone, billing_address,
                    terms, credit_limit_cents, is_active, created_at
                ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    new_id,
                    target_name,
                    cust.company_name,
                    cust.email,
                    cust.phone,
                    cust.billing_address,
                    cust.terms,
                    cust.credit_limit_cents,
                    if cust.is_active { 1 } else { 0 },
                    cust.created_at,
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!("Failed to import customer '{}': {e}", target_name))
            })?;

            used_cust_names.insert(target_name);
            old_cust_id_to_new_id.insert(cust.id.clone(), new_id.clone());
            src_cust_name_to_new_id.insert(cust.name.clone(), new_id.clone());
            if cust.parent_name.is_some() || cust.parent_id.is_some() {
                cust_parents_to_wire.push((
                    new_id,
                    cust.parent_name.clone(),
                    cust.parent_id.clone(),
                ));
            }
            imported_customers += 1;
        }
        for (child_id, parent_name, parent_old_id) in cust_parents_to_wire {
            let resolved_parent = parent_name
                .as_ref()
                .and_then(|n| src_cust_name_to_new_id.get(n).cloned())
                .or_else(|| {
                    parent_old_id
                        .as_ref()
                        .and_then(|pid| old_cust_id_to_new_id.get(pid).cloned())
                });
            if let Some(pid) = resolved_parent {
                if pid != child_id {
                    tx.execute(
                        "UPDATE customers SET parent_id = ?1 WHERE id = ?2",
                        params![pid, child_id],
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                }
            }
        }

        // ---- 4. Vendors ----
        let mut existing_vendor_names: HashSet<String> = HashSet::new();
        {
            let mut stmt = tx
                .prepare("SELECT name FROM vendors")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                existing_vendor_names.insert(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }
        for vendor in &payload.vendors {
            if existing_vendor_names.contains(&vendor.name) && skip_duplicates {
                skipped_duplicates += 1;
                continue;
            }
            let target_name = make_unique_name(&vendor.name, &existing_vendor_names);
            if target_name != vendor.name {
                warnings.push(format!(
                    "Imported duplicate vendor '{}' as '{}'",
                    vendor.name, target_name
                ));
            }
            let new_id = alloc_id(&vendor.id, &mut used_ids);
            let default_exp_id = resolve_account_id(
                vendor.default_expense_account_code.as_deref(),
                vendor.default_expense_account_id.as_deref(),
            );
            tx.execute(
                "INSERT INTO vendors (
                    id, name, company_name, email, phone, address, terms, tax_id,
                    is_1099_eligible, default_expense_account_id, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    new_id,
                    target_name,
                    vendor.company_name,
                    vendor.email,
                    vendor.phone,
                    vendor.address,
                    vendor.terms,
                    vendor.tax_id,
                    if vendor.is_1099_eligible { 1 } else { 0 },
                    default_exp_id,
                    if vendor.is_active { 1 } else { 0 },
                    vendor.created_at,
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!("Failed to import vendor '{}': {e}", target_name))
            })?;
            existing_vendor_names.insert(target_name);
            imported_vendors += 1;
        }

        // ---- 5. Items ----
        let mut existing_item_names: HashSet<String> = HashSet::new();
        {
            let mut stmt = tx
                .prepare("SELECT name FROM items")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                existing_item_names.insert(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }
        for item in &payload.items {
            if existing_item_names.contains(&item.name) && skip_duplicates {
                skipped_duplicates += 1;
                continue;
            }
            let target_name = make_unique_name(&item.name, &existing_item_names);
            if target_name != item.name {
                warnings.push(format!(
                    "Imported duplicate item '{}' as '{}'",
                    item.name, target_name
                ));
            }
            let new_id = alloc_id(&item.id, &mut used_ids);
            let income_acc_id = resolve_account_id(
                item.income_account_code.as_deref(),
                item.income_account_id.as_deref(),
            );
            let expense_acc_id = resolve_account_id(
                item.expense_account_code.as_deref(),
                item.expense_account_id.as_deref(),
            );
            let asset_acc_id = resolve_account_id(
                item.asset_account_code.as_deref(),
                item.asset_account_id.as_deref(),
            );
            tx.execute(
                "INSERT INTO items (
                    id, name, item_type, description, sales_price_cents, purchase_cost_cents,
                    income_account_id, expense_account_id, asset_account_id,
                    is_taxable, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    new_id,
                    target_name,
                    item.item_type,
                    item.description,
                    item.sales_price_cents,
                    item.purchase_cost_cents,
                    income_acc_id,
                    expense_acc_id,
                    asset_acc_id,
                    if item.is_taxable { 1 } else { 0 },
                    if item.is_active { 1 } else { 0 },
                    item.created_at,
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!("Failed to import item '{}': {e}", target_name))
            })?;
            existing_item_names.insert(target_name);
            imported_items += 1;
        }

        // ---- 6. Journal Entries & Lines ----
        let mut existing_je_numbers: HashSet<String> = HashSet::new();
        let mut existing_je_num_dates: HashSet<(String, String)> = HashSet::new();
        {
            let mut stmt = tx
                .prepare("SELECT entry_number, entry_date FROM journal_entries")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (num, date) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                existing_je_numbers.insert(num.clone());
                existing_je_num_dates.insert((num, date));
            }
        }

        for je in &payload.journal_entries {
            let key = (je.entry_number.clone(), je.entry_date.clone());
            if existing_je_num_dates.contains(&key) && skip_duplicates {
                skipped_duplicates += 1;
                continue;
            }

            if je.lines.is_empty() {
                warnings.push(format!(
                    "Skipped journal entry '{}' ({}) because it has no lines",
                    je.entry_number, je.entry_date
                ));
                continue;
            }

            let status = je.status.trim().to_uppercase();
            if !matches!(status.as_str(), "DRAFT" | "POSTED" | "VOIDED") {
                warnings.push(format!(
                    "Skipped journal entry '{}' due to invalid status '{}'",
                    je.entry_number, je.status
                ));
                continue;
            }

            let mut resolved_lines: Vec<(&ArchivedJournalLine, String)> =
                Vec::with_capacity(je.lines.len());
            let mut line_error: Option<String> = None;
            for line in &je.lines {
                if line.debit_cents < 0
                    || line.credit_cents < 0
                    || (line.debit_cents > 0 && line.credit_cents > 0)
                    || (line.debit_cents == 0 && line.credit_cents == 0)
                {
                    line_error = Some(format!(
                        "line {} has invalid debit/credit amounts ({}/{})",
                        line.line_number, line.debit_cents, line.credit_cents
                    ));
                    break;
                }
                let acc_id = resolve_account_id(
                    Some(line.account_code.as_str()),
                    Some(line.account_id.as_str()),
                );
                match acc_id {
                    Some(id) => resolved_lines.push((line, id)),
                    None => {
                        line_error = Some(format!(
                            "account code '{}' could not be resolved",
                            line.account_code
                        ));
                        break;
                    }
                }
            }

            if let Some(reason) = line_error {
                warnings.push(format!(
                    "Skipped journal entry '{}' ({}): {}",
                    je.entry_number, je.entry_date, reason
                ));
                continue;
            }

            let target_number = make_unique_code(&je.entry_number, &existing_je_numbers);
            if target_number != je.entry_number {
                warnings.push(format!(
                    "Imported duplicate journal entry '{}' as '{}'",
                    je.entry_number, target_number
                ));
            }
            let new_je_id = alloc_id(&je.id, &mut used_ids);
            tx.execute(
                "INSERT INTO journal_entries (
                    id, entry_number, entry_date, memo, status, source_type,
                    source_id, reversed_by_id, created_at, posted_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9)",
                params![
                    new_je_id,
                    target_number,
                    je.entry_date,
                    je.memo,
                    status,
                    je.source_type,
                    je.source_id,
                    je.created_at,
                    je.posted_at,
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!(
                    "Failed to import journal entry '{}': {e}",
                    target_number
                ))
            })?;

            for (line, resolved_acc_id) in resolved_lines {
                tx.execute(
                    "INSERT INTO journal_lines (
                        id, journal_entry_id, line_number, account_id, description,
                        debit_cents, credit_cents
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        Uuid::new_v4().to_string(),
                        new_je_id,
                        line.line_number,
                        resolved_acc_id,
                        line.description,
                        line.debit_cents,
                        line.credit_cents,
                    ],
                )
                .map_err(|e| {
                    LedgerError::Storage(format!(
                        "Failed to import line {} for journal entry '{}': {e}",
                        line.line_number, target_number
                    ))
                })?;
            }

            existing_je_numbers.insert(target_number.clone());
            existing_je_num_dates.insert((target_number, je.entry_date.clone()));
            imported_journal_entries += 1;
        }

        // Write audit record (best-effort existence of company_metadata not required)
        let company_id: String = tx
            .query_row("SELECT id FROM company_metadata LIMIT 1", [], |r| r.get(0))
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .unwrap_or_else(|| "archive-import".to_string());
        Self::record_audit(
            &tx,
            "IMPORT_LEDGER_ARCHIVE",
            "COMPANY",
            &company_id,
            &format!(
                "Imported archive (policy={}): {} accounts, {} customers, {} vendors, {} items, {} journal entries ({} skipped)",
                duplicate_policy.trim(),
                imported_accounts,
                imported_customers,
                imported_vendors,
                imported_items,
                imported_journal_entries,
                skipped_duplicates
            ),
        )?;

        tx.commit()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(LedgerArchiveImportResult {
            imported_accounts,
            imported_customers,
            imported_vendors,
            imported_items,
            imported_journal_entries,
            skipped_duplicates,
            warnings,
        })
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{ChartTemplate, NewJournalEntryInput, NewJournalLineInput};

    fn seeded_storage() -> LedgerStorage {
        let mut s = LedgerStorage::open_in_memory().unwrap();
        s.init_company(InitCompanyInput {
            name: "Northwind Ledger Co".to_string(),
            legal_name: "Northwind Ledger Co LLC".to_string(),
            currency_code: "USD".to_string(),
            fiscal_year_start_month: 1,
            template: ChartTemplate::ServiceBusiness,
            seed_sample_data: true,
        })
        .unwrap();
        s
    }

    fn blank_storage() -> LedgerStorage {
        let mut s = LedgerStorage::open_in_memory().unwrap();
        s.init_company(InitCompanyInput {
            name: "Target Co".to_string(),
            legal_name: "Target Co LLC".to_string(),
            currency_code: "USD".to_string(),
            fiscal_year_start_month: 1,
            template: ChartTemplate::Blank,
            seed_sample_data: false,
        })
        .unwrap();
        s
    }

    #[test]
    fn test_json_archive_round_trip_and_skip_policy() {
        let src = seeded_storage();
        let json = src.export_company_to_ledger_json(None).unwrap();

        let preview = src.preview_ledger_archive(&json, None).unwrap();
        assert_eq!(preview.schema_version, 1);
        assert_eq!(preview.company_name, "Northwind Ledger Co");
        assert!(!preview.encrypted);
        assert!(preview.checksum_valid);
        assert!(preview.accounts_count > 0);
        assert!(preview.customers_count > 0);
        assert!(preview.vendors_count > 0);
        assert!(preview.items_count > 0);
        assert!(preview.journal_entries_count > 0);
        assert!(preview.invoices_count > 0);
        assert!(preview.bills_count > 0);
        assert!(preview.warnings.is_empty());

        let mut dst = blank_storage();
        let existing_accounts = dst.list_accounts_with_balances(true, None).unwrap().len();
        let res = dst.import_ledger_archive(&json, None, "SKIP").unwrap();
        assert_eq!(res.imported_accounts + existing_accounts, preview.accounts_count);
        assert_eq!(res.imported_customers, preview.customers_count);
        assert_eq!(res.imported_vendors, preview.vendors_count);
        assert_eq!(res.imported_items, preview.items_count);
        assert_eq!(res.imported_journal_entries, preview.journal_entries_count);
        assert_eq!(res.skipped_duplicates, existing_accounts);

        // Re-importing with SKIP skips all duplicate records
        let res_skip = dst.import_ledger_archive(&json, None, "SKIP").unwrap();
        assert_eq!(res_skip.imported_accounts, 0);
        assert_eq!(res_skip.imported_customers, 0);
        assert_eq!(res_skip.imported_vendors, 0);
        assert_eq!(res_skip.imported_items, 0);
        assert_eq!(res_skip.imported_journal_entries, 0);
        assert!(res_skip.skipped_duplicates > 0);

        // Re-importing with CREATE_NEW imports unique copies without constraint errors
        let res_dup = dst
            .import_ledger_archive(&json, None, "CREATE_NEW")
            .unwrap();
        assert_eq!(res_dup.imported_accounts, preview.accounts_count);
        assert_eq!(
            res_dup.imported_journal_entries,
            preview.journal_entries_count
        );
        assert_eq!(res_dup.skipped_duplicates, 0);
    }

    #[test]
    fn test_encrypted_archive_round_trip_and_raw_base64() {
        let src = seeded_storage();
        let enc = src
            .export_company_to_ledger_enc("S3cr3t!Pass#2026", None)
            .unwrap();
        assert!(enc.starts_with(ENC_PREFIX));

        let preview = src
            .preview_ledger_archive(&enc, Some("S3cr3t!Pass#2026"))
            .unwrap();
        assert!(preview.encrypted);
        assert!(preview.checksum_valid);
        assert_eq!(preview.company_name, "Northwind Ledger Co");
        assert!(preview.accounts_count > 0);
        assert!(preview.journal_entries_count > 0);

        // Raw base64 without LDGRENC1: prefix should also work
        let raw_b64 = enc.strip_prefix(ENC_PREFIX).unwrap();
        let preview_raw = src
            .preview_ledger_archive(raw_b64, Some("S3cr3t!Pass#2026"))
            .unwrap();
        assert!(preview_raw.encrypted);
        assert!(preview_raw.checksum_valid);
        assert_eq!(
            preview_raw.journal_entries_count,
            preview.journal_entries_count
        );

        let mut dst = blank_storage();
        let existing_accounts = dst.list_accounts_with_balances(true, None).unwrap().len();
        let imported = dst
            .import_ledger_archive(&enc, Some("S3cr3t!Pass#2026"), "SKIP")
            .unwrap();
        assert_eq!(
            imported.imported_accounts + existing_accounts,
            preview.accounts_count
        );
        assert_eq!(imported.skipped_duplicates, existing_accounts);
        assert_eq!(
            imported.imported_journal_entries,
            preview.journal_entries_count
        );
    }

    #[test]
    fn test_wrong_password_and_missing_password_rejected() {
        let src = seeded_storage();
        let enc = src
            .export_company_to_ledger_enc("correct-horse-battery", None)
            .unwrap();

        assert!(src.preview_ledger_archive(&enc, None).is_err());
        assert!(src
            .preview_ledger_archive(&enc, Some("wrong-password"))
            .is_err());

        let mut dst = blank_storage();
        assert!(dst
            .import_ledger_archive(&enc, Some("wrong-password"), "SKIP")
            .is_err());
    }

    #[test]
    fn test_checksum_tamper_and_ciphertext_tamper_rejected() {
        let src = seeded_storage();
        let json = src.export_company_to_ledger_json(None).unwrap();
        let tampered_json = json.replace("Northwind Ledger Co", "Evil Tampered Corp");
        assert_ne!(json, tampered_json);

        // Preview reports checksum_valid == false with warning
        let preview = src.preview_ledger_archive(&tampered_json, None).unwrap();
        assert!(!preview.checksum_valid);
        assert!(!preview.warnings.is_empty());

        // Import refuses tampered JSON
        let mut dst = blank_storage();
        let err = dst
            .import_ledger_archive(&tampered_json, None, "SKIP")
            .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("checksum"));

        // Ciphertext tamper fails HMAC authentication
        let enc = src.export_company_to_ledger_enc("vault-pw", None).unwrap();
        let raw_b64 = enc.strip_prefix(ENC_PREFIX).unwrap();
        let mut bytes = BASE64.decode(raw_b64).unwrap();
        let flip_idx = bytes.len() - ENC_TAG_LEN - 1;
        bytes[flip_idx] ^= 0xFF;
        let tampered_enc = format!("{}{}", ENC_PREFIX, BASE64.encode(&bytes));
        assert!(src
            .preview_ledger_archive(&tampered_enc, Some("vault-pw"))
            .is_err());
    }

    #[test]
    fn test_date_range_and_adjusting_only_filtering() {
        let mut src = seeded_storage();
        let code_map = src.get_account_code_to_id_map().unwrap();
        src.create_journal_entry(NewJournalEntryInput {
            entry_number: Some("ADJ-2026-01".to_string()),
            entry_date: "2026-10-31".to_string(),
            memo: "Year-end accrued expense adjustment".to_string(),
            post_immediately: true,
            source_type: Some("ADJUSTMENT".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: code_map["6800"].clone(),
                    description: "Accrued utilities".to_string(),
                    debit_cents: 25_000,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: code_map["2000"].clone(),
                    description: "Accrued liabilities".to_string(),
                    debit_cents: 0,
                    credit_cents: 25_000,
                },
            ],
        })
        .unwrap();

        let full_json = src.export_company_to_ledger_json(None).unwrap();
        let full_preview = src.preview_ledger_archive(&full_json, None).unwrap();

        // Filter to October 2026 only
        let oct_json = src
            .export_company_to_ledger_json(Some(LedgerExportFilter {
                date_from: Some("2026-10-01".to_string()),
                date_to: Some("2026-10-31".to_string()),
                adjusting_only: false,
                include_inactive: true,
            }))
            .unwrap();
        let oct_preview = src.preview_ledger_archive(&oct_json, None).unwrap();
        assert!(oct_preview.journal_entries_count > 0);
        assert!(oct_preview.journal_entries_count < full_preview.journal_entries_count);
        assert!(oct_preview.invoices_count <= full_preview.invoices_count);

        // Verify every exported JE falls within October 2026
        let oct_env: LedgerArchiveEnvelope = serde_json::from_str(&oct_json).unwrap();
        for je in &oct_env.payload.journal_entries {
            assert!(je.entry_date.as_str() >= "2026-10-01");
            assert!(je.entry_date.as_str() <= "2026-10-31");
        }

        // Filter adjusting_only
        let adj_json = src
            .export_company_to_ledger_json(Some(LedgerExportFilter {
                date_from: None,
                date_to: None,
                adjusting_only: true,
                include_inactive: true,
            }))
            .unwrap();
        let adj_preview = src.preview_ledger_archive(&adj_json, None).unwrap();
        assert!(adj_preview.journal_entries_count >= 1);
        assert!(adj_preview.journal_entries_count < full_preview.journal_entries_count);
        assert_eq!(adj_preview.invoices_count, 0);
        assert_eq!(adj_preview.bills_count, 0);

        let adj_env: LedgerArchiveEnvelope = serde_json::from_str(&adj_json).unwrap();
        assert!(adj_env
            .payload
            .journal_entries
            .iter()
            .any(|je| je.entry_number == "ADJ-2026-01"));
    }
}
