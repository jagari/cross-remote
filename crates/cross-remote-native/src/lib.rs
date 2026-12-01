pub mod clipboard;
pub mod encoder;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use anyhow::Result;
use cross_remote_core::protocol::{DisplayInfo, InputEvent, LogicalKey, MouseButton, OsType};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::AtomicBool,
    mpsc::SyncSender,
    Arc,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionStatus {
    pub platform: OsType,
    pub accessibility_granted: bool,
    pub screen_recording_granted: bool,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct RawCaptureFrame {
    pub width: u32,
    pub height: u32,
    /// Packed 24-bit RGB8 pixels (3 bytes/pixel) already scaled to target max_width.
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub enum CapturedLocalInput {
    /// Reported when cursor is local (not grabbed) to drive edge detection.
    LocalCursorPos { x: f64, y: f64 },
    /// Reported when grabbed: forwarded to remote peer.
    MouseMoveRel { dx: f64, dy: f64 },
    MouseButton { button: MouseButton, pressed: bool },
    MouseScroll { dx: f64, dy: f64, smooth: bool },
    Key { key: LogicalKey, pressed: bool },
    /// Emergency local escape shortcut pressed (Ctrl+Alt+Esc / Cmd+Opt+Esc).
    EmergencyRelease,
    /// Global shortcut (Cmd+Opt+S / Ctrl+Alt+S) to toggle cursor between screens.
    ToggleSwitchCursor,
    /// Global shortcut (Cmd+Opt+L / Ctrl+Alt+L) to lock/unlock cursor on current screen.
    ToggleScreenLock,
}

pub fn list_displays() -> Vec<DisplayInfo> {
    #[cfg(target_os = "macos")]
    {
        macos::list_displays()
    }
    #[cfg(target_os = "windows")]
    {
        windows::list_displays()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        vec![DisplayInfo {
            id: 0,
            name: "Primary Display".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        }]
    }
}

pub fn capture_display(display_index: u32, max_width: u32) -> Result<RawCaptureFrame> {
    #[cfg(target_os = "macos")]
    {
        macos::capture_display(display_index, max_width)
    }
    #[cfg(target_os = "windows")]
    {
        windows::capture_display(display_index, max_width)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (display_index, max_width);
        anyhow::bail!("screen capture unsupported on this OS")
    }
}

pub fn inject_input(event: InputEvent, displays: &[DisplayInfo]) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::inject_input(event, displays)
    }
    #[cfg(target_os = "windows")]
    {
        windows::inject_input(event, displays)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (event, displays);
        Ok(())
    }
}

pub fn get_cursor_position() -> Option<(f64, f64)> {
    #[cfg(target_os = "macos")]
    {
        macos::get_cursor_position()
    }
    #[cfg(target_os = "windows")]
    {
        windows::get_cursor_position()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

pub fn warp_cursor(x: f64, y: f64) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::warp_cursor(x, y)
    }
    #[cfg(target_os = "windows")]
    {
        windows::warp_cursor(x, y)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (x, y);
        Ok(())
    }
}

pub fn enter_cursor_grab() {
    #[cfg(target_os = "macos")]
    {
        macos::enter_cursor_grab();
    }
    #[cfg(target_os = "windows")]
    {
        windows::enter_cursor_grab();
    }
}

pub fn exit_cursor_grab() {
    #[cfg(target_os = "macos")]
    {
        macos::exit_cursor_grab();
    }
    #[cfg(target_os = "windows")]
    {
        windows::exit_cursor_grab();
    }
}

pub fn set_cursor_visible(visible: bool) {
    if visible {
        exit_cursor_grab();
    } else {
        enter_cursor_grab();
    }
}

pub fn check_permissions() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        macos::check_permissions()
    }
    #[cfg(target_os = "windows")]
    {
        windows::check_permissions()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        PermissionStatus {
            platform: OsType::Linux,
            accessibility_granted: true,
            screen_recording_granted: true,
            notes: "Linux environment".into(),
        }
    }
}

pub fn open_permission_settings(kind: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::open_permission_settings(kind)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = kind;
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = kind;
        Ok(())
    }
}

pub fn start_input_hook(
    grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    tx: SyncSender<CapturedLocalInput>,
) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::start_input_hook(grabbed, shortcuts_enabled, tx)
    }
    #[cfg(target_os = "windows")]
    {
        windows::start_input_hook(grabbed, shortcuts_enabled, tx)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (grabbed, shortcuts_enabled, tx);
        Ok(())
    }
}

pub fn set_launch_at_login(enabled: bool) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::set_launch_at_login(enabled)
    }
    #[cfg(target_os = "windows")]
    {
        windows::set_launch_at_login(enabled)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = enabled;
        Ok(())
    }
}
