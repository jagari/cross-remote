use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, Manager,
};

use crate::engine::EngineState;

pub const MAIN_TRAY_ID: &str = "main-tray";

pub fn setup_tray(app: &App, engine: Arc<EngineState>, initial_visible: bool) -> tauri::Result<()> {
    let toggle_item = MenuItem::with_id(app, "toggle_window", "Show / Hide Cross Remote", true, None::<&str>)?;
    let lock_item = MenuItem::with_id(app, "toggle_lock", "Toggle Screen Lock", true, None::<&str>)?;
    let reclaim_item = MenuItem::with_id(app, "reclaim", "Reclaim Local Cursor", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Cross Remote", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&toggle_item, &lock_item, &reclaim_item, &quit_item])?;

    let eng_menu = engine.clone();
    let mut builder = TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .menu(&menu)
        .tooltip("Cross Remote — Seamless Control & Remote Desktop")
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "toggle_window" => {
                toggle_main_window(app);
            }
            "toggle_lock" => {
                let e = eng_menu.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = e.toggle_screen_lock().await;
                });
            }
            "reclaim" => {
                let e = eng_menu.clone();
                tauri::async_runtime::spawn(async move {
                    e.reclaim_local_cursor(None).await;
                });
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let tray = builder.build(app)?;
    if !initial_visible {
        let _ = tray.set_visible(false);
    }
    Ok(())
}

fn toggle_main_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let visible = w.is_visible().unwrap_or(false);
        if visible {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
}
