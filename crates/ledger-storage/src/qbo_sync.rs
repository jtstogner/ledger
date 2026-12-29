use crate::bank_sync::mask_secret;
use crate::LedgerStorage;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::{Duration, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, EntryStatus, LedgerError, LedgerResult, Money,
    NewAccountInput, NewJournalEntryInput, NewJournalLineInput,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const QBO_CONFIG_ROW_ID: &str = "default";
const QBO_OAUTH_AUTHORIZE_URL: &str = "https://appcenter.intuit.com/connect/oauth2";
const QBO_OAUTH_TOKEN_URL: &str = "https://oauth.platform.intuit.com/oauth2/v1/tokens/bearer";
const QBO_OAUTH_SCOPE: &str = "com.intuit.quickbooks.accounting";
const QBO_MINOR_VERSION: &str = "75";

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QboApiConfigSummary {
    pub environment: String,
    pub realm_id: String,
    pub client_id: String,
    pub client_secret_masked: String,
    pub access_token_masked: String,
    pub refresh_token_masked: String,
    pub has_credentials: bool,
    pub has_tokens: bool,
    pub token_expires_at: Option<String>,
    pub last_sync_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveQboApiConfigInput {
    pub environment: String,
    pub realm_id: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QboSyncResult {
    pub direction: String,
    pub accounts_synced: usize,
    pub customers_synced: usize,
    pub vendors_synced: usize,
    pub items_synced: usize,
    pub journal_entries_synced: usize,
    pub warnings: Vec<String>,
    pub synced_at: String,
}

#[derive(Debug, Clone)]
struct QboApiConfigRow {
    environment: String,
    realm_id: String,
    client_id: String,
    client_secret: String,
    access_token: String,
    refresh_token: String,
    token_expires_at: Option<String>,
    last_sync_at: Option<String>,
}

impl Default for QboApiConfigRow {
    fn default() -> Self {
        Self {
            environment: "sandbox".to_string(),
            realm_id: String::new(),
            client_id: String::new(),
            client_secret: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            token_expires_at: None,
            last_sync_at: None,
        }
    }
}

impl QboApiConfigRow {
    fn to_summary(&self) -> QboApiConfigSummary {
        QboApiConfigSummary {
            environment: self.environment.clone(),
            realm_id: self.realm_id.clone(),
            client_id: self.client_id.clone(),
            client_secret_masked: mask_secret(&self.client_secret),
            access_token_masked: mask_secret(&self.access_token),
            refresh_token_masked: mask_secret(&self.refresh_token),
            has_credentials: !self.client_id.trim().is_empty()
                && !self.client_secret.trim().is_empty(),
            has_tokens: !self.access_token.trim().is_empty()
                || !self.refresh_token.trim().is_empty(),
            token_expires_at: self.token_expires_at.clone(),
            last_sync_at: self.last_sync_at.clone(),
        }
    }
}

fn normalize_environment(env: &str) -> &'static str {
    match env.trim().to_ascii_lowercase().as_str() {
        "production" | "prod" => "production",
        _ => "sandbox",
    }
}

fn qbo_api_base_url(env: &str) -> &'static str {
    match normalize_environment(env) {
        "production" => "https://quickbooks.api.intuit.com",
        _ => "https://sandbox-quickbooks.api.intuit.com",
    }
}

fn is_blank_or_masked(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.is_empty()
        || trimmed == "(none)"
        || trimmed == "(configured)"
        || trimmed.starts_with("••••••")
}

fn resolve_secret(incoming: Option<&str>, existing: &str) -> (String, bool) {
    match incoming {
        Some(raw) if !is_blank_or_masked(raw) => (raw.trim().to_string(), true),
        _ => (existing.to_string(), false),
    }
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

fn extract_qbo_entities<'a>(root: &'a Value, entity_key: &str) -> Vec<&'a Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().collect();
    }
    if let Some(arr) = root
        .get("QueryResponse")
        .and_then(|qr| qr.get(entity_key))
        .and_then(Value::as_array)
    {
        return arr.iter().collect();
    }
    if let Some(arr) = root.get(entity_key).and_then(Value::as_array) {
        return arr.iter().collect();
    }
    Vec::new()
}

fn parse_json_amount_cents(val: Option<&Value>) -> i64 {
    let Some(v) = val else {
        return 0;
    };
    if let Some(s) = v.as_str() {
        return Money::parse_decimal(s)
            .map(Money::cents)
            .unwrap_or_else(|_| {
                s.trim()
                    .parse::<f64>()
                    .map(|f| (f * 100.0).round() as i64)
                    .unwrap_or(0)
            });
    }
    if let Some(i) = v.as_i64() {
        return i.saturating_mul(100);
    }
    if let Some(f) = v.as_f64() {
        return (f * 100.0).round() as i64;
    }
    0
}

fn cents_to_qbo_amount(cents: i64) -> f64 {
    (cents as f64) / 100.0
}

fn format_qbo_address(addr: Option<&Value>) -> String {
    let Some(obj) = addr.and_then(Value::as_object) else {
        return String::new();
    };
    let get = |k: &str| {
        obj.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let mut parts: Vec<String> = Vec::new();
    for key in ["Line1", "Line2", "Line3"] {
        if let Some(v) = get(key) {
            parts.push(v.to_string());
        }
    }
    let city_state_zip = [
        get("City"),
        get("CountrySubDivisionCode"),
        get("PostalCode"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    if !city_state_zip.is_empty() {
        parts.push(city_state_zip);
    }
    if let Some(country) = get("Country") {
        parts.push(country.to_string());
    }
    parts.join(", ")
}

fn map_qbo_account_subtype(qbo_type: &str, qbo_subtype: &str) -> AccountSubtype {
    let ty = qbo_type.trim().to_ascii_lowercase();
    let sub = qbo_subtype.trim().to_ascii_lowercase();
    match ty.as_str() {
        "bank" => AccountSubtype::Bank,
        "accounts receivable" | "accountsreceivable" => AccountSubtype::AccountsReceivable,
        "other current asset" | "othercurrentasset" => {
            if sub.contains("inventory") {
                AccountSubtype::Inventory
            } else {
                AccountSubtype::OtherCurrentAsset
            }
        }
        "fixed asset" | "fixedasset" => AccountSubtype::FixedAsset,
        "other asset" | "otherasset" => AccountSubtype::OtherAsset,
        "accounts payable" | "accountspayable" => AccountSubtype::AccountsPayable,
        "credit card" | "creditcard" => AccountSubtype::CreditCard,
        "other current liability" | "othercurrentliability" => AccountSubtype::OtherCurrentLiability,
        "long term liability" | "longtermliability" => AccountSubtype::LongTermLiability,
        "equity" => {
            if sub.contains("retained") {
                AccountSubtype::RetainedEarnings
            } else if sub.contains("openingbalance") || sub.contains("opening balance") {
                AccountSubtype::OpeningBalanceEquity
            } else {
                AccountSubtype::OwnersEquity
            }
        }
        "income" | "revenue" => AccountSubtype::Income,
        "other income" | "otherincome" => AccountSubtype::OtherIncome,
        "cost of goods sold" | "costofgoodssold" => AccountSubtype::CostOfGoodsSold,
        "other expense" | "otherexpense" => AccountSubtype::OtherExpense,
        _ => AccountSubtype::Expense,
    }
}

fn map_ledger_subtype_to_qbo(subtype: AccountSubtype) -> (&'static str, &'static str) {
    match subtype {
        AccountSubtype::Bank => ("Bank", "Checking"),
        AccountSubtype::AccountsReceivable => ("Accounts Receivable", "AccountsReceivable"),
        AccountSubtype::OtherCurrentAsset => ("Other Current Asset", "OtherCurrentAssets"),
        AccountSubtype::Inventory => ("Other Current Asset", "Inventory"),
        AccountSubtype::FixedAsset => ("Fixed Asset", "FixedAssetMachineryAndEquipment"),
        AccountSubtype::OtherAsset => ("Other Asset", "OtherLongTermAssets"),
        AccountSubtype::AccountsPayable => ("Accounts Payable", "AccountsPayable"),
        AccountSubtype::CreditCard => ("Credit Card", "CreditCard"),
        AccountSubtype::OtherCurrentLiability => {
            ("Other Current Liability", "OtherCurrentLiabilities")
        }
        AccountSubtype::LongTermLiability => ("Long Term Liability", "NotesPayable"),
        AccountSubtype::OwnersEquity => ("Equity", "OwnersEquity"),
        AccountSubtype::RetainedEarnings => ("Equity", "RetainedEarnings"),
        AccountSubtype::OpeningBalanceEquity => ("Equity", "OpeningBalanceEquity"),
        AccountSubtype::Income => ("Income", "ServiceFeeIncome"),
        AccountSubtype::OtherIncome => ("Other Income", "OtherMiscellaneousIncome"),
        AccountSubtype::CostOfGoodsSold => ("Cost of Goods Sold", "SuppliesMaterialsCogs"),
        AccountSubtype::Expense => ("Expense", "OtherMiscellaneousServiceCost"),
        AccountSubtype::OtherExpense => ("Other Expense", "OtherMiscellaneousExpense"),
    }
}

fn allocate_account_code(
    preferred: Option<&str>,
    qbo_id: Option<&str>,
    account_type: AccountType,
    used_codes: &mut HashSet<String>,
) -> String {
    if let Some(p) = preferred.map(str::trim).filter(|s| !s.is_empty()) {
        if !used_codes.contains(p) {
            used_codes.insert(p.to_string());
            return p.to_string();
        }
    }
    let start = match account_type {
        AccountType::Asset => 1900u32,
        AccountType::Liability => 2900u32,
        AccountType::Equity => 3900u32,
        AccountType::Revenue => 4900u32,
        AccountType::Expense => 6900u32,
    };
    for candidate in start..(start + 999) {
        let code = candidate.to_string();
        if !used_codes.contains(&code) {
            used_codes.insert(code.clone());
            return code;
        }
    }
    let fallback_base = qbo_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("QBO-{s}"))
        .unwrap_or_else(|| format!("QBO-{}", &Uuid::new_v4().to_string()[..8]));
    let mut candidate = fallback_base.clone();
    let mut suffix = 1u32;
    while used_codes.contains(&candidate) {
        candidate = format!("{fallback_base}-{suffix}");
        suffix += 1;
    }
    used_codes.insert(candidate.clone());
    candidate
}

fn qbo_http_get_json(url: &str, access_token: &str) -> LedgerResult<Value> {
    let resp = ureq::get(url)
        .header("Authorization", &format!("Bearer {access_token}"))
        .header("Accept", "application/json")
        .call()
        .map_err(|e| LedgerError::Storage(format!("QBO HTTP GET {url} failed: {e}")))?;
    let text = resp
        .into_body()
        .read_to_string()
        .map_err(|e| LedgerError::Storage(format!("Failed reading QBO response from {url}: {e}")))?;
    serde_json::from_str::<Value>(&text)
        .map_err(|e| LedgerError::Storage(format!("Invalid QBO JSON response from {url}: {e}")))
}

fn qbo_http_post_json(url: &str, access_token: &str, payload: &Value) -> LedgerResult<Value> {
    let body = serde_json::to_string(payload).map_err(db_err)?;
    let resp = ureq::post(url)
        .header("Authorization", &format!("Bearer {access_token}"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(body.as_str())
        .map_err(|e| LedgerError::Storage(format!("QBO HTTP POST {url} failed: {e}")))?;
    let text = resp
        .into_body()
        .read_to_string()
        .map_err(|e| LedgerError::Storage(format!("Failed reading QBO response from {url}: {e}")))?;
    serde_json::from_str::<Value>(&text)
        .map_err(|e| LedgerError::Storage(format!("Invalid QBO JSON response from {url}: {e}")))
}

/// Offline-testable helper that ingests QBO REST API v3 query response payloads
/// (`Account`, `Customer`, `Vendor`, `Item`, `JournalEntry`) into `LedgerStorage`.
pub fn ingest_qbo_query_payloads(
    storage: &mut LedgerStorage,
    accounts_json: Option<&Value>,
    customers_json: Option<&Value>,
    vendors_json: Option<&Value>,
    items_json: Option<&Value>,
    journal_entries_json: Option<&Value>,
) -> LedgerResult<QboSyncResult> {
    let mut warnings: Vec<String> = Vec::new();
    let mut accounts_synced = 0usize;
    let mut customers_synced = 0usize;
    let mut vendors_synced = 0usize;
    let mut items_synced = 0usize;
    let mut journal_entries_synced = 0usize;

    // Seed lookup maps from existing accounts so JournalEntry lines resolve even when
    // accounts were already present prior to sync.
    let existing_accounts = storage.list_accounts_with_balances(true, None)?;
    let mut used_codes: HashSet<String> = HashSet::new();
    let mut code_to_id: HashMap<String, String> = HashMap::new();
    let mut name_lower_to_id: HashMap<String, String> = HashMap::new();
    let mut qbo_acct_id_to_ledger_id: HashMap<String, String> = HashMap::new();

    for awb in existing_accounts {
        used_codes.insert(awb.account.code.clone());
        code_to_id.insert(awb.account.code.clone(), awb.account.id.clone());
        name_lower_to_id.insert(
            awb.account.name.trim().to_ascii_lowercase(),
            awb.account.id.clone(),
        );
    }

    // 1. Accounts
    if let Some(root) = accounts_json {
        for acct in extract_qbo_entities(root, "Account") {
            let qbo_id = acct.get("Id").and_then(Value::as_str).map(str::trim);
            let name = acct
                .get("Name")
                .or_else(|| acct.get("FullyQualifiedName"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                warnings.push("Skipped QBO Account with empty Name".to_string());
                continue;
            }
            let acct_num = acct
                .get("AcctNum")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let name_key = name.to_ascii_lowercase();

            let matched_id = acct_num
                .and_then(|c| code_to_id.get(c).cloned())
                .or_else(|| name_lower_to_id.get(&name_key).cloned());

            if let Some(existing_id) = matched_id {
                if let Some(qid) = qbo_id.filter(|s| !s.is_empty()) {
                    qbo_acct_id_to_ledger_id.insert(qid.to_string(), existing_id);
                }
                continue;
            }

            let qbo_type = acct
                .get("AccountType")
                .and_then(Value::as_str)
                .unwrap_or("Expense");
            let qbo_subtype = acct
                .get("AccountSubType")
                .and_then(Value::as_str)
                .unwrap_or("");
            let subtype = map_qbo_account_subtype(qbo_type, qbo_subtype);
            let description = acct
                .get("Description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let code = allocate_account_code(acct_num, qbo_id, subtype.account_type(), &mut used_codes);

            match storage.create_account(NewAccountInput {
                code: code.clone(),
                name: name.to_string(),
                account_subtype: subtype,
                parent_id: None,
                description,
                opening_balance_cents: 0,
                opening_balance_date: None,
            }) {
                Ok(created) => {
                    code_to_id.insert(created.account.code.clone(), created.account.id.clone());
                    name_lower_to_id.insert(name_key, created.account.id.clone());
                    if let Some(qid) = qbo_id.filter(|s| !s.is_empty()) {
                        qbo_acct_id_to_ledger_id.insert(qid.to_string(), created.account.id);
                    }
                    accounts_synced += 1;
                }
                Err(e) => {
                    warnings.push(format!("Failed to import QBO Account '{name}': {e}"));
                }
            }
        }
    }

    // 2. Customers
    if let Some(root) = customers_json {
        for cust in extract_qbo_entities(root, "Customer") {
            let name = cust
                .get("DisplayName")
                .or_else(|| cust.get("CompanyName"))
                .or_else(|| cust.get("FullyQualifiedName"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                warnings.push("Skipped QBO Customer with empty DisplayName".to_string());
                continue;
            }
            let company = cust
                .get("CompanyName")
                .and_then(Value::as_str)
                .unwrap_or("");
            let email = cust
                .get("PrimaryEmailAddr")
                .and_then(|o| o.get("Address"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let phone = cust
                .get("PrimaryPhone")
                .and_then(|o| o.get("FreeFormNumber"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let address = format_qbo_address(cust.get("BillAddr"));
            let terms = cust
                .get("SalesTermRef")
                .and_then(|o| o.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("Net 30");

            match storage.upsert_customer(name, company, email, phone, &address, terms, 0) {
                Ok(_) => customers_synced += 1,
                Err(e) => warnings.push(format!("Failed to import QBO Customer '{name}': {e}")),
            }
        }
    }

    // 3. Vendors
    if let Some(root) = vendors_json {
        for vend in extract_qbo_entities(root, "Vendor") {
            let name = vend
                .get("DisplayName")
                .or_else(|| vend.get("CompanyName"))
                .or_else(|| vend.get("PrintOnCheckName"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                warnings.push("Skipped QBO Vendor with empty DisplayName".to_string());
                continue;
            }
            let company = vend
                .get("CompanyName")
                .and_then(Value::as_str)
                .unwrap_or("");
            let email = vend
                .get("PrimaryEmailAddr")
                .and_then(|o| o.get("Address"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let phone = vend
                .get("PrimaryPhone")
                .and_then(|o| o.get("FreeFormNumber"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let address = format_qbo_address(vend.get("BillAddr"));
            let terms = vend
                .get("TermRef")
                .and_then(|o| o.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("Net 30");
            let tax_id = vend
                .get("TaxIdentifier")
                .and_then(Value::as_str)
                .unwrap_or("");
            let is_1099 = vend
                .get("Vendor1099")
                .and_then(Value::as_bool)
                .unwrap_or(false);

            match storage.upsert_vendor(name, company, email, phone, &address, terms, tax_id, is_1099)
            {
                Ok(_) => vendors_synced += 1,
                Err(e) => warnings.push(format!("Failed to import QBO Vendor '{name}': {e}")),
            }
        }
    }

    // 4. Items
    if let Some(root) = items_json {
        for item in extract_qbo_entities(root, "Item") {
            let name = item
                .get("Name")
                .or_else(|| item.get("FullyQualifiedName"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                warnings.push("Skipped QBO Item with empty Name".to_string());
                continue;
            }
            let item_type = match item.get("Type").and_then(Value::as_str).unwrap_or("Service") {
                t if t.eq_ignore_ascii_case("Inventory") => "INVENTORY",
                t if t.eq_ignore_ascii_case("NonInventory") => "NON_INVENTORY",
                t if t.eq_ignore_ascii_case("Service") => "SERVICE",
                other => {
                    let upper = other.trim().to_ascii_uppercase();
                    if upper.is_empty() {
                        "SERVICE"
                    } else {
                        match upper.as_str() {
                            "GROUP" => "GROUP",
                            "CATEGORY" => "CATEGORY",
                            _ => "SERVICE",
                        }
                    }
                }
            };
            let description = item
                .get("Description")
                .or_else(|| item.get("PurchaseDesc"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let sales_price_cents = parse_json_amount_cents(item.get("UnitPrice"));
            let purchase_cost_cents = parse_json_amount_cents(item.get("PurchaseCost"));

            match storage.upsert_item(name, item_type, description, sales_price_cents, purchase_cost_cents)
            {
                Ok(_) => items_synced += 1,
                Err(e) => warnings.push(format!("Failed to import QBO Item '{name}': {e}")),
            }
        }
    }

    // 5. Journal Entries
    if let Some(root) = journal_entries_json {
        for je in extract_qbo_entities(root, "JournalEntry") {
            let qbo_je_id = je.get("Id").and_then(Value::as_str).unwrap_or("").trim();
            let doc_number = je
                .get("DocNumber")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    if !qbo_je_id.is_empty() {
                        Some(format!("QBO-JE-{qbo_je_id}"))
                    } else {
                        None
                    }
                });
            let Some(entry_number) = doc_number else {
                warnings.push("Skipped QBO JournalEntry with no DocNumber or Id".to_string());
                continue;
            };

            let exists: Option<String> = storage
                .sqlite
                .query_row(
                    "SELECT id FROM journal_entries WHERE entry_number = ?1",
                    params![entry_number],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if exists.is_some() {
                continue;
            }

            let txn_date = je
                .get("TxnDate")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if validate_iso_date(txn_date).is_err() {
                warnings.push(format!(
                    "Skipped QBO JournalEntry '{entry_number}': invalid TxnDate '{txn_date}'"
                ));
                continue;
            }

            let memo = je
                .get("PrivateNote")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Imported from QuickBooks Online")
                .to_string();

            let raw_lines = je
                .get("Line")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut lines: Vec<NewJournalLineInput> = Vec::new();
            let mut line_error: Option<String> = None;

            for line in &raw_lines {
                let Some(detail) = line.get("JournalEntryLineDetail") else {
                    continue;
                };
                let amt_cents = parse_json_amount_cents(line.get("Amount")).abs();
                if amt_cents == 0 {
                    continue;
                }
                let posting_type = detail
                    .get("PostingType")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let (debit_cents, credit_cents) = if posting_type.eq_ignore_ascii_case("Debit") {
                    (amt_cents, 0)
                } else if posting_type.eq_ignore_ascii_case("Credit") {
                    (0, amt_cents)
                } else {
                    line_error = Some(format!(
                        "invalid PostingType '{posting_type}'"
                    ));
                    break;
                };

                let acct_ref = detail.get("AccountRef");
                let ref_val = acct_ref
                    .and_then(|r| r.get("value"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                let ref_name = acct_ref
                    .and_then(|r| r.get("name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                let leaf_name = ref_name
                    .rsplit(':')
                    .next()
                    .unwrap_or(ref_name)
                    .trim()
                    .to_ascii_lowercase();

                let resolved_account_id = qbo_acct_id_to_ledger_id
                    .get(ref_val)
                    .cloned()
                    .or_else(|| code_to_id.get(ref_val).cloned())
                    .or_else(|| {
                        if !ref_name.is_empty() {
                            name_lower_to_id.get(&ref_name.to_ascii_lowercase()).cloned()
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if !leaf_name.is_empty() {
                            name_lower_to_id.get(&leaf_name).cloned()
                        } else {
                            None
                        }
                    });

                let Some(account_id) = resolved_account_id else {
                    line_error = Some(format!(
                        "unmapped AccountRef value='{ref_val}' name='{ref_name}'"
                    ));
                    break;
                };

                let description = line
                    .get("Description")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();

                lines.push(NewJournalLineInput {
                    account_id,
                    description,
                    debit_cents,
                    credit_cents,
                });
            }

            if let Some(err) = line_error {
                warnings.push(format!(
                    "Skipped QBO JournalEntry '{entry_number}': {err}"
                ));
                continue;
            }
            if lines.len() < 2 {
                warnings.push(format!(
                    "Skipped QBO JournalEntry '{entry_number}': fewer than 2 journal lines"
                ));
                continue;
            }

            match storage.create_journal_entry(NewJournalEntryInput {
                entry_number: Some(entry_number.clone()),
                entry_date: txn_date.to_string(),
                memo,
                post_immediately: true,
                source_type: Some("QBO_API_SYNC".to_string()),
                lines,
            }) {
                Ok(_) => journal_entries_synced += 1,
                Err(e) => warnings.push(format!(
                    "Failed to import QBO JournalEntry '{entry_number}': {e}"
                )),
            }
        }
    }

    Ok(QboSyncResult {
        direction: "PULL".to_string(),
        accounts_synced,
        customers_synced,
        vendors_synced,
        items_synced,
        journal_entries_synced,
        warnings,
        synced_at: Utc::now().to_rfc3339(),
    })
}

/// Offline-testable helper that builds QBO v3 REST JSON payloads for
/// `(accounts, customers, vendors, journal_entries)`.
pub fn build_qbo_push_payloads(
    storage: &LedgerStorage,
    date_from: Option<&str>,
    date_to: Option<&str>,
) -> LedgerResult<(Vec<Value>, Vec<Value>, Vec<Value>, Vec<Value>)> {
    let from_bound = match date_from.map(str::trim).filter(|s| !s.is_empty()) {
        Some(d) => {
            validate_iso_date(d)?;
            Some(d.to_string())
        }
        None => None,
    };
    let to_bound = match date_to.map(str::trim).filter(|s| !s.is_empty()) {
        Some(d) => {
            validate_iso_date(d)?;
            Some(d.to_string())
        }
        None => None,
    };

    let accounts_payload: Vec<Value> = storage
        .list_accounts_with_balances(false, None)?
        .into_iter()
        .map(|awb| {
            let a = awb.account;
            let (qbo_type, qbo_subtype) = map_ledger_subtype_to_qbo(a.account_subtype);
            json!({
                "Name": a.name,
                "AcctNum": a.code,
                "AccountType": qbo_type,
                "AccountSubType": qbo_subtype,
                "Description": a.description,
                "Active": a.is_active,
            })
        })
        .collect();

    let customers_payload: Vec<Value> = storage
        .list_customers()?
        .into_iter()
        .filter(|c| c.is_active)
        .map(|c| {
            let mut obj = serde_json::Map::new();
            obj.insert("DisplayName".to_string(), json!(c.name));
            obj.insert("Active".to_string(), json!(c.is_active));
            if !c.company_name.trim().is_empty() {
                obj.insert("CompanyName".to_string(), json!(c.company_name));
            }
            if !c.email.trim().is_empty() {
                obj.insert("PrimaryEmailAddr".to_string(), json!({ "Address": c.email }));
            }
            if !c.phone.trim().is_empty() {
                obj.insert(
                    "PrimaryPhone".to_string(),
                    json!({ "FreeFormNumber": c.phone }),
                );
            }
            if !c.billing_address.trim().is_empty() {
                obj.insert("BillAddr".to_string(), json!({ "Line1": c.billing_address }));
            }
            Value::Object(obj)
        })
        .collect();

    let vendors_payload: Vec<Value> = storage
        .list_vendors()?
        .into_iter()
        .filter(|v| v.is_active)
        .map(|v| {
            let mut obj = serde_json::Map::new();
            obj.insert("DisplayName".to_string(), json!(v.name));
            obj.insert("Active".to_string(), json!(v.is_active));
            obj.insert("Vendor1099".to_string(), json!(v.is_1099_eligible));
            if !v.company_name.trim().is_empty() {
                obj.insert("CompanyName".to_string(), json!(v.company_name));
            }
            if !v.email.trim().is_empty() {
                obj.insert("PrimaryEmailAddr".to_string(), json!({ "Address": v.email }));
            }
            if !v.phone.trim().is_empty() {
                obj.insert(
                    "PrimaryPhone".to_string(),
                    json!({ "FreeFormNumber": v.phone }),
                );
            }
            if !v.address.trim().is_empty() {
                obj.insert("BillAddr".to_string(), json!({ "Line1": v.address }));
            }
            if !v.tax_id.trim().is_empty() {
                obj.insert("TaxIdentifier".to_string(), json!(v.tax_id));
            }
            Value::Object(obj)
        })
        .collect();

    let journal_entries_payload: Vec<Value> = storage
        .list_journal_entries(Some(EntryStatus::Posted), None)?
        .into_iter()
        .filter(|je| {
            if let Some(ref f) = from_bound {
                if je.entry_date.as_str() < f.as_str() {
                    return false;
                }
            }
            if let Some(ref t) = to_bound {
                if je.entry_date.as_str() > t.as_str() {
                    return false;
                }
            }
            true
        })
        .map(|je| {
            let qbo_lines: Vec<Value> = je
                .lines
                .into_iter()
                .enumerate()
                .map(|(idx, line)| {
                    let (posting_type, cents) = if line.debit_cents > 0 {
                        ("Debit", line.debit_cents)
                    } else {
                        ("Credit", line.credit_cents)
                    };
                    json!({
                        "Id": (idx + 1).to_string(),
                        "Description": line.description,
                        "Amount": cents_to_qbo_amount(cents),
                        "DetailType": "JournalEntryLineDetail",
                        "JournalEntryLineDetail": {
                            "PostingType": posting_type,
                            "AccountRef": {
                                "value": line.account_id,
                                "name": line.account_name,
                            }
                        }
                    })
                })
                .collect();
            json!({
                "DocNumber": je.entry_number,
                "TxnDate": je.entry_date,
                "PrivateNote": je.memo,
                "Line": qbo_lines,
            })
        })
        .collect();

    Ok((
        accounts_payload,
        customers_payload,
        vendors_payload,
        journal_entries_payload,
    ))
}

impl LedgerStorage {
    fn ensure_qbo_api_table(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS qbo_api_config (
                    id TEXT PRIMARY KEY,
                    environment TEXT NOT NULL,
                    realm_id TEXT NOT NULL,
                    client_id TEXT NOT NULL,
                    client_secret TEXT NOT NULL,
                    access_token TEXT NOT NULL,
                    refresh_token TEXT NOT NULL,
                    token_expires_at TEXT,
                    last_sync_at TEXT,
                    updated_at TEXT NOT NULL
                );",
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn load_qbo_api_config_row(&self) -> LedgerResult<QboApiConfigRow> {
        self.ensure_qbo_api_table()?;
        let row = self
            .sqlite
            .query_row(
                "SELECT environment, realm_id, client_id, client_secret,
                        access_token, refresh_token, token_expires_at, last_sync_at
                 FROM qbo_api_config
                 WHERE id = ?1",
                params![QBO_CONFIG_ROW_ID],
                |r| {
                    Ok(QboApiConfigRow {
                        environment: r.get(0)?,
                        realm_id: r.get(1)?,
                        client_id: r.get(2)?,
                        client_secret: r.get(3)?,
                        access_token: r.get(4)?,
                        refresh_token: r.get(5)?,
                        token_expires_at: r.get(6)?,
                        last_sync_at: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;
        Ok(row.unwrap_or_default())
    }

    pub fn get_qbo_api_config_summary(&self) -> LedgerResult<QboApiConfigSummary> {
        Ok(self.load_qbo_api_config_row()?.to_summary())
    }

    pub fn save_qbo_api_config(
        &mut self,
        input: SaveQboApiConfigInput,
    ) -> LedgerResult<QboApiConfigSummary> {
        let existing = self.load_qbo_api_config_row()?;
        let environment = normalize_environment(&input.environment).to_string();
        let realm_id = input.realm_id.trim().to_string();
        let client_id = input.client_id.trim().to_string();
        let (client_secret, _) =
            resolve_secret(input.client_secret.as_deref(), &existing.client_secret);
        let (access_token, access_replaced) =
            resolve_secret(input.access_token.as_deref(), &existing.access_token);
        let (refresh_token, _) =
            resolve_secret(input.refresh_token.as_deref(), &existing.refresh_token);
        let token_expires_at = if access_replaced {
            None
        } else {
            existing.token_expires_at
        };
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO qbo_api_config (
                    id, environment, realm_id, client_id, client_secret,
                    access_token, refresh_token, token_expires_at, last_sync_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(id) DO UPDATE SET
                    environment = excluded.environment,
                    realm_id = excluded.realm_id,
                    client_id = excluded.client_id,
                    client_secret = excluded.client_secret,
                    access_token = excluded.access_token,
                    refresh_token = excluded.refresh_token,
                    token_expires_at = excluded.token_expires_at,
                    updated_at = excluded.updated_at",
                params![
                    QBO_CONFIG_ROW_ID,
                    environment,
                    realm_id,
                    client_id,
                    client_secret,
                    access_token,
                    refresh_token,
                    token_expires_at,
                    existing.last_sync_at,
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "SAVE_QBO_API_CONFIG",
            "QBO_SYNC",
            QBO_CONFIG_ROW_ID,
            &format!("Saved QuickBooks Online API config ({environment})"),
        )?;

        self.get_qbo_api_config_summary()
    }

    pub fn build_qbo_authorize_url(
        &self,
        redirect_uri: &str,
        state_token: &str,
    ) -> LedgerResult<String> {
        let cfg = self.load_qbo_api_config_row()?;
        let client_id = cfg.client_id.trim();
        if client_id.is_empty() {
            return Err(LedgerError::Validation(
                "QuickBooks Online client_id must be saved before generating an authorize URL"
                    .to_string(),
            ));
        }
        let redirect = redirect_uri.trim();
        if redirect.is_empty() {
            return Err(LedgerError::Validation(
                "OAuth2 redirect_uri is required".to_string(),
            ));
        }
        let state = state_token.trim();
        if state.is_empty() {
            return Err(LedgerError::Validation(
                "OAuth2 state_token is required".to_string(),
            ));
        }

        Ok(format!(
            "{QBO_OAUTH_AUTHORIZE_URL}?client_id={}&response_type=code&scope={}&redirect_uri={}&state={}",
            url_encode(client_id),
            url_encode(QBO_OAUTH_SCOPE),
            url_encode(redirect),
            url_encode(state)
        ))
    }

    pub fn refresh_qbo_oauth_token(&mut self) -> LedgerResult<QboApiConfigSummary> {
        let cfg = self.load_qbo_api_config_row()?;
        if cfg.client_id.trim().is_empty() || cfg.client_secret.trim().is_empty() {
            return Err(LedgerError::Validation(
                "QBO client_id and client_secret are required to refresh OAuth2 tokens".to_string(),
            ));
        }
        if cfg.refresh_token.trim().is_empty() {
            return Err(LedgerError::Validation(
                "QBO refresh_token is required to refresh OAuth2 tokens".to_string(),
            ));
        }

        let basic_raw = format!("{}:{}", cfg.client_id.trim(), cfg.client_secret.trim());
        let auth_header = format!("Basic {}", BASE64.encode(basic_raw.as_bytes()));
        let form_body = format!(
            "grant_type=refresh_token&refresh_token={}",
            url_encode(cfg.refresh_token.trim())
        );

        let resp = ureq::post(QBO_OAUTH_TOKEN_URL)
            .header("Authorization", &auth_header)
            .header("Accept", "application/json")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(form_body.as_str())
            .map_err(|e| LedgerError::Storage(format!("Intuit OAuth2 token refresh failed: {e}")))?;
        let text = resp
            .into_body()
            .read_to_string()
            .map_err(|e| LedgerError::Storage(format!("Failed reading Intuit OAuth2 response: {e}")))?;
        let json_body: Value = serde_json::from_str(&text)
            .map_err(|e| LedgerError::Storage(format!("Invalid Intuit OAuth2 JSON response: {e}")))?;

        let new_access = json_body
            .get("access_token")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                LedgerError::Storage("Intuit OAuth2 response missing access_token".to_string())
            })?
            .to_string();
        let new_refresh = json_body
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cfg.refresh_token);
        let expires_at = json_body
            .get("expires_in")
            .and_then(Value::as_i64)
            .map(|secs| (Utc::now() + Duration::seconds(secs)).to_rfc3339());
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "UPDATE qbo_api_config
                 SET access_token = ?1, refresh_token = ?2, token_expires_at = ?3, updated_at = ?4
                 WHERE id = ?5",
                params![new_access, new_refresh, expires_at, now, QBO_CONFIG_ROW_ID],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "REFRESH_QBO_TOKEN",
            "QBO_SYNC",
            QBO_CONFIG_ROW_ID,
            "Refreshed QuickBooks Online OAuth2 access token",
        )?;

        self.get_qbo_api_config_summary()
    }

    pub fn pull_from_qbo_api(&mut self) -> LedgerResult<QboSyncResult> {
        let cfg = self.load_qbo_api_config_row()?;
        let realm_id = cfg.realm_id.trim().to_string();
        let access_token = cfg.access_token.trim().to_string();
        if realm_id.is_empty() || access_token.is_empty() {
            return Err(LedgerError::Validation(
                "QBO realm_id and access_token are required to pull from QuickBooks Online"
                    .to_string(),
            ));
        }

        let base = qbo_api_base_url(&cfg.environment);
        let query_entity = |entity: &str| -> LedgerResult<Value> {
            let sql = format!("SELECT * FROM {entity} MAXRESULTS 1000");
            let url = format!(
                "{base}/v3/company/{}/query?query={}&minorversion={QBO_MINOR_VERSION}",
                url_encode(&realm_id),
                url_encode(&sql)
            );
            qbo_http_get_json(&url, &access_token)
        };

        let accounts_json = query_entity("Account")?;
        let customers_json = query_entity("Customer")?;
        let vendors_json = query_entity("Vendor")?;
        let items_json = query_entity("Item")?;
        let journal_entries_json = query_entity("JournalEntry")?;

        let result = ingest_qbo_query_payloads(
            self,
            Some(&accounts_json),
            Some(&customers_json),
            Some(&vendors_json),
            Some(&items_json),
            Some(&journal_entries_json),
        )?;

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "UPDATE qbo_api_config SET last_sync_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![now, QBO_CONFIG_ROW_ID],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "PULL_QBO_API",
            "QBO_SYNC",
            QBO_CONFIG_ROW_ID,
            &format!(
                "Pulled from QBO ({} accts, {} customers, {} vendors, {} items, {} JEs)",
                result.accounts_synced,
                result.customers_synced,
                result.vendors_synced,
                result.items_synced,
                result.journal_entries_synced
            ),
        )?;

        Ok(result)
    }

    pub fn push_to_qbo_api(
        &self,
        date_from: Option<&str>,
        date_to: Option<&str>,
    ) -> LedgerResult<QboSyncResult> {
        let cfg = self.load_qbo_api_config_row()?;
        let realm_id = cfg.realm_id.trim();
        let access_token = cfg.access_token.trim();
        if realm_id.is_empty() || access_token.is_empty() {
            return Err(LedgerError::Validation(
                "QBO realm_id and access_token are required to push to QuickBooks Online"
                    .to_string(),
            ));
        }

        let (accounts, customers, vendors, journal_entries) =
            build_qbo_push_payloads(self, date_from, date_to)?;

        let base = qbo_api_base_url(&cfg.environment);
        let endpoint = |resource: &str| {
            format!(
                "{base}/v3/company/{}/{resource}?minorversion={QBO_MINOR_VERSION}",
                url_encode(realm_id)
            )
        };

        let mut warnings: Vec<String> = Vec::new();
        let mut accounts_synced = 0usize;
        let mut customers_synced = 0usize;
        let mut vendors_synced = 0usize;
        let mut journal_entries_synced = 0usize;

        // Track remote QBO Account Ids keyed by lowercased Name so pushed JEs reference valid IDs.
        let mut remote_acct_id_by_name: HashMap<String, String> = HashMap::new();
        let acct_url = endpoint("account");
        for payload in &accounts {
            let name = payload
                .get("Name")
                .and_then(Value::as_str)
                .unwrap_or("Account");
            match qbo_http_post_json(&acct_url, access_token, payload) {
                Ok(resp) => {
                    if let Some(id) = resp
                        .get("Account")
                        .and_then(|a| a.get("Id"))
                        .and_then(Value::as_str)
                    {
                        remote_acct_id_by_name.insert(name.to_ascii_lowercase(), id.to_string());
                    }
                    accounts_synced += 1;
                }
                Err(e) => warnings.push(format!("Failed pushing Account '{name}': {e}")),
            }
        }

        let cust_url = endpoint("customer");
        for payload in &customers {
            let name = payload
                .get("DisplayName")
                .and_then(Value::as_str)
                .unwrap_or("Customer");
            match qbo_http_post_json(&cust_url, access_token, payload) {
                Ok(_) => customers_synced += 1,
                Err(e) => warnings.push(format!("Failed pushing Customer '{name}': {e}")),
            }
        }

        let vend_url = endpoint("vendor");
        for payload in &vendors {
            let name = payload
                .get("DisplayName")
                .and_then(Value::as_str)
                .unwrap_or("Vendor");
            match qbo_http_post_json(&vend_url, access_token, payload) {
                Ok(_) => vendors_synced += 1,
                Err(e) => warnings.push(format!("Failed pushing Vendor '{name}': {e}")),
            }
        }

        let je_url = endpoint("journalentry");
        for payload in &journal_entries {
            let doc_num = payload
                .get("DocNumber")
                .and_then(Value::as_str)
                .unwrap_or("JE");
            let mut body = payload.clone();
            if let Some(lines) = body.get_mut("Line").and_then(Value::as_array_mut) {
                for line in lines {
                    if let Some(acct_ref) = line
                        .get_mut("JournalEntryLineDetail")
                        .and_then(|d| d.get_mut("AccountRef"))
                        .and_then(Value::as_object_mut)
                    {
                        if let Some(acct_name) = acct_ref.get("name").and_then(Value::as_str) {
                            if let Some(remote_id) =
                                remote_acct_id_by_name.get(&acct_name.to_ascii_lowercase())
                            {
                                acct_ref.insert("value".to_string(), json!(remote_id));
                            }
                        }
                    }
                }
            }
            match qbo_http_post_json(&je_url, access_token, &body) {
                Ok(_) => journal_entries_synced += 1,
                Err(e) => warnings.push(format!("Failed pushing JournalEntry '{doc_num}': {e}")),
            }
        }

        let synced_at = Utc::now().to_rfc3339();
        let _ = self.sqlite.execute(
            "UPDATE qbo_api_config SET last_sync_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![synced_at, QBO_CONFIG_ROW_ID],
        );

        Ok(QboSyncResult {
            direction: "PUSH".to_string(),
            accounts_synced,
            customers_synced,
            vendors_synced,
            items_synced: 0,
            journal_entries_synced,
            warnings,
            synced_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    fn test_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "QBO Sync Test Co".into(),
                legal_name: "QBO Sync Test LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_qbo_config_persistence_masking_and_secret_preservation() {
        let mut storage = test_storage();

        // Initial summary before saving anything
        let empty = storage.get_qbo_api_config_summary().unwrap();
        assert_eq!(empty.environment, "sandbox");
        assert!(!empty.has_credentials);
        assert!(!empty.has_tokens);
        assert_eq!(empty.client_secret_masked, "(none)");
        assert_eq!(empty.access_token_masked, "(none)");
        assert_eq!(empty.refresh_token_masked, "(none)");

        // Save initial credentials & tokens
        let saved = storage
            .save_qbo_api_config(SaveQboApiConfigInput {
                environment: "production".into(),
                realm_id: "9130350123456789".into(),
                client_id: "ABcDeFgHiJkLmNoP".into(),
                client_secret: Some("super_secret_client_9999".into()),
                access_token: Some("eyJhbGciOi_access_1234".into()),
                refresh_token: Some("AB1170000_refresh_5678".into()),
            })
            .unwrap();

        assert_eq!(saved.environment, "production");
        assert_eq!(saved.realm_id, "9130350123456789");
        assert_eq!(saved.client_id, "ABcDeFgHiJkLmNoP");
        assert_eq!(saved.client_secret_masked, "••••••9999");
        assert_eq!(saved.access_token_masked, "••••••1234");
        assert_eq!(saved.refresh_token_masked, "••••••5678");
        assert!(saved.has_credentials);
        assert!(saved.has_tokens);

        // Update with None, empty, and masked secrets: existing secrets must be preserved
        let updated = storage
            .save_qbo_api_config(SaveQboApiConfigInput {
                environment: "sandbox".into(),
                realm_id: "4620816365000000".into(),
                client_id: "ABcDeFgHiJkLmNoP".into(),
                client_secret: None,
                access_token: Some("   ".into()),
                refresh_token: Some("••••••5678".into()),
            })
            .unwrap();

        assert_eq!(updated.environment, "sandbox");
        assert_eq!(updated.realm_id, "4620816365000000");
        assert_eq!(updated.client_secret_masked, "••••••9999");
        assert_eq!(updated.access_token_masked, "••••••1234");
        assert_eq!(updated.refresh_token_masked, "••••••5678");
        assert!(updated.has_credentials);
        assert!(updated.has_tokens);

        // Verify raw stored values stayed intact
        let raw = storage.load_qbo_api_config_row().unwrap();
        assert_eq!(raw.client_secret, "super_secret_client_9999");
        assert_eq!(raw.access_token, "eyJhbGciOi_access_1234");
        assert_eq!(raw.refresh_token, "AB1170000_refresh_5678");
    }

    #[test]
    fn test_build_qbo_authorize_url() {
        let mut storage = test_storage();
        assert!(storage
            .build_qbo_authorize_url("http://localhost:1420/callback", "state-1")
            .is_err());

        storage
            .save_qbo_api_config(SaveQboApiConfigInput {
                environment: "sandbox".into(),
                realm_id: "".into(),
                client_id: "AB_client+id=123".into(),
                client_secret: Some("secret_12345".into()),
                access_token: None,
                refresh_token: None,
            })
            .unwrap();

        let url = storage
            .build_qbo_authorize_url("https://app.example.com/qbo/cb?foo=bar", "csrf token/1")
            .unwrap();
        assert!(url.starts_with("https://appcenter.intuit.com/connect/oauth2?"));
        assert!(url.contains("client_id=AB_client%2Bid%3D123"));
        assert!(url.contains("response_type=code"));
        assert!(url.contains("scope=com.intuit.quickbooks.accounting"));
        assert!(url.contains("redirect_uri=https%3A%2F%2Fapp.example.com%2Fqbo%2Fcb%3Ffoo%3Dbar"));
        assert!(url.contains("state=csrf%20token%2F1"));
    }

    #[test]
    fn test_ingest_qbo_query_payloads_and_idempotency() {
        let mut storage = test_storage();

        let accounts_json = json!({
            "QueryResponse": {
                "Account": [
                    {
                        "Id": "101",
                        "Name": "QBO Reserve Checking",
                        "AcctNum": "1090",
                        "AccountType": "Bank",
                        "AccountSubType": "Checking",
                        "Description": "Imported reserve account"
                    },
                    {
                        "Id": "102",
                        "Name": "QBO Retainer Income",
                        "AcctNum": "4090",
                        "AccountType": "Income",
                        "AccountSubType": "ServiceFeeIncome"
                    }
                ]
            }
        });

        let customers_json = json!({
            "QueryResponse": {
                "Customer": [{
                    "Id": "201",
                    "DisplayName": "Northstar Analytics",
                    "CompanyName": "Northstar Analytics Inc",
                    "PrimaryEmailAddr": { "Address": "ap@northstar.example" },
                    "PrimaryPhone": { "FreeFormNumber": "555-0100" },
                    "BillAddr": {
                        "Line1": "100 Main St",
                        "City": "Austin",
                        "CountrySubDivisionCode": "TX",
                        "PostalCode": "78701"
                    },
                    "SalesTermRef": { "name": "Net 15" }
                }]
            }
        });

        let vendors_json = json!({
            "QueryResponse": {
                "Vendor": [{
                    "Id": "301",
                    "DisplayName": "Cloud Compute Corp",
                    "CompanyName": "Cloud Compute Corp",
                    "PrimaryEmailAddr": { "Address": "billing@cloudcompute.example" },
                    "Vendor1099": true,
                    "TaxIdentifier": "12-3456789",
                    "TermRef": { "name": "Net 30" }
                }]
            }
        });

        let items_json = json!({
            "QueryResponse": {
                "Item": [{
                    "Id": "401",
                    "Name": "Advisory Sprint",
                    "Type": "Service",
                    "Description": "Two-week architecture advisory",
                    "UnitPrice": 2500.50,
                    "PurchaseCost": "400.25"
                }]
            }
        });

        let journal_entries_json = json!({
            "QueryResponse": {
                "JournalEntry": [
                    {
                        "Id": "501",
                        "DocNumber": "QBO-1001",
                        "TxnDate": "2026-11-15",
                        "PrivateNote": "Retainer deposit",
                        "Line": [
                            {
                                "Amount": 1250.75,
                                "DetailType": "JournalEntryLineDetail",
                                "Description": "Deposit received",
                                "JournalEntryLineDetail": {
                                    "PostingType": "Debit",
                                    "AccountRef": { "value": "101", "name": "QBO Reserve Checking" }
                                }
                            },
                            {
                                "Amount": 1250.75,
                                "DetailType": "JournalEntryLineDetail",
                                "Description": "Retainer revenue",
                                "JournalEntryLineDetail": {
                                    "PostingType": "Credit",
                                    "AccountRef": { "value": "102", "name": "QBO Retainer Income" }
                                }
                            }
                        ]
                    },
                    {
                        "Id": "502",
                        "DocNumber": "QBO-BAD",
                        "TxnDate": "2026-11-16",
                        "PrivateNote": "Unbalanced JE",
                        "Line": [
                            {
                                "Amount": 100.00,
                                "DetailType": "JournalEntryLineDetail",
                                "JournalEntryLineDetail": {
                                    "PostingType": "Debit",
                                    "AccountRef": { "value": "101" }
                                }
                            },
                            {
                                "Amount": 90.00,
                                "DetailType": "JournalEntryLineDetail",
                                "JournalEntryLineDetail": {
                                    "PostingType": "Credit",
                                    "AccountRef": { "value": "102" }
                                }
                            }
                        ]
                    }
                ]
            }
        });

        let res1 = ingest_qbo_query_payloads(
            &mut storage,
            Some(&accounts_json),
            Some(&customers_json),
            Some(&vendors_json),
            Some(&items_json),
            Some(&journal_entries_json),
        )
        .unwrap();

        assert_eq!(res1.direction, "PULL");
        assert_eq!(res1.accounts_synced, 2);
        assert_eq!(res1.customers_synced, 1);
        assert_eq!(res1.vendors_synced, 1);
        assert_eq!(res1.items_synced, 1);
        assert_eq!(res1.journal_entries_synced, 1);
        assert_eq!(res1.warnings.len(), 1); // Unbalanced QBO-BAD

        let customers = storage.list_customers().unwrap();
        assert_eq!(customers.len(), 1);
        assert_eq!(customers[0].name, "Northstar Analytics");
        assert_eq!(customers[0].email, "ap@northstar.example");
        assert_eq!(customers[0].terms, "Net 15");

        let vendors = storage.list_vendors().unwrap();
        assert_eq!(vendors.len(), 1);
        assert_eq!(vendors[0].name, "Cloud Compute Corp");
        assert!(vendors[0].is_1099_eligible);

        let items = storage.list_items().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].sales_price_cents, 250_050);
        assert_eq!(items[0].purchase_cost_cents, 40_025);

        let jes = storage.list_journal_entries(None, None).unwrap();
        assert_eq!(jes.len(), 1);
        assert_eq!(jes[0].entry_number, "QBO-1001");
        assert_eq!(jes[0].total_debit_cents, 125_075);

        // Re-ingesting must not duplicate accounts or journal entries
        let res2 = ingest_qbo_query_payloads(
            &mut storage,
            Some(&accounts_json),
            Some(&customers_json),
            Some(&vendors_json),
            Some(&items_json),
            Some(&journal_entries_json),
        )
        .unwrap();
        assert_eq!(res2.accounts_synced, 0);
        assert_eq!(res2.journal_entries_synced, 0);
        assert_eq!(storage.list_journal_entries(None, None).unwrap().len(), 1);
        assert_eq!(storage.list_customers().unwrap().len(), 1);
        assert_eq!(storage.list_vendors().unwrap().len(), 1);
        assert_eq!(storage.list_items().unwrap().len(), 1);
    }

    #[test]
    fn test_build_qbo_push_payloads_and_date_filtering() {
        let mut storage = test_storage();
        let accts = storage.list_accounts_with_balances(false, None).unwrap();
        let checking = accts
            .iter()
            .find(|a| a.account.code == "1000")
            .unwrap()
            .account
            .id
            .clone();
        let revenue = accts
            .iter()
            .find(|a| a.account.code == "4000")
            .unwrap()
            .account
            .id
            .clone();

        storage
            .upsert_customer(
                "Acme Corp",
                "Acme Corporation",
                "billing@acme.example",
                "555-1234",
                "42 Market St",
                "Net 30",
                0,
            )
            .unwrap();
        storage
            .upsert_vendor(
                "Fiber Co",
                "Fiber Co LLC",
                "ar@fiber.example",
                "555-9876",
                "77 Net Blvd",
                "Net 15",
                "98-7654321",
                true,
            )
            .unwrap();

        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-OCT".into()),
                entry_date: "2026-10-15".into(),
                memo: "October sale".into(),
                post_immediately: true,
                source_type: None,
                lines: vec![
                    NewJournalLineInput {
                        account_id: checking.clone(),
                        description: "Cash received".into(),
                        debit_cents: 50_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: revenue.clone(),
                        description: "Service income".into(),
                        debit_cents: 0,
                        credit_cents: 50_000,
                    },
                ],
            })
            .unwrap();

        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-NOV".into()),
                entry_date: "2026-11-20".into(),
                memo: "November sale".into(),
                post_immediately: true,
                source_type: None,
                lines: vec![
                    NewJournalLineInput {
                        account_id: checking,
                        description: "Cash received".into(),
                        debit_cents: 75_550,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: revenue,
                        description: "Service income".into(),
                        debit_cents: 0,
                        credit_cents: 75_550,
                    },
                ],
            })
            .unwrap();

        let (accounts, customers, vendors, jes) =
            build_qbo_push_payloads(&storage, Some("2026-11-01"), Some("2026-11-30")).unwrap();

        assert!(!accounts.is_empty());
        let checking_json = accounts
            .iter()
            .find(|a| a.get("AcctNum").and_then(Value::as_str) == Some("1000"))
            .unwrap();
        assert_eq!(checking_json["AccountType"], "Bank");
        assert_eq!(checking_json["AccountSubType"], "Checking");

        assert_eq!(customers.len(), 1);
        assert_eq!(customers[0]["DisplayName"], "Acme Corp");
        assert_eq!(customers[0]["PrimaryEmailAddr"]["Address"], "billing@acme.example");

        assert_eq!(vendors.len(), 1);
        assert_eq!(vendors[0]["DisplayName"], "Fiber Co");
        assert_eq!(vendors[0]["Vendor1099"], true);
        assert_eq!(vendors[0]["TaxIdentifier"], "98-7654321");

        assert_eq!(jes.len(), 1);
        assert_eq!(jes[0]["DocNumber"], "JE-NOV");
        assert_eq!(jes[0]["TxnDate"], "2026-11-20");
        let lines = jes[0]["Line"].as_array().unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["Amount"], 755.5);
        assert_eq!(lines[0]["DetailType"], "JournalEntryLineDetail");
        assert_eq!(lines[0]["JournalEntryLineDetail"]["PostingType"], "Debit");
        assert_eq!(lines[1]["JournalEntryLineDetail"]["PostingType"], "Credit");
    }
}
