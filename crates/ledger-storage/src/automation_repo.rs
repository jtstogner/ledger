use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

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
    #[serde(default)]
    pub cert_asset_name: String,
    #[serde(default)]
    pub cert_download_url: String,
    #[serde(default)]
    pub installer_kind: String,
    #[serde(default)]
    pub installed_bundle_type: String,
    #[serde(default)]
    pub can_auto_install: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInstallProgress {
    pub phase: String,
    pub message: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInstallResult {
    pub installed: bool,
    pub installer_launched: bool,
    pub cert_updated: bool,
    pub cert_thumbprint: Option<String>,
    pub relaunch_recommended: bool,
    pub should_exit_now: bool,
    pub downloaded_path: String,
    pub message: String,
}

fn parse_semver_tuple(v: &str) -> (u64, u64, u64) {
    let cleaned = v.trim().trim_start_matches('v');
    let mut parts = cleaned.split(['.', '-', '+']);
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn detect_linux_preferred_exts(
    is_appimage: bool,
    has_dpkg: bool,
    has_rpm: bool,
) -> &'static [&'static str] {
    if is_appimage {
        &[".AppImage", ".deb", ".rpm"]
    } else if has_dpkg {
        &[".deb", ".AppImage", ".rpm"]
    } else if has_rpm {
        &[".rpm", ".AppImage", ".deb"]
    } else {
        &[".AppImage", ".deb", ".rpm"]
    }
}

pub fn preferred_exts_for_bundle_hint(
    bundle_hint: Option<&str>,
    target_os: &str,
) -> &'static [&'static str] {
    match bundle_hint {
        Some("deb") => &[".deb", ".AppImage", ".rpm"],
        Some("rpm") => &[".rpm", ".AppImage", ".deb"],
        Some("appimage") => &[".AppImage", ".deb", ".rpm"],
        Some("msi") => &[".msi", ".exe"],
        Some("nsis") => &[".exe", ".msi"],
        Some("dmg") => &[".dmg", ".app.tar.gz"],
        _ => match target_os {
            "windows" => &[".exe", ".msi"],
            "macos" => &[".dmg", ".app.tar.gz"],
            _ => runtime_linux_preferred_exts(),
        },
    }
}

fn runtime_linux_preferred_exts() -> &'static [&'static str] {
    let is_appimage = std::env::var_os("APPIMAGE").is_some();
    let has_dpkg = Path::new("/usr/bin/dpkg").exists() || Path::new("/etc/debian_version").exists();
    let has_rpm = Path::new("/usr/bin/rpm").exists();
    detect_linux_preferred_exts(is_appimage, has_dpkg, has_rpm)
}

pub fn select_best_asset_with_exts(
    assets: &[Value],
    preferred_exts: &[&str],
    target_arch: &str,
) -> Option<(String, String)> {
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
    select_best_asset_with_exts(assets, preferred_exts, target_arch)
}

pub fn select_windows_cert_asset(assets: &[Value]) -> Option<(String, String)> {
    let preferred = assets.iter().find(|a| {
        a["name"]
            .as_str()
            .map(|n| n.eq_ignore_ascii_case("not-rocket-science-codesign.cer"))
            .unwrap_or(false)
    });
    let found = preferred.or_else(|| {
        assets.iter().find(|a| {
            a["name"]
                .as_str()
                .map(|n| n.to_lowercase().ends_with(".cer"))
                .unwrap_or(false)
        })
    })?;

    let name = found["name"].as_str()?.to_string();
    let url = found["browser_download_url"].as_str()?.to_string();
    Some((name, url))
}

pub fn classify_installer_kind(asset_name: &str) -> (&'static str, bool) {
    let lower = asset_name.trim().to_lowercase();
    if lower.ends_with(".exe") {
        ("windows-nsis", true)
    } else if lower.ends_with(".msi") {
        ("windows-msi", true)
    } else if lower.ends_with(".deb") {
        ("linux-deb", true)
    } else if lower.ends_with(".rpm") {
        ("linux-rpm", true)
    } else if lower.ends_with(".appimage") {
        ("linux-appimage", true)
    } else if lower.ends_with(".dmg") {
        ("macos-dmg", true)
    } else {
        ("manual", false)
    }
}

pub fn validate_github_release_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    let allowed = trimmed.starts_with("https://github.com/jtstogner/ledger/")
        || trimmed.starts_with("https://objects.githubusercontent.com/");
    if !allowed {
        return Err(format!(
            "Refusing to download update from untrusted URL: {trimmed}"
        ));
    }
    Ok(())
}

pub fn sanitize_asset_filename(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err(format!("Invalid release asset filename: '{name}'"));
    }
    Ok(trimmed.to_string())
}

pub fn download_release_file<F>(
    url: &str,
    dest_path: &Path,
    mut on_progress: F,
) -> Result<u64, String>
where
    F: FnMut(u64, Option<u64>),
{
    validate_github_release_url(url)?;
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating update directory: {e}"))?;
    }

    let part_path = dest_path.with_extension(format!(
        "{}.part",
        dest_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("bin")
    ));
    let _ = fs::remove_file(&part_path);

    let resp = ureq::get(url)
        .header("User-Agent", "Ledger-Desktop-Updater")
        .call()
        .map_err(|e| format!("Failed downloading release asset: {e}"))?;

    let total_bytes = resp.body().content_length();
    let mut reader = resp
        .into_body()
        .into_with_config()
        .limit(512 * 1024 * 1024)
        .reader();

    let mut out = File::create(&part_path)
        .map_err(|e| format!("Failed creating staging file {}: {e}", part_path.display()))?;
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;
    let mut reported_first = false;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download read error: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])
            .map_err(|e| format!("Download write error: {e}"))?;
        downloaded += n as u64;
        if !reported_first || downloaded.saturating_sub(last_reported) >= 256 * 1024 {
            on_progress(downloaded, total_bytes);
            last_reported = downloaded;
            reported_first = true;
        }
    }

    out.flush()
        .map_err(|e| format!("Failed flushing downloaded file: {e}"))?;
    drop(out);

    if downloaded == 0 {
        let _ = fs::remove_file(&part_path);
        return Err("Downloaded release asset was empty (0 bytes).".to_string());
    }

    on_progress(downloaded, total_bytes);
    if dest_path.exists() {
        let _ = fs::remove_file(dest_path);
    }
    fs::rename(&part_path, dest_path)
        .map_err(|e| format!("Failed finalizing downloaded file: {e}"))?;

    Ok(downloaded)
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

fn build_status_from_release_json(
    release: &Value,
    current_version: &str,
    release_page: &str,
    bundle_hint: Option<&str>,
) -> AppUpdateStatus {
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

    let preferred_exts = preferred_exts_for_bundle_hint(bundle_hint, std::env::consts::OS);
    let assets = release["assets"].as_array();
    let (asset_name, download_url) = assets
        .and_then(|arr| {
            select_best_asset_with_exts(arr, preferred_exts, std::env::consts::ARCH)
        })
        .unwrap_or_else(|| (String::new(), html_url.clone()));

    let (cert_asset_name, cert_download_url) = assets
        .and_then(|arr| select_windows_cert_asset(arr))
        .unwrap_or_else(|| (String::new(), String::new()));

    let (installer_kind, can_auto_install) = classify_installer_kind(&asset_name);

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
        cert_asset_name,
        cert_download_url,
        installer_kind: installer_kind.to_string(),
        installed_bundle_type: bundle_hint.unwrap_or("auto").to_string(),
        can_auto_install,
    }
}

pub fn check_github_latest_release(current_version: &str) -> AppUpdateStatus {
    check_github_latest_release_for_bundle(current_version, None)
}

pub fn check_github_latest_release_for_bundle(
    current_version: &str,
    bundle_hint: Option<&str>,
) -> AppUpdateStatus {
    let release_page = "https://github.com/jtstogner/ledger/releases".to_string();
    let installed_bundle_type = bundle_hint.unwrap_or("auto").to_string();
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
        cert_asset_name: String::new(),
        cert_download_url: String::new(),
        installer_kind: "manual".to_string(),
        installed_bundle_type: installed_bundle_type.clone(),
        can_auto_install: false,
    };

    // 1. Standard GitHub /releases/latest
    if let Ok(json) = fetch_github_json("https://api.github.com/repos/jtstogner/ledger/releases/latest") {
        if json["tag_name"].as_str().is_some() {
            return build_status_from_release_json(&json, current_version, &release_page, bundle_hint);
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
            return build_status_from_release_json(rel, current_version, &release_page, bundle_hint);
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
                    cert_asset_name: String::new(),
                    cert_download_url: String::new(),
                    installer_kind: "manual".to_string(),
                    installed_bundle_type: installed_bundle_type.clone(),
                    can_auto_install: false,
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
                cert_asset_name: String::new(),
                cert_download_url: String::new(),
                installer_kind: "manual".to_string(),
                installed_bundle_type,
                can_auto_install: false,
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

        assert_eq!(detect_linux_preferred_exts(false, true, false)[0], ".deb");
        assert_eq!(detect_linux_preferred_exts(false, false, true)[0], ".rpm");
        assert_eq!(detect_linux_preferred_exts(true, true, false)[0], ".AppImage");

        let linux_assets = vec![
            serde_json::json!({"name": "Ledger_0.9.0_amd64.AppImage", "browser_download_url": "https://github.com/jtstogner/ledger/releases/download/v0.9.0/Ledger_0.9.0_amd64.AppImage"}),
            serde_json::json!({"name": "Ledger_0.9.0_amd64.deb", "browser_download_url": "https://github.com/jtstogner/ledger/releases/download/v0.9.0/Ledger_0.9.0_amd64.deb"}),
            serde_json::json!({"name": "Ledger-0.9.0-1.x86_64.rpm", "browser_download_url": "https://github.com/jtstogner/ledger/releases/download/v0.9.0/Ledger-0.9.0-1.x86_64.rpm"}),
            serde_json::json!({"name": "not-rocket-science-codesign.cer", "browser_download_url": "https://github.com/jtstogner/ledger/releases/download/v0.9.0/not-rocket-science-codesign.cer"}),
        ];
        assert_eq!(
            select_best_asset_with_exts(&linux_assets, detect_linux_preferred_exts(false, true, false), "x86_64").unwrap().0,
            "Ledger_0.9.0_amd64.deb"
        );
        assert_eq!(
            select_windows_cert_asset(&linux_assets).unwrap().0,
            "not-rocket-science-codesign.cer"
        );

        assert_eq!(classify_installer_kind("Ledger_0.9.0_x64-setup.exe"), ("windows-nsis", true));
        assert_eq!(classify_installer_kind("Ledger_0.9.0_x64_en-US.msi"), ("windows-msi", true));
        assert_eq!(classify_installer_kind("Ledger_0.9.0_amd64.deb"), ("linux-deb", true));
        assert_eq!(classify_installer_kind("Ledger-0.9.0-1.x86_64.rpm"), ("linux-rpm", true));
        assert_eq!(classify_installer_kind("Ledger_0.9.0_amd64.AppImage"), ("linux-appimage", true));
        assert_eq!(classify_installer_kind("Ledger_0.9.0_aarch64.dmg"), ("macos-dmg", true));
        assert_eq!(classify_installer_kind("release.tar.gz"), ("manual", false));

        assert!(validate_github_release_url("https://github.com/jtstogner/ledger/releases/download/v0.9.0/Ledger_0.9.0_amd64.deb").is_ok());
        assert!(validate_github_release_url("http://github.com/jtstogner/ledger/releases/download/v0.9.0/a.deb").is_err());
        assert!(validate_github_release_url("https://evil.example.com/payload.exe").is_err());

        assert_eq!(sanitize_asset_filename("Ledger_0.9.0_x64-setup.exe").unwrap(), "Ledger_0.9.0_x64-setup.exe");
        assert!(sanitize_asset_filename("../evil.exe").is_err());
        assert!(sanitize_asset_filename("a/b.deb").is_err());
        assert!(sanitize_asset_filename("").is_err());

        assert_eq!(
            select_best_asset_with_exts(
                &linux_assets,
                preferred_exts_for_bundle_hint(Some("deb"), "linux"),
                "x86_64"
            ).unwrap().0,
            "Ledger_0.9.0_amd64.deb"
        );
        assert_eq!(
            select_best_asset_with_exts(
                &linux_assets,
                preferred_exts_for_bundle_hint(Some("rpm"), "linux"),
                "x86_64"
            ).unwrap().0,
            "Ledger-0.9.0-1.x86_64.rpm"
        );
        assert_eq!(
            select_best_asset_with_exts(
                &linux_assets,
                preferred_exts_for_bundle_hint(Some("appimage"), "linux"),
                "x86_64"
            ).unwrap().0,
            "Ledger_0.9.0_amd64.AppImage"
        );
        let win_assets = vec![
            serde_json::json!({"name": "Ledger_0.10.0_x64-setup.exe", "browser_download_url": "https://github.com/jtstogner/ledger/releases/download/v0.10.0/Ledger_0.10.0_x64-setup.exe"}),
            serde_json::json!({"name": "Ledger_0.10.0_x64_en-US.msi", "browser_download_url": "https://github.com/jtstogner/ledger/releases/download/v0.10.0/Ledger_0.10.0_x64_en-US.msi"}),
        ];
        assert_eq!(
            select_best_asset_with_exts(
                &win_assets,
                preferred_exts_for_bundle_hint(Some("msi"), "windows"),
                "x86_64"
            ).unwrap().0,
            "Ledger_0.10.0_x64_en-US.msi"
        );
        assert_eq!(
            select_best_asset_with_exts(
                &win_assets,
                preferred_exts_for_bundle_hint(Some("nsis"), "windows"),
                "x86_64"
            ).unwrap().0,
            "Ledger_0.10.0_x64-setup.exe"
        );
    }
}
