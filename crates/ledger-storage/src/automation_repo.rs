use crate::LedgerStorage;
use chrono::{DateTime, Utc};
use ledger_core::{LedgerError, LedgerResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupScheduleConfig {
    pub enabled: bool,
    pub frequency: String, // "DAILY" | "WEEKLY" | "ON_LAUNCH"
    pub target_dir: String,
    pub retention_count: i64,
    pub last_backup_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveBackupScheduleInput {
    pub enabled: bool,
    pub frequency: String,
    pub target_dir: String,
    pub retention_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateStatus {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub download_url: String,
    pub checked_offline: bool,
    pub error_message: Option<String>,
}

fn parse_semver_tuple(v: &str) -> (u64, u64, u64) {
    let cleaned = v.trim().trim_start_matches('v');
    let mut parts = cleaned.split(['.', '-', '+']);
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn check_github_latest_release(current_version: &str) -> AppUpdateStatus {
    let release_page = "https://github.com/jtstogner/ledger/releases".to_string();
    let api_url = "https://api.github.com/repos/jtstogner/ledger/releases/latest";

    let resp = match ureq::get(api_url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Ledger-Desktop-Updater")
        .call()
    {
        Ok(r) => r,
        Err(e) => {
            return AppUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                update_available: false,
                release_url: release_page.clone(),
                release_notes: String::new(),
                download_url: release_page,
                checked_offline: true,
                error_message: Some(format!("Unable to reach GitHub Releases: {e}")),
            };
        }
    };

    let Ok(body) = resp.into_body().read_to_string() else {
        return AppUpdateStatus {
            current_version: current_version.to_string(),
            latest_version: current_version.to_string(),
            update_available: false,
            release_url: release_page.clone(),
            release_notes: String::new(),
            download_url: release_page,
            checked_offline: true,
            error_message: Some("Failed reading update metadata".to_string()),
        };
    };

    let Ok(json) = serde_json::from_str::<Value>(&body) else {
        return AppUpdateStatus {
            current_version: current_version.to_string(),
            latest_version: current_version.to_string(),
            update_available: false,
            release_url: release_page.clone(),
            release_notes: String::new(),
            download_url: release_page,
            checked_offline: true,
            error_message: Some("Invalid JSON from GitHub Releases".to_string()),
        };
    };

    let tag = json["tag_name"]
        .as_str()
        .unwrap_or(current_version)
        .trim_start_matches('v')
        .to_string();
    let html_url = json["html_url"]
        .as_str()
        .unwrap_or(&release_page)
        .to_string();
    let notes = json["body"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(800)
        .collect::<String>();

    let mut download_url = html_url.clone();
    if let Some(assets) = json["assets"].as_array() {
        let preferred_exts: &[&str] = if cfg!(target_os = "windows") {
            &[".exe", ".msi"]
        } else if cfg!(target_os = "macos") {
            &[".dmg", ".app.tar.gz"]
        } else {
            &[".AppImage", ".deb", ".rpm"]
        };
        for ext in preferred_exts {
            if let Some(found) = assets.iter().find(|a| {
                a["name"]
                    .as_str()
                    .map(|n| n.ends_with(ext))
                    .unwrap_or(false)
            }) {
                if let Some(u) = found["browser_download_url"].as_str() {
                    download_url = u.to_string();
                    break;
                }
            }
        }
    }

    let update_available = parse_semver_tuple(&tag) > parse_semver_tuple(current_version);
    AppUpdateStatus {
        current_version: current_version.to_string(),
        latest_version: tag,
        update_available,
        release_url: html_url,
        release_notes: notes,
        download_url,
        checked_offline: false,
        error_message: None,
    }
}

pub fn is_backup_due(config: &BackupScheduleConfig, force: bool) -> bool {
    if force {
        return true;
    }
    if !config.enabled {
        return false;
    }
    let Some(ref last) = config.last_backup_at else {
        return true;
    };
    if config.frequency.eq_ignore_ascii_case("ON_LAUNCH") {
        return true;
    }
    let Ok(last_dt) = DateTime::parse_from_rfc3339(last) else {
        return true;
    };
    let hours = (Utc::now() - last_dt.with_timezone(&Utc)).num_hours();
    if config.frequency.eq_ignore_ascii_case("WEEKLY") {
        hours >= 24 * 7
    } else {
        hours >= 24
    }
}

impl LedgerStorage {
    pub fn get_backup_schedule_config(&self) -> LedgerResult<BackupScheduleConfig> {
        let row = self
            .sqlite
            .query_row(
                "SELECT enabled, frequency, target_dir, retention_count, last_backup_at
                 FROM backup_schedule_config WHERE id = 'default'",
                [],
                |r| {
                    Ok(BackupScheduleConfig {
                        enabled: r.get::<_, i64>(0)? != 0,
                        frequency: r.get(1)?,
                        target_dir: r.get(2)?,
                        retention_count: r.get(3)?,
                        last_backup_at: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(row.unwrap_or(BackupScheduleConfig {
            enabled: false,
            frequency: "DAILY".to_string(),
            target_dir: String::new(),
            retention_count: 10,
            last_backup_at: None,
        }))
    }

    pub fn save_backup_schedule_config(
        &mut self,
        input: SaveBackupScheduleInput,
    ) -> LedgerResult<BackupScheduleConfig> {
        let now = Utc::now().to_rfc3339();
        let ret = input.retention_count.clamp(1, 90);
        let freq = input.frequency.trim().to_uppercase();
        self.sqlite
            .execute(
                "INSERT INTO backup_schedule_config (
                    id, enabled, frequency, target_dir, retention_count, updated_at
                 ) VALUES ('default', ?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                   enabled = excluded.enabled,
                   frequency = excluded.frequency,
                   target_dir = excluded.target_dir,
                   retention_count = excluded.retention_count,
                   updated_at = excluded.updated_at",
                params![
                    if input.enabled { 1 } else { 0 },
                    freq,
                    input.target_dir.trim(),
                    ret,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        self.get_backup_schedule_config()
    }

    pub fn mark_scheduled_backup_completed(&mut self, timestamp: &str) -> LedgerResult<()> {
        let existing = self.get_backup_schedule_config()?;
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO backup_schedule_config (
                    id, enabled, frequency, target_dir, retention_count, last_backup_at, updated_at
                 ) VALUES ('default', ?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   last_backup_at = excluded.last_backup_at,
                   updated_at = excluded.updated_at",
                params![
                    if existing.enabled { 1 } else { 0 },
                    existing.frequency,
                    existing.target_dir,
                    existing.retention_count,
                    timestamp,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backup_schedule_and_semver_comparison() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        let cfg = storage
            .save_backup_schedule_config(SaveBackupScheduleInput {
                enabled: true,
                frequency: "DAILY".to_string(),
                target_dir: "/tmp/ledger_backups".to_string(),
                retention_count: 5,
            })
            .unwrap();
        assert!(cfg.enabled);
        assert!(is_backup_due(&cfg, false));

        storage
            .mark_scheduled_backup_completed(&Utc::now().to_rfc3339())
            .unwrap();
        let updated = storage.get_backup_schedule_config().unwrap();
        assert!(!is_backup_due(&updated, false));
        assert!(is_backup_due(&updated, true));

        assert!(parse_semver_tuple("0.8.0") > parse_semver_tuple("0.7.0"));
        assert_eq!(parse_semver_tuple("v0.7.0"), (0, 7, 0));
    }
}
