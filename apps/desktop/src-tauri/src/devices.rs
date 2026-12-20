use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

use crate::permission_broker::execute_brokered;
use crate::settings_store::SettingsStore;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppAudioSession {
    pub pid: u32,
    pub name: String,
    pub volume_percent: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothDeviceInfo {
    pub id: String,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioPeakSnapshot {
    pub peak: f32,
    pub left: f32,
    pub right: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DevicesSnapshot {
    pub master_volume_percent: u8,
    pub master_muted: bool,
    pub outputs: Vec<AudioDeviceInfo>,
    pub inputs: Vec<AudioDeviceInfo>,
    pub app_sessions: Vec<AppAudioSession>,
    pub bluetooth_devices: Vec<BluetoothDeviceInfo>,
}

#[cfg(target_os = "windows")]
mod win_devices {
    use super::*;
    use std::path::Path;
    use windows::core::Interface;
    use windows::Devices::Enumeration::DeviceInformation;
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eMultimedia, eRender, EDataFlow, IAudioSessionControl2,
        IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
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
        .map_err(|_| "Devices worker panicked".to_string())?
    }

    fn read_device_id(device: &IMMDevice) -> String {
        unsafe {
            let Ok(pwstr) = device.GetId() else {
                return String::new();
            };
            let s = pwstr.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            s
        }
    }

    fn read_device_name(device: &IMMDevice) -> String {
        unsafe {
            let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
                return "Audio Device".to_string();
            };
            let Ok(val) = store.GetValue(&PKEY_Device_FriendlyName) else {
                return "Audio Device".to_string();
            };
            let s = val.to_string();
            if s.is_empty() {
                "Audio Device".to_string()
            } else {
                s
            }
        }
    }

    fn enumerate_audio_endpoints(
        enumerator: &IMMDeviceEnumerator,
        flow: EDataFlow,
    ) -> Vec<AudioDeviceInfo> {
        let default_id = unsafe { enumerator.GetDefaultAudioEndpoint(flow, eMultimedia) }
            .ok()
            .map(|d| read_device_id(&d))
            .unwrap_or_default();

        let Ok(collection) = (unsafe { enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) })
        else {
            return Vec::new();
        };

        let count = unsafe { collection.GetCount() }.unwrap_or(0);
        let mut list = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(dev) = unsafe { collection.Item(i) } {
                let id = read_device_id(&dev);
                let name = read_device_name(&dev);
                list.push(AudioDeviceInfo {
                    is_default: !default_id.is_empty() && id == default_id,
                    id,
                    name,
                });
            }
        }
        list
    }

    fn process_name_from_pid(pid: u32) -> String {
        if pid == 0 {
            return "System Sounds".to_string();
        }
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            return format!("App ({pid})");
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
                .unwrap_or(full)
        } else {
            format!("App ({pid})")
        }
    }

    fn read_app_sessions(endpoint: &IMMDevice) -> Vec<AppAudioSession> {
        let Ok(mgr) = (unsafe { endpoint.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) })
        else {
            return Vec::new();
        };
        let Ok(session_enum) = (unsafe { mgr.GetSessionEnumerator() }) else {
            return Vec::new();
        };
        let count = unsafe { session_enum.GetCount() }.unwrap_or(0);
        let mut sessions = Vec::new();
        let mut seen_pids = Vec::new();

        for i in 0..count {
            let Ok(ctrl) = (unsafe { session_enum.GetSession(i) }) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(pid) = (unsafe { ctrl2.GetProcessId() }) else {
                continue;
            };
            if pid == 0 || seen_pids.contains(&pid) {
                continue;
            }
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let scalar = unsafe { vol.GetMasterVolume() }.unwrap_or(1.0);
            let muted = unsafe { vol.GetMute() }
                .map(|b| b.as_bool())
                .unwrap_or(false);

            seen_pids.push(pid);
            sessions.push(AppAudioSession {
                pid,
                name: process_name_from_pid(pid),
                volume_percent: (scalar.clamp(0.0, 1.0) * 100.0).round() as u8,
                muted,
            });
        }
        sessions
    }

    fn read_bluetooth_devices() -> Vec<BluetoothDeviceInfo> {
        let Ok(selector) =
            windows::Devices::Bluetooth::BluetoothDevice::GetDeviceSelectorFromPairingState(true)
                .or_else(|_| {
                    Ok::<_, windows::core::Error>(windows::core::HSTRING::from(
                        "System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\"",
                    ))
                })
        else {
            return Vec::new();
        };

        let Ok(op) = DeviceInformation::FindAllAsyncAqsFilter(&selector) else {
            return Vec::new();
        };
        let Ok(devs) = op.get() else {
            return Vec::new();
        };
        let count = devs.Size().unwrap_or(0).min(12);
        let mut list = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(info) = devs.GetAt(i) {
                let id = info.Id().map(|s| s.to_string_lossy()).unwrap_or_default();
                let name = info.Name().map(|s| s.to_string_lossy()).unwrap_or_default();
                if !name.is_empty() {
                    list.push(BluetoothDeviceInfo {
                        id,
                        name,
                        connected: false,
                    });
                }
            }
        }
        list
    }

    pub fn get_snapshot() -> Result<DevicesSnapshot, String> {
        run_in_mta(|| {
            let enumerator: IMMDeviceEnumerator =
                unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                    .map_err(|e| e.to_string())?;

            let outputs = enumerate_audio_endpoints(&enumerator, eRender);
            let inputs = enumerate_audio_endpoints(&enumerator, eCapture);

            let (master_volume_percent, master_muted, app_sessions) = if let Ok(default_out) =
                unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            {
                let (vol_pct, muted) = if let Ok(ep) =
                    unsafe { default_out.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
                {
                    let scalar = unsafe { ep.GetMasterVolumeLevelScalar() }.unwrap_or(0.5);
                    let is_muted = unsafe { ep.GetMute() }
                        .map(|b| b.as_bool())
                        .unwrap_or(false);
                    ((scalar.clamp(0.0, 1.0) * 100.0).round() as u8, is_muted)
                } else {
                    (50, false)
                };
                let apps = read_app_sessions(&default_out);
                (vol_pct, muted, apps)
            } else {
                (50, false, Vec::new())
            };

            let bluetooth_devices = read_bluetooth_devices();

            Ok(DevicesSnapshot {
                master_volume_percent,
                master_muted,
                outputs,
                inputs,
                app_sessions,
                bluetooth_devices,
            })
        })
    }

    pub fn set_master_volume_scalar(percent: u8) -> Result<(), String> {
        run_in_mta(move || {
            let enumerator: IMMDeviceEnumerator =
                unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                    .map_err(|e| e.to_string())?;
            let default_out = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
                .map_err(|e| e.to_string())?;
            let ep = unsafe { default_out.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
                .map_err(|e| e.to_string())?;
            let scalar = (percent.min(100) as f32) / 100.0;
            unsafe { ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null()) }
                .map_err(|e| e.to_string())
        })
    }

    pub fn set_master_mute_flag(muted: bool) -> Result<(), String> {
        run_in_mta(move || {
            let enumerator: IMMDeviceEnumerator =
                unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                    .map_err(|e| e.to_string())?;
            let default_out = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
                .map_err(|e| e.to_string())?;
            let ep = unsafe { default_out.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
                .map_err(|e| e.to_string())?;
            unsafe { ep.SetMute(muted, std::ptr::null()) }.map_err(|e| e.to_string())
        })
    }

    pub fn set_app_session_volume(pid: u32, percent: u8, muted: bool) -> Result<(), String> {
        run_in_mta(move || {
            let enumerator: IMMDeviceEnumerator =
                unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                    .map_err(|e| e.to_string())?;
            let default_out = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
                .map_err(|e| e.to_string())?;
            let mgr = unsafe { default_out.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }
                .map_err(|e| e.to_string())?;
            let session_enum = unsafe { mgr.GetSessionEnumerator() }.map_err(|e| e.to_string())?;
            let count = unsafe { session_enum.GetCount() }.unwrap_or(0);
            let scalar = (percent.min(100) as f32) / 100.0;

            for i in 0..count {
                if let Ok(ctrl) = unsafe { session_enum.GetSession(i) } {
                    if let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() {
                        if unsafe { ctrl2.GetProcessId() }.ok() == Some(pid) {
                            if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                                let _ = unsafe { vol.SetMasterVolume(scalar, std::ptr::null()) };
                                let _ = unsafe { vol.SetMute(muted, std::ptr::null()) };
                                return Ok(());
                            }
                        }
                    }
                }
            }
            Err(format!("Audio session for PID {pid} not found"))
        })
    }
    pub fn read_audio_peak() -> AudioPeakSnapshot {
        use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
        use std::sync::OnceLock;
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;

        struct PeakMeterCache {
            peak_bits: AtomicU32,
            left_bits: AtomicU32,
            right_bits: AtomicU32,
            last_poll_ms: AtomicU64,
            running: AtomicBool,
        }

        static CACHE: OnceLock<PeakMeterCache> = OnceLock::new();
        let cache = CACHE.get_or_init(|| PeakMeterCache {
            peak_bits: AtomicU32::new(0),
            left_bits: AtomicU32::new(0),
            right_bits: AtomicU32::new(0),
            last_poll_ms: AtomicU64::new(0),
            running: AtomicBool::new(false),
        });

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        cache.last_poll_ms.store(now_ms, Ordering::Relaxed);

        if cache
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            std::thread::spawn(move || {
                let _com = ComGuard::enter();
                let mut meter: Option<IAudioMeterInformation> = None;
                let mut ticks_since_rebind = 0u32;

                loop {
                    let cur_ms = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    let last = cache.last_poll_ms.load(Ordering::Relaxed);
                    if cur_ms.saturating_sub(last) > 2_500 {
                        cache.peak_bits.store(0, Ordering::Relaxed);
                        cache.left_bits.store(0, Ordering::Relaxed);
                        cache.right_bits.store(0, Ordering::Relaxed);
                        cache.running.store(false, Ordering::SeqCst);
                        break;
                    }

                    if meter.is_none() || ticks_since_rebind >= 60 {
                        ticks_since_rebind = 0;
                        meter = (|| -> Option<IAudioMeterInformation> {
                            let enumerator: IMMDeviceEnumerator =
                                unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                                    .ok()?;
                            let default_out =
                                unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
                                    .ok()?;
                            unsafe {
                                default_out.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                            }
                            .ok()
                        })();
                    }
                    ticks_since_rebind = ticks_since_rebind.saturating_add(1);

                    if let Some(m) = meter.as_ref() {
                        match unsafe { m.GetPeakValue() } {
                            Ok(val) => {
                                let p = val.clamp(0.0, 1.0);
                                let mut ch = [p, p];
                                let ch_count = unsafe { m.GetMeteringChannelCount() }.unwrap_or(1);
                                if ch_count >= 2 {
                                    let _ = unsafe { m.GetChannelsPeakValues(&mut ch) };
                                }
                                cache.peak_bits.store(p.to_bits(), Ordering::Relaxed);
                                cache
                                    .left_bits
                                    .store(ch[0].clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                                cache
                                    .right_bits
                                    .store(ch[1].clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                            }
                            Err(_) => {
                                meter = None;
                            }
                        }
                    }

                    std::thread::sleep(Duration::from_millis(50));
                }
            });
        }

        AudioPeakSnapshot {
            peak: f32::from_bits(cache.peak_bits.load(Ordering::Relaxed)),
            left: f32::from_bits(cache.left_bits.load(Ordering::Relaxed)),
            right: f32::from_bits(cache.right_bits.load(Ordering::Relaxed)),
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_devices {
    use super::*;
    pub fn read_audio_peak() -> AudioPeakSnapshot {
        AudioPeakSnapshot {
            peak: 0.0,
            left: 0.0,
            right: 0.0,
        }
    }
    pub fn get_snapshot() -> Result<DevicesSnapshot, String> {
        Ok(DevicesSnapshot::default())
    }
    pub fn set_master_volume_scalar(_percent: u8) -> Result<(), String> {
        Err("Core Audio is only available on Windows".to_string())
    }
    pub fn set_master_mute_flag(_muted: bool) -> Result<(), String> {
        Err("Core Audio is only available on Windows".to_string())
    }
    pub fn set_app_session_volume(_pid: u32, _percent: u8, _muted: bool) -> Result<(), String> {
        Err("Core Audio is only available on Windows".to_string())
    }
}

#[tauri::command]
pub fn get_devices_snapshot() -> Result<DevicesSnapshot, String> {
    win_devices::get_snapshot()
}

#[tauri::command]
pub fn set_master_volume(app: AppHandle, percent: u8) -> Result<u8, String> {
    let clamped = percent.min(100);
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(
        &store,
        "devices:volume",
        &format!("master:{clamped}"),
        true,
        || win_devices::set_master_volume_scalar(clamped),
    )?;
    Ok(clamped)
}

#[tauri::command]
pub fn set_master_mute(app: AppHandle, muted: bool) -> Result<bool, String> {
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(
        &store,
        "devices:volume",
        if muted {
            "master:mute"
        } else {
            "master:unmute"
        },
        true,
        || win_devices::set_master_mute_flag(muted),
    )?;
    Ok(muted)
}

#[tauri::command]
pub fn set_app_volume(app: AppHandle, pid: u32, percent: u8, muted: bool) -> Result<(), String> {
    let clamped = percent.min(100);
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(
        &store,
        "devices:volume",
        &format!("pid:{pid}:{clamped}"),
        true,
        || win_devices::set_app_session_volume(pid, clamped, muted),
    )
}

#[tauri::command]
pub fn get_audio_peak() -> AudioPeakSnapshot {
    win_devices::read_audio_peak()
}
