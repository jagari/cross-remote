use std::sync::{Arc, OnceLock};
#[cfg(not(target_os = "macos"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    App, AppHandle, Manager,
};

use crate::engine::EngineState;

pub const MAIN_TRAY_ID: &str = "main-tray";

static TRAY_TEMPLATE_PNG: &[u8] = include_bytes!("../icons/tray-template.png");
static SYSTEM_IS_KOREAN: OnceLock<bool> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySnapshot {
    pub language: String,
    pub show_tray_icon: bool,
    pub show_tray_traffic: bool,
    pub screen_locked: bool,
    pub connected: bool,
    pub peer_name: Option<String>,
    pub transport_key: Option<String>,
    pub rtt_ms: Option<u32>,
    pub tx_bytes_per_sec: u64,
    pub rx_bytes_per_sec: u64,
    pub total_bytes: u64,
}

fn detect_system_korean() -> bool {
    *SYSTEM_IS_KOREAN.get_or_init(|| {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let lower = val.to_ascii_lowercase();
                if lower.starts_with("ko") {
                    return true;
                }
                if !lower.is_empty() && lower != "c" && lower != "posix" {
                    return false;
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(out) = std::process::Command::new("defaults")
                .args(["read", "-g", "AppleLocale"])
                .output()
            {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    if s.trim().to_ascii_lowercase().starts_with("ko") {
                        return true;
                    }
                }
            }
        }
        false
    })
}

pub fn is_korean(lang_pref: &str) -> bool {
    match lang_pref {
        "ko" => true,
        "en" => false,
        _ => detect_system_korean(),
    }
}

fn format_rate_full(bps: u64) -> String {
    if bps >= 1024 * 1024 {
        format!("{:.1} MB/s", bps as f64 / (1024.0 * 1024.0))
    } else if bps >= 1024 {
        format!("{:.0} KB/s", bps as f64 / 1024.0)
    } else {
        format!("{} B/s", bps)
    }
}

fn format_rate_compact(bps: u64) -> String {
    if bps >= 1024 * 1024 {
        format!("{:.1}M", bps as f64 / (1024.0 * 1024.0))
    } else if bps >= 1024 {
        format!("{:.0}K", bps as f64 / 1024.0)
    } else {
        format!("{}B", bps)
    }
}

fn format_bytes_total(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn localized_transport(key: Option<&str>, ko: bool) -> &'static str {
    match (key, ko) {
        (Some("usb_direct"), true) => "USB-C 직결",
        (Some("usb_direct"), false) => "USB Direct",
        (Some("ethernet"), true) => "유선 이더넷",
        (Some("ethernet"), false) => "Ethernet",
        (Some("wifi"), true) => "Wi-Fi",
        (Some("wifi"), false) => "Wi-Fi",
        (Some("vpn"), true) => "VPN",
        (Some("vpn"), false) => "VPN",
        (Some("p2p"), true) => "글로벌 P2P",
        (Some("p2p"), false) => "Global P2P",
        (Some("relay"), true) => "릴레이",
        (Some("relay"), false) => "Relay",
        (_, true) => "LAN",
        (_, false) => "LAN",
    }
}

fn build_menu<R: tauri::Runtime, M: Manager<R>>(
    manager: &M,
    snap: &TraySnapshot,
) -> tauri::Result<Menu<R>> {
    let ko = is_korean(&snap.language);

    let status_text = if snap.connected {
        let peer = snap.peer_name.as_deref().unwrap_or("Peer");
        let tr = localized_transport(snap.transport_key.as_deref(), ko);
        match (snap.rtt_ms, ko) {
            (Some(rtt), true) => format!("● 연결됨: {} ({} · {}ms)", peer, tr, rtt),
            (None, true) => format!("● 연결됨: {} ({})", peer, tr),
            (Some(rtt), false) => format!("● Connected: {} ({} · {}ms)", peer, tr, rtt),
            (None, false) => format!("● Connected: {} ({})", peer, tr),
        }
    } else if ko {
        "○ 대기 중 — 주변 기기 탐색 중".to_string()
    } else {
        "○ Standby — Scanning nearby".to_string()
    };

    let status_item = MenuItem::with_id(manager, "status_info", &status_text, false, None::<&str>)?;

    let toggle_label = if ko {
        "Cross Remote 창 열기 / 숨기기"
    } else {
        "Show / Hide Cross Remote"
    };
    let lock_label = match (snap.screen_locked, ko) {
        (true, true) => "화면 전환 잠금 해제 (현재 잠김)",
        (false, true) => "화면 전환 잠금",
        (true, false) => "Unlock Screen Edge (Locked)",
        (false, false) => "Lock to Current Screen",
    };
    let reclaim_label = if ko {
        "로컬 커서 즉시 되찾기"
    } else {
        "Reclaim Local Cursor"
    };
    let traffic_toggle_label = match (snap.show_tray_traffic, ko) {
        (true, true) => "✓ 메뉴바 트래픽 모니터링",
        (false, true) => "메뉴바 트래픽 모니터링 켜기",
        (true, false) => "✓ Menu Bar Traffic Monitor",
        (false, false) => "Enable Menu Bar Traffic Monitor",
    };
    let quit_label = if ko {
        "Cross Remote 종료"
    } else {
        "Quit Cross Remote"
    };

    let sep1 = PredefinedMenuItem::separator(manager)?;
    let toggle_item = MenuItem::with_id(manager, "toggle_window", toggle_label, true, None::<&str>)?;
    let lock_item = MenuItem::with_id(manager, "toggle_lock", lock_label, true, None::<&str>)?;
    let reclaim_item = MenuItem::with_id(manager, "reclaim", reclaim_label, true, None::<&str>)?;
    let traffic_toggle_item =
        MenuItem::with_id(manager, "toggle_traffic", traffic_toggle_label, true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(manager)?;
    let quit_item = MenuItem::with_id(manager, "quit", quit_label, true, None::<&str>)?;

    if snap.show_tray_traffic {
        let traffic_text = if ko {
            format!(
                "트래픽: ↑ {}  ↓ {}  (누적 {})",
                format_rate_full(snap.tx_bytes_per_sec),
                format_rate_full(snap.rx_bytes_per_sec),
                format_bytes_total(snap.total_bytes),
            )
        } else {
            format!(
                "Traffic: ↑ {}  ↓ {}  (Total {})",
                format_rate_full(snap.tx_bytes_per_sec),
                format_rate_full(snap.rx_bytes_per_sec),
                format_bytes_total(snap.total_bytes),
            )
        };
        let traffic_item =
            MenuItem::with_id(manager, "traffic_info", &traffic_text, false, None::<&str>)?;
        Menu::with_items(
            manager,
            &[
                &status_item,
                &traffic_item,
                &sep1,
                &toggle_item,
                &lock_item,
                &reclaim_item,
                &traffic_toggle_item,
                &sep2,
                &quit_item,
            ],
        )
    } else {
        Menu::with_items(
            manager,
            &[
                &status_item,
                &sep1,
                &toggle_item,
                &lock_item,
                &reclaim_item,
                &traffic_toggle_item,
                &sep2,
                &quit_item,
            ],
        )
    }
}

fn build_tooltip(snap: &TraySnapshot) -> String {
    let ko = is_korean(&snap.language);
    if snap.connected {
        let peer = snap.peer_name.as_deref().unwrap_or("Peer");
        if snap.show_tray_traffic {
            if ko {
                format!(
                    "Cross Remote — {} 연결됨 (↑ {} / ↓ {})",
                    peer,
                    format_rate_full(snap.tx_bytes_per_sec),
                    format_rate_full(snap.rx_bytes_per_sec)
                )
            } else {
                format!(
                    "Cross Remote — Connected to {} (↑ {} / ↓ {})",
                    peer,
                    format_rate_full(snap.tx_bytes_per_sec),
                    format_rate_full(snap.rx_bytes_per_sec)
                )
            }
        } else if ko {
            format!("Cross Remote — {} 연결됨", peer)
        } else {
            format!("Cross Remote — Connected to {}", peer)
        }
    } else if ko {
        "Cross Remote — 대기 중".to_string()
    } else {
        "Cross Remote — Standby".to_string()
    }
}

pub fn setup_tray(app: &App, engine: Arc<EngineState>, initial: &TraySnapshot) -> tauri::Result<()> {
    let menu = build_menu(app, initial)?;
    let tooltip = build_tooltip(initial);

    let eng_menu = engine.clone();
    let mut builder = TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .menu(&menu)
        .tooltip(&tooltip)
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
            "toggle_traffic" => {
                let e = eng_menu.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = e.toggle_tray_traffic().await;
                });
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            #[cfg(not(target_os = "macos"))]
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
            #[cfg(target_os = "macos")]
            let _ = (tray, event);
        });

    // Dedicated monochrome white menu bar icon (template mode adapts natively on macOS)
    if let Ok(icon) = Image::from_bytes(TRAY_TEMPLATE_PNG) {
        #[cfg(target_os = "macos")]
        {
            builder = builder.icon_templated(icon);
        }
        #[cfg(not(target_os = "macos"))]
        {
            builder = builder.icon(icon);
        }
    } else if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let tray = builder.build(app)?;
    if !initial.show_tray_icon {
        let _ = tray.set_visible(false);
    }
    Ok(())
}

/// Refreshes the system tray menu text (localized to app language), live traffic readout,
/// tooltip, and macOS menu bar compact speed title.
pub fn refresh_tray(app: &AppHandle, snap: &TraySnapshot) {
    let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) else {
        return;
    };

    if let Ok(menu) = build_menu(app, snap) {
        let _ = tray.set_menu(Some(menu));
    }
    let _ = tray.set_tooltip(Some(build_tooltip(snap)));

    #[cfg(target_os = "macos")]
    {
        if snap.show_tray_traffic && snap.connected {
            let title = format!(
                " ↑{} ↓{}",
                format_rate_compact(snap.tx_bytes_per_sec),
                format_rate_compact(snap.rx_bytes_per_sec)
            );
            let _ = tray.set_title(Some(title));
        } else {
            let _ = tray.set_title(Some(""));
        }
    }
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
