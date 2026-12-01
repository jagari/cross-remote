mod commands;
mod engine;
mod tray;
mod updater;

use engine::EngineState;
use tauri::Manager;
use tracing_subscriber::EnvFilter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cross_remote_app=info,cross_remote_core=info,cross_remote_native=info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let engine = EngineState::initialize(app.handle().clone())
                .expect("failed to initialize Cross Remote engine");
            tray::setup_tray(app, engine.clone())?;
            app.manage(engine);
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::connect_peer,
            commands::connect_manual_ip,
            commands::connect_relay,
            commands::start_relay_host,
            commands::stop_relay_host,
            commands::disconnect_peer,
            commands::respond_pairing,
            commands::force_switch_to_peer,
            commands::reclaim_cursor,
            commands::update_config,
            commands::untrust_peer,
            commands::start_remote_desktop,
            commands::update_remote_video,
            commands::stop_remote_desktop,
            commands::send_remote_mouse_abs,
            commands::send_remote_mouse_button,
            commands::send_remote_scroll,
            commands::send_remote_key,
            commands::send_special_combo,
            commands::send_file,
            commands::get_permissions,
            commands::open_permission_panel,
            commands::save_device,
            commands::remove_saved_device,
            commands::connect_saved_device,
            commands::get_app_version,
            commands::check_for_updates,
            commands::download_and_install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Cross Remote");
}
