use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings_store::{ScreenTimeAppRecord, SettingsStore};
use crate::water::current_date_key;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTimeSnapshot {
    pub date_key: String,
    pub total_seconds: u64,
    pub apps: Vec<ScreenTimeAppRecord>,
}

pub struct ScreenTimeServiceState {
    pub enabled: Arc<AtomicBool>,
    pub worker_running: Arc<AtomicBool>,
}

impl Default for ScreenTimeServiceState {
    fn default() -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(true)),
            worker_running: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[cfg(target_os = "windows")]
fn active_foreground_app_name() -> Option<String> {
    use std::path::Path;
    use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return None;
    }

    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return None;
    };

    let mut buf = [0u16; MAX_PATH as usize];
    let mut size = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    };
    let _ = unsafe { CloseHandle(handle) };

    if ok.is_ok() && size > 0 {
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn active_foreground_app_name() -> Option<String> {
    None
}

pub fn build_screen_time_snapshot(
    date_key: String,
    apps: Vec<ScreenTimeAppRecord>,
) -> ScreenTimeSnapshot {
    let total_seconds = apps.iter().map(|a| a.seconds).sum();
    ScreenTimeSnapshot {
        date_key,
        total_seconds,
        apps,
    }
}

pub fn start_screen_time_tracker(app: AppHandle) {
    let state = app.state::<ScreenTimeServiceState>();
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
        while enabled.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_secs(5));
            if !enabled.load(Ordering::SeqCst) {
                break;
            }
            if let Some(app_name) = active_foreground_app_name() {
                let date_key = current_date_key();
                let store = app.state::<Arc<SettingsStore>>();
                if store
                    .add_screen_time_seconds(&date_key, &app_name, 5)
                    .is_ok()
                {
                    if let Ok(apps) = store.list_screen_time_for_date(&date_key) {
                        let snap = build_screen_time_snapshot(date_key, apps);
                        let _ = app.emit("screen_time://updated", &snap);
                    }
                }
            }
        }
        worker_running.store(false, Ordering::SeqCst);
    });
}

#[tauri::command]
pub fn get_screen_time_today(app: AppHandle) -> Result<ScreenTimeSnapshot, String> {
    let date_key = current_date_key();
    let store = app.state::<Arc<SettingsStore>>();
    let apps = store.list_screen_time_for_date(&date_key)?;
    Ok(build_screen_time_snapshot(date_key, apps))
}

#[tauri::command]
pub fn set_screen_time_enabled(app: AppHandle, enabled: bool) {
    let state = app.state::<ScreenTimeServiceState>();
    state.enabled.store(enabled, Ordering::SeqCst);
    if enabled {
        start_screen_time_tracker(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_screen_time_aggregates_total_and_persists() {
        let store = SettingsStore::open_in_memory().unwrap();
        store
            .add_screen_time_seconds("2026-12-19", "Code", 120)
            .unwrap();
        store
            .add_screen_time_seconds("2026-12-19", "Code", 30)
            .unwrap();
        store
            .add_screen_time_seconds("2026-12-19", "chrome", 60)
            .unwrap();

        let rows = store.list_screen_time_for_date("2026-12-19").unwrap();
        let snap = build_screen_time_snapshot("2026-12-19".into(), rows);
        assert_eq!(snap.total_seconds, 210);
        assert_eq!(snap.apps[0].app_name, "Code");
        assert_eq!(snap.apps[0].seconds, 150);
    }
}
