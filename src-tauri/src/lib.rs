mod commands;
mod engine;
mod tray;
mod updater;

use engine::EngineState;
use tauri::{Manager, WindowEvent};
use tracing_subscriber::EnvFilter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cross_remote_app=info,cross_remote_core=info,cross_remote_native=info".into()),
        )
        .init();

    let start_minimized = std::env::args().any(|a| a == "--minimized");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let engine = EngineState::initialize(app.handle().clone())
                .expect("failed to initialize Cross Remote engine");
            let initial_tray = tauri::async_runtime::block_on(async {
                engine.tray_snapshot().await
            });
            let show_tray = initial_tray.show_tray_icon;
            tray::setup_tray(app, engine.clone(), &initial_tray)?;
            app.manage(engine);

            if let Some(win) = app.get_webview_window("main") {
                if start_minimized && show_tray {
                    let _ = win.hide();
                } else {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if let Some(engine) = window.try_state::<std::sync::Arc<EngineState>>() {
                    let (minimize_on_close, show_tray) = tauri::async_runtime::block_on(async {
                        let cfg = engine.config.read().await;
                        (cfg.minimize_to_tray_on_close, cfg.show_tray_icon)
                    });
                    // Only hide to tray when tray icon is visible so user is never locked out
                    if minimize_on_close && show_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::connect_peer,
            commands::connect_manual_ip,
            commands::connect_p2p,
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
            commands::get_diagnostics,
            commands::hide_main_window,
            commands::get_latest_remote_frame,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Cross Remote")
        .run(|_app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                cross_remote_native::exit_cursor_grab();
            }
        });
}
