#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod host;
mod ipc;
mod metrics;
mod sensors;
mod specs;

use ipc::AppState;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::Manager;

fn main() {
    // Check for the --mock flag before anything else.
    // Usage:  cargo tauri dev -- -- --mock
    //         cargo run -- --mock
    let use_mock = std::env::args().any(|a| a == "--mock");

    let backends = if use_mock {
        sensors::mock::mock_backends()
    } else {
        sensors::detect_backends()
    };

    let app_state = AppState {
        backends: Mutex::new(backends),
        alert_thresholds: Mutex::new(ipc::AlertThresholds::default()),
        alert_states: Mutex::new(ipc::AlertStates::default()),
        latest_snapshot: Mutex::new(None),
        process_cpu_state: Mutex::new(HashMap::new()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            ipc::get_snapshot,
            ipc::get_host_info,
            ipc::get_system_specs,
            ipc::set_fan_speed,
            ipc::get_alert_thresholds,
            ipc::set_alert_thresholds,
            ipc::get_process_list,
        ])
        .setup(|app| {
            // Start the 1 Hz background loop that pushes snapshots to all
            // webview windows via the "sysctrl://snapshot" event.
            ipc::start_polling_loop(app.handle());

            // Start the Prometheus /metrics HTTP exporter on a dedicated OS thread.
            // Port 9184 follows the node_exporter convention (9100s range for
            // system-metrics exporters). Hardcoded for now; a future improvement
            // could make it configurable via a CLI flag or config file.
            //
            // tiny_http is synchronous/blocking, so this MUST run on a plain
            // std::thread — NOT inside the tokio runtime's async task pool.
            let metrics_handle = app.handle().clone();
            std::thread::Builder::new()
                .name("sysctrl-metrics".to_string())
                .spawn(move || {
                    crate::metrics::run_metrics_server(metrics_handle);
                })
                .expect("failed to spawn metrics thread");

            // Set the window icon (works in dev + production on all platforms).
            if let Some(window) = app.get_webview_window("main") {
                let icon = tauri::include_image!("icons/icon.png");
                let _ = window.set_icon(icon);
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
