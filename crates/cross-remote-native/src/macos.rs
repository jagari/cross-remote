use anyhow::{bail, Context, Result};
use cross_remote_core::keymap::{logical_to_macos_keycode, macos_keycode_to_logical, RAW_KEY_HANGUL};
use cross_remote_core::protocol::{DisplayInfo, InputEvent, LogicalKey, MouseButton, OsType};
use std::ffi::{c_char, c_void, CString};
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use tracing::{debug, error, warn};

use crate::{CapturedLocalInput, PermissionStatus, RawCaptureFrame};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

type CGDirectDisplayID = u32;
type CGError = i32;
type CGEventRef = *mut c_void;
type CGEventSourceRef = *mut c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CFStringRef = *const c_void;
type CGImageRef = *mut c_void;
type CGDataProviderRef = *mut c_void;
type CFDataRef = *const c_void;

type CGEventTapCallBack = extern "C" fn(
    proxy: *mut c_void,
    event_type: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef;

// CoreGraphics event type constants
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;
const K_CG_EVENT_RIGHT_MOUSE_DRAGGED: u32 = 7;
const K_CG_EVENT_KEY_DOWN: u32 = 10;
const K_CG_EVENT_KEY_UP: u32 = 11;
const K_CG_EVENT_FLAGS_CHANGED: u32 = 12;
const K_CG_EVENT_SCROLL_WHEEL: u32 = 22;
const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
const K_CG_EVENT_OTHER_MOUSE_UP: u32 = 26;
const K_CG_EVENT_OTHER_MOUSE_DRAGGED: u32 = 27;
const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFFFFFE;
const K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFFFFFF;

// CGEventField constants
const K_CG_MOUSE_EVENT_NUMBER: u32 = 0;
const K_CG_MOUSE_EVENT_BUTTON_NUMBER: u32 = 3;
const K_CG_MOUSE_EVENT_DELTA_X: u32 = 4;
const K_CG_MOUSE_EVENT_DELTA_Y: u32 = 5;
const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;
const K_CG_SCROLL_WHEEL_EVENT_DELTA_AXIS_1: u32 = 11;
const K_CG_SCROLL_WHEEL_EVENT_DELTA_AXIS_2: u32 = 12;
const K_CG_SCROLL_WHEEL_EVENT_IS_CONTINUOUS: u32 = 88;
const K_CG_EVENT_SOURCE_USER_DATA: u32 = 42;

// Event flags masks
const K_CG_EVENT_FLAG_MASK_ALPHA_SHIFT: u64 = 0x00010000;
const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 0x00020000;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x00040000;
const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x00080000;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x00100000;

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_SESSION_EVENT_TAP: u32 = 1;
const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
const K_CG_EVENT_TAP_OPTION_DEFAULT: u32 = 0;
const K_CG_SCROLL_EVENT_UNIT_PIXEL: u32 = 0;
const K_CG_SCROLL_EVENT_UNIT_LINE: u32 = 1;

const INJECTED_USER_DATA_TAG: i64 = 0x4352_4F53_5352_454D; // "CROSSREM"

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> CGDirectDisplayID;
    fn CGGetActiveDisplayList(
        max_displays: u32,
        active_displays: *mut CGDirectDisplayID,
        display_count: *mut u32,
    ) -> CGError;
    fn CGDisplayBounds(display: CGDirectDisplayID) -> CGRect;
    fn CGDisplayPixelsWide(display: CGDirectDisplayID) -> usize;
    fn CGWarpMouseCursorPosition(new_cursor_position: CGPoint) -> CGError;
    fn CGSetLocalEventsSuppressionInterval(seconds: f64) -> CGError;
    fn CGAssociateMouseAndMouseCursorPosition(connected: i32) -> CGError;
    fn CGDisplayHideCursor(display: CGDirectDisplayID) -> CGError;
    fn CGDisplayShowCursor(display: CGDirectDisplayID) -> CGError;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;

    fn CGEventCreate(source: CGEventSourceRef) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    fn CGEventSetIntegerValueField(event: CGEventRef, field: u32, value: i64);
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventCreateMouseEvent(
        source: CGEventSourceRef,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> CGEventRef;
    fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        virtual_key: u16,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventCreateScrollWheelEvent(
        source: CGEventSourceRef,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        ...
    ) -> CGEventRef;
    fn CGEventPost(tap: u32, event: CGEventRef);
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: CGEventTapCallBack,
        user_info: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;

    fn CGImageGetWidth(image: CGImageRef) -> usize;
    fn CGImageGetHeight(image: CGImageRef) -> usize;
    fn CGImageGetBytesPerRow(image: CGImageRef) -> usize;
    fn CGImageGetDataProvider(image: CGImageRef) -> CGDataProviderRef;
    fn CGDataProviderCopyData(provider: CGDataProviderRef) -> CFDataRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: CFStringRef;
    static kCFBooleanTrue: *const c_void;
    fn CFRelease(cf: *const c_void);
    fn CFStringCreateWithCString(
        alloc: *const c_void,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFDataGetBytePtr(the_data: CFDataRef) -> *const u8;
    fn CFDataGetLength(the_data: CFDataRef) -> isize;
    fn CFMachPortCreateRunLoopSource(
        allocator: *const c_void,
        port: CFMachPortRef,
        order: isize,
    ) -> CFRunLoopSourceRef;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopRun();
}

const K_CF_STRING_ENCODING_UTF8: u32 = 0x08000100;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_DEFAULT: *mut c_void = (-2isize) as *mut c_void;

// Track injected modifier and mouse-drag state so drags and shortcuts work smoothly
static INJECTED_MOD_FLAGS: AtomicU64 = AtomicU64::new(0);
static INJECTED_LEFT_DOWN: AtomicBool = AtomicBool::new(false);
static INJECTED_RIGHT_DOWN: AtomicBool = AtomicBool::new(false);
static CURSOR_HIDDEN: AtomicBool = AtomicBool::new(false);
static GRAB_ANCHOR_X: AtomicI64 = AtomicI64::new(640);
static GRAB_ANCHOR_Y: AtomicI64 = AtomicI64::new(360);
static GRAB_STARTED_MS: AtomicU64 = AtomicU64::new(0);
static INJECTED_CURSOR_X_MILLI: AtomicI64 = AtomicI64::new(0);
static INJECTED_CURSOR_Y_MILLI: AtomicI64 = AtomicI64::new(0);
static INJECTED_CURSOR_LAST_MS: AtomicU64 = AtomicU64::new(0);
static ESC_TAP_COUNT: AtomicU32 = AtomicU32::new(0);
static ESC_LAST_MS: AtomicU64 = AtomicU64::new(0);
static CAPS_PHYS_DOWN: AtomicBool = AtomicBool::new(false);
static CAPS_SYNTH_LAST_MS: AtomicU64 = AtomicU64::new(0);

const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: i32 = 1;

pub fn list_displays() -> Vec<DisplayInfo> {
    let mut ids = [0u32; 16];
    let mut count = 0u32;
    let err = unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
    if err != 0 || count == 0 {
        return vec![DisplayInfo {
            id: 0,
            name: "Mac Display".into(),
            x: 0,
            y: 0,
            width: 1440,
            height: 900,
            scale_factor: 2.0,
            is_primary: true,
        }];
    }

    let main_id = unsafe { CGMainDisplayID() };
    let mut result = Vec::with_capacity(count as usize);
    for (idx, &disp_id) in ids[..count as usize].iter().enumerate() {
        let bounds = unsafe { CGDisplayBounds(disp_id) };
        let px_wide = unsafe { CGDisplayPixelsWide(disp_id) } as f32;
        let scale = if bounds.size.width > 0.0 {
            (px_wide / bounds.size.width as f32).clamp(1.0, 3.0)
        } else {
            1.0
        };
        result.push(DisplayInfo {
            id: disp_id,
            name: if disp_id == main_id {
                "Built-in / Main Display".into()
            } else {
                format!("Display {}", idx + 1)
            },
            x: bounds.origin.x.round() as i32,
            y: bounds.origin.y.round() as i32,
            width: bounds.size.width.max(1.0).round() as u32,
            height: bounds.size.height.max(1.0).round() as u32,
            scale_factor: scale,
            is_primary: disp_id == main_id,
        });
    }
    result
}

pub fn check_permissions() -> PermissionStatus {
    let accessibility = unsafe { AXIsProcessTrusted() };
    let screen_recording = unsafe { CGPreflightScreenCaptureAccess() };
    let notes = if accessibility && screen_recording {
        "All macOS permissions granted — Universal Control & Remote Desktop ready.".into()
    } else if !accessibility && !screen_recording {
        "Grant Accessibility (for mouse/keyboard sharing) and Screen Recording (for remote desktop).".into()
    } else if !accessibility {
        "Grant Accessibility permission to enable seamless cursor & keyboard control.".into()
    } else {
        "Grant Screen Recording permission to stream this Mac's screen remotely.".into()
    };

    PermissionStatus {
        platform: OsType::MacOS,
        accessibility_granted: accessibility,
        screen_recording_granted: screen_recording,
        notes,
    }
}

pub fn open_permission_settings(kind: &str) -> Result<()> {
    if kind == "screen_recording" {
        unsafe {
            let _ = CGRequestScreenCaptureAccess();
        }
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn()
            .context("failed to open Screen Recording settings")?;
    } else {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
            .context("failed to open Accessibility settings")?;
    }
    Ok(())
}

pub fn get_cursor_position() -> Option<(f64, f64)> {
    let pt = current_mouse_location();
    Some((pt.x, pt.y))
}

pub fn warp_cursor(x: f64, y: f64) -> Result<()> {
    INJECTED_CURSOR_X_MILLI.store((x * 1000.0).round() as i64, Ordering::SeqCst);
    INJECTED_CURSOR_Y_MILLI.store((y * 1000.0).round() as i64, Ordering::SeqCst);
    INJECTED_CURSOR_LAST_MS.store(cross_remote_core::discovery::now_ms(), Ordering::SeqCst);
    unsafe {
        let _ = CGSetLocalEventsSuppressionInterval(0.0);
        CGWarpMouseCursorPosition(CGPoint { x, y });
    }
    Ok(())
}

/// Allows `CGDisplayHideCursor` to take effect even when Cross Remote is in the background
/// or on another macOS Space / fullscreen Desktop (standard CoreGraphics connection property
/// used by Synergy/Deskflow/Barrier/Parsec/Moonlight).
fn enable_background_cursor_control() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        type FnGetConn = unsafe extern "C" fn() -> u32;
        type FnSetConnProp = unsafe extern "C" fn(u32, u32, CFStringRef, *const c_void) -> CGError;

        let Ok(s_prop) = CString::new("CGSSetConnectionProperty") else {
            return;
        };
        let p_prop = dlsym(RTLD_DEFAULT, s_prop.as_ptr());
        if p_prop.is_null() {
            return;
        }

        let p_conn = CString::new("CGSMainConnectionID")
            .ok()
            .map(|s| dlsym(RTLD_DEFAULT, s.as_ptr()))
            .filter(|p| !p.is_null())
            .or_else(|| {
                CString::new("_CGSDefaultConnection")
                    .ok()
                    .map(|s| dlsym(RTLD_DEFAULT, s.as_ptr()))
                    .filter(|p| !p.is_null())
            });
        let Some(p_conn) = p_conn else {
            return;
        };

        let get_conn: FnGetConn = std::mem::transmute(p_conn);
        let set_prop: FnSetConnProp = std::mem::transmute(p_prop);
        let cid = get_conn();
        if cid == 0 {
            return;
        }

        let Ok(key_c) = CString::new("SetsCursorInBackground") else {
            return;
        };
        let key_cf =
            CFStringCreateWithCString(ptr::null(), key_c.as_ptr(), K_CF_STRING_ENCODING_UTF8);
        if !key_cf.is_null() {
            let err = set_prop(cid, cid, key_cf, kCFBooleanTrue);
            CFRelease(key_cf);
            debug!("CGSSetConnectionProperty(SetsCursorInBackground) -> {}", err);
        }
    });
}

pub fn enter_cursor_grab() {
    enable_background_cursor_control();
    GRAB_STARTED_MS.store(cross_remote_core::discovery::now_ms(), Ordering::SeqCst);
    unsafe {
        let main = CGMainDisplayID();
        let bounds = CGDisplayBounds(main);
        let cx = bounds.origin.x + bounds.size.width / 2.0;
        let cy = bounds.origin.y + bounds.size.height / 2.0;
        GRAB_ANCHOR_X.store(cx.round() as i64, Ordering::SeqCst);
        GRAB_ANCHOR_Y.store(cy.round() as i64, Ordering::SeqCst);
        let _ = CGSetLocalEventsSuppressionInterval(0.0);
        // Warp once to center, then dissociate physical mouse from macOS cursor sprite (0).
        // WindowServer automatically restores association if the process exits, while
        // freezing local cursor movement 100% across ALL Spaces, fullscreen apps, and background windows!
        CGWarpMouseCursorPosition(CGPoint { x: cx, y: cy });
        CGAssociateMouseAndMouseCursorPosition(0);
        if !CURSOR_HIDDEN.swap(true, Ordering::SeqCst) {
            CGDisplayHideCursor(main);
        }
    }
}

pub fn exit_cursor_grab() {
    unsafe {
        let main = CGMainDisplayID();
        CGAssociateMouseAndMouseCursorPosition(1);
        if CURSOR_HIDDEN.swap(false, Ordering::SeqCst) {
            CGDisplayShowCursor(main);
        }
    }
}

/// Captures a display via dynamic CoreGraphics `CGDisplayCreateImage` with single-pass
/// BGRA->RGB downsampling directly into `max_width`, falling back to `screencapture` CLI if needed.
pub fn capture_display(display_index: u32, max_width: u32) -> Result<RawCaptureFrame> {
    let displays = list_displays();
    let target = displays
        .get(display_index as usize)
        .or_else(|| displays.first())
        .context("no displays available")?;

    if let Ok(frame) = capture_via_cg_display_image(target.id, max_width) {
        return Ok(frame);
    }

    capture_via_screencapture_cli(display_index + 1, max_width)
}

fn capture_via_cg_display_image(
    display_id: CGDirectDisplayID,
    max_width: u32,
) -> Result<RawCaptureFrame> {
    type FnCreateImage = unsafe extern "C" fn(CGDirectDisplayID) -> CGImageRef;
    let sym_name = CString::new("CGDisplayCreateImage")?;
    let sym = unsafe { dlsym(RTLD_DEFAULT, sym_name.as_ptr()) };
    if sym.is_null() {
        bail!("CGDisplayCreateImage unavailable");
    }
    let create_fn: FnCreateImage = unsafe { std::mem::transmute(sym) };
    let image = unsafe { create_fn(display_id) };
    if image.is_null() {
        bail!("CGDisplayCreateImage returned null (check Screen Recording permission)");
    }

    let result = (|| -> Result<RawCaptureFrame> {
        let src_w = unsafe { CGImageGetWidth(image) };
        let src_h = unsafe { CGImageGetHeight(image) };
        let bytes_per_row = unsafe { CGImageGetBytesPerRow(image) };
        let provider = unsafe { CGImageGetDataProvider(image) };
        if provider.is_null() || src_w == 0 || src_h == 0 {
            bail!("invalid CGImage metadata");
        }
        let data_ref = unsafe { CGDataProviderCopyData(provider) };
        if data_ref.is_null() {
            bail!("CGDataProviderCopyData returned null");
        }

        let ptr = unsafe { CFDataGetBytePtr(data_ref) };
        let len = unsafe { CFDataGetLength(data_ref) } as usize;
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };

        let (out_w, out_h) = if max_width > 0 && src_w > max_width as usize {
            let w = max_width as usize;
            let h = ((src_h as f64) * (w as f64 / src_w as f64))
                .round()
                .max(1.0) as usize;
            (w, h)
        } else {
            (src_w, src_h)
        };

        // Single-pass BGRA -> RGB + optional downsampling (avoids huge RGBA copy + software resize)
        let mut rgb = vec![0u8; out_w * out_h * 3];
        if out_w == src_w && out_h == src_h {
            for y in 0..out_h {
                let src_row = &slice[y * bytes_per_row..];
                let dst_row = &mut rgb[y * out_w * 3..(y + 1) * out_w * 3];
                for x in 0..out_w {
                    let s = x * 4;
                    let d = x * 3;
                    if s + 2 < src_row.len() {
                        dst_row[d] = src_row[s + 2];
                        dst_row[d + 1] = src_row[s + 1];
                        dst_row[d + 2] = src_row[s];
                    }
                }
            }
        } else {
            let x_lut: Vec<usize> = (0..out_w)
                .map(|x| ((x * src_w) / out_w).min(src_w - 1) * 4)
                .collect();
            for y in 0..out_h {
                let sy = ((y * src_h) / out_h).min(src_h - 1);
                let src_row = &slice[sy * bytes_per_row..];
                let dst_row = &mut rgb[y * out_w * 3..(y + 1) * out_w * 3];
                for (x, &sx4) in x_lut.iter().enumerate() {
                    let d = x * 3;
                    if sx4 + 2 < src_row.len() {
                        dst_row[d] = src_row[sx4 + 2];
                        dst_row[d + 1] = src_row[sx4 + 1];
                        dst_row[d + 2] = src_row[sx4];
                    }
                }
            }
        }

        unsafe { CFRelease(data_ref) };
        Ok(RawCaptureFrame {
            width: out_w as u32,
            height: out_h as u32,
            rgb,
        })
    })();

    unsafe { CFRelease(image as *const c_void) };
    result
}

fn capture_via_screencapture_cli(display_one_based: u32, max_width: u32) -> Result<RawCaptureFrame> {
    let tmp_path = std::env::temp_dir().join(format!(
        "cross_remote_cap_{}_{}.jpg",
        std::process::id(),
        display_one_based
    ));
    let status = Command::new("/usr/sbin/screencapture")
        .args([
            "-x",
            "-C",
            "-t",
            "jpg",
            "-D",
            &display_one_based.to_string(),
            tmp_path.to_str().unwrap_or("/tmp/cross_remote_cap.jpg"),
        ])
        .status()
        .context("failed to invoke screencapture")?;

    if !status.success() || !tmp_path.exists() {
        bail!("screencapture failed (check Screen Recording permission)");
    }

    let bytes = std::fs::read(&tmp_path)?;
    let _ = std::fs::remove_file(&tmp_path);
    let mut dyn_img = image::load_from_memory(&bytes)?;
    if max_width > 0 && dyn_img.width() > max_width {
        let new_h = ((dyn_img.height() as f64) * (max_width as f64 / dyn_img.width() as f64))
            .round()
            .max(1.0) as u32;
        dyn_img = dyn_img.resize_exact(max_width, new_h, image::imageops::FilterType::Nearest);
    }
    let rgb_img = dyn_img.to_rgb8();
    let (w, h) = rgb_img.dimensions();
    Ok(RawCaptureFrame {
        width: w,
        height: h,
        rgb: rgb_img.into_raw(),
    })
}

fn current_mouse_location() -> CGPoint {
    unsafe {
        let ev = CGEventCreate(ptr::null_mut());
        if ev.is_null() {
            return CGPoint::default();
        }
        let pt = CGEventGetLocation(ev);
        CFRelease(ev as *const c_void);
        pt
    }
}

pub fn inject_input(event: InputEvent, displays: &[DisplayInfo]) -> Result<()> {
    match event {
        InputEvent::MouseMoveRel { dx, dy } => {
            let now = cross_remote_core::discovery::now_ms();
            let last = INJECTED_CURSOR_LAST_MS.load(Ordering::Relaxed);
            // Reuse tracked target during active Wi-Fi TCP bursts so async CGEventPost
            // latency never drops intermediate moves by reading a stale OS position.
            let (cur_x, cur_y) = if now.saturating_sub(last) > 120 {
                let cur = current_mouse_location();
                (cur.x, cur.y)
            } else {
                (
                    INJECTED_CURSOR_X_MILLI.load(Ordering::Relaxed) as f64 / 1000.0,
                    INJECTED_CURSOR_Y_MILLI.load(Ordering::Relaxed) as f64 / 1000.0,
                )
            };
            let bounds = cross_remote_core::layout::ScreenBounds::from_displays(displays);
            let nx = (cur_x + dx).clamp(bounds.min_x as f64, (bounds.max_x - 1) as f64);
            let ny = (cur_y + dy).clamp(bounds.min_y as f64, (bounds.max_y - 1) as f64);
            INJECTED_CURSOR_X_MILLI.store((nx * 1000.0).round() as i64, Ordering::Relaxed);
            INJECTED_CURSOR_Y_MILLI.store((ny * 1000.0).round() as i64, Ordering::Relaxed);
            INJECTED_CURSOR_LAST_MS.store(now, Ordering::Relaxed);
            post_mouse_move(CGPoint { x: nx, y: ny });
        }
        InputEvent::MouseMoveAbs {
            x_norm,
            y_norm,
            display_index,
        } => {
            let target = displays
                .get(display_index as usize)
                .or_else(|| displays.first());
            let (ox, oy, w, h) = match target {
                Some(d) => (d.x as f64, d.y as f64, d.width as f64, d.height as f64),
                None => (0.0, 0.0, 1440.0, 900.0),
            };
            let pt = CGPoint {
                x: ox + x_norm.clamp(0.0, 1.0) * w,
                y: oy + y_norm.clamp(0.0, 1.0) * h,
            };
            INJECTED_CURSOR_X_MILLI.store((pt.x * 1000.0).round() as i64, Ordering::Relaxed);
            INJECTED_CURSOR_Y_MILLI.store((pt.y * 1000.0).round() as i64, Ordering::Relaxed);
            INJECTED_CURSOR_LAST_MS.store(cross_remote_core::discovery::now_ms(), Ordering::Relaxed);
            post_mouse_move(pt);
        }
        InputEvent::MouseButton { button, pressed } => {
            let pt = current_mouse_location();
            let (ev_type, btn_num) = match (button, pressed) {
                (MouseButton::Left, true) => {
                    INJECTED_LEFT_DOWN.store(true, Ordering::Relaxed);
                    (K_CG_EVENT_LEFT_MOUSE_DOWN, 0u32)
                }
                (MouseButton::Left, false) => {
                    INJECTED_LEFT_DOWN.store(false, Ordering::Relaxed);
                    (K_CG_EVENT_LEFT_MOUSE_UP, 0u32)
                }
                (MouseButton::Right, true) => {
                    INJECTED_RIGHT_DOWN.store(true, Ordering::Relaxed);
                    (K_CG_EVENT_RIGHT_MOUSE_DOWN, 1u32)
                }
                (MouseButton::Right, false) => {
                    INJECTED_RIGHT_DOWN.store(false, Ordering::Relaxed);
                    (K_CG_EVENT_RIGHT_MOUSE_UP, 1u32)
                }
                (MouseButton::Middle, true) => (K_CG_EVENT_OTHER_MOUSE_DOWN, 2u32),
                (MouseButton::Middle, false) => (K_CG_EVENT_OTHER_MOUSE_UP, 2u32),
                (MouseButton::Back, true) => (K_CG_EVENT_OTHER_MOUSE_DOWN, 3u32),
                (MouseButton::Back, false) => (K_CG_EVENT_OTHER_MOUSE_UP, 3u32),
                (MouseButton::Forward, true) => (K_CG_EVENT_OTHER_MOUSE_DOWN, 4u32),
                (MouseButton::Forward, false) => (K_CG_EVENT_OTHER_MOUSE_UP, 4u32),
            };
            unsafe {
                let ev = CGEventCreateMouseEvent(ptr::null_mut(), ev_type, pt, btn_num);
                if !ev.is_null() {
                    CGEventSetIntegerValueField(ev, K_CG_EVENT_SOURCE_USER_DATA, INJECTED_USER_DATA_TAG);
                    CGEventSetFlags(ev, INJECTED_MOD_FLAGS.load(Ordering::Relaxed));
                    CGEventPost(K_CG_HID_EVENT_TAP, ev);
                    CFRelease(ev as *const c_void);
                }
            }
        }
        InputEvent::MouseScroll { dx, dy, smooth } => {
            let units = if smooth {
                K_CG_SCROLL_EVENT_UNIT_PIXEL
            } else {
                K_CG_SCROLL_EVENT_UNIT_LINE
            };
            let w1 = dy.round() as i32;
            let w2 = dx.round() as i32;
            unsafe {
                let ev = CGEventCreateScrollWheelEvent(ptr::null_mut(), units, 2, w1, w2);
                if !ev.is_null() {
                    CGEventSetIntegerValueField(ev, K_CG_EVENT_SOURCE_USER_DATA, INJECTED_USER_DATA_TAG);
                    CGEventPost(K_CG_HID_EVENT_TAP, ev);
                    CFRelease(ev as *const c_void);
                }
            }
        }
        InputEvent::Key { key, pressed } => {
            // Windows -> macOS Han/Eng key (VK_HANGUL = 0x15): trigger macOS input source switch
            // via Ctrl+Space (standard macOS shortcut) on key-down without sending invalid macOS keycode 0x15 ('4')!
            if key == LogicalKey::Raw(RAW_KEY_HANGUL) {
                if pressed {
                    unsafe {
                        let ev_down = CGEventCreateKeyboardEvent(ptr::null_mut(), 0x31 /* Space */, true);
                        let ev_up = CGEventCreateKeyboardEvent(ptr::null_mut(), 0x31 /* Space */, false);
                        if !ev_down.is_null() {
                            CGEventSetIntegerValueField(ev_down, K_CG_EVENT_SOURCE_USER_DATA, INJECTED_USER_DATA_TAG);
                            CGEventSetFlags(ev_down, K_CG_EVENT_FLAG_MASK_CONTROL);
                            CGEventPost(K_CG_HID_EVENT_TAP, ev_down);
                            CFRelease(ev_down as *const c_void);
                        }
                        if !ev_up.is_null() {
                            CGEventSetIntegerValueField(ev_up, K_CG_EVENT_SOURCE_USER_DATA, INJECTED_USER_DATA_TAG);
                            CGEventSetFlags(ev_up, K_CG_EVENT_FLAG_MASK_CONTROL);
                            CGEventPost(K_CG_HID_EVENT_TAP, ev_up);
                            CFRelease(ev_up as *const c_void);
                        }
                    }
                }
                return Ok(());
            }
            update_injected_modifier_mask(key, pressed);
            if let Some(vk) = logical_to_macos_keycode(key) {
                unsafe {
                    let ev = CGEventCreateKeyboardEvent(ptr::null_mut(), vk, pressed);
                    if !ev.is_null() {
                        CGEventSetIntegerValueField(ev, K_CG_EVENT_SOURCE_USER_DATA, INJECTED_USER_DATA_TAG);
                        CGEventSetFlags(ev, INJECTED_MOD_FLAGS.load(Ordering::Relaxed));
                        CGEventPost(K_CG_HID_EVENT_TAP, ev);
                        CFRelease(ev as *const c_void);
                    }
                }
            }
        }
    }
    Ok(())
}

fn post_mouse_move(pt: CGPoint) {
    let (ev_type, btn) = if INJECTED_LEFT_DOWN.load(Ordering::Relaxed) {
        (K_CG_EVENT_LEFT_MOUSE_DRAGGED, 0u32)
    } else if INJECTED_RIGHT_DOWN.load(Ordering::Relaxed) {
        (K_CG_EVENT_RIGHT_MOUSE_DRAGGED, 1u32)
    } else {
        (K_CG_EVENT_MOUSE_MOVED, 0u32)
    };
    unsafe {
        let ev = CGEventCreateMouseEvent(ptr::null_mut(), ev_type, pt, btn);
        if !ev.is_null() {
            CGEventSetIntegerValueField(ev, K_CG_EVENT_SOURCE_USER_DATA, INJECTED_USER_DATA_TAG);
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev as *const c_void);
        }
    }
}

fn update_injected_modifier_mask(key: LogicalKey, pressed: bool) {
    let mask = match key {
        LogicalKey::ShiftLeft | LogicalKey::ShiftRight => K_CG_EVENT_FLAG_MASK_SHIFT,
        LogicalKey::ControlLeft | LogicalKey::ControlRight => K_CG_EVENT_FLAG_MASK_CONTROL,
        LogicalKey::AltLeft | LogicalKey::AltRight => K_CG_EVENT_FLAG_MASK_ALTERNATE,
        LogicalKey::MetaLeft | LogicalKey::MetaRight => K_CG_EVENT_FLAG_MASK_COMMAND,
        LogicalKey::CapsLock => K_CG_EVENT_FLAG_MASK_ALPHA_SHIFT,
        _ => return,
    };
    if pressed {
        INJECTED_MOD_FLAGS.fetch_or(mask, Ordering::Relaxed);
    } else {
        INJECTED_MOD_FLAGS.fetch_and(!mask, Ordering::Relaxed);
    }
}

struct TapContext {
    grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    tx: SyncSender<CapturedLocalInput>,
    tap_port: CFMachPortRef,
    last_flags: AtomicU64,
}

fn has_shortcut_mods(flags: u64) -> bool {
    let opt = (flags & K_CG_EVENT_FLAG_MASK_ALTERNATE) != 0;
    let cmd_or_ctrl =
        (flags & K_CG_EVENT_FLAG_MASK_COMMAND != 0) || (flags & K_CG_EVENT_FLAG_MASK_CONTROL != 0);
    opt && cmd_or_ctrl
}

extern "C" fn event_tap_callback(
    _proxy: *mut c_void,
    event_type: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef {
    if user_info.is_null() {
        return event;
    }
    let ctx = unsafe { &*(user_info as *const TapContext) };

    if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT
        || event_type == K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT
    {
        if !ctx.tap_port.is_null() {
            unsafe { CGEventTapEnable(ctx.tap_port, true) };
        }
        return event;
    }

    // Ignore events injected by Cross Remote itself
    let user_data = unsafe { CGEventGetIntegerValueField(event, K_CG_EVENT_SOURCE_USER_DATA) };
    if user_data == INJECTED_USER_DATA_TAG {
        return event;
    }

    // Global hotkeys work whether cursor is local or grabbed
    if event_type == K_CG_EVENT_KEY_DOWN {
        let code = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) } as u16;
        let flags = unsafe { CGEventGetFlags(event) };
        let key = macos_keycode_to_logical(code);

        if has_shortcut_mods(flags) {
            if key == LogicalKey::Escape {
                ctx.grabbed.store(false, Ordering::SeqCst);
                exit_cursor_grab();
                let _ = ctx.tx.try_send(CapturedLocalInput::EmergencyRelease);
                return ptr::null_mut();
            }
            if ctx.shortcuts_enabled.load(Ordering::Relaxed) {
                if key == LogicalKey::S {
                    let _ = ctx.tx.try_send(CapturedLocalInput::ToggleSwitchCursor);
                    return ptr::null_mut();
                }
                if key == LogicalKey::L {
                    let _ = ctx.tx.try_send(CapturedLocalInput::ToggleScreenLock);
                    return ptr::null_mut();
                }
            }
        }

        // Failsafe Triple-Esc emergency ungrab (works even if modifier keys are stuck)
        if key == LogicalKey::Escape && ctx.grabbed.load(Ordering::Relaxed) {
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
                ctx.grabbed.store(false, Ordering::SeqCst);
                exit_cursor_grab();
                let _ = ctx.tx.try_send(CapturedLocalInput::EmergencyRelease);
                return ptr::null_mut();
            }
        }
    }

    let is_grabbed = ctx.grabbed.load(Ordering::Relaxed);

    if !is_grabbed {
        if event_type == K_CG_EVENT_FLAGS_CHANGED {
            let flags = unsafe { CGEventGetFlags(event) };
            ctx.last_flags.store(flags, Ordering::Relaxed);
        } else if matches!(
            event_type,
            K_CG_EVENT_MOUSE_MOVED | K_CG_EVENT_LEFT_MOUSE_DRAGGED | K_CG_EVENT_RIGHT_MOUSE_DRAGGED
        ) {
            let pt = unsafe { CGEventGetLocation(event) };
            let _ = ctx
                .tx
                .try_send(CapturedLocalInput::LocalCursorPos { x: pt.x, y: pt.y });
        }
        return event;
    }

    // Grabbed mode: intercept and forward input to peer, suppress locally while keeping cursor anchored at center
    match event_type {
        K_CG_EVENT_MOUSE_MOVED
        | K_CG_EVENT_LEFT_MOUSE_DRAGGED
        | K_CG_EVENT_RIGHT_MOUSE_DRAGGED
        | K_CG_EVENT_OTHER_MOUSE_DRAGGED => {
            let ax = GRAB_ANCHOR_X.load(Ordering::Relaxed) as f64;
            let ay = GRAB_ANCHOR_Y.load(Ordering::Relaxed) as f64;
            let dx = unsafe { CGEventGetIntegerValueField(event, K_CG_MOUSE_EVENT_DELTA_X) } as f64;
            let dy = unsafe { CGEventGetIntegerValueField(event, K_CG_MOUSE_EVENT_DELTA_Y) } as f64;
            let pt = unsafe { CGEventGetLocation(event) };

            let now = cross_remote_core::discovery::now_ms();
            let since_grab = now.saturating_sub(GRAB_STARTED_MS.load(Ordering::Relaxed));
            let is_warp_spike = since_grab < 90 && (dx.abs() > 160.0 || dy.abs() > 160.0);

            if !is_warp_spike && (dx != 0.0 || dy != 0.0) {
                let _ = ctx.tx.try_send(CapturedLocalInput::MouseMoveRel {
                    dx: dx.clamp(-300.0, 300.0),
                    dy: dy.clamp(-300.0, 300.0),
                });
            }
            // Self-heal if macOS Space switching / Mission Control silently re-associated
            // the cursor while grabbed: immediately re-freeze and snap back to anchor.
            if (pt.x - ax).abs() > 1.5 || (pt.y - ay).abs() > 1.5 {
                unsafe {
                    CGAssociateMouseAndMouseCursorPosition(0);
                    CGWarpMouseCursorPosition(CGPoint { x: ax, y: ay });
                }
            }
        }
        K_CG_EVENT_LEFT_MOUSE_DOWN => {
            let _ = ctx.tx.try_send(CapturedLocalInput::MouseButton {
                button: MouseButton::Left,
                pressed: true,
            });
        }
        K_CG_EVENT_LEFT_MOUSE_UP => {
            let _ = ctx.tx.try_send(CapturedLocalInput::MouseButton {
                button: MouseButton::Left,
                pressed: false,
            });
        }
        K_CG_EVENT_RIGHT_MOUSE_DOWN => {
            let _ = ctx.tx.try_send(CapturedLocalInput::MouseButton {
                button: MouseButton::Right,
                pressed: true,
            });
        }
        K_CG_EVENT_RIGHT_MOUSE_UP => {
            let _ = ctx.tx.try_send(CapturedLocalInput::MouseButton {
                button: MouseButton::Right,
                pressed: false,
            });
        }
        K_CG_EVENT_OTHER_MOUSE_DOWN | K_CG_EVENT_OTHER_MOUSE_UP => {
            let pressed = event_type == K_CG_EVENT_OTHER_MOUSE_DOWN;
            let btn_num = unsafe { CGEventGetIntegerValueField(event, K_CG_MOUSE_EVENT_BUTTON_NUMBER) };
            let button = match btn_num {
                2 => MouseButton::Middle,
                3 => MouseButton::Back,
                4 => MouseButton::Forward,
                _ => MouseButton::Middle,
            };
            let _ = ctx
                .tx
                .try_send(CapturedLocalInput::MouseButton { button, pressed });
        }
        K_CG_EVENT_SCROLL_WHEEL => {
            let dy = unsafe { CGEventGetIntegerValueField(event, K_CG_SCROLL_WHEEL_EVENT_DELTA_AXIS_1) } as f64;
            let dx = unsafe { CGEventGetIntegerValueField(event, K_CG_SCROLL_WHEEL_EVENT_DELTA_AXIS_2) } as f64;
            let continuous =
                unsafe { CGEventGetIntegerValueField(event, K_CG_SCROLL_WHEEL_EVENT_IS_CONTINUOUS) } != 0;
            let _ = ctx.tx.try_send(CapturedLocalInput::MouseScroll {
                dx,
                dy,
                smooth: continuous,
            });
        }
        K_CG_EVENT_KEY_DOWN | K_CG_EVENT_KEY_UP => {
            let pressed = event_type == K_CG_EVENT_KEY_DOWN;
            let code = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) } as u16;
            let flags = unsafe { CGEventGetFlags(event) };
            let key = macos_keycode_to_logical(code);

            // Emergency release: Ctrl+Option+Esc or Cmd+Option+Esc
            if pressed
                && key == LogicalKey::Escape
                && (flags & K_CG_EVENT_FLAG_MASK_ALTERNATE != 0)
                && ((flags & K_CG_EVENT_FLAG_MASK_CONTROL != 0)
                    || (flags & K_CG_EVENT_FLAG_MASK_COMMAND != 0))
            {
                ctx.grabbed.store(false, Ordering::SeqCst);
                exit_cursor_grab();
                let _ = ctx.tx.try_send(CapturedLocalInput::EmergencyRelease);
                return ptr::null_mut();
            }

            let _ = ctx.tx.try_send(CapturedLocalInput::Key { key, pressed });
        }
        K_CG_EVENT_FLAGS_CHANGED => {
            let flags = unsafe { CGEventGetFlags(event) };
            let prev = ctx.last_flags.swap(flags, Ordering::Relaxed);
            let code = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) } as u16;
            let key = macos_keycode_to_logical(code);

            // macOS Korean/ABC Caps Lock short-press often does NOT toggle ALPHA_SHIFT at all!
            // Read true physical key state via CGEventSourceKeyState so short-taps and synthetic
            // remaps (hidutil / Karabiner -> CapsLock) are ALWAYS captured cleanly.
            if key == LogicalKey::CapsLock {
                let phys_down =
                    unsafe { CGEventSourceKeyState(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE, 0x39) };
                if phys_down {
                    if !CAPS_PHYS_DOWN.swap(true, Ordering::Relaxed) {
                        let _ = ctx.tx.try_send(CapturedLocalInput::Key {
                            key: LogicalKey::CapsLock,
                            pressed: true,
                        });
                    }
                } else if CAPS_PHYS_DOWN.swap(false, Ordering::Relaxed) {
                    let _ = ctx.tx.try_send(CapturedLocalInput::Key {
                        key: LogicalKey::CapsLock,
                        pressed: false,
                    });
                } else {
                    let now = cross_remote_core::discovery::now_ms();
                    let last = CAPS_SYNTH_LAST_MS.load(Ordering::Relaxed);
                    if now.saturating_sub(last) > 180 {
                        CAPS_SYNTH_LAST_MS.store(now, Ordering::Relaxed);
                        let _ = ctx.tx.try_send(CapturedLocalInput::Key {
                            key: LogicalKey::CapsLock,
                            pressed: true,
                        });
                        let _ = ctx.tx.try_send(CapturedLocalInput::Key {
                            key: LogicalKey::CapsLock,
                            pressed: false,
                        });
                    }
                }
                return ptr::null_mut();
            }

            let bit = match key {
                LogicalKey::ShiftLeft | LogicalKey::ShiftRight => K_CG_EVENT_FLAG_MASK_SHIFT,
                LogicalKey::ControlLeft | LogicalKey::ControlRight => K_CG_EVENT_FLAG_MASK_CONTROL,
                LogicalKey::AltLeft | LogicalKey::AltRight => K_CG_EVENT_FLAG_MASK_ALTERNATE,
                LogicalKey::MetaLeft | LogicalKey::MetaRight => K_CG_EVENT_FLAG_MASK_COMMAND,
                _ => 0,
            };
            if bit != 0 && ((flags ^ prev) & bit) != 0 {
                let pressed = (flags & bit) != 0;
                let _ = ctx.tx.try_send(CapturedLocalInput::Key { key, pressed });
            }
        }
        _ => {}
    }

    let _ = K_CG_MOUSE_EVENT_NUMBER;
    ptr::null_mut()
}

pub fn start_input_hook(
    grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    tx: SyncSender<CapturedLocalInput>,
) -> Result<()> {
    std::thread::Builder::new()
        .name("cross-remote-macos-event-tap".into())
        .spawn(move || {
            let mask: u64 = (1u64 << K_CG_EVENT_LEFT_MOUSE_DOWN)
                | (1u64 << K_CG_EVENT_LEFT_MOUSE_UP)
                | (1u64 << K_CG_EVENT_RIGHT_MOUSE_DOWN)
                | (1u64 << K_CG_EVENT_RIGHT_MOUSE_UP)
                | (1u64 << K_CG_EVENT_MOUSE_MOVED)
                | (1u64 << K_CG_EVENT_LEFT_MOUSE_DRAGGED)
                | (1u64 << K_CG_EVENT_RIGHT_MOUSE_DRAGGED)
                | (1u64 << K_CG_EVENT_KEY_DOWN)
                | (1u64 << K_CG_EVENT_KEY_UP)
                | (1u64 << K_CG_EVENT_FLAGS_CHANGED)
                | (1u64 << K_CG_EVENT_SCROLL_WHEEL)
                | (1u64 << K_CG_EVENT_OTHER_MOUSE_DOWN)
                | (1u64 << K_CG_EVENT_OTHER_MOUSE_UP)
                | (1u64 << K_CG_EVENT_OTHER_MOUSE_DRAGGED);

            // Wait gently until Accessibility permission is granted so the user never
            // has to restart the app after toggling the permission in System Settings.
            let mut logged_wait = false;
            loop {
                if unsafe { AXIsProcessTrusted() } {
                    break;
                }
                if !logged_wait {
                    warn!("Waiting for macOS Accessibility permission (will activate automatically once granted)...");
                    logged_wait = true;
                }
                std::thread::sleep(std::time::Duration::from_millis(2500));
            }

            let ctx = Box::into_raw(Box::new(TapContext {
                grabbed,
                shortcuts_enabled,
                tx,
                tap_port: ptr::null_mut(),
                last_flags: AtomicU64::new(0),
            }));

            let tap = unsafe {
                CGEventTapCreate(
                    K_CG_SESSION_EVENT_TAP,
                    K_CG_HEAD_INSERT_EVENT_TAP,
                    K_CG_EVENT_TAP_OPTION_DEFAULT,
                    mask,
                    event_tap_callback,
                    ctx as *mut c_void,
                )
            };

            if tap.is_null() {
                warn!("CGEventTapCreate returned null even after trust check.");
                unsafe { drop(Box::from_raw(ctx)) };
                return;
            }

            unsafe {
                (*ctx).tap_port = tap;
                let source = CFMachPortCreateRunLoopSource(ptr::null(), tap, 0);
                if source.is_null() {
                    error!("Failed to create CFRunLoopSource for CGEventTap");
                    return;
                }
                let rl = CFRunLoopGetCurrent();
                CFRunLoopAddSource(rl, source, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                debug!("macOS CGEventTap active and listening");
                CFRunLoopRun();
            }
        })?;
    Ok(())
}

pub fn set_launch_at_login(enabled: bool) -> Result<()> {
    let home = std::env::var("HOME").context("HOME env not set")?;
    let agents_dir = std::path::PathBuf::from(home).join("Library/LaunchAgents");
    let plist_path = agents_dir.join("io.crossremote.desktop.plist");

    if !enabled {
        if plist_path.exists() {
            let _ = std::fs::remove_file(&plist_path);
        }
        return Ok(());
    }

    std::fs::create_dir_all(&agents_dir)?;
    let exe = std::env::current_exe().context("cannot determine executable path")?;
    let exe_str = exe.to_string_lossy();
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.crossremote.desktop</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>--minimized</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
        exe_str
    );
    std::fs::write(&plist_path, plist)?;
    Ok(())
}
