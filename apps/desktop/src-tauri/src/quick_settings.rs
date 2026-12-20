use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

use crate::permission_broker::execute_brokered;
use crate::settings_store::SettingsStore;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RadioStatus {
    pub supported: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuickControlsSnapshot {
    pub keep_awake: bool,
    pub brightness_supported: bool,
    pub brightness_percent: u8,
    pub wifi: RadioStatus,
    pub bluetooth: RadioStatus,
}

pub struct QuickSettingsState {
    pub keep_awake: AtomicBool,
}

impl Default for QuickSettingsState {
    fn default() -> Self {
        Self {
            keep_awake: AtomicBool::new(false),
        }
    }
}

/// Maps known quick-settings pages to strict Windows ms-settings: URIs.
pub fn resolve_windows_settings_uri(page: &str) -> Option<&'static str> {
    match page {
        "wifi" => Some("ms-settings:network-wifi"),
        "bluetooth" => Some("ms-settings:bluetooth"),
        "dnd" => Some("ms-settings:quiethours"),
        "nightlight" => Some("ms-settings:nightlight"),
        "power" => Some("ms-settings:powersleep"),
        "hotspot" => Some("ms-settings:network-mobilehotspot"),
        "airplane" => Some("ms-settings:network-airplanemode"),
        "sound" => Some("ms-settings:sound"),
        "privacy_mic" => Some("ms-settings:privacy-microphone"),
        "privacy_cam" => Some("ms-settings:privacy-webcam"),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
mod win_quick {
    use super::*;
    use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
    };

    struct ComGuard {
        should_uninit: bool,
    }
    impl ComGuard {
        fn enter() -> Self {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Self {
                should_uninit: hr.is_ok(),
            }
        }
    }
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    fn run_in_mta<T, F>(f: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, String> + Send + 'static,
    {
        std::thread::spawn(move || {
            let _com = ComGuard::enter();
            f()
        })
        .join()
        .map_err(|_| "Quick settings worker panicked".to_string())?
    }

    pub fn apply_keep_awake(enabled: bool) -> Result<(), String> {
        let flags = if enabled {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        let prev = unsafe { SetThreadExecutionState(flags) };
        if prev.0 == 0 {
            Err("Could not update execution state".to_string())
        } else {
            Ok(())
        }
    }

    fn read_brightness_dxva2() -> Option<u8> {
        let hmon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let mut count: u32 = 0;
        unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) }.ok()?;
        if count == 0 {
            return None;
        }
        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(hmon, &mut monitors) }.is_err() {
            return None;
        }
        let mut min_b = 0_u32;
        let mut cur_b = 0_u32;
        let mut max_b = 0_u32;
        let ok = unsafe {
            GetMonitorBrightness(
                monitors[0].hPhysicalMonitor,
                &mut min_b,
                &mut cur_b,
                &mut max_b,
            )
        } != 0;
        let _ = unsafe { DestroyPhysicalMonitors(&monitors) };
        if ok && max_b > min_b {
            let pct = (((cur_b - min_b) as f32 / (max_b - min_b) as f32) * 100.0).round() as u8;
            Some(pct.min(100))
        } else {
            None
        }
    }

    fn set_brightness_dxva2(percent: u8) -> bool {
        let hmon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let mut count: u32 = 0;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) }.is_err()
            || count == 0
        {
            return false;
        }
        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(hmon, &mut monitors) }.is_err() {
            return false;
        }

        let mut any_ok = false;
        for mon in &monitors {
            let mut min_b = 0_u32;
            let mut cur_b = 0_u32;
            let mut max_b = 0_u32;
            if unsafe {
                GetMonitorBrightness(mon.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
            } != 0
                && max_b > min_b
            {
                let target =
                    min_b + (((max_b - min_b) as f32) * (percent as f32 / 100.0)).round() as u32;
                if unsafe { SetMonitorBrightness(mon.hPhysicalMonitor, target) } != 0 {
                    any_ok = true;
                }
            }
        }
        let _ = unsafe { DestroyPhysicalMonitors(&monitors) };
        any_ok
    }

    fn read_brightness_wmi() -> Option<u8> {
        let out = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1 -ExpandProperty CurrentBrightness)",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        s.trim().parse::<u8>().ok().map(|v| v.min(100))
    }

    fn set_brightness_wmi(percent: u8) -> Result<(), String> {
        let cmd = format!(
            "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1) | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{ Timeout = 1; Brightness = {} }} | Out-Null",
            percent.min(100)
        );
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err("Display brightness control is unavailable on this monitor".to_string())
        }
    }

    pub fn read_brightness() -> (bool, u8) {
        if let Some(val) = read_brightness_dxva2().or_else(read_brightness_wmi) {
            (true, val)
        } else {
            (false, 100)
        }
    }

    pub fn write_brightness(percent: u8) -> Result<(), String> {
        let clamped = percent.min(100);
        if set_brightness_dxva2(clamped) {
            return Ok(());
        }
        set_brightness_wmi(clamped)
    }

    pub fn read_radios() -> (RadioStatus, RadioStatus) {
        run_in_mta(|| {
            let mut wifi = RadioStatus {
                supported: false,
                enabled: false,
            };
            let mut bluetooth = RadioStatus {
                supported: false,
                enabled: false,
            };

            let Ok(op) = Radio::GetRadiosAsync() else {
                return Ok((wifi, bluetooth));
            };
            let Ok(radios) = op.get() else {
                return Ok((wifi, bluetooth));
            };
            let count = radios.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(radio) = radios.GetAt(i) {
                    let kind = radio.Kind().ok();
                    let on = radio.State().ok() == Some(RadioState::On);
                    if kind == Some(RadioKind::WiFi) {
                        wifi = RadioStatus {
                            supported: true,
                            enabled: on,
                        };
                    } else if kind == Some(RadioKind::Bluetooth) {
                        bluetooth = RadioStatus {
                            supported: true,
                            enabled: on,
                        };
                    }
                }
            }
            Ok((wifi, bluetooth))
        })
        .unwrap_or((
            RadioStatus {
                supported: false,
                enabled: false,
            },
            RadioStatus {
                supported: false,
                enabled: false,
            },
        ))
    }

    pub fn set_radio_state(kind_str: &str, enabled: bool) -> Result<(), String> {
        let target_kind = match kind_str {
            "wifi" => RadioKind::WiFi,
            "bluetooth" => RadioKind::Bluetooth,
            _ => return Err("Unsupported radio kind".to_string()),
        };

        run_in_mta(move || {
            let access = Radio::RequestAccessAsync()
                .map_err(|e| e.to_string())?
                .get()
                .map_err(|e| e.to_string())?;
            if access != RadioAccessStatus::Allowed {
                return Err("Radio access denied by Windows; opening Settings instead".to_string());
            }

            let radios = Radio::GetRadiosAsync()
                .map_err(|e| e.to_string())?
                .get()
                .map_err(|e| e.to_string())?;
            let count = radios.Size().unwrap_or(0);
            let next_state = if enabled {
                RadioState::On
            } else {
                RadioState::Off
            };

            for i in 0..count {
                if let Ok(radio) = radios.GetAt(i) {
                    if radio.Kind().ok() == Some(target_kind) {
                        let status = radio
                            .SetStateAsync(next_state)
                            .map_err(|e| e.to_string())?
                            .get()
                            .map_err(|e| e.to_string())?;
                        if status == RadioAccessStatus::Allowed {
                            return Ok(());
                        }
                        return Err("Windows declined radio toggle".to_string());
                    }
                }
            }
            Err("Matching hardware radio not found".to_string())
        })
    }

    pub fn launch_settings_uri(uri: &str) -> Result<(), String> {
        std::process::Command::new("explorer.exe")
            .arg(uri)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod win_quick {
    use super::*;
    pub fn apply_keep_awake(_enabled: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn read_brightness() -> (bool, u8) {
        (false, 100)
    }
    pub fn write_brightness(_percent: u8) -> Result<(), String> {
        Err("Brightness control requires Windows".to_string())
    }
    pub fn read_radios() -> (RadioStatus, RadioStatus) {
        (
            RadioStatus {
                supported: false,
                enabled: false,
            },
            RadioStatus {
                supported: false,
                enabled: false,
            },
        )
    }
    pub fn set_radio_state(_kind_str: &str, _enabled: bool) -> Result<(), String> {
        Err("Radio control requires Windows".to_string())
    }
    pub fn launch_settings_uri(_uri: &str) -> Result<(), String> {
        Err("Windows Settings only exists on Windows".to_string())
    }
}

#[tauri::command]
pub fn get_quick_controls(app: AppHandle) -> QuickControlsSnapshot {
    let state = app.state::<QuickSettingsState>();
    let keep_awake = state.keep_awake.load(Ordering::SeqCst);
    let (brightness_supported, brightness_percent) = win_quick::read_brightness();
    let (wifi, bluetooth) = win_quick::read_radios();

    QuickControlsSnapshot {
        keep_awake,
        brightness_supported,
        brightness_percent,
        wifi,
        bluetooth,
    }
}

#[tauri::command]
pub fn set_keep_awake(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let state = app.state::<QuickSettingsState>();
    execute_brokered(
        &store,
        "quick_settings:toggle",
        if enabled {
            "keep_awake:on"
        } else {
            "keep_awake:off"
        },
        true,
        || win_quick::apply_keep_awake(enabled),
    )?;
    state.keep_awake.store(enabled, Ordering::SeqCst);
    Ok(enabled)
}

#[tauri::command]
pub fn set_brightness(app: AppHandle, percent: u8) -> Result<u8, String> {
    let clamped = percent.min(100);
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(
        &store,
        "quick_settings:toggle",
        &format!("brightness:{clamped}"),
        true,
        || win_quick::write_brightness(clamped),
    )?;
    Ok(clamped)
}

#[tauri::command]
pub fn toggle_radio(
    app: AppHandle,
    kind: String,
    enabled: bool,
) -> Result<QuickControlsSnapshot, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let target = format!("{kind}:{}", if enabled { "on" } else { "off" });
    if let Err(err) = execute_brokered(&store, "quick_settings:toggle", &target, true, || {
        win_quick::set_radio_state(&kind, enabled)
    }) {
        if let Some(uri) = resolve_windows_settings_uri(&kind) {
            let _ = win_quick::launch_settings_uri(uri);
        }
        return Err(err);
    }

    Ok(get_quick_controls(app))
}

#[tauri::command]
pub fn open_windows_settings(app: AppHandle, page: String) -> Result<(), String> {
    let uri = resolve_windows_settings_uri(&page)
        .ok_or_else(|| format!("Unknown Windows Settings page: {page}"))?;
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(&store, "quick_settings:toggle", uri, true, || {
        win_quick::launch_settings_uri(uri)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_uri_allowlist_blocks_arbitrary_uris() {
        assert_eq!(
            resolve_windows_settings_uri("wifi"),
            Some("ms-settings:network-wifi")
        );
        assert_eq!(
            resolve_windows_settings_uri("nightlight"),
            Some("ms-settings:nightlight")
        );
        assert!(resolve_windows_settings_uri("cmd.exe").is_none());
        assert!(resolve_windows_settings_uri("javascript:alert(1)").is_none());
    }
}
