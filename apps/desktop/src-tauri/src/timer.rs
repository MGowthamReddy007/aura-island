use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings_store::{now_millis, SettingsStore, TimerRecord, TimerStatus};

pub struct TimerServiceState {
    pub timers: Arc<Mutex<Vec<TimerRecord>>>,
    pub ticker_running: Arc<AtomicBool>,
}

impl TimerServiceState {
    pub fn from_store(store: &SettingsStore) -> Self {
        let initial = store.list_timers().unwrap_or_default();
        Self {
            timers: Arc::new(Mutex::new(initial)),
            ticker_running: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// Advances all running timers by 1 second and returns whether any timer remains running.
pub fn advance_timers_one_second(timers: &mut [TimerRecord]) -> (bool, Vec<TimerRecord>) {
    let mut any_running = false;
    let mut newly_completed = Vec::new();

    for timer in timers.iter_mut() {
        if timer.status == TimerStatus::Running {
            if timer.remaining_seconds > 1 {
                timer.remaining_seconds -= 1;
                any_running = true;
            } else {
                let mut completed_snapshot = timer.clone();
                completed_snapshot.remaining_seconds = 0;
                completed_snapshot.status = TimerStatus::Completed;
                newly_completed.push(completed_snapshot);

                if timer.repeat && timer.total_seconds > 0 {
                    timer.remaining_seconds = timer.total_seconds;
                    timer.status = TimerStatus::Running;
                    any_running = true;
                } else {
                    timer.remaining_seconds = 0;
                    timer.status = TimerStatus::Completed;
                }
            }
        }
    }

    (any_running, newly_completed)
}

fn ensure_ticker_running(app: AppHandle, state: &TimerServiceState) {
    if state
        .ticker_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let timers = Arc::clone(&state.timers);
    let ticker_running = Arc::clone(&state.ticker_running);

    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));

        let (snapshot, any_running, completed) = {
            let Ok(mut guard) = timers.lock() else {
                break;
            };
            let (any_running, completed) = advance_timers_one_second(&mut guard);
            (guard.clone(), any_running, completed)
        };

        let store = app.state::<Arc<SettingsStore>>();
        for done in &completed {
            if let Some(current) = snapshot.iter().find(|item| item.id == done.id) {
                let _ = store.upsert_timer(current);
            } else {
                let _ = store.upsert_timer(done);
            }
            let _ = app.emit("timer://completed", done);
            let (source, title, body) = if done.kind == "reminder" {
                ("Reminder", "Reminder due", done.label.clone())
            } else {
                (
                    "Timer",
                    "Timer finished",
                    format!("{} completed.", done.label),
                )
            };
            crate::notifications::record_island_notification(&app, source, title, &body);
        }

        let _ = app.emit("timer://updated", &snapshot);

        if !any_running {
            // Persist latest remaining seconds before sleeping
            for timer in &snapshot {
                let _ = store.upsert_timer(timer);
            }
            ticker_running.store(false, Ordering::SeqCst);
            break;
        }
    });
}

fn emit_and_sync(app: &AppHandle, store: &SettingsStore, snapshot: &[TimerRecord]) {
    for timer in snapshot {
        let _ = store.upsert_timer(timer);
    }
    let _ = app.emit("timer://updated", snapshot);
}

#[tauri::command]
pub fn list_timers(app: AppHandle) -> Result<Vec<TimerRecord>, String> {
    let state = app.state::<TimerServiceState>();
    let guard = state
        .timers
        .lock()
        .map_err(|_| "Timer lock poisoned".to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
pub fn create_timer(
    app: AppHandle,
    label: String,
    total_seconds: u32,
    auto_start: Option<bool>,
    kind: Option<String>,
    repeat: Option<bool>,
) -> Result<Vec<TimerRecord>, String> {
    let clamped = total_seconds.clamp(5, 86_400);
    let clean_kind = if kind.as_deref() == Some("reminder") {
        "reminder".to_string()
    } else {
        "timer".to_string()
    };
    let clean_label = if label.trim().is_empty() {
        if clean_kind == "reminder" {
            format!("{}m Reminder", (clamped / 60).max(1))
        } else {
            format!("{}m Timer", (clamped / 60).max(1))
        }
    } else {
        label.trim().to_string()
    };

    let should_start = auto_start.unwrap_or(true);
    let timer = TimerRecord {
        id: format!("tmr-{}", now_millis()),
        label: clean_label,
        total_seconds: clamped,
        remaining_seconds: clamped,
        status: if should_start {
            TimerStatus::Running
        } else {
            TimerStatus::Idle
        },
        kind: clean_kind,
        repeat: repeat.unwrap_or(false),
    };

    let state = app.state::<TimerServiceState>();
    let store = app.state::<Arc<SettingsStore>>();

    let snapshot = {
        let mut guard = state
            .timers
            .lock()
            .map_err(|_| "Timer lock poisoned".to_string())?;
        guard.push(timer);
        guard.clone()
    };

    emit_and_sync(&app, &store, &snapshot);
    if should_start {
        ensure_ticker_running(app.clone(), &state);
    }
    Ok(snapshot)
}

#[tauri::command]
pub fn start_timer(app: AppHandle, id: String) -> Result<Vec<TimerRecord>, String> {
    let state = app.state::<TimerServiceState>();
    let store = app.state::<Arc<SettingsStore>>();

    let snapshot = {
        let mut guard = state
            .timers
            .lock()
            .map_err(|_| "Timer lock poisoned".to_string())?;
        let target = guard
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| "Timer not found".to_string())?;
        if target.remaining_seconds == 0 {
            target.remaining_seconds = target.total_seconds;
        }
        target.status = TimerStatus::Running;
        guard.clone()
    };

    emit_and_sync(&app, &store, &snapshot);
    ensure_ticker_running(app.clone(), &state);
    Ok(snapshot)
}

#[tauri::command]
pub fn pause_timer(app: AppHandle, id: String) -> Result<Vec<TimerRecord>, String> {
    let state = app.state::<TimerServiceState>();
    let store = app.state::<Arc<SettingsStore>>();

    let snapshot = {
        let mut guard = state
            .timers
            .lock()
            .map_err(|_| "Timer lock poisoned".to_string())?;
        let target = guard
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| "Timer not found".to_string())?;
        if target.status == TimerStatus::Running {
            target.status = TimerStatus::Paused;
        }
        guard.clone()
    };

    emit_and_sync(&app, &store, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn reset_timer(app: AppHandle, id: String) -> Result<Vec<TimerRecord>, String> {
    let state = app.state::<TimerServiceState>();
    let store = app.state::<Arc<SettingsStore>>();

    let snapshot = {
        let mut guard = state
            .timers
            .lock()
            .map_err(|_| "Timer lock poisoned".to_string())?;
        let target = guard
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| "Timer not found".to_string())?;
        target.remaining_seconds = target.total_seconds;
        target.status = TimerStatus::Idle;
        guard.clone()
    };

    emit_and_sync(&app, &store, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn snooze_timer(
    app: AppHandle,
    id: String,
    extra_seconds: Option<u32>,
) -> Result<Vec<TimerRecord>, String> {
    let add = extra_seconds.unwrap_or(300).clamp(30, 7200);
    let state = app.state::<TimerServiceState>();
    let store = app.state::<Arc<SettingsStore>>();

    let snapshot = {
        let mut guard = state
            .timers
            .lock()
            .map_err(|_| "Timer lock poisoned".to_string())?;
        let target = guard
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| "Timer not found".to_string())?;
        target.remaining_seconds = target.remaining_seconds.saturating_add(add).min(86_400);
        if target.remaining_seconds > target.total_seconds {
            target.total_seconds = target.remaining_seconds;
        }
        target.status = TimerStatus::Running;
        guard.clone()
    };

    emit_and_sync(&app, &store, &snapshot);
    ensure_ticker_running(app.clone(), &state);
    Ok(snapshot)
}

#[tauri::command]
pub fn delete_timer(app: AppHandle, id: String) -> Result<Vec<TimerRecord>, String> {
    let state = app.state::<TimerServiceState>();
    let store = app.state::<Arc<SettingsStore>>();

    let snapshot = {
        let mut guard = state
            .timers
            .lock()
            .map_err(|_| "Timer lock poisoned".to_string())?;
        guard.retain(|t| t.id != id);
        guard.clone()
    };

    store.delete_timer(&id)?;
    let _ = app.emit("timer://updated", &snapshot);
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_advance_timers_counts_down_and_completes() {
        let mut list = vec![
            TimerRecord {
                id: "1".to_string(),
                label: "Tea".to_string(),
                total_seconds: 10,
                remaining_seconds: 2,
                status: TimerStatus::Running,
                kind: "timer".to_string(),
                repeat: false,
            },
            TimerRecord {
                id: "2".to_string(),
                label: "Paused".to_string(),
                total_seconds: 60,
                remaining_seconds: 30,
                status: TimerStatus::Paused,
                kind: "timer".to_string(),
                repeat: false,
            },
        ];

        let (any_running, completed) = advance_timers_one_second(&mut list);
        assert!(any_running);
        assert!(completed.is_empty());
        assert_eq!(list[0].remaining_seconds, 1);
        assert_eq!(list[1].remaining_seconds, 30);

        let (any_running, completed) = advance_timers_one_second(&mut list);
        assert!(!any_running);
        assert_eq!(completed.len(), 1);
        assert_eq!(list[0].remaining_seconds, 0);
        assert_eq!(list[0].status, TimerStatus::Completed);
    }

    #[test]
    fn test_repeating_reminder_triggers_and_restarts_session() {
        let mut list = vec![TimerRecord {
            id: "rem-1".to_string(),
            label: "Posture Check".to_string(),
            total_seconds: 600,
            remaining_seconds: 1,
            status: TimerStatus::Running,
            kind: "reminder".to_string(),
            repeat: true,
        }];

        let (any_running, completed) = advance_timers_one_second(&mut list);
        assert!(any_running);
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].label, "Posture Check");
        assert_eq!(completed[0].kind, "reminder");
        assert_eq!(list[0].remaining_seconds, 600);
        assert_eq!(list[0].status, TimerStatus::Running);
    }
}
