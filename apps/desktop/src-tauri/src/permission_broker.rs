use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::AppHandle;
use tauri::Manager;

use crate::settings_store::{AuditEntry, SettingsStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionTier {
    Read,
    Act,
    Risky,
    External,
}

impl PermissionTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Act => "act",
            Self::Risky => "risky",
            Self::External => "external",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActionPolicy {
    pub action: String,
    pub tier: PermissionTier,
    pub requires_confirmation: bool,
    pub summary: String,
}

/// Maps every command/action identifier to its security tier per Section A5.
pub fn classify_policy(action: &str, target: &str) -> ActionPolicy {
    match action {
        "metrics:read" | "media:read" | "devices:read" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Read,
            requires_confirmation: false,
            summary: format!("Read {target} status"),
        },
        "media:control"
        | "devices:volume"
        | "quick_settings:toggle"
        | "shelf:open"
        | "launcher:launch" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Act,
            requires_confirmation: false,
            summary: format!("Apply user action on {target}"),
        },
        "launcher:run_script" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Risky,
            requires_confirmation: true,
            summary: format!("Run script '{target}'. Scripts can modify files or system state."),
        },
        "process:close" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Risky,
            requires_confirmation: true,
            summary: format!("Close application '{target}'. Unsaved work may be lost."),
        },
        "port:kill" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Risky,
            requires_confirmation: true,
            summary: format!("Terminate process listening on port {target}."),
        },
        "hosts:edit" | "startup:change" | "files:clean" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Risky,
            requires_confirmation: true,
            summary: format!("Modify system configuration ({target})."),
        },
        "mcp:call" | "plugin:execute" => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::External,
            requires_confirmation: true,
            summary: format!("Run external extension action '{target}'."),
        },
        _ => ActionPolicy {
            action: action.to_string(),
            tier: PermissionTier::Risky,
            requires_confirmation: true,
            summary: format!("Unknown action '{action}' on '{target}' requires confirmation."),
        },
    }
}

/// Executes an action through the permission broker, enforcing confirmation and audit logging.
pub fn execute_brokered<T, F>(
    store: &SettingsStore,
    action: &str,
    target: &str,
    confirmed: bool,
    run: F,
) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String>,
{
    let policy = classify_policy(action, target);

    if policy.requires_confirmation && !confirmed {
        let _ = store.append_audit_entry(
            action,
            policy.tier.as_str(),
            target,
            "confirmation_required",
            Some(&policy.summary),
        );
        return Err(format!("CONFIRM_REQUIRED: {}", policy.summary));
    }

    match run() {
        Ok(value) => {
            if matches!(
                policy.tier,
                PermissionTier::Risky | PermissionTier::External
            ) {
                let outcome = if confirmed { "confirmed" } else { "allowed" };
                let _ = store.append_audit_entry(
                    action,
                    policy.tier.as_str(),
                    target,
                    outcome,
                    Some(&policy.summary),
                );
            }
            Ok(value)
        }
        Err(err) => {
            let _ = store.append_audit_entry(
                action,
                policy.tier.as_str(),
                target,
                "failed",
                Some(&err),
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub fn classify_action(action: String, target: String) -> ActionPolicy {
    classify_policy(&action, &target)
}

#[tauri::command]
pub fn list_audit_log(app: AppHandle, limit: Option<usize>) -> Result<Vec<AuditEntry>, String> {
    let store = app.state::<Arc<SettingsStore>>();
    store.list_audit_entries(limit.unwrap_or(50))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_classification() {
        assert_eq!(
            classify_policy("media:read", "session").tier,
            PermissionTier::Read
        );
        assert_eq!(
            classify_policy("media:control", "play").tier,
            PermissionTier::Act
        );
        let risky = classify_policy("process:close", "chrome.exe");
        assert_eq!(risky.tier, PermissionTier::Risky);
        assert!(risky.requires_confirmation);

        let unknown = classify_policy("mystery:op", "x");
        assert_eq!(unknown.tier, PermissionTier::Risky);
        assert!(unknown.requires_confirmation);
    }

    #[test]
    fn test_risky_action_blocks_without_confirmation_and_logs() {
        let store = SettingsStore::open_in_memory().unwrap();
        let err = execute_brokered(&store, "process:close", "notepad.exe", false, || Ok(()))
            .expect_err("must block unconfirmed risky action");
        assert!(err.starts_with("CONFIRM_REQUIRED:"));

        let entries = store.list_audit_entries(10).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].outcome, "confirmation_required");
    }

    #[test]
    fn test_risky_action_succeeds_when_confirmed_and_writes_audit_log() {
        let store = SettingsStore::open_in_memory().unwrap();
        let result = execute_brokered(&store, "port:kill", "3000", true, || Ok(42)).unwrap();
        assert_eq!(result, 42);

        let entries = store.list_audit_entries(10).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].action, "port:kill");
        assert_eq!(entries[0].outcome, "confirmed");
    }
}
