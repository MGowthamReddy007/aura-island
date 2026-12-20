pub mod ai_coding;
pub mod ask_agent;
pub mod clipboard;
pub mod devices;
pub mod launcher;
pub mod media;
pub mod metrics;
pub mod notes;
pub mod notifications;
pub mod permission_broker;
pub mod privacy;
pub mod processes;
pub mod quick_settings;
pub mod rate_limiter;
pub mod screen_time;
pub mod secrets;
pub mod settings_store;
pub mod shelf;
pub mod supabase_backup;
pub mod timer;
pub mod water;
pub mod weather;
pub mod window_manager;

use std::sync::Arc;
use tauri::Manager;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use ai_coding::get_ai_coding_usage;
use ask_agent::{ask_assistant, clear_ask_api_key, set_ask_api_key};
use clipboard::{
    clear_clipboard_history, copy_clipboard_item, delete_clipboard_item, list_clipboard_items,
    pin_clipboard_item, save_clipboard_link, set_clipboard_watcher_enabled,
    start_clipboard_watcher, ClipboardServiceState,
};
use devices::{
    get_audio_peak, get_devices_snapshot, set_app_volume, set_master_mute, set_master_volume,
};
use launcher::{
    add_launcher_tile, launch_tile, list_launcher_tiles, open_external_url, remove_launcher_tile,
    seed_starter_tiles_if_empty,
};
use media::{
    fetch_lyrics, media_control, media_seek, subscribe_media, unsubscribe_media, MediaServiceState,
};
use metrics::{
    get_battery_status, set_metrics_interval, subscribe_metrics, unsubscribe_metrics,
    MetricsServiceState,
};
use notes::{delete_note, list_notes, save_note};
use notifications::{get_notification_capability, list_recent_notifications};
use permission_broker::{classify_action, list_audit_log};
use privacy::get_privacy_status;
use processes::close_process;
use quick_settings::{
    get_quick_controls, open_windows_settings, set_brightness, set_keep_awake, toggle_radio,
    QuickSettingsState,
};
use rate_limiter::RateLimiter;
use screen_time::{
    get_screen_time_today, set_screen_time_enabled, start_screen_time_tracker,
    ScreenTimeServiceState,
};
use settings_store::SettingsStore;
use shelf::{add_shelf_paths, clear_shelf, list_shelf_items, open_shelf_item, remove_shelf_item};
use supabase_backup::{
    get_supabase_status, save_supabase_config, supabase_backup_now, supabase_restore_latest,
    supabase_sign_in, supabase_sign_out, supabase_sign_up,
};
use timer::{
    create_timer, delete_timer, list_timers, pause_timer, reset_timer, snooze_timer, start_timer,
    TimerServiceState,
};
use water::{get_water_status, log_water, reset_today_water};
use weather::{fetch_weather, set_weather_auto_location, set_weather_city};
use window_manager::{
    check_fullscreen_suppression, get_island_state, get_preferences, layout_island_window,
    save_preferences, set_active_tab, set_island_state, set_ui_mode, toggle_expand_or_collapse,
    top_margin_for_preferences, IslandManagerState, IslandState,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let toggle_shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::Space);

    tauri::Builder::default()
        .manage(IslandManagerState::default())
        .manage(MediaServiceState::default())
        .manage(MetricsServiceState::default())
        .manage(QuickSettingsState::default())
        .manage(ClipboardServiceState::default())
        .manage(ScreenTimeServiceState::default())
        .manage(RateLimiter::default())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if shortcut == &toggle_shortcut && event.state() == ShortcutState::Pressed {
                        let _ = toggle_expand_or_collapse(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let db_path = app
                .path()
                .app_data_dir()
                .map(|dir| dir.join("aura-island.db"))
                .unwrap_or_else(|_| std::path::PathBuf::from("aura-island.db"));

            let store = Arc::new(
                SettingsStore::open(&db_path)
                    .or_else(|_| SettingsStore::open_in_memory())
                    .expect("failed to initialize SettingsStore"),
            );

            let _ = seed_starter_tiles_if_empty(&store);

            let mut clipboard_enabled = true;
            let mut screen_time_enabled = true;
            let mut notch_style = "mac_notch".to_string();
            if let Ok(prefs) = store.get_preferences() {
                if let Ok(mut guard) = app.state::<IslandManagerState>().inner.lock() {
                    guard.mode = prefs.ui_mode;
                }
                clipboard_enabled = prefs.enabled_tools.iter().any(|t| t == "clipboard");
                screen_time_enabled = prefs.enabled_tools.iter().any(|t| t == "screen_time");
                notch_style = prefs.notch_style;
            }

            let timer_state = TimerServiceState::from_store(&store);
            app.manage(store);
            app.manage(timer_state);

            if clipboard_enabled {
                start_clipboard_watcher(app.handle().clone());
            }
            if screen_time_enabled {
                start_screen_time_tracker(app.handle().clone());
            }

            let window = app
                .get_webview_window("island")
                .expect("main island window must exist");

            let top_margin = top_margin_for_preferences(IslandState::Collapsed, &notch_style);
            let _ = layout_island_window(&window, IslandState::Collapsed, top_margin);
            let _ = app.global_shortcut().register(toggle_shortcut);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_island_state,
            set_island_state,
            set_ui_mode,
            set_active_tab,
            check_fullscreen_suppression,
            get_preferences,
            save_preferences,
            classify_action,
            list_audit_log,
            subscribe_media,
            unsubscribe_media,
            media_control,
            media_seek,
            fetch_lyrics,
            list_timers,
            create_timer,
            start_timer,
            pause_timer,
            reset_timer,
            snooze_timer,
            delete_timer,
            list_shelf_items,
            add_shelf_paths,
            remove_shelf_item,
            clear_shelf,
            open_shelf_item,
            list_launcher_tiles,
            add_launcher_tile,
            remove_launcher_tile,
            launch_tile,
            open_external_url,
            get_notification_capability,
            list_recent_notifications,
            get_battery_status,
            subscribe_metrics,
            unsubscribe_metrics,
            set_metrics_interval,
            close_process,
            get_quick_controls,
            set_keep_awake,
            set_brightness,
            toggle_radio,
            open_windows_settings,
            get_devices_snapshot,
            get_audio_peak,
            set_master_volume,
            set_master_mute,
            set_app_volume,
            get_privacy_status,
            set_clipboard_watcher_enabled,
            list_clipboard_items,
            pin_clipboard_item,
            delete_clipboard_item,
            clear_clipboard_history,
            copy_clipboard_item,
            save_clipboard_link,
            list_notes,
            save_note,
            delete_note,
            get_water_status,
            log_water,
            reset_today_water,
            fetch_weather,
            set_weather_city,
            set_weather_auto_location,
            get_screen_time_today,
            set_screen_time_enabled,
            get_ai_coding_usage,
            ask_assistant,
            set_ask_api_key,
            clear_ask_api_key,
            get_supabase_status,
            save_supabase_config,
            supabase_sign_in,
            supabase_sign_up,
            supabase_sign_out,
            supabase_backup_now,
            supabase_restore_latest,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Aura Island");
}
