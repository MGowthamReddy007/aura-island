use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings_store::{now_millis, NotificationFeedItem, SettingsStore};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NotificationCapability {
    pub has_package_identity: bool,
    pub supported: bool,
    pub status_message: String,
}

#[cfg(target_os = "windows")]
pub fn detect_package_identity() -> bool {
    use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

    let mut length: u32 = 0;
    let err = unsafe { GetCurrentPackageFullName(&mut length, None) };
    err != APPMODEL_ERROR_NO_PACKAGE
}

#[cfg(not(target_os = "windows"))]
pub fn detect_package_identity() -> bool {
    false
}

pub fn build_capability_status(has_identity: bool) -> NotificationCapability {
    if has_identity {
        NotificationCapability {
            has_package_identity: true,
            supported: true,
            status_message: "Windows notification peek enabled (MSIX package identity active)."
                .to_string(),
        }
    } else {
        NotificationCapability {
            has_package_identity: false,
            supported: false,
            status_message:
                "External Windows notifications require MSIX identity; showing island activity feed."
                    .to_string(),
        }
    }
}

pub fn record_island_notification(app: &AppHandle, source: &str, title: &str, body: &str) {
    let store = app.state::<Arc<SettingsStore>>();
    let now = now_millis();
    let item = NotificationFeedItem {
        id: format!("ntf-{now}"),
        source: source.to_string(),
        title: title.to_string(),
        body: body.to_string(),
        timestamp_ms: now,
    };
    if store.push_notification(&item).is_ok() {
        if let Ok(feed) = store.list_notifications(15) {
            let _ = app.emit("notifications://updated", &feed);
        }
    }
}

#[tauri::command]
pub fn get_notification_capability() -> NotificationCapability {
    build_capability_status(detect_package_identity())
}

#[tauri::command]
pub fn list_recent_notifications(app: AppHandle) -> Result<Vec<NotificationFeedItem>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.list_notifications(15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_capability_degrades_gracefully_without_identity() {
        let unpackaged = build_capability_status(false);
        assert!(!unpackaged.supported);
        assert!(!unpackaged.has_package_identity);
        assert!(unpackaged.status_message.contains("MSIX"));

        let packaged = build_capability_status(true);
        assert!(packaged.supported);
        assert!(packaged.has_package_identity);
    }
}
