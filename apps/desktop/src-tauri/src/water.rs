use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings_store::{now_millis, SettingsStore, WaterConfig, WaterEntryRecord};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WaterStatus {
    pub date_key: String,
    pub total_ml: u32,
    pub goal_ml: u32,
    pub cup_ml: u32,
    pub reminder_interval_mins: u32,
    pub reminders_enabled: bool,
    pub next_reminder_mins: u32,
    pub due_now: bool,
    pub instruction: String,
    pub entries: Vec<WaterEntryRecord>,
}

/// Computes an approximate UTC calendar date key (YYYY-MM-DD) without external date crates.
pub fn current_date_key() -> String {
    let days = now_millis() / 86_400_000;
    // Howard Hinnant civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn build_water_status(
    date_key: String,
    entries: Vec<WaterEntryRecord>,
    config: &WaterConfig,
    now_ms: i64,
) -> WaterStatus {
    let total_ml: u32 = entries.iter().map(|e| e.amount_ml).sum();
    let interval_ms = (config.reminder_interval_mins.max(5) as i64) * 60_000;

    let (due_now, next_reminder_mins) =
        if !config.reminders_enabled || total_ml >= config.daily_goal_ml {
            (false, config.reminder_interval_mins)
        } else if let Some(latest) = entries.first() {
            let elapsed = (now_ms - latest.logged_at).max(0);
            if elapsed >= interval_ms {
                (true, 0)
            } else {
                let rem_mins = ((interval_ms - elapsed + 59_999) / 60_000) as u32;
                (false, rem_mins)
            }
        } else {
            (true, 0)
        };

    let instruction = if total_ml >= config.daily_goal_ml {
        "Daily hydration goal reached. Keep sipping comfortably.".to_string()
    } else if due_now {
        format!(
            "Time for {} ml of water. Sip slowly and relax your eyes for 20 seconds.",
            config.cup_ml
        )
    } else {
        format!(
            "Next hydration check in {} min · {} ml left to daily goal.",
            next_reminder_mins,
            config.daily_goal_ml.saturating_sub(total_ml)
        )
    };

    WaterStatus {
        date_key,
        total_ml,
        goal_ml: config.daily_goal_ml,
        cup_ml: config.cup_ml,
        reminder_interval_mins: config.reminder_interval_mins,
        reminders_enabled: config.reminders_enabled,
        next_reminder_mins,
        due_now,
        instruction,
        entries,
    }
}

fn load_status(store: &SettingsStore) -> Result<WaterStatus, String> {
    let date_key = current_date_key();
    let entries = store.list_water_entries(&date_key)?;
    let prefs = store.get_preferences()?;
    Ok(build_water_status(
        date_key,
        entries,
        &prefs.water_config,
        now_millis(),
    ))
}

#[tauri::command]
pub fn get_water_status(app: AppHandle) -> Result<WaterStatus, String> {
    let store = app.state::<Arc<SettingsStore>>();
    load_status(&store)
}

#[tauri::command]
pub fn log_water(app: AppHandle, amount_ml: Option<u32>) -> Result<WaterStatus, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let prefs = store.get_preferences()?;
    let amt = amount_ml
        .unwrap_or(prefs.water_config.cup_ml)
        .clamp(50, 2000);
    let date_key = current_date_key();
    store.add_water_entry(&date_key, amt)?;
    let status = load_status(&store)?;
    let _ = app.emit("water://updated", &status);
    Ok(status)
}

#[tauri::command]
pub fn reset_today_water(app: AppHandle) -> Result<WaterStatus, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let date_key = current_date_key();
    store.clear_water_entries_for_date(&date_key)?;
    let status = load_status(&store)?;
    let _ = app.emit("water://updated", &status);
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_water_status_calculates_goal_and_due_state() {
        let cfg = WaterConfig::default();
        let now = 10_000_000;
        let recent = vec![WaterEntryRecord {
            id: 1,
            date_key: "2026-12-19".into(),
            amount_ml: 500,
            logged_at: now - 10 * 60_000, // 10 mins ago
        }];
        let status = build_water_status("2026-12-19".into(), recent, &cfg, now);
        assert_eq!(status.total_ml, 500);
        assert!(!status.due_now);
        assert_eq!(status.next_reminder_mins, 35);

        let overdue = vec![WaterEntryRecord {
            id: 1,
            date_key: "2026-12-19".into(),
            amount_ml: 500,
            logged_at: now - 50 * 60_000, // 50 mins ago (>45m)
        }];
        let due_status = build_water_status("2026-12-19".into(), overdue, &cfg, now);
        assert!(due_status.due_now);
        assert_eq!(due_status.next_reminder_mins, 0);
    }
}
