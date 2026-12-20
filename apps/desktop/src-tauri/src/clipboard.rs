use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings_store::{now_millis, ClipboardRecord, SettingsStore};

pub struct ClipboardServiceState {
    pub enabled: Arc<AtomicBool>,
    pub worker_running: Arc<AtomicBool>,
}

impl Default for ClipboardServiceState {
    fn default() -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(true)),
            worker_running: Arc::new(AtomicBool::new(false)),
        }
    }
}

pub fn classify_clipboard_kind(text: &str) -> &'static str {
    let trimmed = text.trim().to_lowercase();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        "url"
    } else {
        "text"
    }
}

pub fn make_preview(text: &str) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let snippet: String = chars.by_ref().take(120).collect();
    if chars.next().is_some() {
        format!("{snippet}...")
    } else {
        snippet
    }
}

#[cfg(target_os = "windows")]
mod win_clip {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    const CF_UNICODETEXT: u32 = 13;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn sequence_number() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    fn is_excluded_by_password_manager() -> bool {
        let exclude_names = [
            "ExcludeClipboardContentFromMonitorProcessing",
            "ClipboardManagerIgnore",
        ];
        for name in exclude_names {
            let wname = to_wide(name);
            let fmt = unsafe { RegisterClipboardFormatW(PCWSTR(wname.as_ptr())) };
            if fmt != 0 && unsafe { IsClipboardFormatAvailable(fmt) }.is_ok() {
                return true;
            }
        }
        false
    }

    pub fn read_text() -> Option<String> {
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }.is_err() {
            return None;
        }
        if unsafe { OpenClipboard(None) }.is_err() {
            return None;
        }

        if is_excluded_by_password_manager() {
            let _ = unsafe { CloseClipboard() };
            return None;
        }

        let result = (|| -> Option<String> {
            let handle = unsafe { GetClipboardData(CF_UNICODETEXT) }.ok()?;
            let hglobal = HGLOBAL(handle.0);
            let ptr = unsafe { GlobalLock(hglobal) } as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            unsafe {
                while len < 65_536 && *ptr.add(len) != 0 {
                    len += 1;
                }
            }
            let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
            let text = String::from_utf16_lossy(slice);
            let _ = unsafe { GlobalUnlock(hglobal) };
            Some(text)
        })();

        let _ = unsafe { CloseClipboard() };
        result
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let wide = to_wide(text);
        let bytes = wide.len() * std::mem::size_of::<u16>();

        unsafe { OpenClipboard(None) }
            .map_err(|_| "Could not open Windows clipboard".to_string())?;
        let _ = unsafe { EmptyClipboard() };

        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }.map_err(|e| {
            let _ = unsafe { CloseClipboard() };
            e.to_string()
        })?;

        let ptr = unsafe { GlobalLock(hmem) } as *mut u16;
        if ptr.is_null() {
            let _ = unsafe { CloseClipboard() };
            return Err("Could not lock clipboard buffer".to_string());
        }

        unsafe {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hmem);
        }

        let res = unsafe { SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))) };
        let _ = unsafe { CloseClipboard() };
        res.map(|_| ()).map_err(|e| e.to_string())
    }
}

#[cfg(not(target_os = "windows"))]
mod win_clip {
    pub fn sequence_number() -> u32 {
        0
    }
    pub fn read_text() -> Option<String> {
        None
    }
    pub fn write_text(_text: &str) -> Result<(), String> {
        Err("Clipboard write requires Windows".to_string())
    }
}

pub fn start_clipboard_watcher(app: AppHandle) {
    let state = app.state::<ClipboardServiceState>();
    if state
        .worker_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let enabled = Arc::clone(&state.enabled);
    let worker_running = Arc::clone(&state.worker_running);

    std::thread::spawn(move || {
        let mut last_seq = win_clip::sequence_number();
        while enabled.load(Ordering::SeqCst) {
            let seq = win_clip::sequence_number();
            if seq != last_seq {
                last_seq = seq;
                if let Some(raw) = win_clip::read_text() {
                    let trimmed = raw.trim();
                    if !trimmed.is_empty() && trimmed.len() <= 32_768 {
                        let now = now_millis();
                        let record = ClipboardRecord {
                            id: format!("clp-{now}"),
                            kind: classify_clipboard_kind(trimmed).to_string(),
                            content: trimmed.to_string(),
                            preview: make_preview(trimmed),
                            pinned: false,
                            created_at: now,
                        };
                        let store = app.state::<Arc<SettingsStore>>();
                        if store.upsert_clipboard_item(&record).is_ok() {
                            if let Ok(items) = store.list_clipboard_items(50) {
                                let _ = app.emit("clipboard://updated", &items);
                            }
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(700));
        }
        worker_running.store(false, Ordering::SeqCst);
    });
}

#[tauri::command]
pub fn set_clipboard_watcher_enabled(app: AppHandle, enabled: bool) {
    let state = app.state::<ClipboardServiceState>();
    state.enabled.store(enabled, Ordering::SeqCst);
    if enabled {
        start_clipboard_watcher(app);
    }
}

#[tauri::command]
pub fn list_clipboard_items(app: AppHandle) -> Result<Vec<ClipboardRecord>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.list_clipboard_items(60)
}

#[tauri::command]
pub fn pin_clipboard_item(
    app: AppHandle,
    id: String,
    pinned: bool,
) -> Result<Vec<ClipboardRecord>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.set_clipboard_pinned(&id, pinned)?;
    let items = store.list_clipboard_items(60)?;
    let _ = app.emit("clipboard://updated", &items);
    Ok(items)
}

#[tauri::command]
pub fn delete_clipboard_item(app: AppHandle, id: String) -> Result<Vec<ClipboardRecord>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.delete_clipboard_item(&id)?;
    let items = store.list_clipboard_items(60)?;
    let _ = app.emit("clipboard://updated", &items);
    Ok(items)
}

#[tauri::command]
pub fn clear_clipboard_history(app: AppHandle) -> Result<Vec<ClipboardRecord>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.clear_unpinned_clipboard()?;
    let items = store.list_clipboard_items(60)?;
    let _ = app.emit("clipboard://updated", &items);
    Ok(items)
}

#[tauri::command]
pub fn copy_clipboard_item(app: AppHandle, id: String) -> Result<(), String> {
    let store = app.state::<Arc<SettingsStore>>();
    let items = store.list_clipboard_items(100)?;
    let target = items
        .into_iter()
        .find(|i| i.id == id)
        .ok_or_else(|| "Clipboard item not found".to_string())?;
    win_clip::write_text(&target.content)
}

#[tauri::command]
pub fn save_clipboard_link(app: AppHandle, url: String) -> Result<Vec<ClipboardRecord>, String> {
    let trimmed = crate::launcher::validate_external_http_url(&url)?;
    let now = now_millis();
    let record = ClipboardRecord {
        id: format!("lnk-{now}"),
        kind: "url".to_string(),
        content: trimmed.clone(),
        preview: make_preview(&trimmed),
        pinned: true,
        created_at: now,
    };
    let store = app.state::<Arc<SettingsStore>>();
    store.upsert_clipboard_item(&record)?;
    let items = store.list_clipboard_items(60)?;
    let _ = app.emit("clipboard://updated", &items);
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clipboard_classification_and_preview() {
        assert_eq!(classify_clipboard_kind("https://auraisland.dev"), "url");
        assert_eq!(classify_clipboard_kind("hello   \n world"), "text");
        assert_eq!(make_preview("hello   \n   world"), "hello world");
    }
}
