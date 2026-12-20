use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::permission_broker::execute_brokered;
use crate::rate_limiter::RateLimiter;
use crate::settings_store::{now_millis, LauncherTileRecord, SettingsStore, TileKind};

const SHELL_METACHARS: &[char] = &['&', '|', ';', '`', '$', '<', '>', '"', '\''];

/// Validates an external URL strictly to https:// or http:// with no whitespace, quotes, or control chars.
pub fn validate_external_http_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("URL must be 1–2048 characters.".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || SHELL_METACHARS.contains(&c))
    {
        return Err("URL contains invalid or unsafe characters.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err("External links must start with https:// or http://.".to_string());
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherTileView {
    pub id: String,
    pub label: String,
    pub kind: TileKind,
    pub target: String,
    pub valid: bool,
    pub requires_confirmation: bool,
}

/// Validates whether a launcher tile target looks safe and reachable.
pub fn validate_tile_target(kind: TileKind, target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 || trimmed.chars().any(|c| c.is_control()) {
        return false;
    }

    match kind {
        TileKind::Url => {
            if trimmed
                .chars()
                .any(|c| c.is_whitespace() || SHELL_METACHARS.contains(&c))
            {
                return false;
            }
            let lower = trimmed.to_ascii_lowercase();
            lower.starts_with("https://")
                || lower.starts_with("http://")
                || lower.starts_with("ms-settings:")
        }
        TileKind::Folder => {
            !trimmed.chars().any(|c| SHELL_METACHARS.contains(&c)) && Path::new(trimmed).is_dir()
        }
        TileKind::App => {
            if trimmed.chars().any(|c| SHELL_METACHARS.contains(&c)) {
                return false;
            }
            Path::new(trimmed).exists()
                || (!trimmed.contains(['\\', '/']) && !trimmed.contains(char::is_whitespace))
        }
        TileKind::Script => {
            if trimmed.chars().any(|c| SHELL_METACHARS.contains(&c)) {
                return false;
            }
            let lower = trimmed.to_ascii_lowercase();
            let valid_ext =
                lower.ends_with(".ps1") || lower.ends_with(".bat") || lower.ends_with(".cmd");
            valid_ext && Path::new(trimmed).is_file()
        }
    }
}

pub fn build_tile_view(tile: &LauncherTileRecord) -> LauncherTileView {
    LauncherTileView {
        id: tile.id.clone(),
        label: tile.label.clone(),
        kind: tile.kind,
        target: tile.target.clone(),
        valid: validate_tile_target(tile.kind, &tile.target),
        requires_confirmation: tile.kind == TileKind::Script,
    }
}

pub fn seed_starter_tiles_if_empty(store: &SettingsStore) -> Result<(), String> {
    if !store.list_launcher_tiles()?.is_empty() {
        return Ok(());
    }
    let starters = [
        ("tile-explorer", "Explorer", TileKind::App, "explorer.exe"),
        ("tile-settings", "Settings", TileKind::Url, "ms-settings:"),
        (
            "tile-terminal",
            "PowerShell",
            TileKind::App,
            "powershell.exe",
        ),
    ];
    let now = now_millis();
    for (idx, (id, label, kind, target)) in starters.iter().enumerate() {
        store.upsert_launcher_tile(&LauncherTileRecord {
            id: (*id).to_string(),
            label: (*label).to_string(),
            kind: *kind,
            target: (*target).to_string(),
            created_at: now + idx as i64,
        })?;
    }
    Ok(())
}

fn load_tile_views(store: &SettingsStore) -> Result<Vec<LauncherTileView>, String> {
    let rows = store.list_launcher_tiles()?;
    Ok(rows.iter().map(build_tile_view).collect())
}

fn execute_tile_target(tile: &LauncherTileRecord) -> Result<(), String> {
    if !validate_tile_target(tile.kind, &tile.target) {
        return Err(format!(
            "Tile target is invalid or missing: {}",
            tile.target
        ));
    }

    #[cfg(target_os = "windows")]
    {
        let trimmed = tile.target.trim();
        match tile.kind {
            TileKind::Url | TileKind::Folder => {
                std::process::Command::new("explorer.exe")
                    .arg(trimmed)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            TileKind::App => {
                std::process::Command::new(trimmed)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            TileKind::Script => {
                let lower = trimmed.to_lowercase();
                if lower.ends_with(".ps1") {
                    std::process::Command::new("powershell.exe")
                        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", trimmed])
                        .spawn()
                        .map_err(|e| e.to_string())?;
                } else {
                    std::process::Command::new("cmd.exe")
                        .args(["/C", trimmed])
                        .spawn()
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("Launching tiles is only implemented on Windows".to_string())
    }
}

#[tauri::command]
pub fn list_launcher_tiles(app: AppHandle) -> Result<Vec<LauncherTileView>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    load_tile_views(&store)
}

#[tauri::command]
pub fn add_launcher_tile(
    app: AppHandle,
    label: String,
    kind: TileKind,
    target: String,
) -> Result<Vec<LauncherTileView>, String> {
    let clean_label: String = label
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let clean_target = target.trim().trim_matches('"').to_string();
    if clean_label.is_empty() || clean_target.is_empty() {
        return Err("Tile label and target are required".to_string());
    }
    if clean_target
        .chars()
        .any(|c| c.is_control() || SHELL_METACHARS.contains(&c))
    {
        return Err("Target contains unsupported characters".to_string());
    }
    if kind == TileKind::Url && !validate_tile_target(TileKind::Url, &clean_target) {
        return Err("URLs must start with https://, http://, or ms-settings:".to_string());
    }
    if kind == TileKind::Script && !validate_tile_target(TileKind::Script, &clean_target) {
        return Err("Script tiles must point to an existing .ps1, .bat, or .cmd file".to_string());
    }

    let store = app.state::<Arc<SettingsStore>>();
    let record = LauncherTileRecord {
        id: format!("tile-{}", now_millis()),
        label: clean_label,
        kind,
        target: clean_target,
        created_at: now_millis(),
    };
    store.upsert_launcher_tile(&record)?;
    let views = load_tile_views(&store)?;
    let _ = app.emit("launcher://updated", &views);
    Ok(views)
}

#[tauri::command]
pub fn remove_launcher_tile(app: AppHandle, id: String) -> Result<Vec<LauncherTileView>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.delete_launcher_tile(&id)?;
    let views = load_tile_views(&store)?;
    let _ = app.emit("launcher://updated", &views);
    Ok(views)
}

#[tauri::command]
pub fn launch_tile(app: AppHandle, id: String, confirmed: Option<bool>) -> Result<(), String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("launch_tile", 15, 30)?;
    }
    let store = app.state::<Arc<SettingsStore>>();
    let tiles = store.list_launcher_tiles()?;
    let tile = tiles
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| "Launcher tile not found".to_string())?;

    if tile.kind == TileKind::Script {
        execute_brokered(
            &store,
            "launcher:run_script",
            &tile.target,
            confirmed.unwrap_or(false),
            || execute_tile_target(&tile),
        )
    } else {
        execute_brokered(&store, "launcher:launch", &tile.target, true, || {
            execute_tile_target(&tile)
        })
    }
}

#[tauri::command]
pub fn open_external_url(app: AppHandle, url: String) -> Result<(), String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("open_external_url", 15, 30)?;
    }
    let safe_url = validate_external_http_url(&url)?;
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(&store, "launcher:launch", &safe_url, true, || {
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer.exe")
                .arg(&safe_url)
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err("Opening external URLs is only implemented on Windows".to_string())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_tile_target_rejects_unsafe_url_schemes() {
        assert!(validate_tile_target(TileKind::Url, "https://github.com"));
        assert!(validate_tile_target(TileKind::Url, "ms-settings:bluetooth"));
        assert!(!validate_tile_target(TileKind::Url, "javascript:alert(1)"));
        assert!(!validate_tile_target(
            TileKind::Url,
            "https://evil.test & calc.exe"
        ));
        assert!(!validate_tile_target(TileKind::Script, "cmd.exe & whoami"));
        assert!(!validate_tile_target(TileKind::Url, ""));
    }

    #[test]
    fn test_script_tile_requires_confirmation_through_broker() {
        let store = SettingsStore::open_in_memory().unwrap();
        let err = execute_brokered(&store, "launcher:run_script", "cleanup.ps1", false, || {
            Ok(())
        })
        .expect_err("script must require confirmation");
        assert!(err.starts_with("CONFIRM_REQUIRED:"));
    }
}
