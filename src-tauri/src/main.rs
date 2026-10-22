#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod alerts;
mod collector;
mod cpu_tuning;
mod disk_batch;
mod disk_manager;
mod disk_recovery;
mod host;
mod ipc;
mod metrics;
mod privileges;
mod processes;
mod sensors;
mod settings;
mod specs;
mod storage;
mod tuning;
#[cfg(target_os = "windows")]
mod tuning_amd;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager,
};

fn main() {
    let demo = std::env::args().any(|a| a == "--mock");
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_log::Builder::new().level(log::LevelFilter::Info).max_file_size(1_000_000).build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![ipc::get_snapshot, ipc::get_host_info, ipc::get_system_specs,
            ipc::get_process_list, ipc::get_settings, ipc::save_settings, ipc::get_capabilities, ipc::get_alert_history,
            ipc::get_diagnostic_report, ipc::open_support, ipc::set_fan_speed, ipc::export_file,
            ipc::start_storage_scan, ipc::get_storage_scan, ipc::cancel_storage_scan, ipc::end_process,
            tuning::get_tuning_status, tuning::restore_gpu_defaults,
            cpu_tuning::get_cpu_tuning_status, cpu_tuning::restore_cpu_policy,
            ipc::get_disk_inventory, ipc::open_windows_disk_management, ipc::inspect_disk_resize, ipc::preview_disk_operation, ipc::apply_disk_operation,
            disk_batch::preview_disk_batch, disk_recovery::get_disk_recovery_status,
            disk_recovery::prepare_disk_recovery, disk_recovery::schedule_disk_batch,
            disk_recovery::cancel_disk_recovery])
        .setup(move |app| {
            #[cfg(target_os = "windows")]
            {
                use tauri_plugin_autostart::ManagerExt;
                if let Err(error) = app.autolaunch().disable() {
                    log::warn!("Could not remove obsolete login startup entry: {error}");
                }
            }
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let (settings, warning) = match settings::Settings::load(&settings_path) {
                Ok(s) => (s, None), Err(e) => { log::warn!("Settings not loaded: {e}");
                    (settings::Settings::default(), Some("Saved settings could not be loaded. Defaults are active; the original file is preserved until you save.".into())) }
            };
            let stop = Arc::new(AtomicBool::new(false));
            app.manage(storage::StorageAnalyzer::default());
            app.manage(disk_manager::DiskManager::default());
            app.manage(disk_recovery::RecoveryManager::default());
            disk_recovery::initialize_guard(app.handle());
            app.manage(ipc::AppState { settings: Mutex::new(settings), settings_path, settings_warning: Mutex::new(warning),
                alerts: Mutex::new(alerts::AlertEngine::default()), alert_history: Mutex::new(Default::default()),
                latest_snapshot: Mutex::new(None), process_system: Mutex::new(sysinfo::System::new()),
                stop: stop.clone(), metrics_status: Mutex::new("disabled".into()), tray_available: AtomicBool::new(false) });
            let backends = if demo { sensors::mock::mock_backends() } else { sensors::detect_backends() };
            ipc::start_polling_loop(app.handle(), collector::Collectors::start(backends, stop, demo));
            let metrics_handle = app.handle().clone();
            std::thread::Builder::new().name("metrics".into()).spawn(move || metrics::run_metrics_server(metrics_handle))?;
            let show = MenuItem::with_id(app, "show", "Open SysCtrl", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::new().tooltip("SysCtrl").menu(&menu).on_menu_event(|app, event| {
                if event.id.as_ref() == "quit" { app.exit(0); }
                else if let Some(window) = app.get_webview_window("main") { let _ = window.show(); let _ = window.set_focus(); }
            });
            if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
            match tray.build(app) {
                Ok(_) => app.state::<ipc::AppState>().tray_available.store(true, Ordering::Relaxed),
                Err(e) => log::warn!("Tray unavailable: {e}"),
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<disk_manager::DiskManager>().is_busy()
                    || privileges::SYSTEM_MUTATION_LOCK.try_lock().is_err() {
                    api.prevent_close();
                    return;
                }
                let state = window.state::<ipc::AppState>();
                if state.tray_available.load(Ordering::Relaxed) && state.settings.lock().unwrap_or_else(|e| e.into_inner()).close_to_tray { api.prevent_close(); let _ = window.hide(); }
            }
        })
        .build(tauri::generate_context!()).expect("Unable to initialize SysCtrl");
    app.run(|app, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = &event {
            if app.state::<disk_manager::DiskManager>().is_busy()
                || privileges::SYSTEM_MUTATION_LOCK.try_lock().is_err()
            {
                api.prevent_exit();
                return;
            }
        }
        if let tauri::RunEvent::Exit = event {
            app.state::<storage::StorageAnalyzer>().cancel_current();
            app.state::<ipc::AppState>()
                .stop
                .store(true, Ordering::Relaxed);
        }
    });
}
