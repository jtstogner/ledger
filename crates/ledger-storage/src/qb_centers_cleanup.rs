use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, AccountingBasis, LedgerError, LedgerResult, NewJournalEntryInput,
    NewJournalLineInput, NormalBalance, ReportEngine, StatementAccountRow,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::str::FromStr;
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

fn round_pct(numerator: i64, denominator: i64) -> Option<f64> {
    if denominator == 0 {
        None
    } else {
        Some(((numerator as f64 / denominator as f64) * 10_000.0).round() / 100.0)
    }
}

fn round_change_pct(current: i64, prior: i64) -> Option<f64> {
    if prior == 0 {
        None
    } else {
        let change = current - prior;
        Some(((change as f64 / prior.abs() as f64) * 10_000.0).round() / 100.0)
    }
}

fn normalize_opt_date(date_opt: Option<&str>) -> LedgerResult<Option<String>> {
    match date_opt {
        Some(s) if !s.trim().is_empty() => {
            validate_iso_date(s)?;
            Ok(Some(s.trim().to_string()))
        }
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Public DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickZoomLine {
    pub entry_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub source_type: String,
    pub status: String,
    pub memo: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub running_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickZoomDrilldownReport {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    pub ending_balance_cents: i64,
    pub rows: Vec<QuickZoomLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparativeReportRow {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub section: String,
    pub current_cents: i64,
    pub prior_cents: i64,
    pub change_cents: i64,
    pub change_pct: Option<f64>,
    pub pct_of_income: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparativeFinancialReport {
    pub report_type: String,
    pub current_label: String,
    pub prior_label: String,
    pub current_total_cents: i64,
    pub prior_total_cents: i64,
    pub rows: Vec<ComparativeReportRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomReportTemplate {
    pub id: String,
    pub name: String,
    pub report_type: String,
    pub config_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveCustomReportTemplateInput {
    pub id: Option<String>,
    pub name: String,
    pub report_type: String,
    pub config_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityCrmNote {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub note_type: String,
    pub body: String,
    pub due_date: Option<String>,
    pub completed: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewEntityCrmNoteInput {
    pub entity_type: String,
    pub entity_id: String,
    pub note_type: String,
    pub body: String,
    pub due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityCenterTxnRow {
    pub id: String,
    pub doc_type: String,
    pub doc_number: String,
    pub txn_date: String,
    pub amount_cents: i64,
    pub open_balance_cents: i64,
    pub status: String,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityCenterDossier {
    pub entity_type: String,
    pub entity_id: String,
    pub display_name: String,
    pub subtitle: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub open_balance_cents: i64,
    pub transactions: Vec<EntityCenterTxnRow>,
    pub notes: Vec<EntityCrmNote>,
    pub attachments_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchEnterRow {
    pub txn_date: String,
    pub doc_number: String,
    pub counterparty: String,
    pub primary_account_id: String,
    pub offset_account_id: String,
    pub amount_cents: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchEnterInput {
    pub txn_type: String,
    pub rows: Vec<BatchEnterRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchEnterResult {
    pub created_count: usize,
    pub created_entry_ids: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdrCheckItem {
    pub code: String,
    pub severity: String,
    pub title: String,
    pub count: usize,
    pub amount_cents: i64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientDataReviewReport {
    pub as_of_date: String,
    pub checks: Vec<CdrCheckItem>,
    pub total_issues: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkCleanupResult {
    pub affected_count: usize,
    pub total_amount_cents: i64,
    pub journal_entry_ids: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoidedDeletedRow {
    pub id: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub actor: String,
    pub timestamp: String,
    pub diff_json: Option<String>,
}

// ---------------------------------------------------------------------------
// LedgerStorage Implementation
// ---------------------------------------------------------------------------

impl LedgerStorage {
    fn ensure_centers_cleanup_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS entity_crm_notes (
                    id TEXT PRIMARY KEY,
                    entity_type TEXT NOT NULL,
                    entity_id TEXT NOT NULL,
                    note_type TEXT NOT NULL,
                    body TEXT NOT NULL,
                    due_date TEXT,
                    completed INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_entity_crm_notes_entity
                    ON entity_crm_notes(entity_type, entity_id);
                CREATE TABLE IF NOT EXISTS custom_report_templates (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    report_type TEXT NOT NULL,
                    config_json TEXT NOT NULL DEFAULT '{}',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );",
            )
            .map_err(db_err)?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 1. QuickZoom Drill-Down
    // -----------------------------------------------------------------------

    pub fn get_account_drilldown_transactions(
        &self,
        account_id: &str,
        date_from: Option<&str>,
        date_to: Option<&str>,
    ) -> LedgerResult<QuickZoomDrilldownReport> {
        let acct_id = account_id.trim();
        let (found_id, account_code, account_name, normal_balance_str): (
            String,
            String,
            String,
            String,
        ) = self
            .sqlite
            .query_row(
                "SELECT id, code, name, normal_balance FROM accounts WHERE id = ?1",
                params![acct_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Account '{}' not found", acct_id)))?;

        let normal_balance =
            NormalBalance::from_str(&normal_balance_str).unwrap_or(NormalBalance::Debit);
        let start = normalize_opt_date(date_from)?;
        let end = normalize_opt_date(date_to)?;

        // Opening balance strictly prior to `start`
        let opening_balance_cents = if let Some(ref s) = start {
            let (prior_dr, prior_cr): (i64, i64) = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(jl.debit_cents), 0), COALESCE(SUM(jl.credit_cents), 0)
                     FROM journal_lines jl
                     JOIN journal_entries je ON je.id = jl.journal_entry_id
                     WHERE jl.account_id = ?1
                       AND je.status = 'POSTED'
                       AND je.entry_date < ?2",
                    params![found_id, s],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(db_err)?;
            normal_balance.compute_balance(prior_dr, prior_cr)
        } else {
            0
        };

        let start_bound = start.as_deref().unwrap_or("0000-01-01");
        let end_bound = end.as_deref().unwrap_or("9999-12-31");

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT je.id, je.entry_number, je.entry_date, je.source_type, je.status,
                        je.memo, jl.description, jl.debit_cents, jl.credit_cents
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 WHERE jl.account_id = ?1
                   AND je.status = 'POSTED'
                   AND je.entry_date >= ?2
                   AND je.entry_date <= ?3
                 ORDER BY je.entry_date ASC, je.entry_number ASC, jl.line_number ASC",
            )
            .map_err(db_err)?;

        let mut running = opening_balance_cents;
        let mut total_debit_cents = 0i64;
        let mut total_credit_cents = 0i64;

        let mapped = stmt
            .query_map(params![found_id, start_bound, end_bound], |r| {
                let je_memo: String = r.get(5)?;
                let line_desc: String = r.get(6)?;
                let debit_cents: i64 = r.get(7)?;
                let credit_cents: i64 = r.get(8)?;

                let memo = if line_desc.trim().is_empty() {
                    je_memo
                } else if je_memo.trim().is_empty() || line_desc.trim() == je_memo.trim() {
                    line_desc
                } else {
                    format!("{} — {}", je_memo.trim(), line_desc.trim())
                };

                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    memo,
                    debit_cents,
                    credit_cents,
                ))
            })
            .map_err(db_err)?;

        let mut rows = Vec::new();
        for item in mapped {
            let (
                entry_id,
                entry_number,
                entry_date,
                source_type,
                status,
                memo,
                debit_cents,
                credit_cents,
            ) = item.map_err(db_err)?;
            total_debit_cents += debit_cents;
            total_credit_cents += credit_cents;
            running += normal_balance.compute_balance(debit_cents, credit_cents);
            rows.push(QuickZoomLine {
                entry_id,
                entry_number,
                entry_date,
                source_type,
                status,
                memo,
                debit_cents,
                credit_cents,
                running_balance_cents: running,
            });
        }

        Ok(QuickZoomDrilldownReport {
            account_id: found_id,
            account_code,
            account_name,
            total_debit_cents,
            total_credit_cents,
            ending_balance_cents: running,
            rows,
        })
    }

    // -----------------------------------------------------------------------
    // 2. Comparative Financial Reports (P&L / Balance Sheet)
    // -----------------------------------------------------------------------

    pub fn get_comparative_financial_report(
        &self,
        report_type: &str,
        current_from: &str,
        current_to: &str,
        prior_from: &str,
        prior_to: &str,
    ) -> LedgerResult<ComparativeFinancialReport> {
        let rt = report_type.trim().to_uppercase();
        let canonical = match rt.as_str() {
            "PNL" | "PROFIT_AND_LOSS" | "INCOME_STATEMENT" => "PNL",
            "BALANCE_SHEET" | "BS" => "BALANCE_SHEET",
            other => {
                return Err(LedgerError::Validation(format!(
                    "Unsupported comparative report_type '{}' (expected 'PNL' or 'BALANCE_SHEET')",
                    other
                )));
            }
        };

        validate_iso_date(current_to)?;
        validate_iso_date(prior_to)?;

        if canonical == "PNL" {
            validate_iso_date(current_from)?;
            validate_iso_date(prior_from)?;

            let cur = self.get_profit_and_loss(
                current_from,
                current_to,
                AccountingBasis::Accrual,
                ReportEngine::Sqlite,
            )?;
            let pri = self.get_profit_and_loss(
                prior_from,
                prior_to,
                AccountingBasis::Accrual,
                ReportEngine::Sqlite,
            )?;

            let mut merged: BTreeMap<(u8, String, String), (String, String, String, String, i64, i64)> =
                BTreeMap::new();

            let mut add_slice = |rows: &[StatementAccountRow],
                                 section: &str,
                                 order: u8,
                                 is_current: bool| {
                for r in rows {
                    let key = (order, r.account_code.clone(), r.account_id.clone());
                    let entry = merged.entry(key).or_insert_with(|| {
                        (
                            r.account_id.clone(),
                            r.account_code.clone(),
                            r.account_name.clone(),
                            section.to_string(),
                            0,
                            0,
                        )
                    });
                    if is_current {
                        entry.4 += r.amount_cents;
                    } else {
                        entry.5 += r.amount_cents;
                    }
                }
            };

            add_slice(&cur.income_rows, "INCOME", 1, true);
            add_slice(&pri.income_rows, "INCOME", 1, false);
            add_slice(&cur.cogs_rows, "COGS", 2, true);
            add_slice(&pri.cogs_rows, "COGS", 2, false);
            add_slice(&cur.expense_rows, "EXPENSE", 3, true);
            add_slice(&pri.expense_rows, "EXPENSE", 3, false);
            add_slice(&cur.other_income_rows, "OTHER_INCOME", 4, true);
            add_slice(&pri.other_income_rows, "OTHER_INCOME", 4, false);
            add_slice(&cur.other_expense_rows, "OTHER_EXPENSE", 5, true);
            add_slice(&pri.other_expense_rows, "OTHER_EXPENSE", 5, false);

            let total_income_cur = cur.total_income_cents;
            let rows = merged
                .into_values()
                .map(|(account_id, account_code, account_name, section, current_cents, prior_cents)| {
                    let change_cents = current_cents - prior_cents;
                    ComparativeReportRow {
                        account_id,
                        account_code,
                        account_name,
                        section,
                        current_cents,
                        prior_cents,
                        change_cents,
                        change_pct: round_change_pct(current_cents, prior_cents),
                        pct_of_income: round_pct(current_cents, total_income_cur),
                    }
                })
                .collect();

            Ok(ComparativeFinancialReport {
                report_type: "PNL".to_string(),
                current_label: format!("{} to {}", current_from.trim(), current_to.trim()),
                prior_label: format!("{} to {}", prior_from.trim(), prior_to.trim()),
                current_total_cents: cur.net_income_cents,
                prior_total_cents: pri.net_income_cents,
                rows,
            })
        } else {
            let cur = self.get_balance_sheet(
                current_to,
                AccountingBasis::Accrual,
                ReportEngine::Sqlite,
            )?;
            let pri = self.get_balance_sheet(
                prior_to,
                AccountingBasis::Accrual,
                ReportEngine::Sqlite,
            )?;

            let mut merged: BTreeMap<(u8, String, String), (String, String, String, String, i64, i64)> =
                BTreeMap::new();

            let mut add_slice = |rows: &[StatementAccountRow],
                                 section: &str,
                                 order: u8,
                                 is_current: bool| {
                for r in rows {
                    let key = (order, r.account_code.clone(), r.account_id.clone());
                    let entry = merged.entry(key).or_insert_with(|| {
                        (
                            r.account_id.clone(),
                            r.account_code.clone(),
                            r.account_name.clone(),
                            section.to_string(),
                            0,
                            0,
                        )
                    });
                    if is_current {
                        entry.4 += r.amount_cents;
                    } else {
                        entry.5 += r.amount_cents;
                    }
                }
            };

            add_slice(&cur.current_asset_rows, "CURRENT_ASSET", 1, true);
            add_slice(&pri.current_asset_rows, "CURRENT_ASSET", 1, false);
            add_slice(&cur.fixed_asset_rows, "FIXED_ASSET", 2, true);
            add_slice(&pri.fixed_asset_rows, "FIXED_ASSET", 2, false);
            add_slice(&cur.other_asset_rows, "OTHER_ASSET", 3, true);
            add_slice(&pri.other_asset_rows, "OTHER_ASSET", 3, false);
            add_slice(&cur.current_liability_rows, "CURRENT_LIABILITY", 4, true);
            add_slice(&pri.current_liability_rows, "CURRENT_LIABILITY", 4, false);
            add_slice(&cur.long_term_liability_rows, "LONG_TERM_LIABILITY", 5, true);
            add_slice(&pri.long_term_liability_rows, "LONG_TERM_LIABILITY", 5, false);
            add_slice(&cur.equity_rows, "EQUITY", 6, true);
            add_slice(&pri.equity_rows, "EQUITY", 6, false);

            if cur.prior_retained_earnings_cents != 0 || pri.prior_retained_earnings_cents != 0 {
                merged.insert(
                    (7, "RE-PRIOR".to_string(), "synthetic-prior-re".to_string()),
                    (
                        "synthetic-prior-re".to_string(),
                        "RE-PRIOR".to_string(),
                        "Prior Retained Earnings".to_string(),
                        "EQUITY".to_string(),
                        cur.prior_retained_earnings_cents,
                        pri.prior_retained_earnings_cents,
                    ),
                );
            }
            if cur.net_income_ytd_cents != 0 || pri.net_income_ytd_cents != 0 {
                merged.insert(
                    (8, "NI-YTD".to_string(), "synthetic-ytd-ni".to_string()),
                    (
                        "synthetic-ytd-ni".to_string(),
                        "NI-YTD".to_string(),
                        "Net Income (YTD)".to_string(),
                        "EQUITY".to_string(),
                        cur.net_income_ytd_cents,
                        pri.net_income_ytd_cents,
                    ),
                );
            }

            let rows = merged
                .into_values()
                .map(|(account_id, account_code, account_name, section, current_cents, prior_cents)| {
                    ComparativeReportRow {
                        account_id,
                        account_code,
                        account_name,
                        section,
                        current_cents,
                        prior_cents,
                        change_cents: current_cents - prior_cents,
                        change_pct: round_change_pct(current_cents, prior_cents),
                        pct_of_income: None,
                    }
                })
                .collect();

            Ok(ComparativeFinancialReport {
                report_type: "BALANCE_SHEET".to_string(),
                current_label: format!("As of {}", current_to.trim()),
                prior_label: format!("As of {}", prior_to.trim()),
                current_total_cents: cur.total_assets_cents,
                prior_total_cents: pri.total_assets_cents,
                rows,
            })
        }
    }

    // -----------------------------------------------------------------------
    // 3. Custom Report Templates CRUD
    // -----------------------------------------------------------------------

    pub fn list_custom_report_templates(&self) -> LedgerResult<Vec<CustomReportTemplate>> {
        self.ensure_centers_cleanup_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, report_type, config_json, created_at, updated_at
                 FROM custom_report_templates
                 ORDER BY updated_at DESC, name ASC",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok(CustomReportTemplate {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    report_type: r.get(2)?,
                    config_json: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn save_custom_report_template(
        &mut self,
        input: SaveCustomReportTemplateInput,
    ) -> LedgerResult<CustomReportTemplate> {
        self.ensure_centers_cleanup_tables()?;
        let name = input.name.trim();
        let report_type = input.report_type.trim().to_uppercase();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Report template name cannot be empty".into(),
            ));
        }
        if report_type.is_empty() {
            return Err(LedgerError::Validation(
                "Report template report_type cannot be empty".into(),
            ));
        }
        let cfg = if input.config_json.trim().is_empty() {
            "{}".to_string()
        } else {
            serde_json::from_str::<serde_json::Value>(input.config_json.trim()).map_err(|e| {
                LedgerError::Validation(format!("Invalid config_json: {}", e))
            })?;
            input.config_json.trim().to_string()
        };

        let now = Utc::now().to_rfc3339();
        let target_id = if let Some(ref existing_id) = input.id {
            let trimmed = existing_id.trim();
            if !trimmed.is_empty() {
                let updated = self
                    .sqlite
                    .execute(
                        "UPDATE custom_report_templates
                         SET name = ?1, report_type = ?2, config_json = ?3, updated_at = ?4
                         WHERE id = ?5",
                        params![name, report_type, cfg, now, trimmed],
                    )
                    .map_err(db_err)?;
                if updated == 0 {
                    self.sqlite
                        .execute(
                            "INSERT INTO custom_report_templates (id, name, report_type, config_json, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                            params![trimmed, name, report_type, cfg, now, now],
                        )
                        .map_err(db_err)?;
                }
                trimmed.to_string()
            } else {
                let id = Uuid::new_v4().to_string();
                self.sqlite
                    .execute(
                        "INSERT INTO custom_report_templates (id, name, report_type, config_json, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![id, name, report_type, cfg, now, now],
                    )
                    .map_err(db_err)?;
                id
            }
        } else {
            let id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO custom_report_templates (id, name, report_type, config_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![id, name, report_type, cfg, now, now],
                )
                .map_err(db_err)?;
            id
        };

        Self::record_audit(
            &self.sqlite,
            "CUSTOM_REPORT_TEMPLATE_SAVED",
            "REPORT_TEMPLATE",
            &target_id,
            &format!("Saved custom report template '{}' ({})", name, report_type),
        )?;

        self.sqlite
            .query_row(
                "SELECT id, name, report_type, config_json, created_at, updated_at
                 FROM custom_report_templates WHERE id = ?1",
                params![target_id],
                |r| {
                    Ok(CustomReportTemplate {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        report_type: r.get(2)?,
                        config_json: r.get(3)?,
                        created_at: r.get(4)?,
                        updated_at: r.get(5)?,
                    })
                },
            )
            .map_err(db_err)
    }

    pub fn delete_custom_report_template(&mut self, id: &str) -> LedgerResult<()> {
        self.ensure_centers_cleanup_tables()?;
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM custom_report_templates WHERE id = ?1",
                params![id.trim()],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "Custom report template '{}' not found",
                id
            )));
        }
        Self::record_audit(
            &self.sqlite,
            "CUSTOM_REPORT_TEMPLATE_DELETED",
            "REPORT_TEMPLATE",
            id.trim(),
            &format!("Deleted custom report template {}", id.trim()),
        )?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 4. Split-Pane Entity Centers (Customer / Vendor / Employee CRM & To-Dos)
    // -----------------------------------------------------------------------

    pub fn get_entity_center_dossier(
        &self,
        entity_type: &str,
        entity_id: &str,
    ) -> LedgerResult<EntityCenterDossier> {
        self.ensure_centers_cleanup_tables()?;
        let etype = entity_type.trim().to_uppercase();
        let eid = entity_id.trim();
        let mut transactions = Vec::new();
        let (display_name, subtitle, email, phone, address, open_balance_cents) = match etype
            .as_str()
        {
            "CUSTOMER" => {
                let (name, company_name, email, phone, address, terms): (
                    String,
                    String,
                    String,
                    String,
                    String,
                    String,
                ) = self
                    .sqlite
                    .query_row(
                        "SELECT name, company_name, email, phone, billing_address, terms
                         FROM customers WHERE id = ?1",
                        params![eid],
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
                    .ok_or_else(|| LedgerError::NotFound(format!("Customer '{}' not found", eid)))?;

                let mut inv_bal = 0i64;
                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, invoice_number, invoice_date, total_cents, balance_due_cents, status, memo
                             FROM invoices WHERE customer_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "INVOICE".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: r.get(4)?,
                                status: r.get(5)?,
                                memo: r.get(6)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        let t = row.map_err(db_err)?;
                        if t.status == "OPEN" || t.status == "PARTIAL" {
                            inv_bal += t.open_balance_cents;
                        }
                        transactions.push(t);
                    }
                }

                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, payment_number, payment_date, total_amount_cents, memo
                             FROM customer_payments WHERE customer_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "PAYMENT".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: 0,
                                status: "POSTED".to_string(),
                                memo: r.get(4)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        transactions.push(row.map_err(db_err)?);
                    }
                }

                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, estimate_number, estimate_date, total_cents, status, memo
                             FROM estimates WHERE customer_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "ESTIMATE".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: 0,
                                status: r.get(4)?,
                                memo: r.get(5)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        transactions.push(row.map_err(db_err)?);
                    }
                }

                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, receipt_number, receipt_date, total_cents, memo
                             FROM sales_receipts WHERE customer_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "SALES_RECEIPT".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: 0,
                                status: "PAID".to_string(),
                                memo: r.get(4)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        transactions.push(row.map_err(db_err)?);
                    }
                }

                let mut credit_bal = 0i64;
                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, credit_memo_number, credit_date, total_cents, remaining_credit_cents, status, memo
                             FROM credit_memos WHERE customer_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "CREDIT_MEMO".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: r.get(4)?,
                                status: r.get(5)?,
                                memo: r.get(6)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        let t = row.map_err(db_err)?;
                        if t.status == "OPEN" {
                            credit_bal += t.open_balance_cents;
                        }
                        transactions.push(t);
                    }
                }

                let subtitle = if company_name.trim().is_empty() {
                    terms
                } else {
                    format!("{} · {}", company_name.trim(), terms)
                };
                (name, subtitle, email, phone, address, inv_bal - credit_bal)
            }
            "VENDOR" => {
                let (name, company_name, email, phone, address, terms, is_1099): (
                    String,
                    String,
                    String,
                    String,
                    String,
                    String,
                    i64,
                ) = self
                    .sqlite
                    .query_row(
                        "SELECT name, company_name, email, phone, address, terms, is_1099_eligible
                         FROM vendors WHERE id = ?1",
                        params![eid],
                        |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                                r.get(6)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(db_err)?
                    .ok_or_else(|| LedgerError::NotFound(format!("Vendor '{}' not found", eid)))?;

                let mut bill_bal = 0i64;
                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, bill_number, bill_date, total_cents, balance_due_cents, status, memo
                             FROM vendor_bills WHERE vendor_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "BILL".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: r.get(4)?,
                                status: r.get(5)?,
                                memo: r.get(6)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        let t = row.map_err(db_err)?;
                        if t.status == "OPEN" || t.status == "PARTIAL" {
                            bill_bal += t.open_balance_cents;
                        }
                        transactions.push(t);
                    }
                }

                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, disbursement_type, doc_number, disbursement_date, total_cents, memo
                             FROM direct_disbursements WHERE vendor_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: r.get(1)?,
                                doc_number: r.get(2)?,
                                txn_date: r.get(3)?,
                                amount_cents: r.get(4)?,
                                open_balance_cents: 0,
                                status: "POSTED".to_string(),
                                memo: r.get(5)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        transactions.push(row.map_err(db_err)?);
                    }
                }

                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, po_number, po_date, total_cents, status, memo
                             FROM purchase_orders WHERE vendor_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "PO".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: 0,
                                status: r.get(4)?,
                                memo: r.get(5)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        transactions.push(row.map_err(db_err)?);
                    }
                }

                let mut credit_bal = 0i64;
                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, credit_number, credit_date, total_cents, remaining_credit_cents, status, memo
                             FROM vendor_credits WHERE vendor_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "VENDOR_CREDIT".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: r.get(4)?,
                                status: r.get(5)?,
                                memo: r.get(6)?,
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        let t = row.map_err(db_err)?;
                        if t.status == "OPEN" {
                            credit_bal += t.open_balance_cents;
                        }
                        transactions.push(t);
                    }
                }

                let mut parts = Vec::new();
                if !company_name.trim().is_empty() {
                    parts.push(company_name.trim().to_string());
                }
                if !terms.trim().is_empty() {
                    parts.push(terms.trim().to_string());
                }
                if is_1099 != 0 {
                    parts.push("1099-Eligible".to_string());
                }
                (
                    name,
                    parts.join(" · "),
                    email,
                    phone,
                    address,
                    bill_bal - credit_bal,
                )
            }
            "EMPLOYEE" => {
                let (name, email, phone, role_title, comp_type): (
                    String,
                    String,
                    String,
                    String,
                    String,
                ) = self
                    .sqlite
                    .query_row(
                        "SELECT name, email, phone, role_title, compensation_type
                         FROM employees WHERE id = ?1",
                        params![eid],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                    )
                    .optional()
                    .map_err(db_err)?
                    .ok_or_else(|| LedgerError::NotFound(format!("Employee '{}' not found", eid)))?;

                {
                    let mut stmt = self
                        .sqlite
                        .prepare(
                            "SELECT id, check_number, pay_date, gross_pay_cents, net_pay_cents,
                                    pay_period_start, pay_period_end
                             FROM paychecks WHERE employee_id = ?1",
                        )
                        .map_err(db_err)?;
                    let rows = stmt
                        .query_map(params![eid], |r| {
                            let net_cents: i64 = r.get(4)?;
                            let start: String = r.get(5)?;
                            let end: String = r.get(6)?;
                            Ok(EntityCenterTxnRow {
                                id: r.get(0)?,
                                doc_type: "PAYCHECK".to_string(),
                                doc_number: r.get(1)?,
                                txn_date: r.get(2)?,
                                amount_cents: r.get(3)?,
                                open_balance_cents: 0,
                                status: "PAID".to_string(),
                                memo: format!(
                                    "Period {} to {} · Net ${:.2}",
                                    start,
                                    end,
                                    net_cents as f64 / 100.0
                                ),
                            })
                        })
                        .map_err(db_err)?;
                    for row in rows {
                        transactions.push(row.map_err(db_err)?);
                    }
                }

                let subtitle = if role_title.trim().is_empty() {
                    comp_type
                } else {
                    format!("{} · {}", role_title.trim(), comp_type)
                };
                (name, subtitle, email, phone, String::new(), 0)
            }
            other => {
                return Err(LedgerError::Validation(format!(
                    "Unsupported entity_type '{}' (expected 'CUSTOMER', 'VENDOR', or 'EMPLOYEE')",
                    other
                )));
            }
        };

        transactions.sort_by(|a, b| {
            b.txn_date
                .cmp(&a.txn_date)
                .then_with(|| b.doc_number.cmp(&a.doc_number))
        });

        let mut note_stmt = self
            .sqlite
            .prepare(
                "SELECT id, entity_type, entity_id, note_type, body, due_date, completed, created_at
                 FROM entity_crm_notes
                 WHERE UPPER(entity_type) = ?1 AND entity_id = ?2
                 ORDER BY completed ASC, COALESCE(due_date, '9999-12-31') ASC, created_at DESC",
            )
            .map_err(db_err)?;
        let note_rows = note_stmt
            .query_map(params![etype, eid], |r| {
                Ok(EntityCrmNote {
                    id: r.get(0)?,
                    entity_type: r.get(1)?,
                    entity_id: r.get(2)?,
                    note_type: r.get(3)?,
                    body: r.get(4)?,
                    due_date: r.get(5)?,
                    completed: r.get::<_, i64>(6)? != 0,
                    created_at: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        let mut notes = Vec::new();
        for n in note_rows {
            notes.push(n.map_err(db_err)?);
        }

        let attachments_count: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM document_attachments
                 WHERE UPPER(entity_type) = ?1 AND entity_id = ?2",
                params![etype, eid],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        Ok(EntityCenterDossier {
            entity_type: etype,
            entity_id: eid.to_string(),
            display_name,
            subtitle,
            email,
            phone,
            address,
            open_balance_cents,
            transactions,
            notes,
            attachments_count: attachments_count as usize,
        })
    }

    pub fn add_entity_crm_note(
        &mut self,
        input: NewEntityCrmNoteInput,
    ) -> LedgerResult<EntityCrmNote> {
        self.ensure_centers_cleanup_tables()?;
        let etype = input.entity_type.trim().to_uppercase();
        if !matches!(etype.as_str(), "CUSTOMER" | "VENDOR" | "EMPLOYEE") {
            return Err(LedgerError::Validation(format!(
                "Unsupported entity_type '{}' (expected 'CUSTOMER', 'VENDOR', or 'EMPLOYEE')",
                etype
            )));
        }
        let eid = input.entity_id.trim();
        if eid.is_empty() {
            return Err(LedgerError::Validation("entity_id cannot be empty".into()));
        }
        let body = input.body.trim();
        if body.is_empty() {
            return Err(LedgerError::Validation("Note body cannot be empty".into()));
        }
        let note_type = if input.note_type.trim().is_empty() {
            "NOTE".to_string()
        } else {
            input.note_type.trim().to_uppercase()
        };
        let due_date = normalize_opt_date(input.due_date.as_deref())?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO entity_crm_notes (id, entity_type, entity_id, note_type, body, due_date, completed, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
                params![id, etype, eid, note_type, body, due_date, now],
            )
            .map_err(db_err)?;

        Ok(EntityCrmNote {
            id,
            entity_type: etype,
            entity_id: eid.to_string(),
            note_type,
            body: body.to_string(),
            due_date,
            completed: false,
            created_at: now,
        })
    }

    pub fn toggle_entity_todo(&mut self, note_id: &str, completed: bool) -> LedgerResult<()> {
        self.ensure_centers_cleanup_tables()?;
        let affected = self
            .sqlite
            .execute(
                "UPDATE entity_crm_notes SET completed = ?1 WHERE id = ?2",
                params![if completed { 1 } else { 0 }, note_id.trim()],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "CRM note '{}' not found",
                note_id
            )));
        }
        Ok(())
    }

    pub fn delete_entity_crm_note(&mut self, note_id: &str) -> LedgerResult<()> {
        self.ensure_centers_cleanup_tables()?;
        let affected = self
            .sqlite
            .execute(
                "DELETE FROM entity_crm_notes WHERE id = ?1",
                params![note_id.trim()],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(LedgerError::NotFound(format!(
                "CRM note '{}' not found",
                note_id
            )));
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 5. Batch Enter Transactions
    // -----------------------------------------------------------------------

    pub fn batch_enter_transactions(
        &mut self,
        input: BatchEnterInput,
    ) -> LedgerResult<BatchEnterResult> {
        let txn_type = input.txn_type.trim().to_uppercase();
        if !matches!(
            txn_type.as_str(),
            "CHECK" | "DEPOSIT" | "CREDIT_CARD" | "BILL" | "INVOICE" | "JOURNAL_ENTRY"
        ) {
            return Err(LedgerError::Validation(format!(
                "Unsupported batch txn_type '{}' (expected CHECK, DEPOSIT, CREDIT_CARD, BILL, INVOICE, or JOURNAL_ENTRY)",
                txn_type
            )));
        }

        let mut created_entry_ids = Vec::new();
        let mut errors = Vec::new();

        for (idx, row) in input.rows.iter().enumerate() {
            let row_num = idx + 1;
            if let Err(e) = validate_iso_date(&row.txn_date) {
                errors.push(format!("Row {}: {}", row_num, e));
                continue;
            }
            if row.amount_cents <= 0 {
                errors.push(format!(
                    "Row {}: amount_cents must be positive (got {})",
                    row_num, row.amount_cents
                ));
                continue;
            }
            let primary = row.primary_account_id.trim();
            let offset = row.offset_account_id.trim();
            if primary.is_empty() || offset.is_empty() {
                errors.push(format!(
                    "Row {}: both primary_account_id and offset_account_id are required",
                    row_num
                ));
                continue;
            }
            if primary == offset {
                errors.push(format!(
                    "Row {}: primary and offset accounts cannot be the same",
                    row_num
                ));
                continue;
            }

            let (debit_account_id, credit_account_id) = match txn_type.as_str() {
                "CHECK" | "CREDIT_CARD" | "BILL" => (offset, primary),
                "DEPOSIT" | "INVOICE" | "JOURNAL_ENTRY" => (primary, offset),
                _ => unreachable!(),
            };

            let mut desc_parts = Vec::new();
            if !row.doc_number.trim().is_empty() {
                desc_parts.push(row.doc_number.trim().to_string());
            }
            if !row.counterparty.trim().is_empty() {
                desc_parts.push(row.counterparty.trim().to_string());
            }
            if !row.memo.trim().is_empty() {
                desc_parts.push(row.memo.trim().to_string());
            }
            let memo = if desc_parts.is_empty() {
                format!("Batch {}", txn_type)
            } else {
                format!("{} · {}", txn_type, desc_parts.join(" — "))
            };

            let je_input = NewJournalEntryInput {
                entry_number: None,
                entry_date: row.txn_date.trim().to_string(),
                memo: memo.clone(),
                post_immediately: true,
                source_type: Some(txn_type.clone()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: debit_account_id.to_string(),
                        description: memo.clone(),
                        debit_cents: row.amount_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: credit_account_id.to_string(),
                        description: memo,
                        debit_cents: 0,
                        credit_cents: row.amount_cents,
                    },
                ],
            };

            match self.create_journal_entry(je_input) {
                Ok(entry) => created_entry_ids.push(entry.id),
                Err(e) => errors.push(format!("Row {}: {}", row_num, e)),
            }
        }

        let created_count = created_entry_ids.len();
        if created_count > 0 {
            Self::record_audit(
                &self.sqlite,
                "BATCH_ENTER_TRANSACTIONS",
                "JOURNAL_ENTRY",
                &txn_type,
                &format!(
                    "Batch entered {} {} transaction(s) ({} error(s))",
                    created_count,
                    txn_type,
                    errors.len()
                ),
            )?;
        }

        Ok(BatchEnterResult {
            created_count,
            created_entry_ids,
            errors,
        })
    }

    // -----------------------------------------------------------------------
    // 6. Client Data Review (CDR) Cleanup Toolkit
    // -----------------------------------------------------------------------

    pub fn run_client_data_review(&self, as_of_date: &str) -> LedgerResult<ClientDataReviewReport> {
        let effective_date = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date)?;
            as_of_date.trim().to_string()
        };

        let mut checks = Vec::new();

        // 1. Undeposited Funds balance
        let (uf_bal, uf_unlinked_cnt): (i64, i64) = {
            let bal: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(jl.debit_cents - jl.credit_cents), 0)
                     FROM journal_lines jl
                     JOIN journal_entries je ON je.id = jl.journal_entry_id
                     JOIN accounts a ON a.id = jl.account_id
                     WHERE je.status = 'POSTED'
                       AND je.entry_date <= ?1
                       AND (a.code = '1200' OR LOWER(a.name) LIKE '%undeposited%')",
                    params![effective_date],
                    |r| r.get(0),
                )
                .map_err(db_err)?;
            let unlinked: i64 = self
                .sqlite
                .query_row(
                    "SELECT COUNT(*)
                     FROM customer_payments cp
                     JOIN accounts a ON a.id = cp.deposit_to_account_id
                     WHERE cp.bank_deposit_id IS NULL
                       AND cp.payment_date <= ?1
                       AND (a.code = '1200' OR LOWER(a.name) LIKE '%undeposited%')",
                    params![effective_date],
                    |r| r.get(0),
                )
                .map_err(db_err)?;
            (bal, unlinked)
        };
        let uf_count = if uf_bal != 0 {
            (uf_unlinked_cnt as usize).max(1)
        } else {
            uf_unlinked_cnt as usize
        };
        checks.push(CdrCheckItem {
            code: "UNDEPOSITED_FUNDS".to_string(),
            severity: if uf_count > 0 { "WARN" } else { "OK" }.to_string(),
            title: "Undeposited Funds Balance".to_string(),
            count: uf_count,
            amount_cents: uf_bal,
            detail: if uf_count > 0 {
                format!(
                    "{} undeposited payment(s) / ${:.2} sitting in Undeposited Funds",
                    uf_count,
                    uf_bal as f64 / 100.0
                )
            } else {
                "Undeposited Funds balance is $0.00".to_string()
            },
        });

        // 2. Small open invoices eligible for bulk write-off (<= $10.00)
        let (small_inv_cnt, small_inv_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                 FROM invoices
                 WHERE status IN ('OPEN', 'PARTIAL')
                   AND balance_due_cents > 0
                   AND balance_due_cents <= 1000",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        checks.push(CdrCheckItem {
            code: "SMALL_OPEN_INVOICES".to_string(),
            severity: if small_inv_cnt > 0 { "INFO" } else { "OK" }.to_string(),
            title: "Small Open Invoices (<= $10.00)".to_string(),
            count: small_inv_cnt as usize,
            amount_cents: small_inv_amt,
            detail: if small_inv_cnt > 0 {
                format!(
                    "{} open invoice(s) totaling ${:.2} can be reviewed for bulk write-off",
                    small_inv_cnt,
                    small_inv_amt as f64 / 100.0
                )
            } else {
                "No small open residual invoice balances found".to_string()
            },
        });

        // 3. Overdue open invoices
        let (overdue_inv_cnt, overdue_inv_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                 FROM invoices
                 WHERE status IN ('OPEN', 'PARTIAL')
                   AND balance_due_cents > 0
                   AND due_date < ?1",
                params![effective_date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        checks.push(CdrCheckItem {
            code: "OVERDUE_OPEN_INVOICES".to_string(),
            severity: if overdue_inv_cnt > 0 { "WARN" } else { "OK" }.to_string(),
            title: "Overdue Open Invoices".to_string(),
            count: overdue_inv_cnt as usize,
            amount_cents: overdue_inv_amt,
            detail: if overdue_inv_cnt > 0 {
                format!(
                    "{} invoice(s) totaling ${:.2} are past due as of {}",
                    overdue_inv_cnt,
                    overdue_inv_amt as f64 / 100.0,
                    effective_date
                )
            } else {
                "No overdue open invoices".to_string()
            },
        });

        // 4. Overdue open vendor bills
        let (overdue_bill_cnt, overdue_bill_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                 FROM vendor_bills
                 WHERE status IN ('OPEN', 'PARTIAL')
                   AND balance_due_cents > 0
                   AND due_date < ?1",
                params![effective_date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        checks.push(CdrCheckItem {
            code: "OVERDUE_OPEN_BILLS".to_string(),
            severity: if overdue_bill_cnt > 0 { "WARN" } else { "OK" }.to_string(),
            title: "Overdue Open Vendor Bills".to_string(),
            count: overdue_bill_cnt as usize,
            amount_cents: overdue_bill_amt,
            detail: if overdue_bill_cnt > 0 {
                format!(
                    "{} bill(s) totaling ${:.2} are past due as of {}",
                    overdue_bill_cnt,
                    overdue_bill_amt as f64 / 100.0,
                    effective_date
                )
            } else {
                "No overdue open vendor bills".to_string()
            },
        });

        // 5. Unapplied customer credit memos & vendor credits
        let (cm_cnt, cm_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(remaining_credit_cents), 0)
                 FROM credit_memos WHERE status = 'OPEN' AND remaining_credit_cents > 0",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        let (vc_cnt, vc_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(remaining_credit_cents), 0)
                 FROM vendor_credits WHERE status = 'OPEN' AND remaining_credit_cents > 0",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        let unapplied_cnt = (cm_cnt + vc_cnt) as usize;
        let unapplied_amt = cm_amt + vc_amt;
        checks.push(CdrCheckItem {
            code: "UNAPPLIED_CREDITS".to_string(),
            severity: if unapplied_cnt > 0 { "INFO" } else { "OK" }.to_string(),
            title: "Unapplied Open Credits".to_string(),
            count: unapplied_cnt,
            amount_cents: unapplied_amt,
            detail: if unapplied_cnt > 0 {
                format!(
                    "{} customer credit memo(s) (${:.2}) and {} vendor credit(s) (${:.2}) remain open",
                    cm_cnt,
                    cm_amt as f64 / 100.0,
                    vc_cnt,
                    vc_amt as f64 / 100.0
                )
            } else {
                "No unapplied credit memos or vendor credits".to_string()
            },
        });

        // 6. Opening Balance Equity non-zero
        let obe_bal: i64 = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(jl.credit_cents - jl.debit_cents), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED'
                   AND je.entry_date <= ?1
                   AND (a.account_subtype = 'OPENING_BALANCE_EQUITY' OR LOWER(a.name) LIKE '%opening balance equity%')",
                params![effective_date],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        checks.push(CdrCheckItem {
            code: "OPENING_BALANCE_EQUITY".to_string(),
            severity: if obe_bal != 0 { "WARN" } else { "OK" }.to_string(),
            title: "Opening Balance Equity".to_string(),
            count: if obe_bal != 0 { 1 } else { 0 },
            amount_cents: obe_bal,
            detail: if obe_bal != 0 {
                format!(
                    "Opening Balance Equity carries a non-zero balance of ${:.2}; reclassify to Retained Earnings / Equity",
                    obe_bal as f64 / 100.0
                )
            } else {
                "Opening Balance Equity is cleared to $0.00".to_string()
            },
        });

        // 7. Uncategorized / Ask My Accountant lines
        let (uncat_cnt, uncat_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(ABS(jl.debit_cents - jl.credit_cents)), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED'
                   AND je.entry_date <= ?1
                   AND (LOWER(a.name) LIKE '%uncategorized%' OR LOWER(a.name) LIKE '%ask my accountant%')",
                params![effective_date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        checks.push(CdrCheckItem {
            code: "UNCATEGORIZED_ACCOUNTS".to_string(),
            severity: if uncat_cnt > 0 { "WARN" } else { "OK" }.to_string(),
            title: "Uncategorized / Ask My Accountant".to_string(),
            count: uncat_cnt as usize,
            amount_cents: uncat_amt,
            detail: if uncat_cnt > 0 {
                format!(
                    "{} posted line(s) totaling ${:.2} need account reclassification",
                    uncat_cnt,
                    uncat_amt as f64 / 100.0
                )
            } else {
                "No transactions parked in Uncategorized or Ask My Accountant".to_string()
            },
        });

        // 8. Negative AR/AP subledger balances
        let (neg_sub_cnt, neg_sub_amt): (i64, i64) = {
            let (neg_inv_cnt, neg_inv_amt): (i64, i64) = self
                .sqlite
                .query_row(
                    "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                     FROM invoices WHERE balance_due_cents < 0",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(db_err)?;
            let (neg_bill_cnt, neg_bill_amt): (i64, i64) = self
                .sqlite
                .query_row(
                    "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                     FROM vendor_bills WHERE balance_due_cents < 0",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(db_err)?;
            (neg_inv_cnt + neg_bill_cnt, neg_inv_amt + neg_bill_amt)
        };
        checks.push(CdrCheckItem {
            code: "NEGATIVE_AR_AP".to_string(),
            severity: if neg_sub_cnt > 0 { "ERROR" } else { "OK" }.to_string(),
            title: "Negative AR/AP Balances".to_string(),
            count: neg_sub_cnt as usize,
            amount_cents: neg_sub_amt,
            detail: if neg_sub_cnt > 0 {
                format!(
                    "{} invoice/bill record(s) have negative balance due (${:.2})",
                    neg_sub_cnt,
                    neg_sub_amt as f64 / 100.0
                )
            } else {
                "No negative invoice or bill balances detected".to_string()
            },
        });

        // 9. Draft or unbalanced journal entries
        let unbalanced_cnt: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM (
                    SELECT je.id
                    FROM journal_entries je
                    LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
                    WHERE je.status != 'VOIDED'
                    GROUP BY je.id
                    HAVING COALESCE(SUM(jl.debit_cents), 0) != COALESCE(SUM(jl.credit_cents), 0)
                )",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let draft_cnt: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM journal_entries WHERE status = 'DRAFT'",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let je_issue_cnt = (unbalanced_cnt + draft_cnt) as usize;
        checks.push(CdrCheckItem {
            code: "UNBALANCED_OR_DRAFT_JES".to_string(),
            severity: if unbalanced_cnt > 0 {
                "ERROR"
            } else if draft_cnt > 0 {
                "INFO"
            } else {
                "OK"
            }
            .to_string(),
            title: "Draft or Unbalanced Journal Entries".to_string(),
            count: je_issue_cnt,
            amount_cents: 0,
            detail: if je_issue_cnt > 0 {
                format!(
                    "{} unbalanced entry(ies) and {} unposted draft entry(ies)",
                    unbalanced_cnt, draft_cnt
                )
            } else {
                "All journal entries are balanced and posted".to_string()
            },
        });

        // 10. Duplicate vendor bills (same vendor, ref_no, total_cents)
        let (dup_bill_cnt, dup_bill_amt): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COALESCE(SUM(cnt - 1), 0), COALESCE(SUM((cnt - 1) * total_cents), 0)
                 FROM (
                    SELECT COUNT(*) AS cnt, total_cents
                    FROM vendor_bills
                    WHERE status != 'VOIDED' AND TRIM(ref_no) != ''
                    GROUP BY vendor_id, TRIM(ref_no), total_cents
                    HAVING COUNT(*) > 1
                 )",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        checks.push(CdrCheckItem {
            code: "DUPLICATE_VENDOR_BILLS".to_string(),
            severity: if dup_bill_cnt > 0 { "WARN" } else { "OK" }.to_string(),
            title: "Duplicate Vendor Bills".to_string(),
            count: dup_bill_cnt as usize,
            amount_cents: dup_bill_amt,
            detail: if dup_bill_cnt > 0 {
                format!(
                    "{} potential duplicate vendor bill(s) totaling ${:.2}",
                    dup_bill_cnt,
                    dup_bill_amt as f64 / 100.0
                )
            } else {
                "No duplicate vendor bill reference numbers found".to_string()
            },
        });

        let total_issues = checks.iter().map(|c| c.count).sum();

        Ok(ClientDataReviewReport {
            as_of_date: effective_date,
            checks,
            total_issues,
        })
    }

    pub fn bulk_write_off_small_invoices(
        &mut self,
        max_balance_cents: i64,
        write_off_date: &str,
        bad_debt_account_id: &str,
    ) -> LedgerResult<BulkCleanupResult> {
        if max_balance_cents <= 0 {
            return Err(LedgerError::Validation(
                "max_balance_cents must be positive".into(),
            ));
        }
        validate_iso_date(write_off_date)?;
        let bad_debt_id = bad_debt_account_id.trim();
        let active: Option<i64> = self
            .sqlite
            .query_row(
                "SELECT is_active FROM accounts WHERE id = ?1",
                params![bad_debt_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match active {
            None => {
                return Err(LedgerError::NotFound(format!(
                    "Bad debt account '{}' not found",
                    bad_debt_id
                )))
            }
            Some(0) => {
                return Err(LedgerError::Validation(format!(
                    "Bad debt account '{}' is inactive",
                    bad_debt_id
                )))
            }
            _ => {}
        }

        let eligible: Vec<(String, String, String, String, i64)> = {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, invoice_number, customer_name, ar_account_id, balance_due_cents
                     FROM invoices
                     WHERE status IN ('OPEN', 'PARTIAL')
                       AND balance_due_cents > 0
                       AND balance_due_cents <= ?1
                     ORDER BY invoice_date ASC, invoice_number ASC",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![max_balance_cents], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                })
                .map_err(db_err)?;
            let mut out = Vec::new();
            for item in rows {
                out.push(item.map_err(db_err)?);
            }
            out
        };

        if eligible.is_empty() {
            return Ok(BulkCleanupResult {
                affected_count: 0,
                total_amount_cents: 0,
                journal_entry_ids: Vec::new(),
                summary: format!(
                    "No open invoices with balance <= ${:.2} found for write-off",
                    max_balance_cents as f64 / 100.0
                ),
            });
        }

        let mut journal_entry_ids = Vec::with_capacity(eligible.len());
        let mut total_amount_cents = 0i64;

        for (inv_id, inv_num, cust_name, ar_acc_id, bal_cents) in &eligible {
            let memo = format!(
                "CDR Bad Debt Write-Off for {} ({})",
                inv_num, cust_name
            );
            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: write_off_date.trim().to_string(),
                memo: memo.clone(),
                post_immediately: true,
                source_type: Some("CDR_WRITE_OFF".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: bad_debt_id.to_string(),
                        description: memo.clone(),
                        debit_cents: *bal_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: ar_acc_id.clone(),
                        description: memo,
                        debit_cents: 0,
                        credit_cents: *bal_cents,
                    },
                ],
            })?;

            self.sqlite
                .execute(
                    "UPDATE invoices
                     SET amount_paid_cents = amount_paid_cents + ?1,
                         balance_due_cents = 0,
                         status = 'PAID',
                         memo = CASE WHEN TRIM(memo) = '' THEN ?2 ELSE memo || ' ' || ?2 END
                     WHERE id = ?3",
                    params![
                        bal_cents,
                        format!("[Written off {}]", write_off_date.trim()),
                        inv_id
                    ],
                )
                .map_err(db_err)?;

            total_amount_cents += *bal_cents;
            journal_entry_ids.push(je.id);
        }

        let affected_count = journal_entry_ids.len();
        let summary = format!(
            "Wrote off {} small invoice(s) totaling ${:.2} on {}",
            affected_count,
            total_amount_cents as f64 / 100.0,
            write_off_date.trim()
        );
        Self::record_audit(
            &self.sqlite,
            "CDR_BULK_WRITE_OFF",
            "INVOICE",
            bad_debt_id,
            &summary,
        )?;

        Ok(BulkCleanupResult {
            affected_count,
            total_amount_cents,
            journal_entry_ids,
            summary,
        })
    }

    pub fn clear_undeposited_funds_batch(
        &mut self,
        deposit_account_id: &str,
        deposit_date: &str,
    ) -> LedgerResult<BulkCleanupResult> {
        validate_iso_date(deposit_date)?;
        let dep_acc_id = deposit_account_id.trim();
        let dep_active: Option<i64> = self
            .sqlite
            .query_row(
                "SELECT is_active FROM accounts WHERE id = ?1",
                params![dep_acc_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match dep_active {
            None => {
                return Err(LedgerError::NotFound(format!(
                    "Deposit account '{}' not found",
                    dep_acc_id
                )))
            }
            Some(0) => {
                return Err(LedgerError::Validation(format!(
                    "Deposit account '{}' is inactive",
                    dep_acc_id
                )))
            }
            _ => {}
        }

        let uf_accounts: Vec<(String, String, String)> = {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, code, name FROM accounts
                     WHERE code = '1200' OR LOWER(name) LIKE '%undeposited%'
                     ORDER BY code ASC",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(db_err)?;
            let mut out = Vec::new();
            for item in rows {
                out.push(item.map_err(db_err)?);
            }
            out
        };

        if uf_accounts.is_empty() {
            return Err(LedgerError::NotFound(
                "No Undeposited Funds account found in Chart of Accounts".into(),
            ));
        }

        let mut journal_entry_ids = Vec::new();
        let mut total_amount_cents = 0i64;
        let mut affected_count = 0usize;

        for (uf_id, uf_code, uf_name) in uf_accounts {
            if uf_id == dep_acc_id {
                return Err(LedgerError::Validation(
                    "Deposit account cannot be the Undeposited Funds account itself".into(),
                ));
            }

            let net_bal: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(jl.debit_cents - jl.credit_cents), 0)
                     FROM journal_lines jl
                     JOIN journal_entries je ON je.id = jl.journal_entry_id
                     WHERE jl.account_id = ?1 AND je.status = 'POSTED'",
                    params![uf_id],
                    |r| r.get(0),
                )
                .map_err(db_err)?;

            let unlinked_payment_ids: Vec<String> = {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT id FROM customer_payments
                         WHERE deposit_to_account_id = ?1 AND bank_deposit_id IS NULL",
                    )
                    .map_err(db_err)?;
                let rows = stmt
                    .query_map(params![uf_id], |r| r.get::<_, String>(0))
                    .map_err(db_err)?;
                let mut ids = Vec::new();
                for r in rows {
                    ids.push(r.map_err(db_err)?);
                }
                ids
            };

            if net_bal <= 0 {
                continue;
            }

            let memo = format!(
                "CDR Batch Deposit clearing {} ({}) to bank",
                uf_code, uf_name
            );
            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: deposit_date.trim().to_string(),
                memo: memo.clone(),
                post_immediately: true,
                source_type: Some("CDR_UF_CLEAR".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: dep_acc_id.to_string(),
                        description: memo.clone(),
                        debit_cents: net_bal,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: uf_id.clone(),
                        description: memo.clone(),
                        debit_cents: 0,
                        credit_cents: net_bal,
                    },
                ],
            })?;

            // Create a matching bank_deposits record and link any open Undeposited Funds payments
            let dep_count: i64 = self
                .sqlite
                .query_row("SELECT COUNT(*) FROM bank_deposits", [], |r| r.get(0))
                .map_err(db_err)?;
            let mut dep_num_seq = dep_count + 1;
            let dep_number = loop {
                let cand = format!("DEP-CDR-{:04}", dep_num_seq);
                let exists: Option<String> = self
                    .sqlite
                    .query_row(
                        "SELECT id FROM bank_deposits WHERE deposit_number = ?1",
                        params![cand],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(db_err)?;
                if exists.is_none() {
                    break cand;
                }
                dep_num_seq += 1;
            };
            let dep_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            self.sqlite
                .execute(
                    "INSERT INTO bank_deposits (
                        id, deposit_number, deposit_date, bank_account_id, memo,
                        gross_deposit_cents, fee_account_id, fee_cents, net_deposit_cents,
                        journal_entry_id, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 0, ?6, ?7, ?8)",
                    params![
                        dep_id,
                        dep_number,
                        deposit_date.trim(),
                        dep_acc_id,
                        memo,
                        net_bal,
                        je.id,
                        now
                    ],
                )
                .map_err(db_err)?;

            for pmt_id in &unlinked_payment_ids {
                self.sqlite
                    .execute(
                        "UPDATE customer_payments SET bank_deposit_id = ?1 WHERE id = ?2",
                        params![dep_id, pmt_id],
                    )
                    .map_err(db_err)?;
            }

            affected_count += if unlinked_payment_ids.is_empty() {
                1
            } else {
                unlinked_payment_ids.len()
            };
            total_amount_cents += net_bal;
            journal_entry_ids.push(je.id);
        }

        let summary = if journal_entry_ids.is_empty() {
            "Undeposited Funds balance is already $0.00".to_string()
        } else {
            let msg = format!(
                "Cleared {} Undeposited Funds item(s) totaling ${:.2} on {}",
                affected_count,
                total_amount_cents as f64 / 100.0,
                deposit_date.trim()
            );
            Self::record_audit(
                &self.sqlite,
                "CDR_UF_CLEARED",
                "BANK_DEPOSIT",
                dep_acc_id,
                &msg,
            )?;
            msg
        };

        Ok(BulkCleanupResult {
            affected_count,
            total_amount_cents,
            journal_entry_ids,
            summary,
        })
    }

    pub fn get_voided_deleted_transactions_report(
        &self,
        date_from: Option<&str>,
        date_to: Option<&str>,
    ) -> LedgerResult<Vec<VoidedDeletedRow>> {
        let start = normalize_opt_date(date_from)?;
        let end = normalize_opt_date(date_to)?;
        let start_bound = start.as_deref().unwrap_or("0000-01-01");
        let end_bound = end.as_deref().unwrap_or("9999-12-31");

        let mut rows = Vec::new();
        let mut seen_entities: HashSet<(String, String)> = HashSet::new();

        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, event_type, entity_type, entity_id, summary, created_at
                     FROM audit_log
                     WHERE (
                         UPPER(event_type) LIKE '%VOID%'
                         OR UPPER(event_type) LIKE '%DELETE%'
                         OR UPPER(event_type) LIKE '%REVERS%'
                         OR UPPER(event_type) LIKE '%WRITE_OFF%'
                         OR UPPER(event_type) LIKE '%CDR%'
                     )
                     AND substr(created_at, 1, 10) >= ?1
                     AND substr(created_at, 1, 10) <= ?2
                     ORDER BY created_at DESC",
                )
                .map_err(db_err)?;

            let mapped = stmt
                .query_map(params![start_bound, end_bound], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_err)?;

            for item in mapped {
                let (id, action, entity_type, entity_id, summary, timestamp) =
                    item.map_err(db_err)?;
                seen_entities.insert((entity_type.to_uppercase(), entity_id.clone()));

                let diff_json = if entity_type.eq_ignore_ascii_case("JOURNAL_ENTRY") {
                    self.sqlite
                        .query_row(
                            "SELECT je.entry_number, je.entry_date, je.status, je.memo,
                                    COALESCE((SELECT SUM(debit_cents) FROM journal_lines WHERE journal_entry_id = je.id), 0)
                             FROM journal_entries je WHERE je.id = ?1",
                            params![entity_id],
                            |r| {
                                Ok(serde_json::json!({
                                    "entry_number": r.get::<_, String>(0)?,
                                    "entry_date": r.get::<_, String>(1)?,
                                    "status": r.get::<_, String>(2)?,
                                    "memo": r.get::<_, String>(3)?,
                                    "total_debit_cents": r.get::<_, i64>(4)?,
                                })
                                .to_string())
                            },
                        )
                        .optional()
                        .map_err(db_err)?
                } else {
                    None
                };

                rows.push(VoidedDeletedRow {
                    id,
                    action,
                    entity_type,
                    entity_id,
                    summary,
                    actor: "local_user".to_string(),
                    timestamp,
                    diff_json,
                });
            }
        }

        // Also surface any voided journal entries missing from audit_log
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT je.id, je.entry_number, je.entry_date, je.memo, je.created_at,
                            COALESCE((SELECT SUM(debit_cents) FROM journal_lines WHERE journal_entry_id = je.id), 0)
                     FROM journal_entries je
                     WHERE je.status = 'VOIDED'
                       AND je.entry_date >= ?1
                       AND je.entry_date <= ?2",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![start_bound, end_bound], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                })
                .map_err(db_err)?;
            for item in mapped {
                let (je_id, num, entry_date, memo, created_at, total_dr) = item.map_err(db_err)?;
                if seen_entities.insert(("JOURNAL_ENTRY".to_string(), je_id.clone())) {
                    rows.push(VoidedDeletedRow {
                        id: format!("void-je-{}", je_id),
                        action: "JOURNAL_ENTRY_VOIDED".to_string(),
                        entity_type: "JOURNAL_ENTRY".to_string(),
                        entity_id: je_id,
                        summary: format!("Voided {} ({}) — {}", num, entry_date, memo),
                        actor: "local_user".to_string(),
                        timestamp: created_at,
                        diff_json: Some(
                            serde_json::json!({
                                "entry_number": num,
                                "entry_date": entry_date,
                                "status": "VOIDED",
                                "memo": memo,
                                "total_debit_cents": total_dr,
                            })
                            .to_string(),
                        ),
                    });
                }
            }
        }

        // Also surface any voided invoices missing from audit_log
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, invoice_number, customer_name, invoice_date, total_cents, created_at
                     FROM invoices
                     WHERE status = 'VOIDED'
                       AND invoice_date >= ?1
                       AND invoice_date <= ?2",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![start_bound, end_bound], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_err)?;
            for item in mapped {
                let (inv_id, num, cust, inv_date, total, created_at) = item.map_err(db_err)?;
                if seen_entities.insert(("INVOICE".to_string(), inv_id.clone())) {
                    rows.push(VoidedDeletedRow {
                        id: format!("void-inv-{}", inv_id),
                        action: "INVOICE_VOIDED".to_string(),
                        entity_type: "INVOICE".to_string(),
                        entity_id: inv_id,
                        summary: format!(
                            "Voided invoice {} for {} (${:.2})",
                            num,
                            cust,
                            total as f64 / 100.0
                        ),
                        actor: "local_user".to_string(),
                        timestamp: created_at,
                        diff_json: Some(
                            serde_json::json!({
                                "invoice_number": num,
                                "customer_name": cust,
                                "invoice_date": inv_date,
                                "status": "VOIDED",
                                "total_cents": total,
                            })
                            .to_string(),
                        ),
                    });
                }
            }
        }

        // Also surface any voided vendor bills missing from audit_log
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, bill_number, vendor_name, bill_date, total_cents, created_at
                     FROM vendor_bills
                     WHERE status = 'VOIDED'
                       AND bill_date >= ?1
                       AND bill_date <= ?2",
                )
                .map_err(db_err)?;
            let mapped = stmt
                .query_map(params![start_bound, end_bound], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_err)?;
            for item in mapped {
                let (bill_id, num, vendor, bill_date, total, created_at) = item.map_err(db_err)?;
                if seen_entities.insert(("BILL".to_string(), bill_id.clone())) {
                    rows.push(VoidedDeletedRow {
                        id: format!("void-bill-{}", bill_id),
                        action: "BILL_VOIDED".to_string(),
                        entity_type: "BILL".to_string(),
                        entity_id: bill_id,
                        summary: format!(
                            "Voided bill {} from {} (${:.2})",
                            num,
                            vendor,
                            total as f64 / 100.0
                        ),
                        actor: "local_user".to_string(),
                        timestamp: created_at,
                        diff_json: Some(
                            serde_json::json!({
                                "bill_number": num,
                                "vendor_name": vendor,
                                "bill_date": bill_date,
                                "status": "VOIDED",
                                "total_cents": total,
                            })
                            .to_string(),
                        ),
                    });
                }
            }
        }

        rows.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        ChartTemplate, NewInvoiceInput, NewInvoiceLineInput, NewJournalEntryInput,
        NewJournalLineInput,
    };

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Centers Test Co".into(),
                legal_name: "Centers Test Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    fn acc_id(storage: &LedgerStorage, code: &str) -> String {
        storage
            .list_accounts_with_balances(true, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == code)
            .unwrap_or_else(|| panic!("account {} missing", code))
            .account
            .id
    }

    #[test]
    fn test_quickzoom_drilldown_running_balance() {
        let mut storage = setup_storage();
        let cash = acc_id(&storage, "1000");
        let rev = acc_id(&storage, "4000");

        let full = storage
            .get_account_drilldown_transactions(&cash, None, None)
            .unwrap();
        assert_eq!(full.account_code, "1000");
        assert!(!full.rows.is_empty());
        assert_eq!(
            full.ending_balance_cents,
            full.total_debit_cents - full.total_credit_cents
        );

        let before_bal = full.ending_balance_cents;
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-12-10".into(),
                memo: "QuickZoom test deposit".into(),
                post_immediately: true,
                source_type: Some("DEPOSIT".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: cash.clone(),
                        description: "Client retainer".into(),
                        debit_cents: 50_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev,
                        description: "Service fee".into(),
                        debit_cents: 0,
                        credit_cents: 50_000,
                    },
                ],
            })
            .unwrap();

        let dec_only = storage
            .get_account_drilldown_transactions(&cash, Some("2026-12-01"), Some("2026-12-31"))
            .unwrap();
        assert_eq!(dec_only.rows.len(), 1);
        assert_eq!(dec_only.total_debit_cents, 50_000);
        assert_eq!(dec_only.ending_balance_cents, before_bal + 50_000);
    }

    #[test]
    fn test_comparative_pnl_and_balance_sheet() {
        let mut storage = setup_storage();
        let cash = acc_id(&storage, "1000");
        let rev = acc_id(&storage, "4000");
        let rent = acc_id(&storage, "6600");

        // Prior month activity (2026-08): $1,000 rev, $200 expense
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-08-15".into(),
                memo: "Aug revenue".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: cash.clone(),
                        description: "cash".into(),
                        debit_cents: 100_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev.clone(),
                        description: "rev".into(),
                        debit_cents: 0,
                        credit_cents: 100_000,
                    },
                ],
            })
            .unwrap();
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-08-20".into(),
                memo: "Aug rent".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: rent.clone(),
                        description: "rent".into(),
                        debit_cents: 20_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: cash.clone(),
                        description: "cash".into(),
                        debit_cents: 0,
                        credit_cents: 20_000,
                    },
                ],
            })
            .unwrap();

        // Current month activity (2026-09): $1,500 rev, $300 expense
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-09-15".into(),
                memo: "Sep revenue".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: cash.clone(),
                        description: "cash".into(),
                        debit_cents: 150_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev,
                        description: "rev".into(),
                        debit_cents: 0,
                        credit_cents: 150_000,
                    },
                ],
            })
            .unwrap();
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-09-20".into(),
                memo: "Sep rent".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: rent,
                        description: "rent".into(),
                        debit_cents: 30_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: cash,
                        description: "cash".into(),
                        debit_cents: 0,
                        credit_cents: 30_000,
                    },
                ],
            })
            .unwrap();

        let pnl = storage
            .get_comparative_financial_report(
                "PNL",
                "2026-09-01",
                "2026-09-30",
                "2026-08-01",
                "2026-08-31",
            )
            .unwrap();
        assert_eq!(pnl.report_type, "PNL");
        assert_eq!(pnl.prior_total_cents, 80_000);
        assert_eq!(pnl.current_total_cents, 120_000);

        let rev_row = pnl.rows.iter().find(|r| r.account_code == "4000").unwrap();
        assert_eq!(rev_row.change_cents, 50_000);
        assert_eq!(rev_row.change_pct, Some(50.0));
        assert_eq!(rev_row.pct_of_income, Some(100.0));

        let rent_row = pnl.rows.iter().find(|r| r.account_code == "6600").unwrap();
        assert_eq!(rent_row.change_cents, 10_000);
        assert_eq!(rent_row.change_pct, Some(50.0));
        assert_eq!(rent_row.pct_of_income, Some(20.0));

        let bs = storage
            .get_comparative_financial_report(
                "BALANCE_SHEET",
                "2026-09-01",
                "2026-09-30",
                "2026-08-01",
                "2026-08-31",
            )
            .unwrap();
        assert_eq!(bs.report_type, "BALANCE_SHEET");
        assert_eq!(bs.current_total_cents - bs.prior_total_cents, 120_000);
    }

    #[test]
    fn test_custom_report_template_crud() {
        let mut storage = setup_storage();
        assert!(storage.list_custom_report_templates().unwrap().is_empty());

        let created = storage
            .save_custom_report_template(SaveCustomReportTemplateInput {
                id: None,
                name: "Board P&L Compare".into(),
                report_type: "PNL".into(),
                config_json: r#"{"basis":"Accrual","compare":"prior_period"}"#.into(),
            })
            .unwrap();
        assert_eq!(storage.list_custom_report_templates().unwrap().len(), 1);

        let updated = storage
            .save_custom_report_template(SaveCustomReportTemplateInput {
                id: Some(created.id.clone()),
                name: "Board P&L Compare v2".into(),
                report_type: "pnl".into(),
                config_json: r#"{"basis":"Cash"}"#.into(),
            })
            .unwrap();
        assert_eq!(updated.id, created.id);
        assert_eq!(updated.name, "Board P&L Compare v2");
        assert_eq!(updated.report_type, "PNL");

        storage.delete_custom_report_template(&created.id).unwrap();
        assert!(storage.list_custom_report_templates().unwrap().is_empty());
        assert!(storage.delete_custom_report_template(&created.id).is_err());
    }

    #[test]
    fn test_entity_center_dossier_and_crm_notes_todos() {
        let mut storage = setup_storage();
        let cust = storage.list_customers().unwrap().into_iter().next().unwrap();
        let vendor = storage.list_vendors().unwrap().into_iter().next().unwrap();

        let note = storage
            .add_entity_crm_note(NewEntityCrmNoteInput {
                entity_type: "CUSTOMER".into(),
                entity_id: cust.id.clone(),
                note_type: "TODO".into(),
                body: "Follow up on Q4 renewal".into(),
                due_date: Some("2026-12-15".into()),
            })
            .unwrap();
        assert!(!note.completed);

        let dossier = storage
            .get_entity_center_dossier("CUSTOMER", &cust.id)
            .unwrap();
        assert_eq!(dossier.display_name, cust.name);
        assert!(!dossier.transactions.is_empty());
        assert_eq!(dossier.notes.len(), 1);

        storage.toggle_entity_todo(&note.id, true).unwrap();
        let dossier2 = storage
            .get_entity_center_dossier("CUSTOMER", &cust.id)
            .unwrap();
        assert!(dossier2.notes[0].completed);

        storage.delete_entity_crm_note(&note.id).unwrap();
        let dossier3 = storage
            .get_entity_center_dossier("CUSTOMER", &cust.id)
            .unwrap();
        assert!(dossier3.notes.is_empty());

        let v_dossier = storage
            .get_entity_center_dossier("VENDOR", &vendor.id)
            .unwrap();
        assert_eq!(v_dossier.entity_type, "VENDOR");
        assert_eq!(v_dossier.display_name, vendor.name);

        // Employee dossier
        let emp_id = Uuid::new_v4().to_string();
        storage
            .sqlite
            .execute(
                "INSERT INTO employees (id, name, email, phone, role_title, compensation_type, hourly_rate_cents, annual_salary_cents, filing_status, allowances, bank_routing_masked, is_active, created_at)
                 VALUES (?1, 'Alex Rivera', 'alex@example.com', '555-0100', 'Staff Engineer', 'SALARY', 0, 14000000, 'SINGLE', 1, '****1234', 1, ?2)",
                params![emp_id, Utc::now().to_rfc3339()],
            )
            .unwrap();
        let e_dossier = storage
            .get_entity_center_dossier("EMPLOYEE", &emp_id)
            .unwrap();
        assert_eq!(e_dossier.display_name, "Alex Rivera");
        assert!(e_dossier.subtitle.contains("Staff Engineer"));
    }

    #[test]
    fn test_batch_enter_transactions_partial_errors() {
        let mut storage = setup_storage();
        let cash = acc_id(&storage, "1000");
        let rent = acc_id(&storage, "6600");

        let res = storage
            .batch_enter_transactions(BatchEnterInput {
                txn_type: "CHECK".into(),
                rows: vec![
                    BatchEnterRow {
                        txn_date: "2026-12-01".into(),
                        doc_number: "CHK-9001".into(),
                        counterparty: "Landlord LLC".into(),
                        primary_account_id: cash.clone(),
                        offset_account_id: rent.clone(),
                        amount_cents: 120_000,
                        memo: "December rent".into(),
                    },
                    BatchEnterRow {
                        txn_date: "2026-12-02".into(),
                        doc_number: "CHK-9002".into(),
                        counterparty: "Bad Row".into(),
                        primary_account_id: cash.clone(),
                        offset_account_id: cash.clone(),
                        amount_cents: 500,
                        memo: "Same account".into(),
                    },
                    BatchEnterRow {
                        txn_date: "2026-12-03".into(),
                        doc_number: "CHK-9003".into(),
                        counterparty: "Bad Amt".into(),
                        primary_account_id: cash,
                        offset_account_id: rent,
                        amount_cents: 0,
                        memo: "Zero amount".into(),
                    },
                ],
            })
            .unwrap();

        assert_eq!(res.created_count, 1);
        assert_eq!(res.created_entry_ids.len(), 1);
        assert_eq!(res.errors.len(), 2);

        let je = storage.get_journal_entry(&res.created_entry_ids[0]).unwrap();
        assert_eq!(je.total_debit_cents, 120_000);
        assert_eq!(je.total_credit_cents, 120_000);
        assert_eq!(je.source_type, "CHECK");
    }

    #[test]
    fn test_cdr_checks_bulk_writeoff_undeposited_clear_and_void_report() {
        let mut storage = setup_storage();
        let cash = acc_id(&storage, "1000");
        let ar = acc_id(&storage, "1100");
        let rev = acc_id(&storage, "4000");
        let exp = acc_id(&storage, "6600");
        let cust = storage.list_customers().unwrap().into_iter().next().unwrap();

        // Create a small residual invoice ($4.50)
        let small_inv = storage
            .create_invoice(NewInvoiceInput {
                invoice_number: Some("INV-SMALL-1".into()),
                customer_id: cust.id,
                invoice_date: "2026-10-01".into(),
                due_date: "2026-10-15".into(),
                terms: "Net 15".into(),
                ar_account_id: Some(ar),
                memo: "Tiny remainder".into(),
                customer_message: String::new(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Rounding".into(),
                    description: "Tiny fee".into(),
                    quantity_hundredths: 100,
                    unit_price_cents: 450,
                    amount_cents: 450,
                    income_account_id: Some(rev.clone()),
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        // Run CDR before cleanup: seeded data has Undeposited Funds ($2,250.00) and our $4.50 small invoice
        let cdr_before = storage.run_client_data_review("2026-12-31").unwrap();
        let uf_check = cdr_before
            .checks
            .iter()
            .find(|c| c.code == "UNDEPOSITED_FUNDS")
            .unwrap();
        assert!(uf_check.amount_cents > 0);
        let small_check = cdr_before
            .checks
            .iter()
            .find(|c| c.code == "SMALL_OPEN_INVOICES")
            .unwrap();
        assert_eq!(small_check.count, 1);
        assert_eq!(small_check.amount_cents, 450);

        // Bulk write off small invoices <= $10.00
        let wo = storage
            .bulk_write_off_small_invoices(1000, "2026-12-20", &exp)
            .unwrap();
        assert_eq!(wo.affected_count, 1);
        assert_eq!(wo.total_amount_cents, 450);
        assert_eq!(wo.journal_entry_ids.len(), 1);
        let refreshed_inv = storage.get_invoice(&small_inv.id).unwrap();
        assert_eq!(refreshed_inv.balance_due_cents, 0);

        // Clear Undeposited Funds batch
        let uf_res = storage
            .clear_undeposited_funds_batch(&cash, "2026-12-21")
            .unwrap();
        assert!(uf_res.affected_count >= 1);
        assert_eq!(uf_res.total_amount_cents, uf_check.amount_cents);
        assert_eq!(uf_res.journal_entry_ids.len(), 1);

        // Re-run CDR: both should now be clear
        let cdr_after = storage.run_client_data_review("2026-12-31").unwrap();
        assert_eq!(
            cdr_after
                .checks
                .iter()
                .find(|c| c.code == "UNDEPOSITED_FUNDS")
                .unwrap()
                .amount_cents,
            0
        );
        assert_eq!(
            cdr_after
                .checks
                .iter()
                .find(|c| c.code == "SMALL_OPEN_INVOICES")
                .unwrap()
                .count,
            0
        );

        // Void a journal entry and verify voided/deleted audit report picks it up
        let je = storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-12-22".into(),
                memo: "Oops duplicate entry".into(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: cash,
                        description: "cash".into(),
                        debit_cents: 1_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev,
                        description: "rev".into(),
                        debit_cents: 0,
                        credit_cents: 1_000,
                    },
                ],
            })
            .unwrap();
        storage.void_journal_entry(&je.id, "Duplicate").unwrap();

        let void_rows = storage
            .get_voided_deleted_transactions_report(None, None)
            .unwrap();
        assert!(void_rows
            .iter()
            .any(|r| r.action == "JOURNAL_ENTRY_VOIDED" && r.entity_id == je.id));
        assert!(void_rows.iter().any(|r| r.action == "CDR_BULK_WRITE_OFF"));
        assert!(void_rows.iter().any(|r| r.action == "CDR_UF_CLEARED"));
    }
}
