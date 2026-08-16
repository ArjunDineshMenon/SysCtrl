// IPC command handlers for the Tauri frontend.
//
// Commands exposed:
//   • `get_snapshot`           — on-demand poll of CPU / GPU / fan state.
//   • `get_host_info`          — static identity of the current device (hostname, distro, kernel).
//   • `get_system_specs`       — static hardware specifications, fetched once on boot.
//   • `set_fan_speed`          — delegate a fan duty-cycle write to the helper binary.
//   • `get_alert_thresholds`   — return current alert threshold configuration.
//   • `set_alert_thresholds`   — update alert threshold configuration.
//
// A background polling loop (`start_polling_loop`) continuously pushes
// `SystemSnapshot` events to the frontend at 1 Hz, so the UI can simply
// listen for the "sysctrl://snapshot" event rather than polling.
//
// The same loop also checks thresholds and fires native desktop notifications
// via tauri-plugin-notification.  Per-alert debounce flags ensure each alert
// fires exactly once on the rising edge (value crosses from below to above
// threshold) and resets when the value drops back below threshold.

use crate::host;
use crate::sensors::{self, CpuReading, ProcessReading, SystemSnapshot};
use crate::specs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

// ---------------------------------------------------------------------------
// Alert configuration types
// ---------------------------------------------------------------------------

/// User-configured thresholds for desktop notifications.
///
/// Stored in `AppState` behind a `Mutex` so the frontend can update them
/// live via `set_alert_thresholds` while the polling loop reads them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertThresholds {
    /// Fire a notification when CPU temperature exceeds this value (°C).
    pub cpu_temp_celsius: f32,
    /// Fire a notification when any GPU temperature exceeds this value (°C).
    pub gpu_temp_celsius: f32,
    /// Fire a notification when any disk usage exceeds this percentage (0–100).
    pub disk_percent_full: f32,
    /// Master on/off switch — if false, no alerts are checked or fired.
    pub enabled: bool,
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            cpu_temp_celsius: 85.0,
            gpu_temp_celsius: 90.0,
            disk_percent_full: 90.0,
            enabled: true,
        }
    }
}

/// Per-alert-type debounce state.
///
/// Each `bool` tracks whether that sensor is currently "in alarm" (above
/// threshold).  A notification is fired only on the rising edge (false →
/// true).  The flag resets to false when the value drops below threshold,
/// enabling future alerts if the value crosses again.
///
/// `gpu_temp_alarming` and `disk_alarming` are `Vec<bool>` because there
/// can be multiple GPUs / disks; they are resized to match the snapshot
/// on each poll cycle.
#[derive(Debug, Default)]
pub struct AlertStates {
    pub cpu_temp_alarming: bool,
    pub gpu_temp_alarming: Vec<bool>,
    pub disk_alarming: Vec<bool>,
}

// ---------------------------------------------------------------------------
// Shared application state
// ---------------------------------------------------------------------------

/// Holds the detected sensor backends behind a `std::sync::Mutex`.
///
/// WHY `std::sync::Mutex` instead of `tokio::sync::Mutex`?
///
/// All sensor reads are fast blocking syscalls on sysfs files (a couple of
/// microseconds each).  `std::sync::Mutex` is cheaper than the async variant
/// when the critical section is short and never awaits — it avoids the overhead
/// of wrapping every access in an async block.
///
/// If a backend ever becomes genuinely async (e.g. an NVML call that talks to
/// a daemon), swap this for `tokio::sync::Mutex` so the runtime thread isn't
/// blocked.
pub struct AppState {
    pub backends: Mutex<sensors::DetectedBackends>,
    /// User-configurable alert thresholds. Updated live by `set_alert_thresholds`.
    pub alert_thresholds: Mutex<AlertThresholds>,
    /// Rising-edge debounce flags, one per sensor type / index.
    pub alert_states: Mutex<AlertStates>,
    /// Most-recently collected snapshot, shared with the /metrics HTTP server.
    ///
    /// Written by the 1 Hz polling loop on every cycle; read by the metrics
    /// server thread on each GET /metrics request.  Starts as `None` until the
    /// first poll cycle completes — the HTTP handler returns an empty 200 in
    /// that case rather than panicking.
    pub latest_snapshot: Mutex<Option<SystemSnapshot>>,
    /// Per-PID CPU tick tracking for the process list feature.
    ///
    /// Maps pid → (previous_total_ticks, previous_wall_time).  Used to compute
    /// per-process CPU% via a tick delta between successive get_process_list calls.
    /// Entries for exited PIDs are pruned after each scan.  Follows the exact
    /// same Mutex-in-AppState pattern used for AlertStates above.
    pub process_cpu_state: Mutex<HashMap<u32, (u64, Instant)>>,
}

// ---------------------------------------------------------------------------
// Snapshot helper (used by both the command and the push loop)
// ---------------------------------------------------------------------------

/// Read all backends and assemble a `SystemSnapshot`.
///
/// Errors from individual backends are logged but swallowed — a dead GPU
/// sensor shouldn't prevent the rest of the snapshot from being delivered.
fn collect_snapshot(backends: &sensors::DetectedBackends) -> SystemSnapshot {
    // CPU
    let cpu = backends.cpu.read().unwrap_or_else(|e| {
        eprintln!("[SysCtrl] CPU read error: {:#}", e);
        CpuReading {
            usage_percent: 0.0,
            temp_celsius: None,
            freq_mhz: None,
            core_count: 0,
        }
    });

    // GPUs
    let mut gpus = Vec::with_capacity(backends.gpus.len());
    for gpu in &backends.gpus {
        match gpu.read() {
            Ok(reading) => gpus.push(reading),
            Err(e) => eprintln!("[SysCtrl] GPU '{}' read error: {:#}", gpu.name(), e),
        }
    }

    // Fans
    let fans = backends.fan.read_all().unwrap_or_else(|e| {
        eprintln!("[SysCtrl] fan read error: {:#}", e);
        Vec::new()
    });

    // Disks
    let disks = backends.disks.read_all().unwrap_or_else(|e| {
        eprintln!("[SysCtrl] disk read error: {:#}", e);
        Vec::new()
    });

    // RAM
    let ram = sensors::read_ram();

    SystemSnapshot {
        cpu,
        gpus,
        fans,
        ram,
        disks,
    }
}

// ---------------------------------------------------------------------------
// Alert checking helper
// ---------------------------------------------------------------------------

/// Check the snapshot against configured thresholds and fire notifications.
///
/// Implements rising-edge debouncing: a notification fires only when a value
/// transitions from below-threshold to above-threshold.  The alarm flag resets
/// once the value drops back below threshold so future crossings fire again.
///
/// Lock ordering (to avoid deadlocks):
///   The `backends` lock is held BEFORE this function is called and RELEASED
///   before entering this function.  Here we hold `alert_thresholds` briefly,
///   release it, then hold `alert_states` briefly — never simultaneously.
fn check_alerts(handle: &AppHandle, snapshot: &SystemSnapshot) {
    // ── Read thresholds (short critical section) ──────────────────────────
    let thresholds = {
        let state = handle.state::<AppState>();
        let guard = state
            .alert_thresholds
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };

    if !thresholds.enabled {
        return;
    }

    // ── Mutate debounce flags ─────────────────────────────────────────────
    let state = handle.state::<AppState>();
    let mut flags = state.alert_states.lock().unwrap_or_else(|e| e.into_inner());

    // Resize per-index vecs to match current snapshot (new GPU/disk → default false).
    let gpu_count = snapshot.gpus.len();
    let disk_count = snapshot.disks.len();
    if flags.gpu_temp_alarming.len() != gpu_count {
        flags.gpu_temp_alarming.resize(gpu_count, false);
    }
    if flags.disk_alarming.len() != disk_count {
        flags.disk_alarming.resize(disk_count, false);
    }

    // ── CPU temperature ───────────────────────────────────────────────────
    if let Some(temp) = snapshot.cpu.temp_celsius {
        if temp > thresholds.cpu_temp_celsius {
            if !flags.cpu_temp_alarming {
                flags.cpu_temp_alarming = true;
                let msg = format!(
                    "CPU temperature high: {:.0}°C (threshold: {:.0}°C)",
                    temp, thresholds.cpu_temp_celsius
                );
                fire_notification(handle, "SysCtrl Alert — CPU", &msg);
            }
        } else {
            flags.cpu_temp_alarming = false;
        }
    }

    // ── GPU temperatures ──────────────────────────────────────────────────
    for (i, gpu) in snapshot.gpus.iter().enumerate() {
        if let Some(temp) = gpu.temp_celsius {
            if temp > thresholds.gpu_temp_celsius {
                if !flags.gpu_temp_alarming[i] {
                    flags.gpu_temp_alarming[i] = true;
                    let name = if gpu.name.is_empty() {
                        format!("GPU {}", i + 1)
                    } else {
                        gpu.name.clone()
                    };
                    let msg = format!(
                        "{} temperature high: {:.0}°C (threshold: {:.0}°C)",
                        name, temp, thresholds.gpu_temp_celsius
                    );
                    fire_notification(handle, "SysCtrl Alert — GPU", &msg);
                }
            } else {
                flags.gpu_temp_alarming[i] = false;
            }
        }
    }

    // ── Disk usage ────────────────────────────────────────────────────────
    for (i, disk) in snapshot.disks.iter().enumerate() {
        if disk.total_bytes > 0 {
            let pct = disk.used_bytes as f32 / disk.total_bytes as f32 * 100.0;
            if pct > thresholds.disk_percent_full {
                if !flags.disk_alarming[i] {
                    flags.disk_alarming[i] = true;
                    let label = if disk.device.is_empty() {
                        format!("Disk {}", i + 1)
                    } else {
                        disk.device.clone()
                    };
                    let mount_info = disk
                        .mount
                        .as_deref()
                        .map(|m| format!(" ({})", m))
                        .unwrap_or_default();
                    let msg = format!(
                        "{}{} is {:.0}% full (threshold: {:.0}%)",
                        label, mount_info, pct, thresholds.disk_percent_full
                    );
                    fire_notification(handle, "SysCtrl Alert — Disk", &msg);
                }
            } else {
                flags.disk_alarming[i] = false;
            }
        }
    }
}

/// Fire a single native desktop notification.
///
/// Errors are logged to stderr and silently swallowed — a failed notification
/// must never crash the polling loop.
fn fire_notification(handle: &AppHandle, title: &str, body: &str) {
    if let Err(e) = handle
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show()
    {
        eprintln!("[SysCtrl] notification error: {:#}", e);
    }
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

/// Return a fresh system snapshot to the frontend on demand.
#[tauri::command]
pub async fn get_snapshot(state: tauri::State<'_, AppState>) -> Result<SystemSnapshot, String> {
    let guard = state.backends.lock().map_err(|e| e.to_string())?;
    let snapshot = collect_snapshot(&guard);
    Ok(snapshot)
}

/// Return static identity of the device the app is currently running on
/// (hostname, distribution, kernel, architecture).  Read-only, never fails.
#[tauri::command]
pub async fn get_host_info() -> host::HostInfo {
    host::read_host_info()
}

/// Return static hardware specifications to the frontend.
///
/// This is fetched ONCE on app boot — not polled.  Every field degrades
/// gracefully to null/None if the relevant sysfs file or tool is unavailable.
/// Does NOT touch get_snapshot, the polling loop, or any snapshot struct.
#[tauri::command]
pub async fn get_system_specs() -> specs::SystemSpecs {
    specs::read_system_specs()
}

/// Set a fan's duty cycle (0-100 %) via the privileged helper binary.
///
/// `label` must match one of the labels returned in `FanReading`; `percent`
/// is clamped to 0-100 by the backend.
#[tauri::command]
pub async fn set_fan_speed(
    state: tauri::State<'_, AppState>,
    label: String,
    percent: u8,
) -> Result<(), String> {
    let guard = state.backends.lock().map_err(|e| e.to_string())?;
    guard
        .fan
        .set_percent(&label, percent)
        .map_err(|e| format!("{:#}", e))
}

/// Return the current alert threshold configuration.
///
/// The frontend calls this on Alerts page load to populate the input fields
/// with whatever the user previously saved (not just the hardcoded defaults).
#[tauri::command]
pub async fn get_alert_thresholds(
    state: tauri::State<'_, AppState>,
) -> Result<AlertThresholds, String> {
    let guard = state.alert_thresholds.lock().map_err(|e| e.to_string())?;
    Ok(guard.clone())
}

/// Update the stored alert thresholds.
///
/// Takes effect on the very next poll cycle — no restart required.
#[tauri::command]
pub async fn set_alert_thresholds(
    state: tauri::State<'_, AppState>,
    thresholds: AlertThresholds,
) -> Result<(), String> {
    let mut guard = state.alert_thresholds.lock().map_err(|e| e.to_string())?;
    *guard = thresholds;
    Ok(())
}

/// Return the current list of running processes, sorted by CPU% descending.
///
/// This is an ON-DEMAND command — it is NOT called by the background 1 Hz
/// polling loop. The frontend polls this every 2 seconds only while the
/// Processes page is visible, and stops polling when the user navigates away.
/// This avoids the cost of enumerating every /proc entry every second when
/// the user isn’t looking at the process list.
///
/// CPU% is computed as a delta between successive calls (per-core convention,
/// matching top(1)). On the first call after startup, all processes report
/// 0.0% — the second call will show real values.
#[tauri::command]
#[cfg(target_os = "linux")]
pub async fn get_process_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ProcessReading>, String> {
    let mut cpu_state = state
        .process_cpu_state
        .lock()
        .map_err(|e| e.to_string())?;
    let processes = crate::sensors::process::scan_processes(&mut cpu_state);
    Ok(processes)
}

/// Stub for non-Linux builds so main.rs can unconditionally register the command.
#[tauri::command]
#[cfg(not(target_os = "linux"))]
pub async fn get_process_list(
    _state: tauri::State<'_, AppState>,
) -> Result<Vec<ProcessReading>, String> {
    Ok(Vec::new())
}

// ---------------------------------------------------------------------------
// Background push loop
// ---------------------------------------------------------------------------

/// Spawn a tokio task that emits a `SystemSnapshot` every second.
///
/// The frontend can listen for the `"sysctrl://snapshot"` event to receive
/// live updates without polling.
///
/// After emitting the snapshot, the loop also calls `check_alerts` to
/// compare sensor values against configured thresholds and fire native
/// desktop notifications on the rising edge (below → above threshold).
pub fn start_polling_loop(app: &AppHandle) {
    let handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));

        loop {
            interval.tick().await;

            // Grab the lock, collect the snapshot, and release immediately.
            // unwrap_or_else recovers from a poisoned mutex (caused by a
            // panic in another thread while holding the lock). The inner
            // data is still usable — we just keep going.
            let snapshot = {
                let state = handle.state::<AppState>();
                let guard = state.backends.lock().unwrap_or_else(|e| e.into_inner());
                collect_snapshot(&guard)
                // `guard` is dropped here — backends lock released before alert checking.
            };

            // Cache the snapshot for the Prometheus /metrics HTTP endpoint.
            // This write is outside every other lock, so there is no deadlock risk.
            {
                let state = handle.state::<AppState>();
                let mut cached = state
                    .latest_snapshot
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                *cached = Some(snapshot.clone());
            }

            // Emit to all webview windows.
            if let Err(e) = handle.emit("sysctrl://snapshot", &snapshot) {
                eprintln!("[SysCtrl] failed to emit snapshot: {}", e);
            }

            // Check thresholds and fire notifications.
            // This happens AFTER the backends lock is released (see above).
            check_alerts(&handle, &snapshot);
        }
    });
}
