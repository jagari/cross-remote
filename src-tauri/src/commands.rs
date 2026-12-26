use cross_remote_core::config::{AppConfig, SavedDevice};
use cross_remote_core::keymap::dom_code_to_logical;
use cross_remote_core::protocol::{EdgeDirection, InputEvent, LogicalKey, MouseButton, RemoteVideoConfig};
use cross_remote_native::{check_permissions, open_permission_settings, PermissionStatus};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use crate::engine::{DiagnosticsReport, EngineState, LocalStatus, SessionSnapshot, TransferItem};
use crate::updater::{self, UpdateInfo};

#[tauri::command]
pub async fn get_status(engine: State<'_, Arc<EngineState>>) -> Result<LocalStatus, String> {
    Ok(engine.get_status().await)
}

#[tauri::command]
pub async fn connect_peer(
    engine: State<'_, Arc<EngineState>>,
    device_id: String,
) -> Result<SessionSnapshot, String> {
    engine
        .connect_discovered_peer(&device_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_manual_ip(
    engine: State<'_, Arc<EngineState>>,
    address: String,
) -> Result<SessionSnapshot, String> {
    engine
        .connect_manual_ip(&address)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_p2p(
    engine: State<'_, Arc<EngineState>>,
    endpoint_id: String,
) -> Result<SessionSnapshot, String> {
    engine
        .connect_p2p_id(&endpoint_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_relay(
    engine: State<'_, Arc<EngineState>>,
    relay_addr: String,
    room_code: String,
) -> Result<SessionSnapshot, String> {
    engine
        .connect_via_relay_code(&relay_addr, &room_code)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_relay_host(engine: State<'_, Arc<EngineState>>) -> Result<(), String> {
    engine
        .start_relay_hosting()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn stop_relay_host(engine: State<'_, Arc<EngineState>>) -> Result<(), String> {
    engine.stop_relay_hosting().await;
    Ok(())
}

#[tauri::command]
pub async fn disconnect_peer(engine: State<'_, Arc<EngineState>>) -> Result<(), String> {
    engine.disconnect().await;
    Ok(())
}

#[tauri::command]
pub async fn respond_pairing(
    engine: State<'_, Arc<EngineState>>,
    request_id: String,
    accepted: bool,
) -> Result<(), String> {
    engine
        .respond_pairing(&request_id, accepted)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn force_switch_to_peer(
    engine: State<'_, Arc<EngineState>>,
    edge: EdgeDirection,
    target_display_id: Option<u32>,
) -> Result<(), String> {
    let resolved_target = if target_display_id.is_some() {
        target_display_id
    } else {
        let peer_id = engine
            .session_snapshot
            .read()
            .await
            .peer
            .as_ref()
            .map(|p| p.device_id.clone());
        if let Some(pid) = peer_id {
            engine
                .config
                .read()
                .await
                .placements
                .iter()
                .find(|p| p.peer_device_id == pid)
                .and_then(|p| p.target_display_id)
        } else {
            None
        }
    };
    engine
        .hand_off_cursor_to_peer(edge, 0.5, resolved_target)
        .await;
    Ok(())
}

#[tauri::command]
pub async fn reclaim_cursor(engine: State<'_, Arc<EngineState>>) -> Result<(), String> {
    engine.reclaim_local_cursor(None).await;
    Ok(())
}

#[tauri::command]
pub async fn update_config(
    engine: State<'_, Arc<EngineState>>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    engine.update_config(config).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn untrust_peer(
    engine: State<'_, Arc<EngineState>>,
    device_id: String,
) -> Result<AppConfig, String> {
    let mut cfg = engine.config.read().await.clone();
    cfg.untrust_peer(&device_id);
    engine.update_config(cfg).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_remote_desktop(
    engine: State<'_, Arc<EngineState>>,
    config: RemoteVideoConfig,
) -> Result<(), String> {
    engine
        .start_remote_desktop(config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_remote_video(
    engine: State<'_, Arc<EngineState>>,
    config: RemoteVideoConfig,
) -> Result<(), String> {
    engine
        .update_remote_video_config(config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn stop_remote_desktop(engine: State<'_, Arc<EngineState>>) -> Result<(), String> {
    engine
        .stop_remote_desktop()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_remote_mouse_abs(
    engine: State<'_, Arc<EngineState>>,
    x_norm: f64,
    y_norm: f64,
    display_index: u32,
) -> Result<(), String> {
    engine
        .send_remote_input(InputEvent::MouseMoveAbs {
            x_norm,
            y_norm,
            display_index,
        })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_remote_mouse_button(
    engine: State<'_, Arc<EngineState>>,
    button: MouseButton,
    pressed: bool,
) -> Result<(), String> {
    engine
        .send_remote_input(InputEvent::MouseButton { button, pressed })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_remote_scroll(
    engine: State<'_, Arc<EngineState>>,
    dx: f64,
    dy: f64,
) -> Result<(), String> {
    engine
        .send_remote_input(InputEvent::MouseScroll {
            dx,
            dy,
            smooth: true,
        })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_remote_key(
    engine: State<'_, Arc<EngineState>>,
    dom_code: String,
    pressed: bool,
) -> Result<(), String> {
    if let Some(key) = dom_code_to_logical(&dom_code) {
        engine
            .send_remote_input(InputEvent::Key { key, pressed })
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn send_special_combo(
    engine: State<'_, Arc<EngineState>>,
    combo: String,
) -> Result<(), String> {
    let keys: Vec<LogicalKey> = match combo.as_str() {
        "ctrl_alt_del" => vec![
            LogicalKey::ControlLeft,
            LogicalKey::AltLeft,
            LogicalKey::Delete,
        ],
        "alt_tab" => vec![LogicalKey::AltLeft, LogicalKey::Tab],
        "meta_space" => vec![LogicalKey::MetaLeft, LogicalKey::Space],
        "win_key" => vec![LogicalKey::MetaLeft],
        "escape" => vec![LogicalKey::Escape],
        _ => return Ok(()),
    };

    for &k in &keys {
        let _ = engine
            .send_remote_input(InputEvent::Key {
                key: k,
                pressed: true,
            })
            .await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(35)).await;
    for &k in keys.iter().rev() {
        let _ = engine
            .send_remote_input(InputEvent::Key {
                key: k,
                pressed: false,
            })
            .await;
    }
    Ok(())
}

#[tauri::command]
pub async fn send_file(
    engine: State<'_, Arc<EngineState>>,
    file_path: String,
) -> Result<TransferItem, String> {
    engine.send_file(file_path).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_permissions() -> Result<PermissionStatus, String> {
    Ok(check_permissions())
}

#[tauri::command]
pub async fn open_permission_panel(kind: String) -> Result<(), String> {
    open_permission_settings(&kind).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_device(
    engine: State<'_, Arc<EngineState>>,
    device: SavedDevice,
) -> Result<AppConfig, String> {
    engine.save_device(device).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_saved_device(
    engine: State<'_, Arc<EngineState>>,
    id: String,
) -> Result<AppConfig, String> {
    engine
        .remove_saved_device(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_saved_device(
    engine: State<'_, Arc<EngineState>>,
    id: String,
) -> Result<SessionSnapshot, String> {
    engine
        .connect_saved_device(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_app_version() -> String {
    updater::current_version().to_string()
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateInfo, String> {
    updater::check_for_updates()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    info: UpdateInfo,
) -> Result<(), String> {
    updater::download_and_install_update(app, info)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_diagnostics(
    engine: State<'_, Arc<EngineState>>,
) -> Result<DiagnosticsReport, String> {
    Ok(engine.get_diagnostics().await)
}

#[tauri::command]
pub async fn hide_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    Ok(())
}

#[tauri::command]
pub async fn get_latest_remote_frame(
    engine: State<'_, Arc<EngineState>>,
) -> Result<tauri::ipc::Response, String> {
    let bytes = engine.take_latest_remote_jpeg().await;
    Ok(tauri::ipc::Response::new(bytes))
}
