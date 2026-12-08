use crate::LedgerStorage;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use ledger_core::{LedgerError, LedgerResult, Money};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BankSyncAccountLink {
    pub id: String,
    pub connection_id: String,
    pub remote_account_id: String,
    pub remote_account_name: String,
    pub remote_institution: String,
    pub remote_mask: String,
    pub remote_balance_cents: i64,
    pub ledger_account_id: Option<String>,
    pub ledger_account_name: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankSyncConnectionSummary {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub environment: String,
    pub masked_credential: String,
    pub last_synced_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub links: Vec<BankSyncAccountLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectSimpleFinInput {
    pub label: String,
    pub setup_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectPlaidInput {
    pub label: String,
    pub environment: String,
    pub client_id: String,
    pub client_secret: String,
    pub access_token: Option<String>,
    pub public_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankSyncRunResult {
    pub connection_id: String,
    pub provider: String,
    pub accounts_discovered: usize,
    pub accounts_linked: usize,
    pub transactions_fetched: usize,
    pub transactions_inserted: usize,
    pub warnings: Vec<String>,
    pub synced_at: String,
}

pub fn mask_secret(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "(none)".to_string();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 6 {
        return "(configured)".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("••••••{tail}")
}

pub fn parse_simplefin_access_url(access_url: &str) -> LedgerResult<(String, Option<String>)> {
    let trimmed = access_url.trim().trim_end_matches('/');
    let Some(scheme_pos) = trimmed.find("://") else {
        return Err(LedgerError::Validation(
            "SimpleFIN access URL must include scheme (https://)".into(),
        ));
    };
    let scheme = &trimmed[..scheme_pos + 3];
    let rest = &trimmed[scheme_pos + 3..];
    let path_split = rest.find('/').unwrap_or(rest.len());
    let authority = &rest[..path_split];
    let tail = &rest[path_split..];

    if let Some(at_pos) = authority.rfind('@') {
        let userinfo = &authority[..at_pos];
        let host = &authority[at_pos + 1..];
        if host.is_empty() {
            return Err(LedgerError::Validation(
                "Invalid SimpleFIN access URL host".into(),
            ));
        }
        let clean_url = format!("{scheme}{host}{tail}");
        let encoded = STANDARD.encode(userinfo.as_bytes());
        Ok((clean_url, Some(format!("Basic {encoded}"))))
    } else {
        Ok((trimmed.to_string(), None))
    }
}

fn plaid_base_url(env: &str) -> &'static str {
    match env.trim().to_lowercase().as_str() {
        "sandbox" => "https://sandbox.plaid.com",
        "development" => "https://development.plaid.com",
        _ => "https://production.plaid.com",
    }
}

fn http_post_json(url: &str, payload: &Value) -> LedgerResult<Value> {
    let body = serde_json::to_string(payload).map_err(db_err)?;
    let resp = ureq::post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(body.as_str())
        .map_err(|e| LedgerError::Storage(format!("HTTP POST {url} failed: {e}")))?;
    let text = resp
        .into_body()
        .read_to_string()
        .map_err(|e| LedgerError::Storage(format!("Failed reading response from {url}: {e}")))?;
    serde_json::from_str::<Value>(&text)
        .map_err(|e| LedgerError::Storage(format!("Invalid JSON response from {url}: {e}")))
}

fn http_get_text(url: &str, auth_header: Option<&str>) -> LedgerResult<String> {
    let req = ureq::get(url).header("Accept", "application/json");
    let req = if let Some(auth) = auth_header {
        req.header("Authorization", auth)
    } else {
        req
    };
    let resp = req
        .call()
        .map_err(|e| LedgerError::Storage(format!("HTTP GET {url} failed: {e}")))?;
    resp.into_body()
        .read_to_string()
        .map_err(|e| LedgerError::Storage(format!("Failed reading response from {url}: {e}")))
}

impl LedgerStorage {
    pub fn list_bank_sync_connections(&self) -> LedgerResult<Vec<BankSyncConnectionSummary>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, provider, label, environment, access_url, client_id,
                        last_synced_at, last_error, created_at
                 FROM bank_sync_connections
                 ORDER BY created_at DESC",
            )
            .map_err(db_err)?;

        let conns = stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let provider: String = r.get(1)?;
                let label: String = r.get(2)?;
                let environment: String = r.get(3)?;
                let access_url: String = r.get(4)?;
                let client_id: String = r.get(5)?;
                let masked = if provider == "SIMPLEFIN" {
                    mask_secret(&access_url)
                } else {
                    mask_secret(&client_id)
                };
                Ok((
                    id,
                    provider,
                    label,
                    environment,
                    masked,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, String>(8)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut link_stmt = self
            .sqlite
            .prepare(
                "SELECT l.id, l.connection_id, l.remote_account_id, l.remote_account_name,
                        l.remote_institution, l.remote_mask, l.remote_balance_cents,
                        l.ledger_account_id, a.name, l.updated_at
                 FROM bank_sync_account_links l
                 LEFT JOIN accounts a ON a.id = l.ledger_account_id
                 ORDER BY l.remote_institution ASC, l.remote_account_name ASC",
            )
            .map_err(db_err)?;

        let all_links = link_stmt
            .query_map([], |r| {
                Ok(BankSyncAccountLink {
                    id: r.get(0)?,
                    connection_id: r.get(1)?,
                    remote_account_id: r.get(2)?,
                    remote_account_name: r.get(3)?,
                    remote_institution: r.get(4)?,
                    remote_mask: r.get(5)?,
                    remote_balance_cents: r.get(6)?,
                    ledger_account_id: r.get(7)?,
                    ledger_account_name: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut links_by_conn: HashMap<String, Vec<BankSyncAccountLink>> = HashMap::new();
        for l in all_links {
            links_by_conn
                .entry(l.connection_id.clone())
                .or_default()
                .push(l);
        }

        let mut out = Vec::with_capacity(conns.len());
        for (
            id,
            provider,
            label,
            environment,
            masked_credential,
            last_synced_at,
            last_error,
            created_at,
        ) in conns
        {
            let links = links_by_conn.remove(&id).unwrap_or_default();
            out.push(BankSyncConnectionSummary {
                id,
                provider,
                label,
                environment,
                masked_credential,
                last_synced_at,
                last_error,
                created_at,
                links,
            });
        }
        Ok(out)
    }

    pub fn connect_simplefin(
        &mut self,
        input: ConnectSimpleFinInput,
    ) -> LedgerResult<BankSyncConnectionSummary> {
        let token = input.setup_token.trim();
        if token.is_empty() {
            return Err(LedgerError::Validation(
                "SimpleFIN Setup Token or Access URL is required".into(),
            ));
        }

        let access_url = if token.starts_with("https://") {
            token.to_string()
        } else {
            let decoded_bytes = STANDARD.decode(token.as_bytes()).map_err(|_| {
                LedgerError::Validation(
                    "Invalid SimpleFIN Setup Token (expected Base64 token or https:// Access URL)"
                        .into(),
                )
            })?;
            let claim_url = String::from_utf8(decoded_bytes)
                .map_err(|_| LedgerError::Validation("Setup Token is not valid UTF-8".into()))?;
            let claim_url = claim_url.trim();
            if !claim_url.starts_with("https://") {
                return Err(LedgerError::Validation(
                    "Decoded SimpleFIN claim URL must start with https://".into(),
                ));
            }
            let resp = ureq::post(claim_url)
                .send_empty()
                .map_err(|e| {
                    LedgerError::Storage(format!(
                        "Failed claiming SimpleFIN Setup Token (tokens can only be claimed once): {e}"
                    ))
                })?;
            resp.into_body()
                .read_to_string()
                .map_err(|e| LedgerError::Storage(format!("Failed reading SimpleFIN claim: {e}")))?
                .trim()
                .to_string()
        };

        let (clean_url, auth_header) = parse_simplefin_access_url(&access_url)?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let label = if input.label.trim().is_empty() {
            "SimpleFIN Bridge".to_string()
        } else {
            input.label.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO bank_sync_connections (
                    id, provider, label, environment, access_url, created_at
                 ) VALUES (?1, 'SIMPLEFIN', ?2, 'production', ?3, ?4)",
                params![id, label, access_url, now],
            )
            .map_err(db_err)?;

        let accounts_url = format!("{clean_url}/accounts?balances-only=1");
        if let Ok(json_body) = http_get_text(&accounts_url, auth_header.as_deref()) {
            let _ = self.ingest_simplefin_payload(&id, &json_body);
        }

        Self::record_audit(
            &self.sqlite,
            "CONNECT_SIMPLEFIN",
            "BANK_SYNC",
            &id,
            &format!("Connected SimpleFIN Bridge '{label}'"),
        )?;

        self.list_bank_sync_connections()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| LedgerError::NotFound("Connection missing after insert".into()))
    }

    pub fn connect_plaid(
        &mut self,
        input: ConnectPlaidInput,
    ) -> LedgerResult<BankSyncConnectionSummary> {
        let client_id = input.client_id.trim();
        let client_secret = input.client_secret.trim();
        if client_id.is_empty() || client_secret.is_empty() {
            return Err(LedgerError::Validation(
                "Plaid client_id and secret are required".into(),
            ));
        }

        let env = match input.environment.trim().to_lowercase().as_str() {
            "sandbox" => "sandbox",
            "development" => "development",
            _ => "production",
        };
        let base = plaid_base_url(env);

        let access_token = if let Some(tok) = input
            .access_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            tok.to_string()
        } else {
            let public_token = if let Some(pt) = input
                .public_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                pt.to_string()
            } else if env == "sandbox" {
                let sandbox_resp = http_post_json(
                    &format!("{base}/sandbox/public_token/create"),
                    &json!({
                        "client_id": client_id,
                        "secret": client_secret,
                        "institution_id": "ins_109508",
                        "initial_products": ["transactions"]
                    }),
                )?;
                sandbox_resp
                    .get("public_token")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        LedgerError::Storage(
                            "Plaid sandbox did not return a public_token".into(),
                        )
                    })?
                    .to_string()
            } else {
                return Err(LedgerError::Validation(
                    "Provide either a Plaid access_token or public_token (only Sandbox auto-creates test tokens)".into(),
                ));
            };

            let exchange_resp = http_post_json(
                &format!("{base}/item/public_token/exchange"),
                &json!({
                    "client_id": client_id,
                    "secret": client_secret,
                    "public_token": public_token
                }),
            )?;
            exchange_resp
                .get("access_token")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    LedgerError::Storage("Plaid exchange did not return an access_token".into())
                })?
                .to_string()
        };

        let accounts_resp = http_post_json(
            &format!("{base}/accounts/get"),
            &json!({
                "client_id": client_id,
                "secret": client_secret,
                "access_token": access_token
            }),
        )?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let label = if input.label.trim().is_empty() {
            format!("Plaid ({env})")
        } else {
            input.label.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO bank_sync_connections (
                    id, provider, label, environment, client_id, client_secret, access_token, created_at
                 ) VALUES (?1, 'PLAID', ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, label, env, client_id, client_secret, access_token, now],
            )
            .map_err(db_err)?;

        let _ = self.ingest_plaid_payload(&id, &accounts_resp, None)?;

        Self::record_audit(
            &self.sqlite,
            "CONNECT_PLAID",
            "BANK_SYNC",
            &id,
            &format!("Connected Plaid '{label}' ({env})"),
        )?;

        self.list_bank_sync_connections()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| LedgerError::NotFound("Connection missing after insert".into()))
    }

    pub fn map_bank_sync_account(
        &mut self,
        link_id: &str,
        ledger_account_id: Option<&str>,
    ) -> LedgerResult<BankSyncAccountLink> {
        let acct_opt = ledger_account_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref aid) = acct_opt {
            self.get_account_with_balance(aid)?;
        }
        let now = Utc::now().to_rfc3339();
        let updated = self
            .sqlite
            .execute(
                "UPDATE bank_sync_account_links
                 SET ledger_account_id = ?1, updated_at = ?2
                 WHERE id = ?3",
                params![acct_opt, now, link_id],
            )
            .map_err(db_err)?;
        if updated == 0 {
            return Err(LedgerError::NotFound(format!(
                "Synced account link {link_id} not found"
            )));
        }

        self.sqlite
            .query_row(
                "SELECT l.id, l.connection_id, l.remote_account_id, l.remote_account_name,
                        l.remote_institution, l.remote_mask, l.remote_balance_cents,
                        l.ledger_account_id, a.name, l.updated_at
                 FROM bank_sync_account_links l
                 LEFT JOIN accounts a ON a.id = l.ledger_account_id
                 WHERE l.id = ?1",
                params![link_id],
                |r| {
                    Ok(BankSyncAccountLink {
                        id: r.get(0)?,
                        connection_id: r.get(1)?,
                        remote_account_id: r.get(2)?,
                        remote_account_name: r.get(3)?,
                        remote_institution: r.get(4)?,
                        remote_mask: r.get(5)?,
                        remote_balance_cents: r.get(6)?,
                        ledger_account_id: r.get(7)?,
                        ledger_account_name: r.get(8)?,
                        updated_at: r.get(9)?,
                    })
                },
            )
            .map_err(db_err)
    }

    pub fn sync_bank_connection(
        &mut self,
        connection_id: &str,
        days_back: i64,
    ) -> LedgerResult<BankSyncRunResult> {
        let (provider, env, access_url, client_id, client_secret, access_token): (
            String,
            String,
            String,
            String,
            String,
            String,
        ) = self
            .sqlite
            .query_row(
                "SELECT provider, environment, access_url, client_id, client_secret, access_token
                 FROM bank_sync_connections WHERE id = ?1",
                params![connection_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Connection {connection_id} not found")))?;

        let clamped_days = days_back.clamp(1, 365);
        let outcome = if provider == "SIMPLEFIN" {
            let (clean_url, auth_header) = parse_simplefin_access_url(&access_url)?;
            let start_ts = (Utc::now() - Duration::days(clamped_days)).timestamp();
            let url = format!("{clean_url}/accounts?start-date={start_ts}");
            let body = http_get_text(&url, auth_header.as_deref())?;
            self.ingest_simplefin_payload(connection_id, &body)
        } else {
            let base = plaid_base_url(&env);
            let start_date = (Utc::now() - Duration::days(clamped_days))
                .format("%Y-%m-%d")
                .to_string();
            let end_date = Utc::now().format("%Y-%m-%d").to_string();
            let resp = http_post_json(
                &format!("{base}/transactions/get"),
                &json!({
                    "client_id": client_id,
                    "secret": client_secret,
                    "access_token": access_token,
                    "start_date": start_date,
                    "end_date": end_date,
                    "options": { "count": 500, "offset": 0 }
                }),
            )?;
            self.ingest_plaid_payload(connection_id, &resp, Some(&resp))
        };

        let now = Utc::now().to_rfc3339();
        match outcome {
            Ok(res) => {
                self.sqlite
                    .execute(
                        "UPDATE bank_sync_connections
                         SET last_synced_at = ?1, last_error = NULL
                         WHERE id = ?2",
                        params![now, connection_id],
                    )
                    .map_err(db_err)?;
                Self::record_audit(
                    &self.sqlite,
                    "SYNC_BANK_FEED",
                    "BANK_SYNC",
                    connection_id,
                    &format!(
                        "Synced {} via {} ({} new transactions)",
                        res.accounts_linked, provider, res.transactions_inserted
                    ),
                )?;
                Ok(res)
            }
            Err(err) => {
                let msg = err.to_string();
                let _ = self.sqlite.execute(
                    "UPDATE bank_sync_connections SET last_error = ?1 WHERE id = ?2",
                    params![msg, connection_id],
                );
                Err(err)
            }
        }
    }

    pub fn delete_bank_sync_connection(&mut self, connection_id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute(
                "DELETE FROM bank_sync_connections WHERE id = ?1",
                params![connection_id],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn ingest_simplefin_payload(
        &mut self,
        connection_id: &str,
        json_body: &str,
    ) -> LedgerResult<BankSyncRunResult> {
        let root: Value = serde_json::from_str(json_body)
            .map_err(|e| LedgerError::Validation(format!("Invalid SimpleFIN JSON: {e}")))?;

        let warnings: Vec<String> = root
            .get("errors")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let accounts = root
            .get("accounts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let now = Utc::now().to_rfc3339();
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let mut accounts_linked = 0usize;
        let mut transactions_fetched = 0usize;
        let mut transactions_inserted = 0usize;

        for acct in &accounts {
            let remote_id = acct
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim();
            if remote_id.is_empty() {
                continue;
            }
            let remote_name = acct
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Account")
                .trim();
            let org_name = acct
                .get("org")
                .and_then(|o| o.get("name").or_else(|| o.get("domain")))
                .and_then(Value::as_str)
                .unwrap_or("SimpleFIN Institution");
            let balance_cents = acct
                .get("balance")
                .and_then(|b| {
                    b.as_str()
                        .and_then(|s| Money::parse_decimal(s).ok())
                        .map(|m| m.cents())
                        .or_else(|| b.as_f64().map(|f| (f * 100.0).round() as i64))
                })
                .unwrap_or(0);

            self.sqlite
                .execute(
                    "INSERT INTO bank_sync_account_links (
                        id, connection_id, remote_account_id, remote_account_name,
                        remote_institution, remote_mask, remote_balance_cents, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, ?7)
                    ON CONFLICT(connection_id, remote_account_id) DO UPDATE SET
                        remote_account_name = excluded.remote_account_name,
                        remote_institution = excluded.remote_institution,
                        remote_balance_cents = excluded.remote_balance_cents,
                        updated_at = excluded.updated_at",
                    params![
                        Uuid::new_v4().to_string(),
                        connection_id,
                        remote_id,
                        remote_name,
                        org_name,
                        balance_cents,
                        now
                    ],
                )
                .map_err(db_err)?;

            let ledger_account_id: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT ledger_account_id FROM bank_sync_account_links
                     WHERE connection_id = ?1 AND remote_account_id = ?2",
                    params![connection_id, remote_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .flatten();

            let Some(ledger_acct) = ledger_account_id else {
                continue;
            };
            accounts_linked += 1;

            let txs = acct
                .get("transactions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for tx in txs {
                if tx.get("pending").and_then(Value::as_bool).unwrap_or(false) {
                    continue;
                }
                let tx_id = tx.get("id").and_then(Value::as_str).unwrap_or("").trim();
                if tx_id.is_empty() {
                    continue;
                }
                let amt_cents = tx
                    .get("amount")
                    .and_then(|a| {
                        a.as_str()
                            .and_then(|s| Money::parse_decimal(s).ok())
                            .map(|m| m.cents())
                            .or_else(|| a.as_f64().map(|f| (f * 100.0).round() as i64))
                    })
                    .unwrap_or(0);
                if amt_cents == 0 {
                    continue;
                }
                transactions_fetched += 1;

                let posted_date = tx
                    .get("posted")
                    .and_then(Value::as_i64)
                    .and_then(|ts| DateTime::from_timestamp(ts, 0))
                    .map(|dt| dt.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| today.clone());
                let payee = tx
                    .get("payee")
                    .or_else(|| tx.get("description"))
                    .and_then(Value::as_str)
                    .unwrap_or("Bank Transaction")
                    .trim();
                let memo = tx
                    .get("memo")
                    .or_else(|| tx.get("description"))
                    .and_then(Value::as_str)
                    .unwrap_or(payee)
                    .trim();
                let trn_type = if amt_cents > 0 { "CREDIT" } else { "DEBIT" };
                let fit_id = format!("SFIN-{tx_id}");

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT INTO bank_feed_items (
                            id, bank_account_id, fit_id, posted_date, payee_name, memo,
                            amount_cents, trn_type, status, matched_journal_entry_id,
                            matched_line_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'FOR_REVIEW', NULL, NULL, ?9)
                        ON CONFLICT(bank_account_id, fit_id) DO NOTHING",
                        params![
                            Uuid::new_v4().to_string(),
                            ledger_acct,
                            fit_id,
                            posted_date,
                            payee,
                            memo,
                            amt_cents,
                            trn_type,
                            now
                        ],
                    )
                    .map_err(db_err)?;
                if inserted > 0 {
                    transactions_inserted += 1;
                }
            }
        }

        Ok(BankSyncRunResult {
            connection_id: connection_id.to_string(),
            provider: "SIMPLEFIN".to_string(),
            accounts_discovered: accounts.len(),
            accounts_linked,
            transactions_fetched,
            transactions_inserted,
            warnings,
            synced_at: now,
        })
    }

    pub fn ingest_plaid_payload(
        &mut self,
        connection_id: &str,
        accounts_root: &Value,
        tx_root: Option<&Value>,
    ) -> LedgerResult<BankSyncRunResult> {
        let now = Utc::now().to_rfc3339();
        let accounts = accounts_root
            .get("accounts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut mapped_by_remote: HashMap<String, String> = HashMap::new();
        for acct in &accounts {
            let remote_id = acct
                .get("account_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim();
            if remote_id.is_empty() {
                continue;
            }
            let remote_name = acct
                .get("name")
                .or_else(|| acct.get("official_name"))
                .and_then(Value::as_str)
                .unwrap_or("Plaid Account")
                .trim();
            let mask = acct
                .get("mask")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let balance_cents = acct
                .get("balances")
                .and_then(|b| b.get("current").or_else(|| b.get("available")))
                .and_then(Value::as_f64)
                .map(|f| (f * 100.0).round() as i64)
                .unwrap_or(0);
            let subtype = acct
                .get("subtype")
                .and_then(Value::as_str)
                .unwrap_or("Plaid");

            self.sqlite
                .execute(
                    "INSERT INTO bank_sync_account_links (
                        id, connection_id, remote_account_id, remote_account_name,
                        remote_institution, remote_mask, remote_balance_cents, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                    ON CONFLICT(connection_id, remote_account_id) DO UPDATE SET
                        remote_account_name = excluded.remote_account_name,
                        remote_mask = excluded.remote_mask,
                        remote_balance_cents = excluded.remote_balance_cents,
                        updated_at = excluded.updated_at",
                    params![
                        Uuid::new_v4().to_string(),
                        connection_id,
                        remote_id,
                        remote_name,
                        format!("Plaid ({subtype})"),
                        mask,
                        balance_cents,
                        now
                    ],
                )
                .map_err(db_err)?;

            let ledger_account_id: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT ledger_account_id FROM bank_sync_account_links
                     WHERE connection_id = ?1 AND remote_account_id = ?2",
                    params![connection_id, remote_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .flatten();
            if let Some(lid) = ledger_account_id {
                mapped_by_remote.insert(remote_id.to_string(), lid);
            }
        }

        let mut transactions_fetched = 0usize;
        let mut transactions_inserted = 0usize;
        if let Some(tx_obj) = tx_root {
            let txs = tx_obj
                .get("transactions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for tx in txs {
                if tx.get("pending").and_then(Value::as_bool).unwrap_or(false) {
                    continue;
                }
                let remote_acct = tx
                    .get("account_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let Some(ledger_acct) = mapped_by_remote.get(remote_acct) else {
                    continue;
                };
                let tx_id = tx
                    .get("transaction_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if tx_id.is_empty() {
                    continue;
                }
                // Plaid uses positive values for outflows and negative values for inflows/deposits.
                let raw_amount = tx.get("amount").and_then(Value::as_f64).unwrap_or(0.0);
                let amt_cents = -((raw_amount * 100.0).round() as i64);
                if amt_cents == 0 {
                    continue;
                }
                transactions_fetched += 1;

                let posted_date = tx
                    .get("date")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if posted_date.is_empty() {
                    continue;
                }
                let payee = tx
                    .get("merchant_name")
                    .and_then(Value::as_str)
                    .or_else(|| tx.get("name").and_then(Value::as_str))
                    .unwrap_or("Plaid Transaction")
                    .trim();
                let memo = tx
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(payee)
                    .trim();
                let trn_type = if amt_cents > 0 { "CREDIT" } else { "DEBIT" };
                let fit_id = format!("PLAID-{tx_id}");

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT INTO bank_feed_items (
                            id, bank_account_id, fit_id, posted_date, payee_name, memo,
                            amount_cents, trn_type, status, matched_journal_entry_id,
                            matched_line_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'FOR_REVIEW', NULL, NULL, ?9)
                        ON CONFLICT(bank_account_id, fit_id) DO NOTHING",
                        params![
                            Uuid::new_v4().to_string(),
                            ledger_acct,
                            fit_id,
                            posted_date,
                            payee,
                            memo,
                            amt_cents,
                            trn_type,
                            now
                        ],
                    )
                    .map_err(db_err)?;
                if inserted > 0 {
                    transactions_inserted += 1;
                }
            }
        }

        Ok(BankSyncRunResult {
            connection_id: connection_id.to_string(),
            provider: "PLAID".to_string(),
            accounts_discovered: accounts.len(),
            accounts_linked: mapped_by_remote.len(),
            transactions_fetched,
            transactions_inserted,
            warnings: Vec::new(),
            synced_at: now,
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
                name: "Sync Test Co".into(),
                legal_name: "Sync Test LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_mask_secret_and_simplefin_url_parsing() {
        assert_eq!(mask_secret(""), "(none)");
        assert_eq!(mask_secret("abc"), "(configured)");
        assert_eq!(mask_secret("super_secret_token_9876"), "••••••9876");

        let (clean, auth) =
            parse_simplefin_access_url("https://user1:pass1@beta-bridge.simplefin.org/simplefin/")
                .unwrap();
        assert_eq!(clean, "https://beta-bridge.simplefin.org/simplefin");
        assert!(auth.unwrap().starts_with("Basic "));
    }

    #[test]
    fn test_simplefin_payload_ingestion_and_deduplication() {
        let mut storage = test_storage();
        let checking = storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == "1000")
            .unwrap();

        let conn_id = Uuid::new_v4().to_string();
        storage
            .sqlite
            .execute(
                "INSERT INTO bank_sync_connections (id, provider, label, environment, created_at)
                 VALUES (?1, 'SIMPLEFIN', 'My Bank', 'production', '2026-12-08T00:00:00Z')",
                params![conn_id],
            )
            .unwrap();

        let initial = serde_json::json!({
            "errors": [],
            "accounts": [{
                "id": "ACT-1",
                "name": "Checking Plus",
                "org": { "name": "First National" },
                "balance": "1525.50",
                "transactions": [{
                    "id": "TX-100",
                    "posted": 1765152000,
                    "amount": "-42.75",
                    "description": "CORNER GROCERY",
                    "payee": "Corner Grocery"
                }]
            }]
        })
        .to_string();

        // First ingestion discovers the account before mapping
        let r1 = storage.ingest_simplefin_payload(&conn_id, &initial).unwrap();
        assert_eq!(r1.accounts_discovered, 1);
        assert_eq!(r1.accounts_linked, 0);
        assert_eq!(r1.transactions_inserted, 0);

        let conns = storage.list_bank_sync_connections().unwrap();
        assert_eq!(conns[0].links.len(), 1);
        let link_id = conns[0].links[0].id.clone();

        // Map to Ledger 1000 Checking and re-ingest twice to verify dedupe
        storage
            .map_bank_sync_account(&link_id, Some(&checking.account.id))
            .unwrap();
        let r2 = storage.ingest_simplefin_payload(&conn_id, &initial).unwrap();
        assert_eq!(r2.accounts_linked, 1);
        assert_eq!(r2.transactions_inserted, 1);

        let r3 = storage.ingest_simplefin_payload(&conn_id, &initial).unwrap();
        assert_eq!(r3.transactions_inserted, 0);

        let feed = storage
            .list_bank_feed_items(Some(&checking.account.id))
            .unwrap();
        assert_eq!(feed.len(), 1);
        assert_eq!(feed[0].amount_cents, -4275);
        assert_eq!(feed[0].payee_name, "Corner Grocery");
    }

    #[test]
    fn test_plaid_payload_ingestion_sign_inversion_and_deduplication() {
        let mut storage = test_storage();
        let checking = storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == "1000")
            .unwrap();

        let conn_id = Uuid::new_v4().to_string();
        storage
            .sqlite
            .execute(
                "INSERT INTO bank_sync_connections (id, provider, label, environment, client_id, created_at)
                 VALUES (?1, 'PLAID', 'Plaid Sandbox', 'sandbox', 'cid_123456', '2026-12-08T00:00:00Z')",
                params![conn_id],
            )
            .unwrap();

        let payload = serde_json::json!({
            "accounts": [{
                "account_id": "plaid_acct_1",
                "name": "Plaid Checking",
                "mask": "0000",
                "subtype": "checking",
                "balances": { "current": 2500.00 }
            }],
            "transactions": [
                {
                    "account_id": "plaid_acct_1",
                    "transaction_id": "ptx_1",
                    "amount": 18.50,
                    "date": "2026-12-05",
                    "name": "BLUE BOTTLE COFFEE",
                    "merchant_name": "Blue Bottle",
                    "pending": false
                },
                {
                    "account_id": "plaid_acct_1",
                    "transaction_id": "ptx_2",
                    "amount": -1200.00,
                    "date": "2026-12-06",
                    "name": "PAYROLL DIRECT DEPOSIT",
                    "pending": false
                },
                {
                    "account_id": "plaid_acct_1",
                    "transaction_id": "ptx_pending",
                    "amount": 9.99,
                    "date": "2026-12-07",
                    "name": "PENDING HOLD",
                    "pending": true
                }
            ]
        });

        let r1 = storage
            .ingest_plaid_payload(&conn_id, &payload, None)
            .unwrap();
        assert_eq!(r1.accounts_discovered, 1);
        let link_id = storage.list_bank_sync_connections().unwrap()[0].links[0]
            .id
            .clone();
        storage
            .map_bank_sync_account(&link_id, Some(&checking.account.id))
            .unwrap();

        let r2 = storage
            .ingest_plaid_payload(&conn_id, &payload, Some(&payload))
            .unwrap();
        assert_eq!(r2.transactions_fetched, 2);
        assert_eq!(r2.transactions_inserted, 2);

        let r3 = storage
            .ingest_plaid_payload(&conn_id, &payload, Some(&payload))
            .unwrap();
        assert_eq!(r3.transactions_inserted, 0);

        let feed = storage
            .list_bank_feed_items(Some(&checking.account.id))
            .unwrap();
        assert_eq!(feed.len(), 2);
        let coffee = feed.iter().find(|i| i.payee_name == "Blue Bottle").unwrap();
        assert_eq!(coffee.amount_cents, -1850);
        let deposit = feed
            .iter()
            .find(|i| i.payee_name == "PAYROLL DIRECT DEPOSIT")
            .unwrap();
        assert_eq!(deposit.amount_cents, 120_000);
    }
}
