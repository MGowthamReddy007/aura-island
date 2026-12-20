use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};

use crate::processes::{build_top_processes, ProcessItem};

pub const RING_BUFFER_CAPACITY: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthLevel {
    Good,
    Notice,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HealthVerdict {
    pub score: u8,
    pub level: HealthLevel,
    pub headline: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatteryInfo {
    pub available: bool,
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSample {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub disk_percent: f32,
    pub net_kbps: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSnapshot {
    pub cpu_percent: f32,
    pub per_core_cpu: Vec<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_percent: f32,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_percent: f32,
    pub net_rx_kbps: f32,
    pub net_tx_kbps: f32,
    pub battery: BatteryInfo,
    pub health: HealthVerdict,
    pub history: Vec<MetricsSample>,
    pub top_processes: Vec<ProcessItem>,
    pub self_cpu_percent: f32,
    pub self_ram_mb: f32,
}

pub struct MetricsServiceState {
    pub subscribers: Arc<AtomicUsize>,
    pub worker_running: Arc<AtomicBool>,
    pub poll_interval_ms: Arc<AtomicU64>,
    pub history: Arc<Mutex<VecDeque<MetricsSample>>>,
    pub latest: Arc<Mutex<Option<MetricsSnapshot>>>,
}

impl Default for MetricsServiceState {
    fn default() -> Self {
        Self {
            subscribers: Arc::new(AtomicUsize::new(0)),
            worker_running: Arc::new(AtomicBool::new(false)),
            poll_interval_ms: Arc::new(AtomicU64::new(1000)),
            history: Arc::new(Mutex::new(VecDeque::with_capacity(RING_BUFFER_CAPACITY))),
            latest: Arc::new(Mutex::new(None)),
        }
    }
}

pub fn push_ring_sample(history: &mut VecDeque<MetricsSample>, sample: MetricsSample) {
    if history.len() >= RING_BUFFER_CAPACITY {
        history.pop_front();
    }
    history.push_back(sample);
}

/// Computes a 0-100 health score and plain-language insight for S1 Overview.
pub fn compute_health_verdict(
    cpu_percent: f32,
    ram_percent: f32,
    disk_percent: f32,
    top_app: Option<&ProcessItem>,
) -> HealthVerdict {
    let cpu_penalty = ((cpu_percent - 55.0).max(0.0) * 0.75).min(40.0);
    let ram_penalty = ((ram_percent - 70.0).max(0.0) * 1.1).min(40.0);
    let disk_penalty = ((disk_percent - 85.0).max(0.0) * 1.3).min(20.0);

    let score = (100.0 - cpu_penalty - ram_penalty - disk_penalty)
        .round()
        .clamp(0.0, 100.0) as u8;

    let level = if score >= 80 {
        HealthLevel::Good
    } else if score >= 55 {
        HealthLevel::Notice
    } else {
        HealthLevel::Critical
    };

    let (headline, recommendation) = if cpu_percent >= 85.0 {
        let culprit = top_app
            .map(|p| format!("{} is using {:.0}% CPU", p.name, p.cpu_percent))
            .unwrap_or_else(|| "High CPU usage detected".to_string());
        (
            "PC is working hard".to_string(),
            format!("{culprit}. Review top apps if things feel sluggish."),
        )
    } else if ram_percent >= 85.0 {
        let culprit = top_app
            .map(|p| format!("{} is using {:.1} GB RAM", p.name, p.memory_mb / 1024.0))
            .unwrap_or_else(|| "Memory is nearly full".to_string());
        (
            "Memory is running tight".to_string(),
            format!("{culprit}. Closing unused apps can free memory."),
        )
    } else if disk_percent >= 92.0 {
        (
            "Storage is almost full".to_string(),
            format!(
                "Primary drive is {:.0}% full. Freeing space helps Windows stay fast.",
                disk_percent
            ),
        )
    } else if level == HealthLevel::Notice {
        (
            "Moderate load".to_string(),
            "Background activity is elevated, but still responsive.".to_string(),
        )
    } else {
        (
            "Everything looks smooth".to_string(),
            "CPU, memory, and storage are in a comfortable range.".to_string(),
        )
    };

    HealthVerdict {
        score,
        level,
        headline,
        recommendation,
    }
}

#[cfg(target_os = "windows")]
pub fn read_battery_info() -> BatteryInfo {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_err() {
        return BatteryInfo {
            available: false,
            percent: 0,
            charging: false,
        };
    }

    // 128 = No system battery; 255 = Unknown status
    let has_battery = (sps.BatteryFlag & 128) == 0 && sps.BatteryLifePercent <= 100;
    BatteryInfo {
        available: has_battery,
        percent: if has_battery {
            sps.BatteryLifePercent
        } else {
            0
        },
        charging: sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn read_battery_info() -> BatteryInfo {
    BatteryInfo {
        available: false,
        percent: 0,
        charging: false,
    }
}

fn collect_snapshot(
    sys: &mut System,
    disks: &mut Disks,
    networks: &mut Networks,
    elapsed_secs: f32,
    history: &Arc<Mutex<VecDeque<MetricsSample>>>,
) -> MetricsSnapshot {
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    disks.refresh(true);
    networks.refresh(true);

    let cpu_percent = sys.global_cpu_usage().clamp(0.0, 100.0);
    let per_core_cpu: Vec<f32> = sys
        .cpus()
        .iter()
        .map(|c| c.cpu_usage().clamp(0.0, 100.0))
        .collect();
    let core_count = per_core_cpu.len().max(1);

    let bytes_per_gb = 1024.0_f32 * 1024.0 * 1024.0;
    let ram_total_gb = sys.total_memory() as f32 / bytes_per_gb;
    let ram_used_gb = sys.used_memory() as f32 / bytes_per_gb;
    let ram_percent = if ram_total_gb > 0.0 {
        ((ram_used_gb / ram_total_gb) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    let (disk_used_gb, disk_total_gb, disk_percent) = {
        let primary = disks
            .list()
            .iter()
            .find(|d| {
                let m = d.mount_point().to_string_lossy();
                m == "C:\\" || m == "/"
            })
            .or_else(|| disks.list().first());

        if let Some(d) = primary {
            let total = d.total_space() as f32 / bytes_per_gb;
            let avail = d.available_space() as f32 / bytes_per_gb;
            let used = (total - avail).max(0.0);
            let pct = if total > 0.0 {
                ((used / total) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            (used, total, pct)
        } else {
            (0.0, 0.0, 0.0)
        }
    };

    let safe_elapsed = elapsed_secs.max(0.2);
    let (rx_bytes, tx_bytes) = networks
        .iter()
        .fold((0_u64, 0_u64), |(rx, tx), (_name, data)| {
            (rx + data.received(), tx + data.transmitted())
        });
    let net_rx_kbps = (rx_bytes as f32 / 1024.0) / safe_elapsed;
    let net_tx_kbps = (tx_bytes as f32 / 1024.0) / safe_elapsed;

    let battery = read_battery_info();
    let self_pid = std::process::id();
    let (self_cpu_percent, self_ram_mb) = sys
        .process(Pid::from_u32(self_pid))
        .map(|p| {
            (
                (p.cpu_usage() / core_count as f32).clamp(0.0, 100.0),
                p.memory() as f32 / (1024.0 * 1024.0),
            )
        })
        .unwrap_or((0.0, 0.0));

    let top_processes = build_top_processes(sys, core_count, self_pid, 10);
    let top_app = top_processes.first();
    let health = compute_health_verdict(cpu_percent, ram_percent, disk_percent, top_app);

    let sample = MetricsSample {
        cpu_percent,
        ram_percent,
        disk_percent,
        net_kbps: net_rx_kbps + net_tx_kbps,
    };

    let history_vec = if let Ok(mut guard) = history.lock() {
        push_ring_sample(&mut guard, sample);
        guard.iter().cloned().collect()
    } else {
        Vec::new()
    };

    MetricsSnapshot {
        cpu_percent,
        per_core_cpu,
        ram_used_gb,
        ram_total_gb,
        ram_percent,
        disk_used_gb,
        disk_total_gb,
        disk_percent,
        net_rx_kbps,
        net_tx_kbps,
        battery,
        health,
        history: history_vec,
        top_processes,
        self_cpu_percent,
        self_ram_mb,
    }
}

fn spawn_metrics_poller(app: AppHandle, state: &MetricsServiceState) {
    if state
        .worker_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let subscribers = Arc::clone(&state.subscribers);
    let worker_running = Arc::clone(&state.worker_running);
    let poll_interval_ms = Arc::clone(&state.poll_interval_ms);
    let history = Arc::clone(&state.history);
    let latest = Arc::clone(&state.latest);

    std::thread::spawn(move || {
        let mut sys = System::new();
        let mut disks = Disks::new_with_refreshed_list();
        let mut networks = Networks::new_with_refreshed_list();

        // Prime baseline CPU & network counters
        sys.refresh_cpu_usage();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);

        let mut last_tick = Instant::now();
        while subscribers.load(Ordering::SeqCst) > 0 {
            let elapsed = last_tick.elapsed().as_secs_f32();
            last_tick = Instant::now();

            let snapshot = collect_snapshot(&mut sys, &mut disks, &mut networks, elapsed, &history);
            if let Ok(mut guard) = latest.lock() {
                *guard = Some(snapshot.clone());
            }
            let _ = app.emit("metrics://updated", &snapshot);

            let wait_ms = poll_interval_ms.load(Ordering::SeqCst).clamp(500, 10_000);
            std::thread::sleep(Duration::from_millis(wait_ms));
        }

        worker_running.store(false, Ordering::SeqCst);
    });
}

#[tauri::command]
pub fn get_battery_status() -> BatteryInfo {
    read_battery_info()
}

#[tauri::command]
pub fn subscribe_metrics(app: AppHandle) -> Result<Option<MetricsSnapshot>, String> {
    let state = app.state::<MetricsServiceState>();
    state.subscribers.fetch_add(1, Ordering::SeqCst);

    let cached = state
        .latest
        .lock()
        .map_err(|_| "Metrics lock poisoned".to_string())?
        .clone();

    spawn_metrics_poller(app.clone(), &state);
    Ok(cached)
}

#[tauri::command]
pub fn unsubscribe_metrics(app: AppHandle) {
    let state = app.state::<MetricsServiceState>();
    let _ = state
        .subscribers
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |curr| {
            Some(curr.saturating_sub(1))
        });
}

#[tauri::command]
pub fn set_metrics_interval(app: AppHandle, interval_ms: u64) {
    let state = app.state::<MetricsServiceState>();
    state
        .poll_interval_ms
        .store(interval_ms.clamp(500, 10_000), Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_buffer_caps_at_60_samples() {
        let mut buf = VecDeque::new();
        for i in 0..75 {
            push_ring_sample(
                &mut buf,
                MetricsSample {
                    cpu_percent: i as f32,
                    ram_percent: 40.0,
                    disk_percent: 50.0,
                    net_kbps: 10.0,
                },
            );
        }
        assert_eq!(buf.len(), 60);
        assert_eq!(buf.front().unwrap().cpu_percent, 15.0);
        assert_eq!(buf.back().unwrap().cpu_percent, 74.0);
    }

    #[test]
    fn test_health_verdict_identifies_high_ram_culprit() {
        let proc_item = ProcessItem {
            pid: 1234,
            name: "chrome.exe".to_string(),
            cpu_percent: 12.0,
            memory_mb: 2457.6,
            is_protected: false,
        };
        let verdict = compute_health_verdict(20.0, 90.0, 50.0, Some(&proc_item));
        assert!(verdict.score < 85);
        assert!(verdict.recommendation.contains("chrome.exe"));
    }

    #[test]
    fn test_health_verdict_reports_good_when_idle() {
        let verdict = compute_health_verdict(8.0, 42.0, 45.0, None);
        assert_eq!(verdict.score, 100);
        assert_eq!(verdict.level, HealthLevel::Good);
    }
}
