use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Position, Size, WebviewWindow,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IslandState {
    Collapsed,
    Peek,
    Expanded,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiMode {
    Simple,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IslandTab {
    Home,
    System,
    Music,
    Timer,
    Shelf,
    Launcher,
    Clipboard,
    Notes,
    Water,
    Weather,
    Calendar,
    Links,
    Messages,
    Converter,
    ScreenTime,
    Analytics,
    AiCoding,
    Dev,
    Ask,
    Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandSnapshot {
    pub state: IslandState,
    pub mode: UiMode,
    pub active_tab: IslandTab,
    pub is_fullscreen_suppressed: bool,
    pub glass_applied: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalBounds {
    pub width: f64,
    pub height: f64,
}

pub struct IslandManagerState {
    pub inner: Mutex<IslandSnapshot>,
    pub fullscreen_ignore_classes: Mutex<Vec<String>>,
}

impl Default for IslandManagerState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(IslandSnapshot {
                state: IslandState::Collapsed,
                mode: UiMode::Simple,
                active_tab: IslandTab::Home,
                is_fullscreen_suppressed: false,
                glass_applied: false,
            }),
            fullscreen_ignore_classes: Mutex::new(vec![
                "Progman".to_string(),
                "WorkerW".to_string(),
                "Shell_TrayWnd".to_string(),
                "Shell_SecondaryTrayWnd".to_string(),
            ]),
        }
    }
}

/// Returns the logical outer window dimensions for each island state.
pub fn bounds_for_state(state: IslandState) -> LogicalBounds {
    match state {
        IslandState::Collapsed => LogicalBounds {
            width: 244.0,
            height: 40.0,
        },
        IslandState::Peek => LogicalBounds {
            width: 364.0,
            height: 56.0,
        },
        IslandState::Expanded => LogicalBounds {
            width: 688.0,
            height: 280.0,
        },
        IslandState::Hidden => LogicalBounds {
            width: 1.0,
            height: 1.0,
        },
    }
}

/// Computes top-center physical coordinates on a monitor with DPI scaling.
pub fn compute_top_center_position(
    monitor_x: i32,
    monitor_y: i32,
    monitor_width_px: u32,
    scale_factor: f64,
    logical_width: f64,
    top_margin_logical: f64,
) -> (i32, i32) {
    let safe_scale = if scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let window_width_px = (logical_width * safe_scale).round() as i32;
    let margin_px = (top_margin_logical * safe_scale).round() as i32;
    let centered_x = monitor_x + ((monitor_width_px as i32 - window_width_px) / 2);
    let top_y = monitor_y + margin_px;
    (centered_x, top_y)
}

/// Ensures Windows DWM does not paint a rectangular system backdrop behind rounded WebView2 corners.
pub fn apply_native_glass_for_theme(
    window: &WebviewWindow,
    _theme: crate::settings_store::ThemeId,
    _reduce_transparency: bool,
) -> bool {
    #[cfg(target_os = "windows")]
    {
        let _ = window_vibrancy::clear_acrylic(window);
        let _ = window.set_shadow(false);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
    }
    false
}

/// Clears legacy GDI clipping and suppresses Windows 11 DWM border/corner artifacts
/// so DirectComposition transparent WebView2 corners render completely smoothly.
pub fn clear_window_region(window: &WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        };
        use windows::Win32::Graphics::Gdi::SetWindowRgn;

        if let Ok(raw_hwnd) = window.hwnd() {
            let hwnd = HWND(raw_hwnd.0);
            unsafe {
                let _ = SetWindowRgn(hwnd, None, true);
                let corner_pref = DWMWCP_DONOTROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &corner_pref as *const _ as *const std::ffi::c_void,
                    std::mem::size_of_val(&corner_pref) as u32,
                );
                let no_border = DWMWA_COLOR_NONE;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR,
                    &no_border as *const _ as *const std::ffi::c_void,
                    std::mem::size_of_val(&no_border) as u32,
                );
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
    }
}

/// Positions and resizes the island window at top-center of its current (or primary) monitor.
pub fn layout_island_window(
    window: &WebviewWindow,
    state: IslandState,
    top_margin_logical: f64,
) -> Result<(), String> {
    if state == IslandState::Hidden {
        window.hide().map_err(|e| e.to_string())?;
        return Ok(());
    }

    let bounds = bounds_for_state(state);
    window
        .set_size(Size::Logical(LogicalSize::new(bounds.width, bounds.height)))
        .map_err(|e| e.to_string())?;

    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .or_else(|| window.primary_monitor().ok().flatten());

    if let Some(mon) = monitor {
        let pos = mon.position();
        let size = mon.size();
        let scale_factor = mon.scale_factor();
        let (x, y) = compute_top_center_position(
            pos.x,
            pos.y,
            size.width,
            scale_factor,
            bounds.width,
            top_margin_logical,
        );
        window
            .set_position(Position::Physical(PhysicalPosition::new(x, y)))
            .map_err(|e| e.to_string())?;
    }

    clear_window_region(window);

    if !window.is_visible().unwrap_or(true) {
        window.show().map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Checks whether a foreground window on Windows covers its entire monitor (game/video fullscreen).
pub fn is_foreground_fullscreen(_window: &WebviewWindow, _ignored_classes: &[String]) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetClassNameW, GetForegroundWindow, GetWindowRect,
        };

        let fg: HWND = unsafe { GetForegroundWindow() };
        if fg.0.is_null() {
            return false;
        }

        if let Ok(own_hwnd) = _window.hwnd() {
            if fg.0 == own_hwnd.0 {
                return false;
            }
        }

        let mut class_buf = [0u16; 128];
        let class_len = unsafe { GetClassNameW(fg, &mut class_buf) };
        if class_len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if _ignored_classes.iter().any(|c| c == &class_name) {
                return false;
            }
        }

        let mut win_rect = RECT::default();
        if unsafe { GetWindowRect(fg, &mut win_rect) }.is_err() {
            return false;
        }

        let monitor = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut mi) }.as_bool() {
            return false;
        }

        let mon = mi.rcMonitor;
        win_rect.left <= mon.left
            && win_rect.top <= mon.top
            && win_rect.right >= mon.right
            && win_rect.bottom >= mon.bottom
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn emit_snapshot(app: &AppHandle, snapshot: &IslandSnapshot) {
    let _ = app.emit("island://state-changed", snapshot);
}

pub fn top_margin_for_preferences(state: IslandState, notch_style: &str) -> f64 {
    if state == IslandState::Expanded || notch_style == "pill_island" {
        8.0
    } else {
        0.0
    }
}

pub fn sync_window_glass_for_state(app: &AppHandle, state: IslandState) -> bool {
    let Some(window) = app.get_webview_window("island") else {
        return false;
    };
    let store = app.state::<std::sync::Arc<crate::settings_store::SettingsStore>>();
    let prefs = store.get_preferences().unwrap_or_default();

    if state == IslandState::Expanded {
        apply_native_glass_for_theme(&window, prefs.theme, prefs.reduce_transparency)
    } else {
        #[cfg(target_os = "windows")]
        {
            let _ = window_vibrancy::clear_acrylic(&window);
        }
        false
    }
}

pub fn transition_state(
    app: &AppHandle,
    next_state: IslandState,
) -> Result<IslandSnapshot, String> {
    let manager_state = app.state::<IslandManagerState>();
    let window = app
        .get_webview_window("island")
        .ok_or_else(|| "Island window not found".to_string())?;

    let store = app.state::<std::sync::Arc<crate::settings_store::SettingsStore>>();
    let notch_style = store
        .get_preferences()
        .map(|p| p.notch_style)
        .unwrap_or_else(|_| "mac_notch".to_string());
    let top_margin = top_margin_for_preferences(next_state, &notch_style);

    layout_island_window(&window, next_state, top_margin)?;
    let glass_applied = sync_window_glass_for_state(app, next_state);

    let snapshot = {
        let mut guard = manager_state
            .inner
            .lock()
            .map_err(|_| "State lock poisoned".to_string())?;
        guard.state = next_state;
        guard.glass_applied = glass_applied;
        guard.clone()
    };

    if next_state == IslandState::Expanded {
        let _ = window.set_focus();
    }

    emit_snapshot(app, &snapshot);
    Ok(snapshot)
}

pub fn toggle_expand_or_collapse(app: &AppHandle) -> Result<IslandSnapshot, String> {
    let current = {
        let manager_state = app.state::<IslandManagerState>();
        let guard = manager_state
            .inner
            .lock()
            .map_err(|_| "State lock poisoned".to_string())?;
        guard.state
    };

    let next = match current {
        IslandState::Expanded => IslandState::Collapsed,
        _ => IslandState::Expanded,
    };
    transition_state(app, next)
}

#[tauri::command]
pub fn get_island_state(app: AppHandle) -> Result<IslandSnapshot, String> {
    let manager_state = app.state::<IslandManagerState>();
    let guard = manager_state
        .inner
        .lock()
        .map_err(|_| "State lock poisoned".to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
pub fn set_island_state(app: AppHandle, state: IslandState) -> Result<IslandSnapshot, String> {
    transition_state(&app, state)
}

#[tauri::command]
pub fn set_ui_mode(app: AppHandle, mode: UiMode) -> Result<IslandSnapshot, String> {
    let manager_state = app.state::<IslandManagerState>();
    let snapshot = {
        let mut guard = manager_state
            .inner
            .lock()
            .map_err(|_| "State lock poisoned".to_string())?;
        guard.mode = mode;
        if mode == UiMode::Simple && guard.active_tab == IslandTab::Dev {
            guard.active_tab = IslandTab::System;
        }
        guard.clone()
    };

    let store = app.state::<std::sync::Arc<crate::settings_store::SettingsStore>>();
    if let Ok(mut prefs) = store.get_preferences() {
        prefs.ui_mode = mode;
        if store.save_preferences(&prefs).is_ok() {
            let safe_prefs = store
                .get_preferences()
                .map(|p| p.redacted_for_ipc())
                .unwrap_or_else(|_| prefs.redacted_for_ipc());
            let _ = app.emit("preferences://updated", &safe_prefs);
        }
    }

    emit_snapshot(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn get_preferences(app: AppHandle) -> Result<crate::settings_store::UserPreferences, String> {
    let store = app.state::<std::sync::Arc<crate::settings_store::SettingsStore>>();
    store.get_preferences().map(|p| p.redacted_for_ipc())
}

#[tauri::command]
pub fn save_preferences(
    app: AppHandle,
    prefs: crate::settings_store::UserPreferences,
) -> Result<crate::settings_store::UserPreferences, String> {
    if prefs.ask_config.provider == "ollama" || prefs.ask_config.provider == "openai_compatible" {
        crate::ask_agent::validate_ai_endpoint(
            &prefs.ask_config.provider,
            &prefs.ask_config.endpoint,
        )?;
    }

    let store = app.state::<std::sync::Arc<crate::settings_store::SettingsStore>>();
    store.save_preferences(&prefs)?;
    let safe_prefs = store.get_preferences()?.redacted_for_ipc();

    let manager_state = app.state::<IslandManagerState>();
    let snapshot = {
        let mut guard = manager_state
            .inner
            .lock()
            .map_err(|_| "State lock poisoned".to_string())?;
        guard.mode = safe_prefs.ui_mode;
        if safe_prefs.ui_mode == UiMode::Simple && guard.active_tab == IslandTab::Dev {
            guard.active_tab = IslandTab::Home;
        }
        guard.clone()
    };
    emit_snapshot(&app, &snapshot);

    if let Some(window) = app.get_webview_window("island") {
        let current_state = manager_state
            .inner
            .lock()
            .map(|g| g.state)
            .unwrap_or(IslandState::Collapsed);
        let top_margin = top_margin_for_preferences(current_state, &safe_prefs.notch_style);
        let _ = layout_island_window(&window, current_state, top_margin);
        let glass_ok = sync_window_glass_for_state(&app, current_state);
        if let Ok(mut guard) = manager_state.inner.lock() {
            guard.glass_applied = glass_ok;
        }
    }

    let clip_enabled = safe_prefs.enabled_tools.iter().any(|t| t == "clipboard");
    crate::clipboard::set_clipboard_watcher_enabled(app.clone(), clip_enabled);
    let st_enabled = safe_prefs.enabled_tools.iter().any(|t| t == "screen_time");
    crate::screen_time::set_screen_time_enabled(app.clone(), st_enabled);
    let _ = app.emit("preferences://updated", &safe_prefs);
    let _ = app.emit(
        "water://updated",
        &crate::water::get_water_status(app.clone()).ok(),
    );
    Ok(safe_prefs)
}

#[tauri::command]
pub fn set_active_tab(app: AppHandle, tab: IslandTab) -> Result<IslandSnapshot, String> {
    let manager_state = app.state::<IslandManagerState>();
    let snapshot = {
        let mut guard = manager_state
            .inner
            .lock()
            .map_err(|_| "State lock poisoned".to_string())?;
        if tab == IslandTab::Dev && guard.mode == UiMode::Simple {
            return Err("Dev tab is only available in Power mode".to_string());
        }
        guard.active_tab = tab;
        guard.clone()
    };
    emit_snapshot(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn check_fullscreen_suppression(app: AppHandle) -> Result<bool, String> {
    let manager_state = app.state::<IslandManagerState>();
    let window = app
        .get_webview_window("island")
        .ok_or_else(|| "Island window not found".to_string())?;
    let ignored = manager_state
        .fullscreen_ignore_classes
        .lock()
        .map_err(|_| "Ignore lock poisoned".to_string())?
        .clone();

    let suppressed = is_foreground_fullscreen(&window, &ignored);
    let mut guard = manager_state
        .inner
        .lock()
        .map_err(|_| "State lock poisoned".to_string())?;
    guard.is_fullscreen_suppressed = suppressed;
    Ok(suppressed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bounds_for_states_match_spec() {
        let collapsed = bounds_for_state(IslandState::Collapsed);
        let peek = bounds_for_state(IslandState::Peek);
        let expanded = bounds_for_state(IslandState::Expanded);

        assert!(collapsed.width < peek.width && peek.width < expanded.width);
        assert!(collapsed.height < peek.height && peek.height < expanded.height);
        assert_eq!(expanded.width, 688.0);
        assert_eq!(expanded.height, 280.0);
    }

    #[test]
    fn test_top_center_position_1080p_100_percent_dpi() {
        let (x, y) = compute_top_center_position(0, 0, 1920, 1.0, 212.0, 8.0);
        assert_eq!(x, (1920 - 212) / 2);
        assert_eq!(y, 8);
    }

    #[test]
    fn test_top_center_position_secondary_monitor_150_percent_dpi() {
        // Secondary monitor starts at x=1920, width 2560px at 1.5x scaling
        let (x, y) = compute_top_center_position(1920, 0, 2560, 1.5, 688.0, 8.0);
        let expected_w = (688.0 * 1.5_f64).round() as i32; // 1032
        assert_eq!(x, 1920 + (2560 - expected_w) / 2);
        assert_eq!(y, 12);
    }

    #[test]
    fn test_top_center_handles_zero_scale_safely() {
        let (x, y) = compute_top_center_position(0, 0, 1920, 0.0, 212.0, 8.0);
        assert_eq!(x, (1920 - 212) / 2);
        assert_eq!(y, 8);
    }
}
