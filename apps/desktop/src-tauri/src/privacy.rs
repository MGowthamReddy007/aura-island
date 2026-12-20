use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyStatus {
    pub mic_in_use: bool,
    pub mic_apps: Vec<String>,
    pub cam_in_use: bool,
    pub cam_apps: Vec<String>,
}

/// Formats a Windows CapabilityAccessManager key name (NonPackaged `#`-delimited path or AUMID).
pub fn format_consent_app_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains('#') {
        let normalized = trimmed.replace('#', "\\");
        return std::path::Path::new(&normalized)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or(normalized);
    }
    if let Some(before_underscore) = trimmed.split('_').next() {
        return before_underscore
            .rsplit('.')
            .next()
            .unwrap_or(before_underscore)
            .to_string();
    }
    trimmed.to_string()
}

#[cfg(target_os = "windows")]
mod win_privacy {
    use super::*;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, REG_QWORD,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_qword(hkey: HKEY, value_name: &str) -> Option<u64> {
        let wname = to_wide(value_name);
        let mut data: u64 = 0;
        let mut size = std::mem::size_of::<u64>() as u32;
        let mut reg_type = REG_QWORD;
        let status = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(wname.as_ptr()),
                None,
                Some(&mut reg_type),
                Some((&mut data as *mut u64).cast::<u8>()),
                Some(&mut size),
            )
        };
        if status == ERROR_SUCCESS {
            Some(data)
        } else {
            None
        }
    }

    fn collect_active_in_key(path: &str, out: &mut Vec<String>) {
        let wpath = to_wide(path);
        let mut root = HKEY::default();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wpath.as_ptr()),
                Some(0),
                KEY_READ,
                &mut root,
            )
        } != ERROR_SUCCESS
        {
            return;
        }

        let mut index = 0_u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    root,
                    index,
                    Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status != ERROR_SUCCESS {
                break;
            }
            index += 1;

            let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if sub_name.eq_ignore_ascii_case("NonPackaged") {
                collect_active_in_key(&format!("{path}\\NonPackaged"), out);
                continue;
            }

            let sub_path = format!("{path}\\{sub_name}");
            let wsub = to_wide(&sub_path);
            let mut sub_key = HKEY::default();
            if unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(wsub.as_ptr()),
                    Some(0),
                    KEY_READ,
                    &mut sub_key,
                )
            } == ERROR_SUCCESS
            {
                let start = read_qword(sub_key, "LastUsedTimeStart").unwrap_or(0);
                let stop = read_qword(sub_key, "LastUsedTimeStop").unwrap_or(1);
                let _ = unsafe { RegCloseKey(sub_key) };

                if start > 0 && stop == 0 {
                    let formatted = format_consent_app_name(&sub_name);
                    if !out.contains(&formatted) {
                        out.push(formatted);
                    }
                }
            }
        }

        let _ = unsafe { RegCloseKey(root) };
    }

    pub fn read_privacy_status() -> PrivacyStatus {
        let mut mic_apps = Vec::new();
        let mut cam_apps = Vec::new();
        collect_active_in_key(
            r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone",
            &mut mic_apps,
        );
        collect_active_in_key(
            r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam",
            &mut cam_apps,
        );
        PrivacyStatus {
            mic_in_use: !mic_apps.is_empty(),
            mic_apps,
            cam_in_use: !cam_apps.is_empty(),
            cam_apps,
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_privacy {
    use super::*;
    pub fn read_privacy_status() -> PrivacyStatus {
        PrivacyStatus::default()
    }
}

#[tauri::command]
pub fn get_privacy_status() -> PrivacyStatus {
    win_privacy::read_privacy_status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_consent_app_name_parses_nonpackaged_and_aumid() {
        assert_eq!(
            format_consent_app_name("C:#Program Files#Google#Chrome#Application#chrome.exe"),
            "chrome"
        );
        assert_eq!(
            format_consent_app_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"),
            "WindowsCamera"
        );
    }
}
