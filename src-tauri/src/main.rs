#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod host;
mod ipc;
mod sensors;
mod specs;

use ipc::AppState;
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
        ])
        .setup(|app| {
            // Start the 1 Hz background loop that pushes snapshots to all
            // webview windows via the "sysctrl://snapshot" event.
            ipc::start_polling_loop(app.handle());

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
