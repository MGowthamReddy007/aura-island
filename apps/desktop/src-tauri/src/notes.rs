use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings_store::{now_millis, NoteRecord, SettingsStore};

#[tauri::command]
pub fn list_notes(app: AppHandle) -> Result<Vec<NoteRecord>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.list_notes()
}

#[tauri::command]
pub fn save_note(
    app: AppHandle,
    id: Option<String>,
    title: String,
    body: String,
    is_checklist: bool,
    pinned: bool,
) -> Result<Vec<NoteRecord>, String> {
    let sanitized_title: String = title
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    let clean_title = if sanitized_title.is_empty() {
        "Quick Note".to_string()
    } else {
        sanitized_title
    };
    let clean_body: String = body
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(20_000)
        .collect();

    let now = now_millis();
    let note = NoteRecord {
        id: id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("note-{now}")),
        title: clean_title,
        body: clean_body,
        is_checklist,
        pinned,
        updated_at: now,
    };

    let store = app.state::<Arc<SettingsStore>>();
    store.upsert_note(&note)?;
    let list = store.list_notes()?;
    let _ = app.emit("notes://updated", &list);
    Ok(list)
}

#[tauri::command]
pub fn delete_note(app: AppHandle, id: String) -> Result<Vec<NoteRecord>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.delete_note(&id)?;
    let list = store.list_notes()?;
    let _ = app.emit("notes://updated", &list);
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_roundtrip_and_pinned_sort() {
        let store = SettingsStore::open_in_memory().unwrap();
        store
            .upsert_note(&NoteRecord {
                id: "n1".into(),
                title: "Scratch".into(),
                body: "Buy milk".into(),
                is_checklist: false,
                pinned: false,
                updated_at: 100,
            })
            .unwrap();
        store
            .upsert_note(&NoteRecord {
                id: "n2".into(),
                title: "Pinned Tasks".into(),
                body: "[ ] Ship Step 5".into(),
                is_checklist: true,
                pinned: true,
                updated_at: 50,
            })
            .unwrap();

        let notes = store.list_notes().unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].id, "n2");
    }
}
