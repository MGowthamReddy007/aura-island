use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use sysinfo::{Pid, ProcessesToUpdate, System};
use tauri::{AppHandle, Manager};

use crate::permission_broker::execute_brokered;
use crate::rate_limiter::RateLimiter;
use crate::settings_store::SettingsStore;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcessItem {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_mb: f32,
    pub is_protected: bool,
}

const PROTECTED_PROCESS_NAMES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "winlogon.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "explorer.exe",
    "taskmgr.exe",
    "audiodg.exe",
    "sihost.exe",
    "ctfmon.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
];

pub fn is_protected_process(name: &str, pid: u32, self_pid: u32) -> bool {
    if pid <= 4 || pid == self_pid {
        return true;
    }
    let lower = name.trim().to_lowercase();
    PROTECTED_PROCESS_NAMES.iter().any(|p| *p == lower)
}

/// Aggregates process stats by executable name (or top individual PIDs) for S3 Top Apps.
pub fn build_top_processes(
    sys: &System,
    core_count: usize,
    self_pid: u32,
    limit: usize,
) -> Vec<ProcessItem> {
    let mut grouped: HashMap<String, (ProcessItem, f32)> = HashMap::new();
    let cores = core_count.max(1) as f32;

    for (pid, proc_info) in sys.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == 0 {
            continue;
        }
        let name = proc_info.name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("System Idle Process") {
            continue;
        }

        let cpu = (proc_info.cpu_usage() / cores).clamp(0.0, 100.0);
        let mem_mb = proc_info.memory() as f32 / (1024.0 * 1024.0);
        let protected = is_protected_process(&name, pid_u32, self_pid);

        grouped
            .entry(name.clone())
            .and_modify(|(existing, max_mem)| {
                existing.cpu_percent = (existing.cpu_percent + cpu).min(100.0);
                existing.memory_mb += mem_mb;
                existing.is_protected = existing.is_protected || protected;
                if mem_mb > *max_mem {
                    *max_mem = mem_mb;
                    existing.pid = pid_u32;
                }
            })
            .or_insert((
                ProcessItem {
                    pid: pid_u32,
                    name,
                    cpu_percent: cpu,
                    memory_mb: mem_mb,
                    is_protected: protected,
                },
                mem_mb,
            ));
    }

    let mut list: Vec<ProcessItem> = grouped.into_values().map(|(item, _)| item).collect();
    list.sort_by(|a, b| {
        let score_a = a.cpu_percent * 2.0 + (a.memory_mb / 256.0);
        let score_b = b.cpu_percent * 2.0 + (b.memory_mb / 256.0);
        score_b
            .partial_cmp(&score_a)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    list.truncate(limit);
    list
}

fn terminate_process_by_pid(pid: u32, name: &str) -> Result<(), String> {
    let self_pid = std::process::id();
    if is_protected_process(name, pid, self_pid) {
        return Err(format!("'{name}' is a protected Windows system process."));
    }

    let mut sys = System::new();
    let target_pid = Pid::from_u32(pid);
    sys.refresh_processes(ProcessesToUpdate::Some(&[target_pid]), true);

    let Some(proc_info) = sys.process(target_pid) else {
        return Err(format!(
            "Process '{name}' (PID {pid}) is no longer running."
        ));
    };

    if proc_info.kill() {
        Ok(())
    } else {
        Err(format!(
            "Could not close '{name}' (it may require elevated permissions)."
        ))
    }
}

#[tauri::command]
pub fn close_process(
    app: AppHandle,
    pid: u32,
    name: String,
    confirmed: Option<bool>,
) -> Result<(), String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("close_process", 10, 30)?;
    }
    let self_pid = std::process::id();
    if is_protected_process(&name, pid, self_pid) {
        return Err(format!(
            "'{name}' is a protected system process and cannot be closed."
        ));
    }

    let store = app.state::<Arc<SettingsStore>>();
    let target_label = format!("{name} (PID {pid})");
    execute_brokered(
        &store,
        "process:close",
        &target_label,
        confirmed.unwrap_or(false),
        || terminate_process_by_pid(pid, &name),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protected_processes_are_locked() {
        assert!(is_protected_process("System", 4, 9999));
        assert!(is_protected_process("svchost.exe", 812, 9999));
        assert!(is_protected_process("explorer.exe", 1200, 9999));
        assert!(is_protected_process("aura-island-desktop.exe", 9999, 9999));
        assert!(!is_protected_process("notepad.exe", 4242, 9999));
    }
}
