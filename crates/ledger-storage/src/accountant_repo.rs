use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{LedgerError, LedgerResult};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnitOfMeasureSet {
    pub id: String,
    pub name: String,
    pub base_unit: String,
    pub related_unit: String,
    pub conversion_factor: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewUomSetInput {
    pub name: String,
    pub base_unit: String,
    pub related_unit: String,
    pub conversion_factor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppUserProfile {
    pub id: String,
    pub username: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchReclassifyInput {
    pub line_ids: Vec<String>,
    pub new_account_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbIntegrityReport {
    pub status: String,
    pub checked_at: String,
    pub journal_entry_count: i64,
    pub account_count: i64,
}

impl LedgerStorage {
    pub fn batch_reclassify_journal_lines(
        &mut self,
        input: BatchReclassifyInput,
    ) -> LedgerResult<i64> {
        if input.line_ids.is_empty() {
            return Ok(0);
        }
        let mut updated = 0i64;
        for lid in &input.line_ids {
            let rows = self
                .sqlite
                .execute(
                    "UPDATE journal_lines SET account_id = ?1 WHERE id = ?2",
                    params![input.new_account_id, lid],
                )
                .map_err(db_err)?;
            updated += rows as i64;
        }
        Self::record_audit(
            &self.sqlite,
            "BATCH_RECLASSIFY",
            "JOURNAL_LINE",
            &input.new_account_id,
            &format!(
                "Reclassified {} journal lines to account {} ({})",
                updated, input.new_account_id, input.reason
            ),
        )?;
        Ok(updated)
    }

    pub fn list_uom_sets(&self) -> LedgerResult<Vec<UnitOfMeasureSet>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, base_unit, related_unit, conversion_factor, created_at
                 FROM unit_of_measure_sets ORDER BY name ASC",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok(UnitOfMeasureSet {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    base_unit: r.get(2)?,
                    related_unit: r.get(3)?,
                    conversion_factor: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn create_uom_set(&mut self, input: NewUomSetInput) -> LedgerResult<UnitOfMeasureSet> {
        if input.name.trim().is_empty() || input.conversion_factor <= 0 {
            return Err(LedgerError::Validation(
                "U/M name and positive conversion factor are required".into(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO unit_of_measure_sets (id, name, base_unit, related_unit, conversion_factor, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    input.name.trim(),
                    input.base_unit.trim(),
                    input.related_unit.trim(),
                    input.conversion_factor,
                    now
                ],
            )
            .map_err(db_err)?;
        Ok(UnitOfMeasureSet {
            id,
            name: input.name.trim().to_string(),
            base_unit: input.base_unit.trim().to_string(),
            related_unit: input.related_unit.trim().to_string(),
            conversion_factor: input.conversion_factor,
            created_at: now,
        })
    }

    pub fn list_app_users(&self) -> LedgerResult<Vec<AppUserProfile>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, username, role, is_active, created_at FROM app_users ORDER BY username ASC",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok(AppUserProfile {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    role: r.get(2)?,
                    is_active: r.get::<_, i64>(3)? != 0,
                    created_at: r.get(4)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn create_app_user(
        &mut self,
        username: &str,
        role: &str,
    ) -> LedgerResult<AppUserProfile> {
        let name = username.trim();
        if name.is_empty() {
            return Err(LedgerError::Validation("Username is required".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let norm_role = role.trim().to_uppercase();
        self.sqlite
            .execute(
                "INSERT INTO app_users (id, username, role, is_active, created_at)
                 VALUES (?1, ?2, ?3, 1, ?4)",
                params![id, name, norm_role, now],
            )
            .map_err(db_err)?;
        Ok(AppUserProfile {
            id,
            username: name.to_string(),
            role: norm_role,
            is_active: true,
            created_at: now,
        })
    }

    pub fn verify_database_integrity(&self) -> LedgerResult<DbIntegrityReport> {
        let status: String = self
            .sqlite
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(db_err)?;
        let journal_entry_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM journal_entries", [], |r| r.get(0))
            .map_err(db_err)?;
        let account_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
            .map_err(db_err)?;
        Ok(DbIntegrityReport {
            status,
            checked_at: Utc::now().to_rfc3339(),
            journal_entry_count,
            account_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_accountant_tools_uom_users_and_integrity() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Accountant Co".into(),
                legal_name: "Accountant Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let uom = storage
            .create_uom_set(NewUomSetInput {
                name: "Case of 24".into(),
                base_unit: "Each".into(),
                related_unit: "Case".into(),
                conversion_factor: 24,
            })
            .unwrap();
        assert_eq!(uom.conversion_factor, 24);
        assert_eq!(storage.list_uom_sets().unwrap().len(), 1);

        let user = storage.create_app_user("cpa_reviewer", "ACCOUNTANT").unwrap();
        assert_eq!(user.role, "ACCOUNTANT");
        assert_eq!(storage.list_app_users().unwrap().len(), 1);

        let integrity = storage.verify_database_integrity().unwrap();
        assert_eq!(integrity.status, "ok");
        assert!(integrity.account_count > 0);
    }
}

