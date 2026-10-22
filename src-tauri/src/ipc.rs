use crate::{
    alerts::{AlertEngine, AlertEvent},
    collector::Collectors,
    sensors::{self, ProcessReading, SystemSnapshot},
    settings::Settings,
};
use serde::Serialize;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub settings_warning: Mutex<Option<String>>,
    pub alerts: Mutex<AlertEngine>,
    pub alert_history: Mutex<VecDeque<AlertEvent>>,
    pub latest_snapshot: Mutex<Option<SystemSnapshot>>,
    pub process_system: Mutex<sysinfo::System>,
    pub stop: Arc<AtomicBool>,
    pub metrics_status: Mutex<String>,
    pub tray_available: AtomicBool,
}
#[derive(Debug, Serialize)]
pub struct AppError {
    code: &'static str,
    message: String,
}
impl AppError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
#[tauri::command]
pub fn get_snapshot(state: tauri::State<'_, AppState>) -> Result<SystemSnapshot, AppError> {
    state
        .latest_snapshot
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| AppError::new("initializing", "Sensors are starting"))
}
#[tauri::command]
pub fn get_host_info() -> crate::host::HostInfo {
    crate::host::read_host_info()
}
#[tauri::command]
pub async fn get_system_specs() -> Result<crate::specs::SystemSpecs, AppError> {
    tauri::async_runtime::spawn_blocking(crate::specs::read_system_specs)
        .await
        .map_err(|e| AppError::new("collection_failed", e.to_string()))
}
#[tauri::command]
pub fn get_storage_scan(
    state: tauri::State<'_, crate::storage::StorageAnalyzer>,
) -> Option<crate::storage::StorageScan> {
    state.report()
}
#[tauri::command]
pub fn cancel_storage_scan(
    state: tauri::State<'_, crate::storage::StorageAnalyzer>,
    scan_id: u64,
) -> bool {
    state.cancel(scan_id)
}
#[tauri::command]
pub async fn start_storage_scan(
    app: AppHandle,
) -> Result<Option<crate::storage::StorageScan>, AppError> {
    let state = app.state::<crate::storage::StorageAnalyzer>();
    if state.report().is_some_and(|scan| scan.status == "running")
        || state.choosing.swap(true, Ordering::Relaxed)
    {
        return Err(AppError::new(
            "scan_busy",
            "A folder scan or folder selection is already active",
        ));
    }
    let dialog_app = app.clone();
    let selected = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Choose a folder to analyze")
            .blocking_pick_folder()
    })
    .await;
    state.choosing.store(false, Ordering::Relaxed);
    let selected = selected.map_err(|e| AppError::new("scan_failed", e.to_string()))?;
    let Some(path) = selected else {
        return Ok(None);
    };
    let path = path
        .into_path()
        .map_err(|_| AppError::new("scan_failed", "This location is not a local folder"))?;
    state
        .start(path)
        .map(Some)
        .map_err(|e| AppError::new("scan_failed", e))
}
#[tauri::command]
pub async fn get_disk_inventory(
    app: AppHandle,
) -> Result<crate::disk_manager::DiskInventory, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::disk_manager::DiskManager>().inventory()
    })
    .await
    .map_err(|error| AppError::new("disk_worker_failed", error.to_string()))?
    .map_err(|error| {
        AppError::new(
            "disk_inventory_failed",
            format!("{}: {}", error.code, error.message),
        )
    })
}
#[tauri::command]
pub async fn open_windows_disk_management(
    app: AppHandle,
) -> Result<(), crate::disk_manager::DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::disk_manager::DiskManager>()
            .open_windows_disk_management()
    })
    .await
    .map_err(|_| crate::disk_manager::DiskError {
        code: "tool_worker_failed".into(),
        message: "The Windows console launcher stopped. No partition command was requested.".into(),
    })?
}
#[tauri::command]
pub async fn inspect_disk_resize(
    app: AppHandle,
    disk_id: String,
    partition_id: String,
) -> Result<crate::disk_manager::DiskResizeAssessment, crate::disk_manager::DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::disk_manager::DiskManager>()
            .inspect_resize(disk_id, partition_id)
    })
    .await
    .map_err(|_| crate::disk_manager::DiskError {
        code: "disk_worker_failed".into(),
        message: "The resize check could not finish. No change was requested.".into(),
    })?
}
#[tauri::command]
pub async fn preview_disk_operation(
    app: AppHandle,
    request: crate::disk_manager::DiskRequest,
) -> Result<crate::disk_manager::DiskPlan, crate::disk_manager::DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::disk_manager::DiskManager>()
            .preview(request)
    })
    .await
    .map_err(|_| crate::disk_manager::DiskError {
        code: "disk_worker_failed".into(),
        message: "The disk review could not finish.".into(),
    })?
}
#[tauri::command]
pub async fn apply_disk_operation(
    app: AppHandle,
    plan_id: u64,
    confirmation: String,
) -> Result<crate::disk_manager::DiskApplyResult, crate::disk_manager::DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::disk_manager::DiskManager>()
            .apply(plan_id, confirmation)
    })
    .await
    .map_err(|_| crate::disk_manager::DiskError {
        code: "disk_worker_failed".into(),
        message:
            "The disk worker stopped. Refresh before continuing; a change may have been applied."
                .into(),
    })?
}
#[tauri::command]
pub fn get_settings(state: tauri::State<'_, AppState>) -> Settings {
    state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}
#[tauri::command]
pub fn save_settings(
    state: tauri::State<'_, AppState>,
    settings: Settings,
) -> Result<(), AppError> {
    settings
        .validate()
        .map_err(|e| AppError::new("invalid_settings", e))?;
    let mut guard = state.settings.lock().unwrap_or_else(|e| e.into_inner());
    settings
        .save(&state.settings_path)
        .map_err(|e| AppError::new("save_failed", e))?;
    if guard.alerts != settings.alerts {
        state
            .alerts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reset();
    }
    *guard = settings;
    *state
        .settings_warning
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}
#[tauri::command]
pub fn get_alert_history(state: tauri::State<'_, AppState>) -> Vec<AlertEvent> {
    state
        .alert_history
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .rev()
        .cloned()
        .collect()
}
#[tauri::command]
pub async fn get_process_list(app: AppHandle) -> Result<Vec<ProcessReading>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut system = state
            .process_system
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        sensors::common::read_processes(&mut system)
    })
    .await
    .map_err(|e| AppError::new("collection_failed", e.to_string()))
}
#[tauri::command]
pub async fn end_process(pid: u32, start_time: u64) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || crate::processes::end_process(pid, start_time))
        .await
        .map_err(|e| AppError::new("end_failed", e.to_string()))?
        .map_err(|e| AppError::new(e.code, e.message))
}
#[tauri::command]
pub fn set_fan_speed(device_id: String, percent: u8) -> Result<(), AppError> {
    let _ = (device_id, percent);
    Err(AppError::new(
        "unsupported",
        "Manual fan control is disabled until hardware safety validation is complete",
    ))
}
#[tauri::command]
pub fn get_capabilities(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let product: serde_json::Value =
        serde_json::from_str(include_str!("../../public/product.json")).unwrap_or_default();
    serde_json::json!({ "platform": std::env::consts::OS, "experimental": !cfg!(target_os = "windows"),
        "administrator": crate::privileges::is_administrator(), "administrator_required": cfg!(target_os = "windows"),
        "fan_control": false, "gpu_sensors": cfg!(any(target_os = "linux", target_os = "windows")), "storage_analyzer": true,
        "overclocking": false, "undervolting": false, "partition_writes": cfg!(target_os = "windows"),
        "updates_configured": product["updates_configured"],
        "metrics_status": *state.metrics_status.lock().unwrap_or_else(|e| e.into_inner()),
        "settings_warning": *state.settings_warning.lock().unwrap_or_else(|e| e.into_inner()),
        "tray_available": state.tray_available.load(Ordering::Relaxed) })
}
#[tauri::command]
pub fn open_support(app: AppHandle, destination: String) -> Result<(), AppError> {
    let config: serde_json::Value = serde_json::from_str(include_str!("../../public/product.json"))
        .map_err(|e| AppError::new("configuration", e.to_string()))?;
    let url = match destination.as_str() {
        "donate" => config["website_url"]
            .as_str()
            .map(|s| format!("{}/donate/", s.trim_end_matches('/'))),
        "support" => config["website_url"]
            .as_str()
            .map(|s| format!("{}/support/", s.trim_end_matches('/'))),
        "pro" => config["website_url"]
            .as_str()
            .map(|s| format!("{}/pro/", s.trim_end_matches('/'))),
        "releases" => config["website_url"]
            .as_str()
            .map(|s| format!("{}/changelog/", s.trim_end_matches('/'))),
        _ => return Err(AppError::new("invalid_destination", "Unknown destination")),
    }
    .ok_or_else(|| AppError::new("not_configured", "The website has not been configured yet"))?;
    if !url.starts_with("https://") {
        return Err(AppError::new(
            "invalid_destination",
            "An HTTPS destination is required",
        ));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}
#[tauri::command]
pub fn get_diagnostic_report(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let snapshot = state
        .latest_snapshot
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    // Do not export hostnames, mount paths, network names, process names, usernames, or hardware IDs.
    serde_json::json!({ "schema_version": 1, "app_version": env!("CARGO_PKG_VERSION"), "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH, "timestamp_ms": sensors::now_ms(),
        "summary": snapshot.map(|s| serde_json::json!({ "demo": s.demo, "cpu_usage_percent": s.cpu.usage_percent,
            "cpu_temperature_celsius": s.cpu.temp_celsius, "logical_cores": s.cpu.core_count,
            "memory_percent": s.ram.percent, "gpu_count": s.gpus.len(), "disk_count": s.disks.len(),
            "fan_count": s.fans.len(), "collector_states": s.collectors.into_iter().map(|c| c.status).collect::<Vec<_>>() })) })
}

#[tauri::command]
pub async fn export_file(app: AppHandle, name: String, contents: String) -> Result<bool, AppError> {
    if ![
        "sysctrl-processes.csv",
        "sysctrl-history.csv",
        "sysctrl-diagnostics.json",
    ]
    .contains(&name.as_str())
        || contents.len() > 50_000_000
    {
        return Err(AppError::new(
            "invalid_export",
            "Invalid export name or report too large",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let extension = if name.ends_with(".csv") {
            "csv"
        } else {
            "json"
        };
        let path = app
            .dialog()
            .file()
            .add_filter("SysCtrl export", &[extension])
            .set_file_name(&name)
            .blocking_save_file();
        let Some(path) = path else {
            return Ok(false);
        };
        let path = path
            .into_path()
            .map_err(|e| AppError::new("save_failed", e.to_string()))?;
        std::fs::write(path, contents).map_err(|e| AppError::new("save_failed", e.to_string()))?;
        Ok(true)
    })
    .await
    .map_err(|e| AppError::new("save_failed", e.to_string()))?
}
pub fn start_polling_loop(app: &AppHandle, collectors: Collectors) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let state = handle.state::<AppState>();
            if state.stop.load(Ordering::Relaxed) {
                break;
            }
            let background = handle.get_webview_window("main").is_some_and(|window| {
                !window.is_visible().unwrap_or(true) || window.is_minimized().unwrap_or(false)
            });
            collectors.set_background(background);
            let snapshot = collectors.snapshot();
            let thresholds = state
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .alerts
                .clone();
            let events = state
                .alerts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .check(&snapshot, &thresholds);
            for event in events {
                if let Err(e) = handle
                    .notification()
                    .builder()
                    .title(format!("SysCtrl · {}", event.title))
                    .body(&event.message)
                    .show()
                {
                    log::warn!("Notification failed: {e}");
                }
                let mut history = state
                    .alert_history
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                history.push_back(event);
                if history.len() > 100 {
                    history.pop_front();
                }
            }
            *state
                .latest_snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(snapshot.clone());
            if let Err(e) = handle.emit("sysctrl://snapshot", snapshot) {
                log::warn!("Snapshot delivery failed: {e}");
            }
            tokio::time::sleep(Duration::from_secs(if background { 3 } else { 1 })).await;
        }
    });
}
