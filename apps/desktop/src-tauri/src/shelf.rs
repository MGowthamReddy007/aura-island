use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::permission_broker::execute_brokered;
use crate::settings_store::{now_millis, SettingsStore, ShelfItemRecord};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItemView {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub exists: bool,
    pub extension: String,
    pub pinned_at: i64,
}

pub fn build_shelf_view(record: &ShelfItemRecord) -> ShelfItemView {
    let p = Path::new(&record.path);
    let extension = if record.is_dir {
        "folder".to_string()
    } else {
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default()
    };

    ShelfItemView {
        id: record.id.clone(),
        name: record.name.clone(),
        path: record.path.clone(),
        is_dir: record.is_dir,
        exists: p.exists(),
        extension,
        pinned_at: record.pinned_at,
    }
}

pub fn normalize_dropped_path(raw: &str) -> Option<ShelfItemRecord> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() || trimmed.len() > 1024 || trimmed.chars().any(|c| c.is_control()) {
        return None;
    }
    let path = Path::new(trimmed);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| trimmed.to_string());

    let now = now_millis();
    Some(ShelfItemRecord {
        id: format!("shf-{now}-{}", trimmed.len()),
        name,
        path: trimmed.to_string(),
        is_dir: path.is_dir(),
        pinned_at: now,
    })
}

fn load_views(store: &SettingsStore) -> Result<Vec<ShelfItemView>, String> {
    let rows = store.list_shelf_items()?;
    Ok(rows.iter().map(build_shelf_view).collect())
}

fn open_path_with_shell(path: &str, reveal_only: bool) -> Result<(), String> {
    if path.is_empty() || path.len() > 1024 || path.chars().any(|c| c.is_control()) {
        return Err("Invalid file path".to_string());
    }
    let target = Path::new(path);
    if !target.exists() {
        return Err(format!("Path no longer exists: {path}"));
    }

    #[cfg(target_os = "windows")]
    {
        if reveal_only {
            std::process::Command::new("explorer.exe")
                .arg(format!("/select,{path}"))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            std::process::Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = reveal_only;
        Err("Opening shelf files is only implemented on Windows".to_string())
    }
}

#[tauri::command]
pub fn list_shelf_items(app: AppHandle) -> Result<Vec<ShelfItemView>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    load_views(&store)
}

#[tauri::command]
pub fn add_shelf_paths(app: AppHandle, paths: Vec<String>) -> Result<Vec<ShelfItemView>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    for (idx, raw) in paths.iter().enumerate() {
        if let Some(mut record) = normalize_dropped_path(raw) {
            record.id = format!("{}-{idx}", record.id);
            store.upsert_shelf_item(&record)?;
        }
    }
    let views = load_views(&store)?;
    let _ = app.emit("shelf://updated", &views);
    Ok(views)
}

#[tauri::command]
pub fn remove_shelf_item(app: AppHandle, id: String) -> Result<Vec<ShelfItemView>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.delete_shelf_item(&id)?;
    let views = load_views(&store)?;
    let _ = app.emit("shelf://updated", &views);
    Ok(views)
}

#[tauri::command]
pub fn clear_shelf(app: AppHandle) -> Result<Vec<ShelfItemView>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.clear_shelf_items()?;
    let views = load_views(&store)?;
    let _ = app.emit("shelf://updated", &views);
    Ok(views)
}

#[tauri::command]
pub fn open_shelf_item(
    app: AppHandle,
    path: String,
    reveal_only: Option<bool>,
) -> Result<(), String> {
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(&store, "shelf:open", &path, true, || {
        open_path_with_shell(&path, reveal_only.unwrap_or(false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_dropped_path_strips_quotes_and_extracts_name() {
        let rec = normalize_dropped_path("  \"C:\\Users\\demo\\notes.md\" ").expect("valid path");
        assert_eq!(rec.name, "notes.md");
        assert_eq!(rec.path, "C:\\Users\\demo\\notes.md");
        assert!(normalize_dropped_path("   ").is_none());
    }

    #[test]
    fn test_shelf_view_extracts_extension_and_handles_missing_path() {
        let rec = ShelfItemRecord {
            id: "1".to_string(),
            name: "report.pdf".to_string(),
            path: "Z:\\definitely_missing_aura_island_file.pdf".to_string(),
            is_dir: false,
            pinned_at: 100,
        };
        let view = build_shelf_view(&rec);
        assert!(!view.exists);
        assert_eq!(view.extension, "pdf");
    }
}
