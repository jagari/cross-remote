use anyhow::{bail, Context, Result};
use cross_remote_core::keymap::{logical_to_windows_vk, windows_vk_to_logical};
use cross_remote_core::protocol::{DisplayInfo, InputEvent, LogicalKey, MouseButton, OsType};
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, OnceLock};
use tracing::{debug, warn};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW, ReleaseDC, SelectObject,
    SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, COLORONCOLOR,
    DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFOEXW, SRCCOPY,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
    MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, SetCursorPos,
    SetWindowsHookExW, TranslateMessage, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLMHF_INJECTED, MONITORINFOF_PRIMARY, MSG, MSLLHOOKSTRUCT, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::{CapturedLocalInput, PermissionStatus, RawCaptureFrame};

struct HookGlobals {
    grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    tx: SyncSender<CapturedLocalInput>,
    anchor_x: AtomicI32,
    anchor_y: AtomicI32,
}

static HOOK_GLOBALS: OnceLock<HookGlobals> = OnceLock::new();
static GRAB_STARTED_MS: AtomicU64 = AtomicU64::new(0);
static SUBPIXEL_X_MILLI: AtomicI32 = AtomicI32::new(0);
static SUBPIXEL_Y_MILLI: AtomicI32 = AtomicI32::new(0);
static ESC_TAP_COUNT: AtomicU32 = AtomicU32::new(0);
static ESC_LAST_MS: AtomicU64 = AtomicU64::new(0);

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<DisplayInfo>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
        let rc = info.monitorInfo.rcMonitor;
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let idx = list.len() as u32;
        list.push(DisplayInfo {
            id: idx,
            name: if is_primary {
                "Primary Monitor".into()
            } else {
                format!("Monitor {}", idx + 1)
            },
            x: rc.left,
            y: rc.top,
            width: (rc.right - rc.left).max(1) as u32,
            height: (rc.bottom - rc.top).max(1) as u32,
            scale_factor: 1.0,
            is_primary,
        });
    }
    BOOL(1)
}

pub fn list_displays() -> Vec<DisplayInfo> {
    let mut list: Vec<DisplayInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut list as *mut Vec<DisplayInfo> as isize),
        );
    }
    if list.is_empty() {
        list.push(DisplayInfo {
            id: 0,
            name: "Primary Monitor".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        });
    }
    list
}

pub fn check_permissions() -> PermissionStatus {
    PermissionStatus {
        platform: OsType::Windows,
        accessibility_granted: true,
        screen_recording_granted: true,
        notes: "Windows native Win32 hooks and GDI capture are ready (no special permissions needed).".into(),
    }
}

pub fn get_cursor_position() -> Option<(f64, f64)> {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            return Some((pt.x as f64, pt.y as f64));
        }
    }
    None
}

pub fn warp_cursor(x: f64, y: f64) -> Result<()> {
    unsafe {
        let _ = SetCursorPos(x.round() as i32, y.round() as i32);
    }
    Ok(())
}

pub fn enter_cursor_grab() {
    GRAB_STARTED_MS.store(cross_remote_core::discovery::now_ms(), Ordering::SeqCst);
    let displays = list_displays();
    let primary = displays
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| displays.first());
    let (cx, cy) = match primary {
        Some(d) => (d.x + (d.width as i32) / 2, d.y + (d.height as i32) / 2),
        None => (640, 360),
    };
    if let Some(g) = HOOK_GLOBALS.get() {
        g.anchor_x.store(cx, Ordering::SeqCst);
        g.anchor_y.store(cy, Ordering::SeqCst);
    }
    unsafe {
        let _ = SetCursorPos(cx, cy);
    }
}

pub fn exit_cursor_grab() {
    // Cursor remains safely associated via LRESULT(1) suppression; nothing to unhide.
}

/// High-speed Windows screen capture using GDI hardware-accelerated `StretchBlt`
/// when downscaling to `max_width` (cuts pixel transfer bandwidth by 4x-9x on QHD/4K)
/// and direct single-pass BGRA -> RGB24 extraction.
pub fn capture_display(display_index: u32, max_width: u32) -> Result<RawCaptureFrame> {
    let displays = list_displays();
    let target = displays
        .get(display_index as usize)
        .or_else(|| displays.first())
        .context("no displays available")?;

    let src_w = target.width as i32;
    let src_h = target.height as i32;
    let (out_w, out_h) = if max_width > 0 && target.width > max_width {
        let w = max_width as i32;
        let h = ((target.height as f64) * (max_width as f64 / target.width as f64))
            .round()
            .max(1.0) as i32;
        (w, h)
    } else {
        (src_w, src_h)
    };

    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            bail!("GetDC failed");
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            ReleaseDC(HWND::default(), screen_dc);
            bail!("CreateCompatibleDC failed");
        }
        let bmp = CreateCompatibleBitmap(screen_dc, out_w, out_h);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(HWND::default(), screen_dc);
            bail!("CreateCompatibleBitmap failed");
        }

        let old_obj = SelectObject(mem_dc, bmp);
        let blt_ok = if out_w == src_w && out_h == src_h {
            BitBlt(mem_dc, 0, 0, out_w, out_h, screen_dc, target.x, target.y, SRCCOPY).is_ok()
        } else {
            let _ = SetStretchBltMode(mem_dc, COLORONCOLOR);
            StretchBlt(
                mem_dc, 0, 0, out_w, out_h, screen_dc, target.x, target.y, src_w, src_h, SRCCOPY,
            )
            .as_bool()
        };

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: out_w,
                biHeight: -out_h, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let pixel_count = (out_w * out_h) as usize;
        let mut bgra = vec![0u8; pixel_count * 4];
        let lines = if blt_ok {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                out_h as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(HWND::default(), screen_dc);

        if lines == 0 {
            bail!("GDI BitBlt/StretchBlt capture failed");
        }

        // Convert BGRA -> packed RGB24 in a single linear scan
        let mut rgb = vec![0u8; pixel_count * 3];
        for (i, px) in bgra.chunks_exact(4).enumerate() {
            let d = i * 3;
            rgb[d] = px[2];
            rgb[d + 1] = px[1];
            rgb[d + 2] = px[0];
        }

        Ok(RawCaptureFrame {
            width: out_w as u32,
            height: out_h as u32,
            rgb,
        })
    }
}

fn is_extended_key(key: LogicalKey) -> bool {
    matches!(
        key,
        LogicalKey::ArrowUp
            | LogicalKey::ArrowDown
            | LogicalKey::ArrowLeft
            | LogicalKey::ArrowRight
            | LogicalKey::Insert
            | LogicalKey::Delete
            | LogicalKey::Home
            | LogicalKey::End
            | LogicalKey::PageUp
            | LogicalKey::PageDown
            | LogicalKey::ControlRight
            | LogicalKey::AltRight
            | LogicalKey::MetaLeft
            | LogicalKey::MetaRight
    )
}

pub fn inject_input(event: InputEvent, displays: &[DisplayInfo]) -> Result<()> {
    match event {
        InputEvent::MouseMoveRel { dx, dy } => {
            // Preserve sub-pixel fractions from macOS trackpads so slow movement never drops to 0px
            let total_x = SUBPIXEL_X_MILLI.load(Ordering::Relaxed) + (dx * 1000.0).round() as i32;
            let total_y = SUBPIXEL_Y_MILLI.load(Ordering::Relaxed) + (dy * 1000.0).round() as i32;
            let step_x = total_x / 1000;
            let step_y = total_y / 1000;
            SUBPIXEL_X_MILLI.store(total_x - step_x * 1000, Ordering::Relaxed);
            SUBPIXEL_Y_MILLI.store(total_y - step_y * 1000, Ordering::Relaxed);

            if step_x != 0 || step_y != 0 {
                let input = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: step_x,
                            dy: step_y,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_MOVE,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                };
                unsafe {
                    SendInput(&[input], size_of::<INPUT>() as i32);
                }
            }
        }
        InputEvent::MouseMoveAbs {
            x_norm,
            y_norm,
            display_index,
        } => {
            let target = displays
                .get(display_index as usize)
                .or_else(|| displays.first());
            let (px, py) = match target {
                Some(d) => (
                    d.x as f64 + x_norm.clamp(0.0, 1.0) * d.width as f64,
                    d.y as f64 + y_norm.clamp(0.0, 1.0) * d.height as f64,
                ),
                None => (x_norm * 1920.0, y_norm * 1080.0),
            };

            unsafe {
                let vx = GetSystemMetrics(SM_XVIRTUALSCREEN) as f64;
                let vy = GetSystemMetrics(SM_YVIRTUALSCREEN) as f64;
                let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) as f64;
                let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) as f64;

                let abs_x = (((px - vx) * 65535.0) / vw).round() as i32;
                let abs_y = (((py - vy) * 65535.0) / vh).round() as i32;

                let input = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: abs_x,
                            dy: abs_y,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                };
                SendInput(&[input], size_of::<INPUT>() as i32);
            }
        }
        InputEvent::MouseButton { button, pressed } => {
            let (flags, data) = match (button, pressed) {
                (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0u32),
                (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
                (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
                (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
                (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
                (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
                (MouseButton::Back, true) => (MOUSEEVENTF_XDOWN, 1),
                (MouseButton::Back, false) => (MOUSEEVENTF_XUP, 1),
                (MouseButton::Forward, true) => (MOUSEEVENTF_XDOWN, 2),
                (MouseButton::Forward, false) => (MOUSEEVENTF_XUP, 2),
            };
            let input = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: data,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            unsafe {
                SendInput(&[input], size_of::<INPUT>() as i32);
            }
        }
        InputEvent::MouseScroll { dx, dy, smooth } => {
            let scale = if smooth { 15.0 } else { 120.0 };
            if dy.abs() > 0.01 {
                let input = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: 0,
                            dy: 0,
                            mouseData: (dy * scale).round() as i32 as u32,
                            dwFlags: MOUSEEVENTF_WHEEL,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                };
                unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
            }
            if dx.abs() > 0.01 {
                let input = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: 0,
                            dy: 0,
                            mouseData: (dx * scale).round() as i32 as u32,
                            dwFlags: MOUSEEVENTF_HWHEEL,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                };
                unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
            }
        }
        InputEvent::Key { key, pressed } => {
            if let Some(vk) = logical_to_windows_vk(key) {
                let mut flags = if is_extended_key(key) {
                    KEYEVENTF_EXTENDEDKEY
                } else {
                    Default::default()
                };
                if !pressed {
                    flags |= KEYEVENTF_KEYUP;
                }
                let scan_code: u16 = if vk == 0x15 { 0x00F2 } else { 0 };
                let input = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(vk),
                            wScan: scan_code,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                };
                unsafe {
                    SendInput(&[input], size_of::<INPUT>() as i32);
                }
            }
        }
    }
    Ok(())
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(g) = HOOK_GLOBALS.get() {
            let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            // Pass through our own SendInput events
            if (info.flags & LLMHF_INJECTED) != 0 {
                return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
            }

            let is_grabbed = g.grabbed.load(Ordering::Relaxed);
            let msg = wparam.0 as u32;

            if !is_grabbed {
                if msg == WM_MOUSEMOVE {
                    g.anchor_x.store(info.pt.x, Ordering::Relaxed);
                    g.anchor_y.store(info.pt.y, Ordering::Relaxed);
                    let _ = g.tx.try_send(CapturedLocalInput::LocalCursorPos {
                        x: info.pt.x as f64,
                        y: info.pt.y as f64,
                    });
                }
                return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
            }

            // Grabbed: compute delta relative to center anchor and suppress locally.
            // IMPORTANT: Returning LRESULT(1) keeps the OS cursor pinned at (ax, ay) WITHOUT
            // calling SetCursorPos recursively inside the hook!
            match msg {
                WM_MOUSEMOVE => {
                    let ax = g.anchor_x.load(Ordering::Relaxed);
                    let ay = g.anchor_y.load(Ordering::Relaxed);
                    let dx = (info.pt.x - ax) as f64;
                    let dy = (info.pt.y - ay) as f64;

                    // Ignore pre-SetCursorPos queued edge events right after enter_cursor_grab()
                    // (e.g. info.pt still at x=0 while anchor is at screen center x=960 -> dx=-960).
                    let since_grab = cross_remote_core::discovery::now_ms()
                        .saturating_sub(GRAB_STARTED_MS.load(Ordering::Relaxed));
                    let is_settle_spike =
                        since_grab < 90 && (dx.abs() > 160.0 || dy.abs() > 160.0);

                    if !is_settle_spike && (dx != 0.0 || dy != 0.0) {
                        let _ = g.tx.try_send(CapturedLocalInput::MouseMoveRel {
                            dx: dx.clamp(-300.0, 300.0),
                            dy: dy.clamp(-300.0, 300.0),
                        });
                    }
                }
                WM_LBUTTONDOWN => {
                    let _ = g.tx.try_send(CapturedLocalInput::MouseButton {
                        button: MouseButton::Left,
                        pressed: true,
                    });
                }
                WM_LBUTTONUP => {
                    let _ = g.tx.try_send(CapturedLocalInput::MouseButton {
                        button: MouseButton::Left,
                        pressed: false,
                    });
                }
                WM_RBUTTONDOWN => {
                    let _ = g.tx.try_send(CapturedLocalInput::MouseButton {
                        button: MouseButton::Right,
                        pressed: true,
                    });
                }
                WM_RBUTTONUP => {
                    let _ = g.tx.try_send(CapturedLocalInput::MouseButton {
                        button: MouseButton::Right,
                        pressed: false,
                    });
                }
                WM_MBUTTONDOWN => {
                    let _ = g.tx.try_send(CapturedLocalInput::MouseButton {
                        button: MouseButton::Middle,
                        pressed: true,
                    });
                }
                WM_MBUTTONUP => {
                    let _ = g.tx.try_send(CapturedLocalInput::MouseButton {
                        button: MouseButton::Middle,
                        pressed: false,
                    });
                }
                WM_XBUTTONDOWN | WM_XBUTTONUP => {
                    let pressed = msg == WM_XBUTTONDOWN;
                    let xbtn = ((info.mouseData >> 16) & 0xFFFF) as u16;
                    let button = if xbtn == 1 {
                        MouseButton::Back
                    } else {
                        MouseButton::Forward
                    };
                    let _ = g
                        .tx
                        .try_send(CapturedLocalInput::MouseButton { button, pressed });
                }
                WM_MOUSEWHEEL => {
                    let delta = ((info.mouseData >> 16) & 0xFFFF) as i16 as f64 / 120.0;
                    let _ = g.tx.try_send(CapturedLocalInput::MouseScroll {
                        dx: 0.0,
                        dy: delta,
                        smooth: false,
                    });
                }
                WM_MOUSEHWHEEL => {
                    let delta = ((info.mouseData >> 16) & 0xFFFF) as i16 as f64 / 120.0;
                    let _ = g.tx.try_send(CapturedLocalInput::MouseScroll {
                        dx: delta,
                        dy: 0.0,
                        smooth: false,
                    });
                }
                _ => {}
            }
            return LRESULT(1);
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe extern "system" fn keyboard_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(g) = HOOK_GLOBALS.get() {
            let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            if (info.flags.0 & LLKHF_INJECTED.0) != 0 {
                return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
            }

            let msg = wparam.0 as u32;
            let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let released = msg == WM_KEYUP || msg == WM_SYSKEYUP;

            // Global hotkeys work both locally and when grabbed
            if pressed {
                let key = windows_vk_to_logical(info.vkCode as u16);
                let ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
                let alt = (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0;
                if ctrl && alt {
                    if key == LogicalKey::Escape {
                        g.grabbed.store(false, Ordering::SeqCst);
                        let _ = g.tx.try_send(CapturedLocalInput::EmergencyRelease);
                        return LRESULT(1);
                    }
                    if g.shortcuts_enabled.load(Ordering::Relaxed) {
                        if key == LogicalKey::S {
                            let _ = g.tx.try_send(CapturedLocalInput::ToggleSwitchCursor);
                            return LRESULT(1);
                        }
                        if key == LogicalKey::L {
                            let _ = g.tx.try_send(CapturedLocalInput::ToggleScreenLock);
                            return LRESULT(1);
                        }
                    }
                }

                // Failsafe Triple-Esc emergency ungrab
                if key == LogicalKey::Escape && g.grabbed.load(Ordering::Relaxed) {
                    let now = cross_remote_core::discovery::now_ms();
                    let prev = ESC_LAST_MS.swap(now, Ordering::Relaxed);
                    let count = if now.saturating_sub(prev) <= 1200 {
                        ESC_TAP_COUNT.fetch_add(1, Ordering::Relaxed) + 1
                    } else {
                        ESC_TAP_COUNT.store(1, Ordering::Relaxed);
                        1
                    };
                    if count >= 3 {
                        ESC_TAP_COUNT.store(0, Ordering::Relaxed);
                        g.grabbed.store(false, Ordering::SeqCst);
                        let _ = g.tx.try_send(CapturedLocalInput::EmergencyRelease);
                        return LRESULT(1);
                    }
                }
            }

            if !g.grabbed.load(Ordering::Relaxed) {
                return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
            }

            if pressed || released {
                let key = windows_vk_to_logical(info.vkCode as u16);
                let _ = g.tx.try_send(CapturedLocalInput::Key { key, pressed });
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

pub fn start_input_hook(
    grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    tx: SyncSender<CapturedLocalInput>,
) -> Result<()> {
    let _ = HOOK_GLOBALS.set(HookGlobals {
        grabbed,
        shortcuts_enabled,
        tx,
        anchor_x: AtomicI32::new(640),
        anchor_y: AtomicI32::new(360),
    });

    std::thread::Builder::new()
        .name("cross-remote-win32-hooks".into())
        .spawn(|| unsafe {
            let mh = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0);
            let kh = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0);
            if mh.is_err() || kh.is_err() {
                warn!("Failed to install Win32 low-level hooks");
                return;
            }
            debug!("Windows WH_MOUSE_LL + WH_KEYBOARD_LL hooks active");
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })?;
    Ok(())
}

pub fn set_launch_at_login(enabled: bool) -> Result<()> {
    use std::process::Command;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "CrossRemote";

    if enabled {
        let exe = std::env::current_exe().context("cannot determine executable path")?;
        let cmd_val = format!("\"{}\" --minimized", exe.to_string_lossy());
        let status = Command::new("reg")
            .args([
                "add",
                RUN_KEY,
                "/v",
                VALUE_NAME,
                "/t",
                "REG_SZ",
                "/d",
                &cmd_val,
                "/f",
            ])
            .status()
            .context("failed to invoke reg.exe")?;
        if !status.success() {
            bail!("reg add failed with status {}", status);
        }
    } else {
        let _ = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
            .status();
    }
    Ok(())
}
