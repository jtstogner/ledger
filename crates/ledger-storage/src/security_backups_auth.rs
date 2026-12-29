use crate::bank_sync::mask_secret;
use crate::internal_archive::LedgerArchiveImportResult;
use crate::qbb_crypto::{aes256_ctr_xor, hmac_sha256, pbkdf2_hmac_sha256};
use crate::LedgerStorage;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use ledger_core::{LedgerError, LedgerResult};
use rusqlite::{params, Connection as SqliteConnection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{compiler_fence, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use uuid::Uuid;

// ============================================================================
// Constants & DDL
// ============================================================================

const SECURITY_CONFIG_ROW_ID: &str = "default";
const ACTIVE_SESSION_ROW_ID: &str = "active";
const VAULT_MAGIC: &[u8; 8] = b"LDGRSEC1";
const VAULT_IV_LEN: usize = 16;
const VAULT_TAG_LEN: usize = 32;
const VAULT_HEADER_LEN: usize = VAULT_MAGIC.len() + VAULT_IV_LEN;
const DEFAULT_VAULT_PBKDF2_ITERS: u32 = 120_000;
const DEFAULT_IDLE_TIMEOUT_MINUTES: i64 = 15;
const DEFAULT_RETENTION_COUNT: i64 = 7;
const OFFSITE_HTTP_TIMEOUT_SECS: u64 = 60;
const AUTH_PBKDF2_ITERS: u32 = 120_000;

const VAULT_ENC_KEY_DOMAIN: &[u8] = b"LDGRSEC1-ENC";
const VAULT_MAC_KEY_DOMAIN: &[u8] = b"LDGRSEC1-MAC";
const VAULT_VERIFY_DOMAIN: &[u8] = b"LDGRSEC1-VERIFY";

const SECURITY_BACKUPS_AUTH_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS security_vault_config (
    id TEXT PRIMARY KEY,
    passphrase_salt_b64 TEXT NOT NULL,
    passphrase_hash_b64 TEXT NOT NULL,
    pbkdf2_iters INTEGER NOT NULL DEFAULT 120000,
    idle_timeout_minutes INTEGER NOT NULL DEFAULT 15,
    encrypt_secrets_at_rest INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS encrypted_secret_vault (
    secret_key TEXT PRIMARY KEY,
    ciphertext_b64 TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS offsite_backup_targets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    target_type TEXT NOT NULL,
    endpoint_url TEXT NOT NULL DEFAULT '',
    bucket_or_path TEXT NOT NULL,
    region TEXT NOT NULL DEFAULT 'us-east-1',
    access_key TEXT NOT NULL DEFAULT '',
    secret_key TEXT NOT NULL DEFAULT '',
    backup_passphrase TEXT NOT NULL DEFAULT '',
    retention_count INTEGER NOT NULL DEFAULT 7,
    schedule_frequency TEXT NOT NULL DEFAULT 'DAILY',
    enabled INTEGER NOT NULL DEFAULT 1,
    last_backup_at TEXT,
    last_status TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS offsite_backup_runs (
    id TEXT PRIMARY KEY,
    target_id TEXT NOT NULL,
    target_name TEXT NOT NULL,
    file_name TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    status TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_offsite_backup_runs_created
    ON offsite_backup_runs(created_at DESC);

CREATE TABLE IF NOT EXISTS app_user_credentials (
    user_id TEXT PRIMARY KEY,
    password_salt_b64 TEXT NOT NULL,
    password_hash_b64 TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1,
    last_login_at TEXT
);

CREATE TABLE IF NOT EXISTS app_active_session (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    username TEXT NOT NULL,
    display_name TEXT NOT NULL,
    role TEXT NOT NULL,
    signed_in_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_log_actors (
    audit_id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    username TEXT NOT NULL,
    role TEXT NOT NULL
);
"#;

static VAULT_KEYS: OnceLock<Mutex<HashMap<String, [u8; 32]>>> = OnceLock::new();
static RNG_COUNTER: AtomicU64 = AtomicU64::new(1);

fn vault_keys() -> &'static Mutex<HashMap<String, [u8; 32]>> {
    VAULT_KEYS.get_or_init(|| Mutex::new(HashMap::new()))
}

// ============================================================================
// Public DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityVaultStatus {
    pub configured: bool,
    pub unlocked: bool,
    pub idle_timeout_minutes: i64,
    pub encrypt_secrets_at_rest: bool,
    pub encrypted_secret_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsiteBackupTargetSummary {
    pub id: String,
    pub name: String,
    pub target_type: String,
    pub endpoint_url: String,
    pub bucket_or_path: String,
    pub region: String,
    pub access_key: String,
    pub secret_key_masked: String,
    pub backup_passphrase_masked: String,
    pub has_secret_key: bool,
    pub has_backup_passphrase: bool,
    pub retention_count: i64,
    pub schedule_frequency: String,
    pub enabled: bool,
    pub last_backup_at: Option<String>,
    pub last_status: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertOffsiteBackupTargetInput {
    pub id: Option<String>,
    pub name: String,
    pub target_type: String,
    pub endpoint_url: Option<String>,
    pub bucket_or_path: String,
    pub region: Option<String>,
    pub access_key: Option<String>,
    pub secret_key: Option<String>,
    pub backup_passphrase: Option<String>,
    pub retention_count: Option<i64>,
    pub schedule_frequency: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsiteBackupRunRecord {
    pub id: String,
    pub target_id: String,
    pub target_name: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub status: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct PreparedOffsiteBackup {
    pub run_id: String,
    pub target_id: String,
    pub target_name: String,
    pub target_type: String,
    pub endpoint_url: String,
    pub bucket_or_path: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub retention_count: i64,
    pub file_name: String,
    pub payload: Vec<u8>,
    pub sha256: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsiteBackupUploadOutcome {
    pub run_id: String,
    pub target_id: String,
    pub target_name: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub status: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveUserSession {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub signed_in_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributedAuditLogEntry {
    pub id: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub created_at: String,
    pub actor_user_id: Option<String>,
    pub actor_username: Option<String>,
    pub actor_role: Option<String>,
}

// ============================================================================
// Internal Helper Functions
// ============================================================================

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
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

fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        // Volatile write prevents optimizer from eliding key erasure.
        unsafe {
            std::ptr::write_volatile(b, 0u8);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    let mut got_os = false;
    #[cfg(unix)]
    {
        use std::io::Read as _;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            if f.read_exact(&mut out).is_ok() {
                got_os = true;
            }
        }
    }

    let mut offset = 0usize;
    let mut block_idx = 0u64;
    while offset < N {
        let mut hasher = Sha256::new();
        hasher.update(Uuid::new_v4().as_bytes());
        hasher.update(RNG_COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        hasher.update(block_idx.to_le_bytes());
        hasher.update(Utc::now().timestamp_nanos_opt().unwrap_or(0).to_le_bytes());
        if got_os {
            hasher.update(&out[offset..(offset + 32).min(N)]);
        }
        let digest = hasher.finalize();
        let take = (N - offset).min(digest.len());
        if got_os {
            for i in 0..take {
                out[offset + i] ^= digest[i];
            }
        } else {
            out[offset..offset + take].copy_from_slice(&digest[..take]);
        }
        offset += take;
        block_idx += 1;
    }
    out
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    hex_lower(&digest)
}

fn derive_vault_subkeys(master_key: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let enc_key = hmac_sha256(master_key, VAULT_ENC_KEY_DOMAIN);
    let mac_key = hmac_sha256(master_key, VAULT_MAC_KEY_DOMAIN);
    (enc_key, mac_key)
}

fn derive_master_key_and_verifier(
    passphrase: &str,
    salt: &[u8],
    iters: u32,
) -> ([u8; 32], [u8; 32]) {
    let mut master_key = [0u8; 32];
    pbkdf2_hmac_sha256(passphrase.as_bytes(), salt, iters.max(1), &mut master_key);
    let verifier = hmac_sha256(&master_key, VAULT_VERIFY_DOMAIN);
    (master_key, verifier)
}

fn encrypt_vault_bytes(master_key: &[u8; 32], plaintext: &[u8]) -> Vec<u8> {
    let (mut enc_key, mut mac_key) = derive_vault_subkeys(master_key);
    let iv: [u8; VAULT_IV_LEN] = random_bytes();
    let ciphertext = aes256_ctr_xor(&enc_key, &iv, plaintext);

    let mut out = Vec::with_capacity(VAULT_HEADER_LEN + ciphertext.len() + VAULT_TAG_LEN);
    out.extend_from_slice(VAULT_MAGIC);
    out.extend_from_slice(&iv);
    out.extend_from_slice(&ciphertext);

    let tag = hmac_sha256(&mac_key, &out);
    out.extend_from_slice(&tag);

    zeroize_bytes(&mut enc_key);
    zeroize_bytes(&mut mac_key);
    out
}

fn decrypt_vault_bytes(master_key: &[u8; 32], container: &[u8]) -> LedgerResult<Vec<u8>> {
    if container.len() < VAULT_HEADER_LEN + VAULT_TAG_LEN
        || &container[0..VAULT_MAGIC.len()] != VAULT_MAGIC
    {
        return Err(LedgerError::Validation(
            "Invalid or corrupted LDGRSEC1 secret vault envelope".to_string(),
        ));
    }

    let mut iv = [0u8; VAULT_IV_LEN];
    iv.copy_from_slice(&container[VAULT_MAGIC.len()..VAULT_HEADER_LEN]);

    let tag_start = container.len() - VAULT_TAG_LEN;
    let body = &container[0..tag_start];
    let ciphertext = &container[VAULT_HEADER_LEN..tag_start];
    let expected_tag = &container[tag_start..];

    let (mut enc_key, mut mac_key) = derive_vault_subkeys(master_key);
    let actual_tag = hmac_sha256(&mac_key, body);
    if !ct_eq(&actual_tag, expected_tag) {
        zeroize_bytes(&mut enc_key);
        zeroize_bytes(&mut mac_key);
        return Err(LedgerError::Validation(
            "Secret vault authentication failed (HMAC mismatch or tampered ciphertext)".to_string(),
        ));
    }

    let plaintext = aes256_ctr_xor(&enc_key, &iv, ciphertext);
    zeroize_bytes(&mut enc_key);
    zeroize_bytes(&mut mac_key);
    Ok(plaintext)
}

fn is_blank_or_masked(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.is_empty()
        || trimmed == "(none)"
        || trimmed == "(configured)"
        || trimmed.starts_with("••••••")
}

fn resolve_secret_update(incoming: Option<&str>, existing: &str) -> String {
    match incoming {
        Some(raw) if !is_blank_or_masked(raw) => raw.trim().to_string(),
        _ => existing.to_string(),
    }
}

fn sanitize_secret_error(message: &str, secrets: &[&str]) -> String {
    let mut sanitized = message.to_string();
    for &secret in secrets {
        let trimmed = secret.trim();
        if trimmed.len() >= 3 {
            sanitized = sanitized.replace(trimmed, "[REDACTED]");
        }
    }
    sanitized
}

fn normalize_target_type(raw: &str) -> LedgerResult<&'static str> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "LOCAL_NAS" | "LOCAL" | "NAS" => Ok("LOCAL_NAS"),
        "WEBDAV" => Ok("WEBDAV"),
        "S3_COMPAT" | "S3" => Ok("S3_COMPAT"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported off-site backup target_type '{}' (expected LOCAL_NAS, WEBDAV, or S3_COMPAT)",
            other
        ))),
    }
}

fn normalize_schedule_frequency(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("DAILY").trim().to_ascii_uppercase().as_str() {
        "HOURLY" => "HOURLY",
        "WEEKLY" => "WEEKLY",
        "MANUAL" => "MANUAL",
        _ => "DAILY",
    }
}

fn uri_encode_sigv4(input: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        let is_unreserved = matches!(b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~');
        if is_unreserved || (b == b'/' && !encode_slash) {
            out.push(b as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn parse_endpoint_host(endpoint_url: &str) -> String {
    let trimmed = endpoint_url.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let authority = without_scheme.split('/').next().unwrap_or(without_scheme);
    authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .trim()
        .to_string()
}

fn build_s3_object_path(bucket: &str, object_key: &str) -> String {
    let b = bucket.trim().trim_matches('/');
    let k = object_key.trim().trim_matches('/');
    if b.is_empty() {
        format!("/{}", uri_encode_sigv4(k, false))
    } else if k.is_empty() {
        format!("/{}", uri_encode_sigv4(b, false))
    } else {
        format!(
            "/{}/{}",
            uri_encode_sigv4(b, false),
            uri_encode_sigv4(k, false)
        )
    }
}

fn build_http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(OFFSITE_HTTP_TIMEOUT_SECS)))
        .build()
        .new_agent()
}

fn prune_local_nas_backups(dir: &Path, retention_count: usize) -> LedgerResult<usize> {
    let keep = retention_count.max(1);
    let mut entries: Vec<(SystemTime, String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| {
        LedgerError::Storage(format!("Failed reading backup directory: {e}"))
    })? {
        let entry = entry.map_err(|e| {
            LedgerError::Storage(format!("Failed reading backup directory entry: {e}"))
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".ledger.enc") {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        entries.push((modified, name, path));
    }

    // Sort newest first; break ties on filename descending.
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let mut pruned = 0usize;
    for (_, _, path) in entries.into_iter().skip(keep) {
        if std::fs::remove_file(&path).is_ok() {
            pruned += 1;
        }
    }
    Ok(pruned)
}

#[derive(Debug, Clone)]
struct OffsiteBackupTargetRow {
    id: String,
    name: String,
    target_type: String,
    endpoint_url: String,
    bucket_or_path: String,
    region: String,
    access_key: String,
    secret_key: String,
    backup_passphrase: String,
    retention_count: i64,
    schedule_frequency: String,
    enabled: bool,
    last_backup_at: Option<String>,
    last_status: Option<String>,
    updated_at: String,
}

impl OffsiteBackupTargetRow {
    fn to_summary(&self) -> OffsiteBackupTargetSummary {
        OffsiteBackupTargetSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            target_type: self.target_type.clone(),
            endpoint_url: self.endpoint_url.clone(),
            bucket_or_path: self.bucket_or_path.clone(),
            region: self.region.clone(),
            access_key: self.access_key.clone(),
            secret_key_masked: mask_secret(&self.secret_key),
            backup_passphrase_masked: mask_secret(&self.backup_passphrase),
            has_secret_key: !self.secret_key.trim().is_empty(),
            has_backup_passphrase: !self.backup_passphrase.trim().is_empty(),
            retention_count: self.retention_count,
            schedule_frequency: self.schedule_frequency.clone(),
            enabled: self.enabled,
            last_backup_at: self.last_backup_at.clone(),
            last_status: self.last_status.clone(),
            updated_at: self.updated_at.clone(),
        }
    }
}

fn read_target_row(
    conn: &SqliteConnection,
    id: &str,
) -> LedgerResult<Option<OffsiteBackupTargetRow>> {
    conn.query_row(
        "SELECT id, name, target_type, endpoint_url, bucket_or_path, region,
                access_key, secret_key, backup_passphrase, retention_count,
                schedule_frequency, enabled, last_backup_at, last_status, updated_at
         FROM offsite_backup_targets
         WHERE id = ?1",
        params![id],
        |r| {
            Ok(OffsiteBackupTargetRow {
                id: r.get(0)?,
                name: r.get(1)?,
                target_type: r.get(2)?,
                endpoint_url: r.get(3)?,
                bucket_or_path: r.get(4)?,
                region: r.get(5)?,
                access_key: r.get(6)?,
                secret_key: r.get(7)?,
                backup_passphrase: r.get(8)?,
                retention_count: r.get(9)?,
                schedule_frequency: r.get(10)?,
                enabled: r.get::<_, i64>(11)? != 0,
                last_backup_at: r.get(12)?,
                last_status: r.get(13)?,
                updated_at: r.get(14)?,
            })
        },
    )
    .optional()
    .map_err(db_err)
}

// ============================================================================
// Pure Exported Helpers
// ============================================================================

/// Builds AWS Signature Version 4 headers for an S3-compatible HTTP `PUT` request
/// (AWS S3, Backblaze B2, Cloudflare R2, MinIO, Wasabi).
///
/// `amz_date` must be formatted as `YYYYMMDDTHHMMSSZ`.
pub fn build_aws_sigv4_put_headers(
    endpoint_url: &str,
    bucket: &str,
    object_key: &str,
    region: &str,
    access_key: &str,
    secret_key: &str,
    payload: &[u8],
    amz_date: &str,
) -> Vec<(String, String)> {
    let clean_region = if region.trim().is_empty() {
        "us-east-1"
    } else {
        region.trim()
    };
    let clean_amz_date = amz_date.trim();
    let date_stamp = if clean_amz_date.len() >= 8 {
        &clean_amz_date[..8]
    } else {
        clean_amz_date
    };

    let host = parse_endpoint_host(endpoint_url);
    let canonical_uri = build_s3_object_path(bucket, object_key);
    let payload_hash = sha256_hex(payload);

    let canonical_headers = format!(
        "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{clean_amz_date}\n"
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";

    let canonical_request = format!(
        "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let canonical_request_hash = sha256_hex(canonical_request.as_bytes());

    let credential_scope = format!("{date_stamp}/{clean_region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{clean_amz_date}\n{credential_scope}\n{canonical_request_hash}"
    );

    let k_secret = format!("AWS4{}", secret_key.trim());
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, clean_region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex_lower(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
        access_key.trim()
    );

    vec![
        ("Host".to_string(), host),
        ("x-amz-date".to_string(), clean_amz_date.to_string()),
        ("x-amz-content-sha256".to_string(), payload_hash),
        ("Authorization".to_string(), authorization),
        (
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        ),
    ]
}

/// Lock-free executor for a prepared encrypted off-site backup upload.
/// Performs filesystem or network I/O without holding any database locks.
pub fn execute_prepared_offsite_backup(
    prepared: PreparedOffsiteBackup,
) -> OffsiteBackupUploadOutcome {
    let size_bytes = prepared.payload.len() as i64;
    let base = |status: &str, message: String| OffsiteBackupUploadOutcome {
        run_id: prepared.run_id.clone(),
        target_id: prepared.target_id.clone(),
        target_name: prepared.target_name.clone(),
        file_name: prepared.file_name.clone(),
        size_bytes,
        sha256: prepared.sha256.clone(),
        status: status.to_string(),
        message,
        created_at: prepared.created_at.clone(),
    };

    match prepared.target_type.as_str() {
        "LOCAL_NAS" => {
            let dir = PathBuf::from(prepared.bucket_or_path.trim());
            if prepared.bucket_or_path.trim().is_empty() {
                return base("FAILED", "LOCAL_NAS backup path cannot be empty".to_string());
            }
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return base(
                    "FAILED",
                    format!("Failed to create backup directory '{}': {e}", dir.display()),
                );
            }
            let dest = dir.join(&prepared.file_name);
            if let Err(e) = std::fs::write(&dest, &prepared.payload) {
                return base(
                    "FAILED",
                    format!("Failed to write backup file '{}': {e}", dest.display()),
                );
            }
            match prune_local_nas_backups(&dir, prepared.retention_count.max(1) as usize) {
                Ok(pruned) => base(
                    "SUCCESS",
                    format!(
                        "Saved encrypted backup to {} ({} bytes; pruned {} old archive(s))",
                        dest.display(),
                        size_bytes,
                        pruned
                    ),
                ),
                Err(e) => base(
                    "SUCCESS",
                    format!(
                        "Saved encrypted backup to {} ({} bytes; retention prune warning: {e})",
                        dest.display(),
                        size_bytes
                    ),
                ),
            }
        }
        "WEBDAV" => {
            let endpoint = prepared.endpoint_url.trim().trim_end_matches('/');
            if endpoint.is_empty() {
                return base(
                    "FAILED",
                    "WEBDAV endpoint_url cannot be empty".to_string(),
                );
            }
            let subpath = prepared.bucket_or_path.trim().trim_matches('/');
            let url = if subpath.is_empty() {
                format!("{}/{}", endpoint, prepared.file_name)
            } else {
                format!("{}/{}/{}", endpoint, subpath, prepared.file_name)
            };

            let agent = build_http_agent();
            let mut req = agent
                .put(&url)
                .header("Content-Type", "application/octet-stream");
            if !prepared.access_key.trim().is_empty() || !prepared.secret_key.trim().is_empty() {
                let creds = format!(
                    "{}:{}",
                    prepared.access_key.trim(),
                    prepared.secret_key.trim()
                );
                req = req.header("Authorization", &format!("Basic {}", BASE64.encode(creds.as_bytes())));
            }

            match req.send(prepared.payload.as_slice()) {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if (200..300).contains(&status) {
                        base(
                            "SUCCESS",
                            format!(
                                "Uploaded encrypted backup via WebDAV (HTTP {status}, {size_bytes} bytes)"
                            ),
                        )
                    } else {
                        base(
                            "FAILED",
                            format!("WebDAV upload returned unexpected HTTP {status}"),
                        )
                    }
                }
                Err(e) => {
                    let msg = sanitize_secret_error(
                        &format!("WebDAV upload failed: {e}"),
                        &[&prepared.access_key, &prepared.secret_key],
                    );
                    base("FAILED", msg)
                }
            }
        }
        "S3_COMPAT" => {
            let endpoint = prepared.endpoint_url.trim().trim_end_matches('/');
            if endpoint.is_empty() {
                return base(
                    "FAILED",
                    "S3_COMPAT endpoint_url cannot be empty".to_string(),
                );
            }
            let bucket = prepared.bucket_or_path.trim().trim_matches('/');
            if bucket.is_empty() {
                return base(
                    "FAILED",
                    "S3_COMPAT bucket name cannot be empty".to_string(),
                );
            }
            if prepared.access_key.trim().is_empty() || prepared.secret_key.trim().is_empty() {
                return base(
                    "FAILED",
                    "S3_COMPAT access_key and secret_key are required".to_string(),
                );
            }

            let object_path = build_s3_object_path(bucket, &prepared.file_name);
            let url = format!("{endpoint}{object_path}");
            let amz_date = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
            let headers = build_aws_sigv4_put_headers(
                endpoint,
                bucket,
                &prepared.file_name,
                &prepared.region,
                &prepared.access_key,
                &prepared.secret_key,
                &prepared.payload,
                &amz_date,
            );

            let agent = build_http_agent();
            let mut req = agent.put(&url);
            for (k, v) in headers {
                // ureq computes Host directly from the URL; avoid duplicate Host header.
                if k.eq_ignore_ascii_case("host") {
                    continue;
                }
                req = req.header(&k, &v);
            }

            match req.send(prepared.payload.as_slice()) {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if (200..300).contains(&status) {
                        base(
                            "SUCCESS",
                            format!(
                                "Uploaded encrypted backup to S3-compatible bucket '{bucket}' (HTTP {status}, {size_bytes} bytes)"
                            ),
                        )
                    } else {
                        base(
                            "FAILED",
                            format!("S3 upload returned unexpected HTTP {status}"),
                        )
                    }
                }
                Err(e) => {
                    let msg = sanitize_secret_error(
                        &format!("S3 upload failed: {e}"),
                        &[&prepared.access_key, &prepared.secret_key],
                    );
                    base("FAILED", msg)
                }
            }
        }
        other => base(
            "FAILED",
            format!("Unsupported off-site backup target_type '{other}'"),
        ),
    }
}

/// Stamps the currently signed-in RBAC user onto an audit log entry.
/// Quiet no-op if `app_active_session` does not exist yet or no user is signed in.
pub(crate) fn stamp_audit_actor(conn: &SqliteConnection, audit_id: &str) {
    if audit_id.trim().is_empty() {
        return;
    }
    let session: Option<(String, String, String)> = match conn
        .query_row(
            "SELECT user_id, username, role FROM app_active_session WHERE id = ?1 LIMIT 1",
            params![ACTIVE_SESSION_ROW_ID],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
    {
        Ok(val) => val,
        Err(_) => return,
    };

    let Some((user_id, username, role)) = session else {
        return;
    };

    let _ = conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS audit_log_actors (
            audit_id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            username TEXT NOT NULL,
            role TEXT NOT NULL
        );",
    );
    let _ = conn.execute(
        "INSERT OR IGNORE INTO audit_log_actors (audit_id, user_id, username, role)
         VALUES (?1, ?2, ?3, ?4)",
        params![audit_id, user_id, username, role],
    );
}

// ============================================================================
// LedgerStorage Implementation
// ============================================================================

impl LedgerStorage {
    fn ensure_security_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(SECURITY_BACKUPS_AUTH_DDL)
            .map_err(db_err)
    }

    fn record_security_audit(
        &self,
        event_type: &str,
        entity_type: &str,
        entity_id: &str,
        summary: &str,
    ) -> LedgerResult<String> {
        let audit_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO audit_log (id, event_type, entity_type, entity_id, summary, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![audit_id, event_type, entity_type, entity_id, summary, now],
            )
            .map_err(db_err)?;
        stamp_audit_actor(&self.sqlite, &audit_id);
        Ok(audit_id)
    }

    fn vault_db_key(&self) -> String {
        if let Ok(Some(company_id)) = self
            .sqlite
            .query_row("SELECT id FROM company_metadata LIMIT 1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()
        {
            if !company_id.trim().is_empty() {
                return format!("company:{company_id}");
            }
        }
        if let Some(path) = self.sqlite_path() {
            return format!("path:{}", path.to_string_lossy());
        }
        if let Ok(Some(salt)) = self
            .sqlite
            .query_row(
                "SELECT passphrase_salt_b64 FROM security_vault_config WHERE id = ?1 LIMIT 1",
                params![SECURITY_CONFIG_ROW_ID],
                |r| r.get::<_, String>(0),
            )
            .optional()
        {
            if !salt.trim().is_empty() {
                return format!("salt:{salt}");
            }
        }
        "mem:default".to_string()
    }

    fn get_unlocked_vault_key(&self) -> Option<[u8; 32]> {
        let key = self.vault_db_key();
        let map = vault_keys().lock().ok()?;
        map.get(&key).copied()
    }

    fn set_unlocked_vault_key(&self, master_key: [u8; 32]) {
        let key = self.vault_db_key();
        if let Ok(mut map) = vault_keys().lock() {
            if let Some(mut old) = map.insert(key, master_key) {
                zeroize_bytes(&mut old);
            }
        }
    }

    fn remove_and_zero_vault_key(&self) {
        let key = self.vault_db_key();
        if let Ok(mut map) = vault_keys().lock() {
            if let Some(mut old) = map.remove(&key) {
                zeroize_bytes(&mut old);
            }
        }
    }

    // ------------------------------------------------------------------------
    // 1. App Passphrase Lock & At-Rest Secret Vault Encryption
    // ------------------------------------------------------------------------

    pub fn get_security_vault_status(&self) -> LedgerResult<SecurityVaultStatus> {
        self.ensure_security_tables()?;
        let cfg: Option<(i64, i64)> = self
            .sqlite
            .query_row(
                "SELECT idle_timeout_minutes, encrypt_secrets_at_rest
                 FROM security_vault_config
                 WHERE id = ?1",
                params![SECURITY_CONFIG_ROW_ID],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;

        let encrypted_secret_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM encrypted_secret_vault", [], |r| {
                r.get(0)
            })
            .map_err(db_err)?;

        let (configured, idle_timeout_minutes, encrypt_secrets_at_rest) = match cfg {
            Some((timeout, enc)) => (true, timeout, enc != 0),
            None => (false, DEFAULT_IDLE_TIMEOUT_MINUTES, true),
        };
        let unlocked = configured && self.get_unlocked_vault_key().is_some();

        Ok(SecurityVaultStatus {
            configured,
            unlocked,
            idle_timeout_minutes,
            encrypt_secrets_at_rest,
            encrypted_secret_count: encrypted_secret_count.max(0) as usize,
        })
    }

    pub fn configure_master_passphrase(
        &mut self,
        passphrase: &str,
        idle_timeout_minutes: i64,
        encrypt_secrets_at_rest: bool,
    ) -> LedgerResult<SecurityVaultStatus> {
        self.ensure_security_tables()?;
        if passphrase.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Master passphrase cannot be empty".to_string(),
            ));
        }

        let existing_secrets: Vec<(String, String)> = {
            let mut stmt = self
                .sqlite
                .prepare("SELECT secret_key, ciphertext_b64 FROM encrypted_secret_vault")
                .map_err(db_err)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(db_err)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
            out
        };

        let mut old_key_opt = self.get_unlocked_vault_key();
        if !existing_secrets.is_empty() && old_key_opt.is_none() {
            return Err(LedgerError::Validation(
                "Unlock the security vault before changing the master passphrase so existing secrets can be re-encrypted".to_string(),
            ));
        }

        // Remove any previous key under an older salt-based identity if uninitialized in-memory DB.
        self.remove_and_zero_vault_key();

        let timeout = idle_timeout_minutes.clamp(1, 1440);
        let salt: [u8; 16] = random_bytes();
        let (master_key, verifier) =
            derive_master_key_and_verifier(passphrase, &salt, DEFAULT_VAULT_PBKDF2_ITERS);
        let salt_b64 = BASE64.encode(salt);
        let hash_b64 = BASE64.encode(verifier);
        let now = Utc::now().to_rfc3339();

        let tx = self.sqlite.transaction().map_err(db_err)?;
        tx.execute(
            "INSERT INTO security_vault_config (
                id, passphrase_salt_b64, passphrase_hash_b64, pbkdf2_iters,
                idle_timeout_minutes, encrypt_secrets_at_rest, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(id) DO UPDATE SET
                passphrase_salt_b64 = excluded.passphrase_salt_b64,
                passphrase_hash_b64 = excluded.passphrase_hash_b64,
                pbkdf2_iters = excluded.pbkdf2_iters,
                idle_timeout_minutes = excluded.idle_timeout_minutes,
                encrypt_secrets_at_rest = excluded.encrypt_secrets_at_rest,
                updated_at = excluded.updated_at",
            params![
                SECURITY_CONFIG_ROW_ID,
                salt_b64,
                hash_b64,
                DEFAULT_VAULT_PBKDF2_ITERS as i64,
                timeout,
                if encrypt_secrets_at_rest { 1 } else { 0 },
                now,
            ],
        )
        .map_err(db_err)?;

        if let Some(ref old_key) = old_key_opt {
            for (secret_key, ct_b64) in &existing_secrets {
                let raw = BASE64
                    .decode(ct_b64.as_bytes())
                    .map_err(|e| LedgerError::Storage(format!("Invalid vault base64: {e}")))?;
                let mut plaintext = decrypt_vault_bytes(old_key, &raw)?;
                let reencrypted = encrypt_vault_bytes(&master_key, &plaintext);
                zeroize_bytes(&mut plaintext);
                tx.execute(
                    "UPDATE encrypted_secret_vault SET ciphertext_b64 = ?1, updated_at = ?2 WHERE secret_key = ?3",
                    params![BASE64.encode(&reencrypted), now, secret_key],
                )
                .map_err(db_err)?;
            }
        }
        tx.commit().map_err(db_err)?;

        if let Some(ref mut old_key) = old_key_opt {
            zeroize_bytes(old_key);
        }

        self.set_unlocked_vault_key(master_key);
        let _ = self.record_security_audit(
            "VAULT_CONFIGURED",
            "SECURITY_VAULT",
            SECURITY_CONFIG_ROW_ID,
            &format!(
                "Configured master passphrase vault (idle timeout: {}m, encrypt at rest: {})",
                timeout, encrypt_secrets_at_rest
            ),
        );
        self.get_security_vault_status()
    }

    pub fn unlock_security_vault(&self, passphrase: &str) -> LedgerResult<bool> {
        self.ensure_security_tables()?;
        let row: Option<(String, String, i64)> = self
            .sqlite
            .query_row(
                "SELECT passphrase_salt_b64, passphrase_hash_b64, pbkdf2_iters
                 FROM security_vault_config
                 WHERE id = ?1",
                params![SECURITY_CONFIG_ROW_ID],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;

        let Some((salt_b64, hash_b64, iters_i64)) = row else {
            return Err(LedgerError::Validation(
                "Security vault passphrase is not configured".to_string(),
            ));
        };

        let salt = BASE64
            .decode(salt_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid vault salt base64: {e}")))?;
        let expected_hash = BASE64
            .decode(hash_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid vault hash base64: {e}")))?;

        let iters = (iters_i64.max(1) as u32).max(1);
        let (mut master_key, verifier) = derive_master_key_and_verifier(passphrase, &salt, iters);
        if ct_eq(&verifier, &expected_hash) {
            self.set_unlocked_vault_key(master_key);
            Ok(true)
        } else {
            zeroize_bytes(&mut master_key);
            Ok(false)
        }
    }

    pub fn lock_security_vault(&self) -> LedgerResult<SecurityVaultStatus> {
        self.ensure_security_tables()?;
        self.remove_and_zero_vault_key();
        self.get_security_vault_status()
    }

    pub fn disable_master_passphrase(
        &mut self,
        current_passphrase: &str,
    ) -> LedgerResult<SecurityVaultStatus> {
        self.ensure_security_tables()?;
        let row: Option<(String, String, i64)> = self
            .sqlite
            .query_row(
                "SELECT passphrase_salt_b64, passphrase_hash_b64, pbkdf2_iters
                 FROM security_vault_config
                 WHERE id = ?1",
                params![SECURITY_CONFIG_ROW_ID],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;

        let Some((salt_b64, hash_b64, iters_i64)) = row else {
            self.remove_and_zero_vault_key();
            return self.get_security_vault_status();
        };

        let salt = BASE64
            .decode(salt_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid vault salt base64: {e}")))?;
        let expected_hash = BASE64
            .decode(hash_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid vault hash base64: {e}")))?;
        let (mut master_key, verifier) =
            derive_master_key_and_verifier(current_passphrase, &salt, iters_i64.max(1) as u32);
        let ok = ct_eq(&verifier, &expected_hash);
        zeroize_bytes(&mut master_key);

        if !ok {
            return Err(LedgerError::Validation(
                "Current passphrase is incorrect".to_string(),
            ));
        }

        self.remove_and_zero_vault_key();

        let tx = self.sqlite.transaction().map_err(db_err)?;
        tx.execute(
            "DELETE FROM encrypted_secret_vault",
            [],
        )
        .map_err(db_err)?;
        tx.execute(
            "DELETE FROM security_vault_config WHERE id = ?1",
            params![SECURITY_CONFIG_ROW_ID],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;

        let _ = self.record_security_audit(
            "VAULT_DISABLED",
            "SECURITY_VAULT",
            SECURITY_CONFIG_ROW_ID,
            "Disabled master passphrase lock and cleared encrypted secret vault",
        );
        self.get_security_vault_status()
    }

    pub fn store_vault_secret(&mut self, secret_key: &str, plaintext: &str) -> LedgerResult<()> {
        self.ensure_security_tables()?;
        let key = secret_key.trim();
        if key.is_empty() {
            return Err(LedgerError::Validation(
                "Secret key cannot be empty".to_string(),
            ));
        }

        let mut master_key = self.get_unlocked_vault_key().ok_or_else(|| {
            LedgerError::Validation(
                "Security vault is locked or not configured; unlock it before storing secrets"
                    .to_string(),
            )
        })?;
        let encrypted = encrypt_vault_bytes(&master_key, plaintext.as_bytes());
        zeroize_bytes(&mut master_key);

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO encrypted_secret_vault (secret_key, ciphertext_b64, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(secret_key) DO UPDATE SET
                     ciphertext_b64 = excluded.ciphertext_b64,
                     updated_at = excluded.updated_at",
                params![key, BASE64.encode(&encrypted), now],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn read_vault_secret(&self, secret_key: &str) -> LedgerResult<Option<String>> {
        self.ensure_security_tables()?;
        let key = secret_key.trim();
        if key.is_empty() {
            return Err(LedgerError::Validation(
                "Secret key cannot be empty".to_string(),
            ));
        }

        let ct_b64: Option<String> = self
            .sqlite
            .query_row(
                "SELECT ciphertext_b64 FROM encrypted_secret_vault WHERE secret_key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;

        let Some(ct_b64) = ct_b64 else {
            return Ok(None);
        };

        let mut master_key = self.get_unlocked_vault_key().ok_or_else(|| {
            LedgerError::Validation(
                "Security vault is locked; unlock it to read encrypted secrets".to_string(),
            )
        })?;

        let raw = BASE64
            .decode(ct_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid vault ciphertext base64: {e}")))?;
        let plaintext = decrypt_vault_bytes(&master_key, &raw);
        zeroize_bytes(&mut master_key);

        let text = String::from_utf8(plaintext?).map_err(|e| {
            LedgerError::Validation(format!("Decrypted secret is not valid UTF-8: {e}"))
        })?;
        Ok(Some(text))
    }

    // ------------------------------------------------------------------------
    // 2. Automated Off-Site Encrypted Backups
    // ------------------------------------------------------------------------

    pub fn list_offsite_backup_targets(&self) -> LedgerResult<Vec<OffsiteBackupTargetSummary>> {
        self.ensure_security_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, target_type, endpoint_url, bucket_or_path, region,
                        access_key, secret_key, backup_passphrase, retention_count,
                        schedule_frequency, enabled, last_backup_at, last_status, updated_at
                 FROM offsite_backup_targets
                 ORDER BY name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(OffsiteBackupTargetRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    target_type: r.get(2)?,
                    endpoint_url: r.get(3)?,
                    bucket_or_path: r.get(4)?,
                    region: r.get(5)?,
                    access_key: r.get(6)?,
                    secret_key: r.get(7)?,
                    backup_passphrase: r.get(8)?,
                    retention_count: r.get(9)?,
                    schedule_frequency: r.get(10)?,
                    enabled: r.get::<_, i64>(11)? != 0,
                    last_backup_at: r.get(12)?,
                    last_status: r.get(13)?,
                    updated_at: r.get(14)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?.to_summary());
        }
        Ok(out)
    }

    pub fn upsert_offsite_backup_target(
        &mut self,
        input: UpsertOffsiteBackupTargetInput,
    ) -> LedgerResult<OffsiteBackupTargetSummary> {
        self.ensure_security_tables()?;
        let name = input.name.trim();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Off-site backup target name is required".to_string(),
            ));
        }
        let target_type = normalize_target_type(&input.target_type)?;
        let bucket_or_path = input.bucket_or_path.trim();
        if bucket_or_path.is_empty() {
            return Err(LedgerError::Validation(
                "bucket_or_path is required".to_string(),
            ));
        }

        let endpoint_url = input.endpoint_url.unwrap_or_default().trim().to_string();
        if (target_type == "WEBDAV" || target_type == "S3_COMPAT") && endpoint_url.is_empty() {
            return Err(LedgerError::Validation(format!(
                "endpoint_url is required for {target_type} targets"
            )));
        }

        let region = match input.region {
            Some(r) if !r.trim().is_empty() => r.trim().to_string(),
            _ => "us-east-1".to_string(),
        };
        let access_key = input.access_key.unwrap_or_default().trim().to_string();
        let retention_count = input.retention_count.unwrap_or(DEFAULT_RETENTION_COUNT).max(1);
        let schedule_frequency =
            normalize_schedule_frequency(input.schedule_frequency.as_deref()).to_string();
        let enabled = input.enabled.unwrap_or(true);

        let target_id = match input.id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => Uuid::new_v4().to_string(),
        };

        let existing = read_target_row(&self.sqlite, &target_id)?;
        let (secret_key, backup_passphrase) = match &existing {
            Some(prev) => (
                resolve_secret_update(input.secret_key.as_deref(), &prev.secret_key),
                resolve_secret_update(input.backup_passphrase.as_deref(), &prev.backup_passphrase),
            ),
            None => (
                resolve_secret_update(input.secret_key.as_deref(), ""),
                resolve_secret_update(input.backup_passphrase.as_deref(), ""),
            ),
        };

        let now = Utc::now().to_rfc3339();
        let last_backup_at = existing.as_ref().and_then(|e| e.last_backup_at.clone());
        let last_status = existing.as_ref().and_then(|e| e.last_status.clone());

        self.sqlite
            .execute(
                "INSERT INTO offsite_backup_targets (
                    id, name, target_type, endpoint_url, bucket_or_path, region,
                    access_key, secret_key, backup_passphrase, retention_count,
                    schedule_frequency, enabled, last_backup_at, last_status, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    target_type = excluded.target_type,
                    endpoint_url = excluded.endpoint_url,
                    bucket_or_path = excluded.bucket_or_path,
                    region = excluded.region,
                    access_key = excluded.access_key,
                    secret_key = excluded.secret_key,
                    backup_passphrase = excluded.backup_passphrase,
                    retention_count = excluded.retention_count,
                    schedule_frequency = excluded.schedule_frequency,
                    enabled = excluded.enabled,
                    updated_at = excluded.updated_at",
                params![
                    target_id,
                    name,
                    target_type,
                    endpoint_url,
                    bucket_or_path,
                    region,
                    access_key,
                    secret_key,
                    backup_passphrase,
                    retention_count,
                    schedule_frequency,
                    if enabled { 1 } else { 0 },
                    last_backup_at,
                    last_status,
                    now,
                ],
            )
            .map_err(db_err)?;

        let _ = self.record_security_audit(
            "OFFSITE_BACKUP_TARGET_SAVED",
            "BACKUP_TARGET",
            &target_id,
            &format!("Saved off-site backup target '{}' ({})", name, target_type),
        );

        let saved = read_target_row(&self.sqlite, &target_id)?
            .ok_or_else(|| LedgerError::NotFound("Saved backup target not found".to_string()))?;
        Ok(saved.to_summary())
    }

    pub fn delete_offsite_backup_target(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_security_tables()?;
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM offsite_backup_targets WHERE id = ?1",
                params![id.trim()],
            )
            .map_err(db_err)?;
        if affected > 0 {
            let _ = self.record_security_audit(
                "OFFSITE_BACKUP_TARGET_DELETED",
                "BACKUP_TARGET",
                id.trim(),
                &format!("Deleted off-site backup target {}", id.trim()),
            );
        }
        Ok(())
    }

    pub fn list_offsite_backup_runs(
        &self,
        limit: usize,
    ) -> LedgerResult<Vec<OffsiteBackupRunRecord>> {
        self.ensure_security_tables()?;
        let cap = limit.clamp(1, 500) as i64;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, target_id, target_name, file_name, size_bytes, sha256,
                        status, message, created_at
                 FROM offsite_backup_runs
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![cap], |r| {
                Ok(OffsiteBackupRunRecord {
                    id: r.get(0)?,
                    target_id: r.get(1)?,
                    target_name: r.get(2)?,
                    file_name: r.get(3)?,
                    size_bytes: r.get(4)?,
                    sha256: r.get(5)?,
                    status: r.get(6)?,
                    message: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn prepare_offsite_encrypted_backup(
        &self,
        target_id: &str,
    ) -> LedgerResult<PreparedOffsiteBackup> {
        self.ensure_security_tables()?;
        let target = read_target_row(&self.sqlite, target_id.trim())?.ok_or_else(|| {
            LedgerError::NotFound(format!("Off-site backup target '{target_id}' not found"))
        })?;
        if target.backup_passphrase.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Backup target passphrase is required before running an encrypted backup"
                    .to_string(),
            ));
        }

        let enc_archive = self.export_company_to_ledger_enc(&target.backup_passphrase, None)?;
        let payload = enc_archive.into_bytes();
        let sha256 = sha256_hex(&payload);
        let run_id = Uuid::new_v4().to_string();
        let now_dt = Utc::now();
        let short_id = &run_id[..8];
        let file_name = format!(
            "ledger-backup-{}-{}.ledger.enc",
            now_dt.format("%Y%m%dT%H%M%SZ"),
            short_id
        );

        Ok(PreparedOffsiteBackup {
            run_id,
            target_id: target.id,
            target_name: target.name,
            target_type: target.target_type,
            endpoint_url: target.endpoint_url,
            bucket_or_path: target.bucket_or_path,
            region: target.region,
            access_key: target.access_key,
            secret_key: target.secret_key,
            retention_count: target.retention_count.max(1),
            file_name,
            payload,
            sha256,
            created_at: now_dt.to_rfc3339(),
        })
    }

    pub fn finalize_offsite_encrypted_backup(
        &mut self,
        outcome: OffsiteBackupUploadOutcome,
    ) -> LedgerResult<OffsiteBackupRunRecord> {
        self.ensure_security_tables()?;
        self.sqlite
            .execute(
                "INSERT INTO offsite_backup_runs (
                    id, target_id, target_name, file_name, size_bytes, sha256,
                    status, message, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    outcome.run_id,
                    outcome.target_id,
                    outcome.target_name,
                    outcome.file_name,
                    outcome.size_bytes,
                    outcome.sha256,
                    outcome.status,
                    outcome.message,
                    outcome.created_at,
                ],
            )
            .map_err(db_err)?;

        self.sqlite
            .execute(
                "UPDATE offsite_backup_targets
                 SET last_backup_at = ?1, last_status = ?2, updated_at = ?1
                 WHERE id = ?3",
                params![outcome.created_at, outcome.status, outcome.target_id],
            )
            .map_err(db_err)?;

        let _ = self.record_security_audit(
            "OFFSITE_BACKUP_RUN",
            "BACKUP_TARGET",
            &outcome.target_id,
            &format!(
                "Off-site backup '{}' to '{}': {} ({})",
                outcome.file_name, outcome.target_name, outcome.status, outcome.message
            ),
        );

        Ok(OffsiteBackupRunRecord {
            id: outcome.run_id,
            target_id: outcome.target_id,
            target_name: outcome.target_name,
            file_name: outcome.file_name,
            size_bytes: outcome.size_bytes,
            sha256: outcome.sha256,
            status: outcome.status,
            message: outcome.message,
            created_at: outcome.created_at,
        })
    }

    pub fn run_offsite_encrypted_backup(
        &mut self,
        target_id: &str,
    ) -> LedgerResult<OffsiteBackupRunRecord> {
        let prepared = self.prepare_offsite_encrypted_backup(target_id)?;
        let outcome = execute_prepared_offsite_backup(prepared);
        self.finalize_offsite_encrypted_backup(outcome)
    }

    pub fn restore_from_offsite_backup_file(
        &mut self,
        file_path: &str,
        passphrase: &str,
    ) -> LedgerResult<LedgerArchiveImportResult> {
        let path = file_path.trim();
        if path.is_empty() {
            return Err(LedgerError::Validation(
                "Backup file path cannot be empty".to_string(),
            ));
        }
        let content = std::fs::read_to_string(path).map_err(|e| {
            LedgerError::Storage(format!("Failed to read backup file '{path}': {e}"))
        })?;
        let result = self.import_ledger_archive(&content, Some(passphrase), "SKIP")?;
        let _ = self.record_security_audit(
            "OFFSITE_BACKUP_RESTORED",
            "BACKUP_FILE",
            path,
            &format!(
                "Restored archive from '{}' ({} accounts, {} JEs, {} skipped)",
                path,
                result.imported_accounts,
                result.imported_journal_entries,
                result.skipped_duplicates
            ),
        );
        Ok(result)
    }

    // ------------------------------------------------------------------------
    // 3. RBAC Sign-In & Per-User Audit Attribution
    // ------------------------------------------------------------------------

    pub fn set_app_user_password(&mut self, user_id: &str, password: &str) -> LedgerResult<()> {
        self.ensure_security_tables()?;
        let uid = user_id.trim();
        if uid.is_empty() {
            return Err(LedgerError::Validation("user_id is required".to_string()));
        }
        if password.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Password cannot be empty".to_string(),
            ));
        }

        let exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT username FROM app_users WHERE id = ?1",
                params![uid],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;

        let Some(username) = exists else {
            return Err(LedgerError::NotFound(format!("App user '{uid}' not found")));
        };

        let salt: [u8; 16] = random_bytes();
        let mut hash = [0u8; 32];
        pbkdf2_hmac_sha256(password.as_bytes(), &salt, AUTH_PBKDF2_ITERS, &mut hash);
        let salt_b64 = BASE64.encode(salt);
        let hash_b64 = BASE64.encode(hash);
        zeroize_bytes(&mut hash);

        self.sqlite
            .execute(
                "INSERT INTO app_user_credentials (
                    user_id, password_salt_b64, password_hash_b64, active, last_login_at
                ) VALUES (?1, ?2, ?3, 1, NULL)
                ON CONFLICT(user_id) DO UPDATE SET
                    password_salt_b64 = excluded.password_salt_b64,
                    password_hash_b64 = excluded.password_hash_b64,
                    active = 1",
                params![uid, salt_b64, hash_b64],
            )
            .map_err(db_err)?;

        let _ = self.record_security_audit(
            "USER_PASSWORD_SET",
            "APP_USER",
            uid,
            &format!("Set login password for user '{}'", username),
        );
        Ok(())
    }

    pub fn sign_in_app_user(
        &mut self,
        username: &str,
        password: &str,
    ) -> LedgerResult<ActiveUserSession> {
        self.ensure_security_tables()?;
        let uname = username.trim();
        if uname.is_empty() || password.is_empty() {
            return Err(LedgerError::Validation(
                "Username and password are required".to_string(),
            ));
        }

        let user_row: Option<(String, String, String, i64)> = self
            .sqlite
            .query_row(
                "SELECT id, username, role, is_active
                 FROM app_users
                 WHERE LOWER(username) = LOWER(?1)
                 LIMIT 1",
                params![uname],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;

        let Some((user_id, canonical_username, role, user_active)) = user_row else {
            return Err(LedgerError::Validation(
                "Invalid username or password".to_string(),
            ));
        };
        if user_active == 0 {
            return Err(LedgerError::Validation(
                "User account is deactivated".to_string(),
            ));
        }

        let cred_row: Option<(String, String, i64)> = self
            .sqlite
            .query_row(
                "SELECT password_salt_b64, password_hash_b64, active
                 FROM app_user_credentials
                 WHERE user_id = ?1",
                params![user_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;

        let Some((salt_b64, hash_b64, cred_active)) = cred_row else {
            return Err(LedgerError::Validation(
                "Invalid username or password".to_string(),
            ));
        };
        if cred_active == 0 {
            return Err(LedgerError::Validation(
                "User credentials are disabled".to_string(),
            ));
        }

        let salt = BASE64
            .decode(salt_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid credential salt base64: {e}")))?;
        let expected_hash = BASE64
            .decode(hash_b64.as_bytes())
            .map_err(|e| LedgerError::Storage(format!("Invalid credential hash base64: {e}")))?;

        let mut actual_hash = [0u8; 32];
        pbkdf2_hmac_sha256(
            password.as_bytes(),
            &salt,
            AUTH_PBKDF2_ITERS,
            &mut actual_hash,
        );
        let ok = ct_eq(&actual_hash, &expected_hash);
        zeroize_bytes(&mut actual_hash);
        if !ok {
            return Err(LedgerError::Validation(
                "Invalid username or password".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339();
        let display_name = canonical_username.clone();
        self.sqlite
            .execute(
                "UPDATE app_user_credentials SET last_login_at = ?1 WHERE user_id = ?2",
                params![now, user_id],
            )
            .map_err(db_err)?;

        self.sqlite
            .execute(
                "INSERT INTO app_active_session (
                    id, user_id, username, display_name, role, signed_in_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(id) DO UPDATE SET
                    user_id = excluded.user_id,
                    username = excluded.username,
                    display_name = excluded.display_name,
                    role = excluded.role,
                    signed_in_at = excluded.signed_in_at",
                params![
                    ACTIVE_SESSION_ROW_ID,
                    user_id,
                    canonical_username,
                    display_name,
                    role,
                    now,
                ],
            )
            .map_err(db_err)?;

        let _ = self.record_security_audit(
            "USER_SIGN_IN",
            "APP_USER",
            &user_id,
            &format!("User '{}' ({}) signed in", canonical_username, role),
        );

        Ok(ActiveUserSession {
            user_id,
            username: canonical_username,
            display_name,
            role,
            signed_in_at: now,
        })
    }

    pub fn sign_out_app_user(&mut self) -> LedgerResult<()> {
        self.ensure_security_tables()?;
        if let Some(active) = self.get_active_app_user()? {
            let _ = self.record_security_audit(
                "USER_SIGN_OUT",
                "APP_USER",
                &active.user_id,
                &format!("User '{}' ({}) signed out", active.username, active.role),
            );
        }
        self.sqlite
            .execute(
                "DELETE FROM app_active_session WHERE id = ?1",
                params![ACTIVE_SESSION_ROW_ID],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn get_active_app_user(&self) -> LedgerResult<Option<ActiveUserSession>> {
        self.ensure_security_tables()?;
        self.sqlite
            .query_row(
                "SELECT user_id, username, display_name, role, signed_in_at
                 FROM app_active_session
                 WHERE id = ?1",
                params![ACTIVE_SESSION_ROW_ID],
                |r| {
                    Ok(ActiveUserSession {
                        user_id: r.get(0)?,
                        username: r.get(1)?,
                        display_name: r.get(2)?,
                        role: r.get(3)?,
                        signed_in_at: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)
    }

    pub fn check_active_user_permission(&self, module: &str, action: &str) -> LedgerResult<bool> {
        let Some(active) = self.get_active_app_user()? else {
            return Ok(false);
        };
        self.check_role_permission(&active.role, module, action)
    }

    pub fn list_audit_log_with_actors(
        &self,
        limit: usize,
    ) -> LedgerResult<Vec<AttributedAuditLogEntry>> {
        self.ensure_security_tables()?;
        let cap = limit.clamp(1, 1000) as i64;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT a.id, a.event_type, a.entity_type, a.entity_id, a.summary, a.created_at,
                        aa.user_id, aa.username, aa.role
                 FROM audit_log a
                 LEFT JOIN audit_log_actors aa ON aa.audit_id = a.id
                 ORDER BY a.created_at DESC, a.rowid DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![cap], |r| {
                Ok(AttributedAuditLogEntry {
                    id: r.get(0)?,
                    event_type: r.get(1)?,
                    entity_type: r.get(2)?,
                    entity_id: r.get(3)?,
                    summary: r.get(4)?,
                    created_at: r.get(5)?,
                    actor_user_id: r.get(6)?,
                    actor_username: r.get(7)?,
                    actor_role: r.get(8)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    fn setup_storage(name: &str) -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: name.to_string(),
                legal_name: format!("{name} LLC"),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_vault_encrypt_decrypt_lock_and_tamper_reject() {
        let mut storage = setup_storage("Vault Test Co");

        let initial = storage.get_security_vault_status().unwrap();
        assert!(!initial.configured);
        assert!(!initial.unlocked);
        assert_eq!(initial.encrypted_secret_count, 0);

        // Cannot store before configuring.
        assert!(storage.store_vault_secret("plaid_secret", "abc").is_err());

        let status = storage
            .configure_master_passphrase("CorrectHorse!2026", 30, true)
            .unwrap();
        assert!(status.configured);
        assert!(status.unlocked);
        assert_eq!(status.idle_timeout_minutes, 30);
        assert!(status.encrypt_secrets_at_rest);

        storage
            .store_vault_secret("openai_api_key", "sk-test-secret-987654")
            .unwrap();
        assert_eq!(
            storage.get_security_vault_status().unwrap().encrypted_secret_count,
            1
        );
        assert_eq!(
            storage.read_vault_secret("openai_api_key").unwrap(),
            Some("sk-test-secret-987654".to_string())
        );
        assert_eq!(storage.read_vault_secret("missing_key").unwrap(), None);

        // Verify stored envelope starts with LDGRSEC1 and does not contain plaintext.
        let ct_b64: String = storage
            .sqlite
            .query_row(
                "SELECT ciphertext_b64 FROM encrypted_secret_vault WHERE secret_key = ?1",
                params!["openai_api_key"],
                |r| r.get(0),
            )
            .unwrap();
        let raw = BASE64.decode(ct_b64.as_bytes()).unwrap();
        assert_eq!(&raw[..8], VAULT_MAGIC);
        assert!(!raw
            .windows("sk-test-secret".len())
            .any(|w| w == b"sk-test-secret"));

        // Locking removes in-memory key and blocks reads/writes.
        let locked = storage.lock_security_vault().unwrap();
        assert!(locked.configured);
        assert!(!locked.unlocked);
        assert!(storage.read_vault_secret("openai_api_key").is_err());
        assert!(storage.store_vault_secret("another", "val").is_err());

        // Wrong passphrase rejected.
        assert!(!storage.unlock_security_vault("WrongPass").unwrap());
        assert!(!storage.get_security_vault_status().unwrap().unlocked);

        // Correct passphrase unlocks again.
        assert!(storage.unlock_security_vault("CorrectHorse!2026").unwrap());
        assert!(storage.get_security_vault_status().unwrap().unlocked);
        assert_eq!(
            storage.read_vault_secret("openai_api_key").unwrap(),
            Some("sk-test-secret-987654".to_string())
        );

        // Passphrase rotation re-encrypts existing secrets seamlessly.
        storage
            .configure_master_passphrase("NewStrongPass!2027", 10, true)
            .unwrap();
        storage.lock_security_vault().unwrap();
        assert!(!storage.unlock_security_vault("CorrectHorse!2026").unwrap());
        assert!(storage.unlock_security_vault("NewStrongPass!2027").unwrap());
        assert_eq!(
            storage.read_vault_secret("openai_api_key").unwrap(),
            Some("sk-test-secret-987654".to_string())
        );

        // Tampering with ciphertext must fail HMAC verification.
        let cur_b64: String = storage
            .sqlite
            .query_row(
                "SELECT ciphertext_b64 FROM encrypted_secret_vault WHERE secret_key = ?1",
                params!["openai_api_key"],
                |r| r.get(0),
            )
            .unwrap();
        let mut cur_raw = BASE64.decode(cur_b64.as_bytes()).unwrap();
        cur_raw[VAULT_HEADER_LEN] ^= 0x42;
        storage
            .sqlite
            .execute(
                "UPDATE encrypted_secret_vault SET ciphertext_b64 = ?1 WHERE secret_key = ?2",
                params![BASE64.encode(&cur_raw), "openai_api_key"],
            )
            .unwrap();
        let err = storage.read_vault_secret("openai_api_key").unwrap_err();
        assert!(err.to_string().contains("HMAC"));

        // Disable rejects wrong passphrase and succeeds with right one.
        assert!(storage.disable_master_passphrase("nope").is_err());
        let disabled = storage
            .disable_master_passphrase("NewStrongPass!2027")
            .unwrap();
        assert!(!disabled.configured);
        assert!(!disabled.unlocked);
        assert_eq!(disabled.encrypted_secret_count, 0);
    }

    #[test]
    fn test_aws_sigv4_put_headers_format() {
        let headers = build_aws_sigv4_put_headers(
            "https://s3.us-west-2.amazonaws.com",
            "my-ledger-backups",
            "ledger-backup-20261229T180000Z-abcd1234.ledger.enc",
            "us-west-2",
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            b"encrypted-backup-payload",
            "20261229T180000Z",
        );

        let get_hdr = |name: &str| -> String {
            headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| panic!("missing header {name}"))
        };

        assert_eq!(get_hdr("Host"), "s3.us-west-2.amazonaws.com");
        assert_eq!(get_hdr("x-amz-date"), "20261229T180000Z");
        assert_eq!(
            get_hdr("x-amz-content-sha256"),
            sha256_hex(b"encrypted-backup-payload")
        );
        assert_eq!(get_hdr("Content-Type"), "application/octet-stream");

        let auth = get_hdr("Authorization");
        assert!(auth.starts_with(
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20261229/us-west-2/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature="
        ));
        let sig = auth.split("Signature=").nth(1).unwrap();
        assert_eq!(sig.len(), 64);
        assert!(sig.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!auth.contains("wJalrXUtnFEMI"));
    }

    #[test]
    fn test_local_nas_backup_retention_pruning_and_restore() {
        let mut storage = setup_storage("Backup Source Co");
        let backup_dir = std::env::temp_dir().join(format!("ledger_nas_test_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&backup_dir).unwrap();

        let target = storage
            .upsert_offsite_backup_target(UpsertOffsiteBackupTargetInput {
                id: None,
                name: "Office NAS".to_string(),
                target_type: "LOCAL_NAS".to_string(),
                endpoint_url: None,
                bucket_or_path: backup_dir.to_string_lossy().to_string(),
                region: None,
                access_key: None,
                secret_key: Some("super-secret-nas-token".to_string()),
                backup_passphrase: Some("BackupPassphrase!2026".to_string()),
                retention_count: Some(2),
                schedule_frequency: Some("DAILY".to_string()),
                enabled: Some(true),
            })
            .unwrap();

        // Secrets must be masked in summary DTOs.
        assert!(target.has_secret_key);
        assert!(target.has_backup_passphrase);
        assert!(!target.secret_key_masked.contains("super-secret"));
        assert!(!target.backup_passphrase_masked.contains("BackupPassphrase"));

        // Updating with masked/blank secrets preserves existing values.
        let updated = storage
            .upsert_offsite_backup_target(UpsertOffsiteBackupTargetInput {
                id: Some(target.id.clone()),
                name: "Office NAS Renamed".to_string(),
                target_type: "LOCAL_NAS".to_string(),
                endpoint_url: None,
                bucket_or_path: backup_dir.to_string_lossy().to_string(),
                region: None,
                access_key: None,
                secret_key: Some(target.secret_key_masked.clone()),
                backup_passphrase: Some(String::new()),
                retention_count: Some(2),
                schedule_frequency: Some("WEEKLY".to_string()),
                enabled: Some(true),
            })
            .unwrap();
        assert_eq!(updated.name, "Office NAS Renamed");
        assert!(updated.has_secret_key);
        assert!(updated.has_backup_passphrase);

        // Seed 2 older archives so retention=2 prunes down to 2 total files after run.
        let old1 = backup_dir.join("ledger-backup-20250101T000000Z-old1.ledger.enc");
        let old2 = backup_dir.join("ledger-backup-20250102T000000Z-old2.ledger.enc");
        std::fs::write(&old1, b"old-1").unwrap();
        std::fs::write(&old2, b"old-2").unwrap();

        let run1 = storage.run_offsite_encrypted_backup(&target.id).unwrap();
        assert_eq!(run1.status, "SUCCESS");
        assert!(run1.size_bytes > 0);
        assert_eq!(run1.sha256.len(), 64);

        let files: Vec<_> = std::fs::read_dir(&backup_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".ledger.enc"))
            .collect();
        assert_eq!(files.len(), 2);

        let newest_path = backup_dir.join(&run1.file_name);
        assert!(newest_path.exists());

        // Verify runs list records the backup.
        let runs = storage.list_offsite_backup_runs(10).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, run1.id);

        // Restore into a fresh blank company database.
        let mut restore_storage = LedgerStorage::open_in_memory().unwrap();
        restore_storage
            .init_company(InitCompanyInput {
                name: "Restore Target Co".to_string(),
                legal_name: "Restore Target Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::Blank,
                seed_sample_data: false,
            })
            .unwrap();

        // Wrong passphrase fails restore.
        assert!(restore_storage
            .restore_from_offsite_backup_file(&newest_path.to_string_lossy(), "wrong-pass")
            .is_err());

        // Right passphrase restores accounts & journal entries.
        let imported = restore_storage
            .restore_from_offsite_backup_file(
                &newest_path.to_string_lossy(),
                "BackupPassphrase!2026",
            )
            .unwrap();
        assert!(imported.imported_accounts > 0);
        assert!(imported.imported_journal_entries > 0);

        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    #[test]
    fn test_rbac_sign_in_permissions_and_audit_attribution() {
        let mut storage = setup_storage("RBAC Audit Co");

        // No active user -> fail closed.
        assert!(storage.get_active_app_user().unwrap().is_none());
        assert!(!storage
            .check_active_user_permission("REPORTS", "VIEW")
            .unwrap());

        let cpa = storage.create_app_user("alice.cpa", "CPA_READONLY").unwrap();
        let admin = storage.create_app_user("bob.admin", "ADMIN").unwrap();

        storage
            .set_app_user_password(&cpa.id, "CpaPass!123")
            .unwrap();
        storage
            .set_app_user_password(&admin.id, "AdminPass!456")
            .unwrap();

        // Wrong password rejected.
        assert!(storage.sign_in_app_user("alice.cpa", "bad-pass").is_err());
        assert!(storage.get_active_app_user().unwrap().is_none());

        // Sign in as CPA_READONLY.
        let session = storage
            .sign_in_app_user("ALICE.CPA", "CpaPass!123")
            .unwrap();
        assert_eq!(session.user_id, cpa.id);
        assert_eq!(session.username, "alice.cpa");
        assert_eq!(session.role, "CPA_READONLY");
        assert!(storage
            .check_active_user_permission("REPORTS", "VIEW")
            .unwrap());
        assert!(!storage
            .check_active_user_permission("REPORTS", "EDIT")
            .unwrap());
        assert!(!storage
            .check_active_user_permission("SETTINGS", "APPROVE")
            .unwrap());

        // Stamp an audit entry while Alice is signed in.
        let alice_audit_id = storage
            .record_security_audit(
                "REPORT_VIEWED",
                "REPORT",
                "pnl",
                "Viewed Profit & Loss report",
            )
            .unwrap();

        // Switch session to Admin.
        storage.sign_out_app_user().unwrap();
        assert!(storage.get_active_app_user().unwrap().is_none());

        let admin_session = storage
            .sign_in_app_user("bob.admin", "AdminPass!456")
            .unwrap();
        assert_eq!(admin_session.role, "ADMIN");
        assert!(storage
            .check_active_user_permission("SETTINGS", "APPROVE")
            .unwrap());

        // Verify per-user audit attribution persisted.
        let entries = storage.list_audit_log_with_actors(50).unwrap();
        let alice_entry = entries.iter().find(|e| e.id == alice_audit_id).unwrap();
        assert_eq!(alice_entry.actor_user_id.as_deref(), Some(cpa.id.as_str()));
        assert_eq!(alice_entry.actor_username.as_deref(), Some("alice.cpa"));
        assert_eq!(alice_entry.actor_role.as_deref(), Some("CPA_READONLY"));

        let admin_signin = entries
            .iter()
            .find(|e| e.event_type == "USER_SIGN_IN" && e.entity_id == admin.id)
            .unwrap();
        assert_eq!(admin_signin.actor_username.as_deref(), Some("bob.admin"));
        assert_eq!(admin_signin.actor_role.as_deref(), Some("ADMIN"));

        // Calling stamp_audit_actor on an unknown audit table / no error path is safe.
        storage.sign_out_app_user().unwrap();
        stamp_audit_actor(&storage.sqlite, "no-session-audit-id");
    }
}
