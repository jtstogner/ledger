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
    pub asset_name: String,
    pub published_at: String,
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

pub fn select_best_asset_for_platform(
    assets: &[Value],
    target_os: &str,
    target_arch: &str,
) -> Option<(String, String)> {
    let preferred_exts: &[&str] = match target_os {
        "windows" => &[".exe", ".msi"],
        "macos" => &[".dmg", ".app.tar.gz"],
        _ => &[".AppImage", ".deb", ".rpm"],
    };
    let arch_tokens: &[&str] = if target_arch == "aarch64" || target_arch == "arm64" {
        &["arm64", "aarch64"]
    } else {
        &["x64", "x86_64", "amd64"]
    };

    // 1. Prefer asset matching both OS extension AND CPU architecture
    for ext in preferred_exts {
        if let Some(found) = assets.iter().find(|a| {
            let Some(name) = a["name"].as_str() else {
                return false;
            };
            let lower = name.to_lowercase();
            name.ends_with(ext) && arch_tokens.iter().any(|tok| lower.contains(tok))
        }) {
            if let (Some(name), Some(url)) = (
                found["name"].as_str(),
                found["browser_download_url"].as_str(),
            ) {
                return Some((name.to_string(), url.to_string()));
            }
        }
    }

    // 2. Fallback to OS extension match
    for ext in preferred_exts {
        if let Some(found) = assets.iter().find(|a| {
            a["name"]
                .as_str()
                .map(|n| n.ends_with(ext))
                .unwrap_or(false)
        }) {
            if let (Some(name), Some(url)) = (
                found["name"].as_str(),
                found["browser_download_url"].as_str(),
            ) {
                return Some((name.to_string(), url.to_string()));
            }
        }
    }

    None
}

fn fetch_github_json(url: &str) -> Result<Value, String> {
    let resp = ureq::get(url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Ledger-Desktop-Updater")
        .call()
        .map_err(|e| format!("Unable to reach GitHub: {e}"))?;
    let body = resp
        .into_body()
        .read_to_string()
        .map_err(|e| format!("Failed reading GitHub response: {e}"))?;
    serde_json::from_str::<Value>(&body)
        .map_err(|e| format!("Invalid JSON from GitHub: {e}"))
}

fn build_status_from_release_json(release: &Value, current_version: &str, release_page: &str) -> AppUpdateStatus {
    let tag = release["tag_name"]
        .as_str()
        .unwrap_or(current_version)
        .trim_start_matches('v')
        .to_string();
    let html_url = release["html_url"]
        .as_str()
        .unwrap_or(release_page)
        .to_string();
    let published_at = release["published_at"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let notes = release["body"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(1200)
        .collect::<String>();

    let (asset_name, download_url) = release["assets"]
        .as_array()
        .and_then(|arr| {
            select_best_asset_for_platform(arr, std::env::consts::OS, std::env::consts::ARCH)
        })
        .unwrap_or_else(|| (String::new(), html_url.clone()));

    let update_available = parse_semver_tuple(&tag) > parse_semver_tuple(current_version);
    AppUpdateStatus {
        current_version: current_version.to_string(),
        latest_version: tag,
        update_available,
        release_url: html_url,
        release_notes: notes,
        download_url,
        asset_name,
        published_at,
        checked_offline: false,
        error_message: None,
    }
}

pub fn check_github_latest_release(current_version: &str) -> AppUpdateStatus {
    let release_page = "https://github.com/jtstogner/ledger/releases".to_string();
    let offline_fallback = |msg: String| AppUpdateStatus {
        current_version: current_version.to_string(),
        latest_version: current_version.to_string(),
        update_available: false,
        release_url: release_page.clone(),
        release_notes: String::new(),
        download_url: release_page.clone(),
        asset_name: String::new(),
        published_at: String::new(),
        checked_offline: true,
        error_message: Some(msg),
    };

    // 1. Standard GitHub /releases/latest
    if let Ok(json) = fetch_github_json("https://api.github.com/repos/jtstogner/ledger/releases/latest") {
        if json["tag_name"].as_str().is_some() {
            return build_status_from_release_json(&json, current_version, &release_page);
        }
    }

    // 2. Fallback to /releases list (in case only prereleases exist)
    if let Ok(Value::Array(releases)) =
        fetch_github_json("https://api.github.com/repos/jtstogner/ledger/releases?per_page=10")
    {
        if let Some(rel) = releases
            .iter()
            .find(|r| !r["draft"].as_bool().unwrap_or(false) && r["tag_name"].as_str().is_some())
        {
            return build_status_from_release_json(rel, current_version, &release_page);
        }
    }

    // 3. Fallback to /tags if releases haven't been published yet
    match fetch_github_json("https://api.github.com/repos/jtstogner/ledger/tags?per_page=20") {
        Ok(Value::Array(tags)) => {
            if let Some(best_tag) = tags
                .iter()
                .filter_map(|t| t["name"].as_str())
                .max_by_key(|name| parse_semver_tuple(name))
            {
                let latest_ver = best_tag.trim_start_matches('v').to_string();
                let tag_url = format!("https://github.com/jtstogner/ledger/releases/tag/{best_tag}");
                return AppUpdateStatus {
                    current_version: current_version.to_string(),
                    latest_version: latest_ver.clone(),
                    update_available: parse_semver_tuple(&latest_ver) > parse_semver_tuple(current_version),
                    release_url: tag_url.clone(),
                    release_notes: "Source tag detected on GitHub. Download installers from GitHub Releases once build finishes.".to_string(),
                    download_url: tag_url,
                    asset_name: String::new(),
                    published_at: String::new(),
                    checked_offline: false,
                    error_message: None,
                };
            }
            AppUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                update_available: false,
                release_url: release_page.clone(),
                release_notes: String::new(),
                download_url: release_page,
                asset_name: String::new(),
                published_at: String::new(),
                checked_offline: false,
                error_message: None,
            }
        }
        Ok(_) => offline_fallback("Unexpected GitHub response format.".to_string()),
        Err(e) => offline_fallback(e),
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

        let assets = vec![
            serde_json::json!({"name": "Ledger_0.8.0_x64-setup.exe", "browser_download_url": "https://example.com/win-x64.exe"}),
            serde_json::json!({"name": "Ledger_0.8.0_arm64-setup.exe", "browser_download_url": "https://example.com/win-arm64.exe"}),
            serde_json::json!({"name": "Ledger_0.8.0_aarch64.dmg", "browser_download_url": "https://example.com/mac-arm64.dmg"}),
            serde_json::json!({"name": "Ledger_0.8.0_x64.dmg", "browser_download_url": "https://example.com/mac-x64.dmg"}),
            serde_json::json!({"name": "Ledger_0.8.0_amd64.AppImage", "browser_download_url": "https://example.com/linux-x64.AppImage"}),
            serde_json::json!({"name": "Ledger_0.8.0_arm64.AppImage", "browser_download_url": "https://example.com/linux-arm64.AppImage"}),
        ];
        assert_eq!(
            select_best_asset_for_platform(&assets, "windows", "x86_64").unwrap().0,
            "Ledger_0.8.0_x64-setup.exe"
        );
        assert_eq!(
            select_best_asset_for_platform(&assets, "windows", "aarch64").unwrap().0,
            "Ledger_0.8.0_arm64-setup.exe"
        );
        assert_eq!(
            select_best_asset_for_platform(&assets, "macos", "aarch64").unwrap().0,
            "Ledger_0.8.0_aarch64.dmg"
        );
        assert_eq!(
            select_best_asset_for_platform(&assets, "linux", "x86_64").unwrap().0,
            "Ledger_0.8.0_amd64.AppImage"
        );
    }
}
