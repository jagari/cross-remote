use serde::{Deserialize, Serialize};

use crate::protocol::{LogicalKey, OsType};

/// Wire-compatible raw keycode for Korean/English IME toggle (`VK_HANGUL = 0x15` on Windows).
/// Using `LogicalKey::Raw(RAW_KEY_HANGUL)` works seamlessly with existing v0.7/v0.8 peers
/// without breaking bincode `LogicalKey` enum discriminants.
pub const RAW_KEY_HANGUL: u32 = 0x15;

/// High-bit tag for macOS-only extended/IME virtual keycodes (`F13`..`F20`, `JIS Kana/Eisu`)
/// so they NEVER collide with Windows ASCII VK codes (e.g. macOS `kVK_F18 = 0x4F` vs Win `'O' = 0x4F`!).
pub const MACOS_EXT_KEY_TAG: u32 = 0x0001_0000;

/// Controls how macOS Han/Eng (한영 전환) keys are translated when controlling a Windows PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImeToggleMode {
    /// Automatically translates Caps Lock short-tap, Right Command standalone tap,
    /// and Karabiner/hidutil IME keys (F13–F20, JIS Kana/Eisu) into Windows `VK_HANGUL`.
    Auto,
    /// Only Caps Lock short-tap (+ Karabiner F13–F20/Kana) triggers Windows `VK_HANGUL`.
    CapsLock,
    /// Only Right Command standalone tap (+ Karabiner F13–F20/Kana) triggers Windows `VK_HANGUL`.
    RightCmd,
    /// Only Left Command standalone tap (+ Karabiner F13–F20/Kana) triggers Windows `VK_HANGUL`.
    LeftCmd,
    /// Either Left or Right Command standalone tap (+ Caps Lock & Karabiner keys) triggers Windows `VK_HANGUL`.
    BothCmd,
    /// Disable automatic macOS → Windows Han/Eng key translation.
    Off,
}

impl Default for ImeToggleMode {
    fn default() -> Self {
        ImeToggleMode::Auto
    }
}

impl ImeToggleMode {
    pub fn uses_caps_lock(self) -> bool {
        matches!(self, ImeToggleMode::Auto | ImeToggleMode::CapsLock | ImeToggleMode::BothCmd)
    }

    pub fn uses_right_cmd_tap(self) -> bool {
        matches!(self, ImeToggleMode::Auto | ImeToggleMode::RightCmd | ImeToggleMode::BothCmd)
    }

    pub fn uses_left_cmd_tap(self) -> bool {
        matches!(self, ImeToggleMode::LeftCmd | ImeToggleMode::BothCmd)
    }

    pub fn uses_karabiner_ime_keys(self) -> bool {
        self != ImeToggleMode::Off
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartKeyMapConfig {
    /// Automatically swap macOS Command (Meta) and Windows Control when controlling a different OS.
    pub swap_cmd_ctrl_across_os: bool,
    /// How macOS Han/Eng (한영 전환) keys map to Windows `VK_HANGUL`.
    #[serde(default)]
    pub ime_toggle_mode: ImeToggleMode,
}

impl Default for SmartKeyMapConfig {
    fn default() -> Self {
        Self {
            swap_cmd_ctrl_across_os: true,
            ime_toggle_mode: ImeToggleMode::Auto,
        }
    }
}

/// Returns true for macOS Karabiner / hidutil / JIS IME trigger keys (`F13`..`F20`,
/// `kVK_JIS_Eisu = 0x66`, `kVK_JIS_Kana = 0x68`).
pub fn is_macos_ime_trigger_key(key: LogicalKey) -> bool {
    match key {
        LogicalKey::Raw(code) if (code & MACOS_EXT_KEY_TAG) != 0 => {
            let mac_vk = (code & 0xFFFF) as u16;
            matches!(
                mac_vk,
                0x69 // F13
                    | 0x6B // F14
                    | 0x71 // F15
                    | 0x6A // F16
                    | 0x40 // F17
                    | 0x4F // F18 (most common Karabiner Right-Cmd -> Han/Eng)
                    | 0x50 // F19
                    | 0x5A // F20
                    | 0x66 // JIS Eisu / Lang2
                    | 0x68 // JIS Kana / Lang1
            )
        }
        _ => false,
    }
}

/// Translates a logical key between source OS and destination OS for natural shortcuts
/// (e.g., Cmd+C on Mac triggers Ctrl+C on Windows, and macOS Karabiner F18/Kana triggers `VK_HANGUL`).
pub fn translate_key_for_peer(
    key: LogicalKey,
    source_os: OsType,
    target_os: OsType,
    cfg: &SmartKeyMapConfig,
) -> LogicalKey {
    // Translate macOS Karabiner / JIS IME keys -> Windows VK_HANGUL (0x15)
    if source_os == OsType::MacOS
        && target_os == OsType::Windows
        && cfg.ime_toggle_mode.uses_karabiner_ime_keys()
        && is_macos_ime_trigger_key(key)
    {
        return LogicalKey::Raw(RAW_KEY_HANGUL);
    }

    if !cfg.swap_cmd_ctrl_across_os || source_os == target_os {
        return key;
    }

    let is_mac_win_pair = matches!(
        (source_os, target_os),
        (OsType::MacOS, OsType::Windows) | (OsType::Windows, OsType::MacOS)
    );
    if !is_mac_win_pair {
        return key;
    }

    match key {
        LogicalKey::MetaLeft => LogicalKey::ControlLeft,
        LogicalKey::MetaRight => LogicalKey::ControlRight,
        LogicalKey::ControlLeft => LogicalKey::MetaLeft,
        LogicalKey::ControlRight => LogicalKey::MetaRight,
        other => other,
    }
}

/// Convert macOS Carbon/CoreGraphics virtual keycode (kVK_*) to LogicalKey.
pub fn macos_keycode_to_logical(code: u16) -> LogicalKey {
    use LogicalKey::*;
    match code {
        0x00 => A, 0x01 => S, 0x02 => D, 0x03 => F, 0x04 => H, 0x05 => G,
        0x06 => Z, 0x07 => X, 0x08 => C, 0x09 => V, 0x0B => B, 0x0C => Q,
        0x0D => W, 0x0E => E, 0x0F => R, 0x10 => Y, 0x11 => T,
        0x12 => Digit1, 0x13 => Digit2, 0x14 => Digit3, 0x15 => Digit4,
        0x16 => Digit6, 0x17 => Digit5, 0x18 => Equal, 0x19 => Digit9,
        0x1A => Digit7, 0x1B => Minus, 0x1C => Digit8, 0x1D => Digit0,
        0x1E => BracketRight, 0x1F => O, 0x20 => U, 0x21 => BracketLeft,
        0x22 => I, 0x23 => P, 0x24 => Enter, 0x25 => L, 0x26 => J,
        0x27 => Quote, 0x28 => K, 0x29 => Semicolon, 0x2A => Backslash,
        0x2B => Comma, 0x2C => Slash, 0x2D => N, 0x2E => M, 0x2F => Period,
        0x30 => Tab, 0x31 => Space, 0x32 => Backquote, 0x33 => Backspace,
        0x35 => Escape, 0x36 => MetaRight, 0x37 => MetaLeft, 0x38 => ShiftLeft,
        0x39 => CapsLock, 0x3A => AltLeft, 0x3B => ControlLeft,
        0x3C => ShiftRight, 0x3D => AltRight, 0x3E => ControlRight,
        0x72 => Insert, 0x73 => Home, 0x74 => PageUp, 0x75 => Delete,
        0x77 => End, 0x79 => PageDown,
        0x7A => F1, 0x78 => F2, 0x63 => F3, 0x76 => F4, 0x60 => F5, 0x61 => F6,
        0x62 => F7, 0x64 => F8, 0x65 => F9, 0x6D => F10, 0x67 => F11, 0x6F => F12,
        0x7B => ArrowLeft, 0x7C => ArrowRight, 0x7D => ArrowDown, 0x7E => ArrowUp,
        // Tag macOS extended/IME keys (F13..F20, JIS Eisu/Kana) with MACOS_EXT_KEY_TAG
        // so they never accidentally turn into 'O'/'P' on Windows!
        0x69 | 0x6B | 0x71 | 0x6A | 0x40 | 0x4F | 0x50 | 0x5A | 0x66 | 0x68 => {
            Raw(MACOS_EXT_KEY_TAG | (code as u32))
        }
        other => Raw(other as u32),
    }
}

/// Convert LogicalKey to macOS Carbon/CoreGraphics virtual keycode.
pub fn logical_to_macos_keycode(key: LogicalKey) -> Option<u16> {
    use LogicalKey::*;
    Some(match key {
        A => 0x00, S => 0x01, D => 0x02, F => 0x03, H => 0x04, G => 0x05,
        Z => 0x06, X => 0x07, C => 0x08, V => 0x09, B => 0x0B, Q => 0x0C,
        W => 0x0D, E => 0x0E, R => 0x0F, Y => 0x10, T => 0x11,
        Digit1 => 0x12, Digit2 => 0x13, Digit3 => 0x14, Digit4 => 0x15,
        Digit6 => 0x16, Digit5 => 0x17, Equal => 0x18, Digit9 => 0x19,
        Digit7 => 0x1A, Minus => 0x1B, Digit8 => 0x1C, Digit0 => 0x1D,
        BracketRight => 0x1E, O => 0x1F, U => 0x20, BracketLeft => 0x21,
        I => 0x22, P => 0x23, Enter => 0x24, L => 0x25, J => 0x26,
        Quote => 0x27, K => 0x28, Semicolon => 0x29, Backslash => 0x2A,
        Comma => 0x2B, Slash => 0x2C, N => 0x2D, M => 0x2E, Period => 0x2F,
        Tab => 0x30, Space => 0x31, Backquote => 0x32, Backspace => 0x33,
        Escape => 0x35, MetaRight => 0x36, MetaLeft => 0x37, ShiftLeft => 0x38,
        CapsLock => 0x39, AltLeft => 0x3A, ControlLeft => 0x3B,
        ShiftRight => 0x3C, AltRight => 0x3D, ControlRight => 0x3E,
        Insert => 0x72, Home => 0x73, PageUp => 0x74, Delete => 0x75,
        End => 0x77, PageDown => 0x79,
        F1 => 0x7A, F2 => 0x78, F3 => 0x63, F4 => 0x76, F5 => 0x60, F6 => 0x61,
        F7 => 0x62, F8 => 0x64, F9 => 0x65, F10 => 0x6D, F11 => 0x67, F12 => 0x6F,
        ArrowLeft => 0x7B, ArrowRight => 0x7C, ArrowDown => 0x7D, ArrowUp => 0x7E,
        Raw(code) if (code & MACOS_EXT_KEY_TAG) != 0 => (code & 0xFFFF) as u16,
        Raw(code) if code <= u16::MAX as u32 => code as u16,
        _ => return None,
    })
}

/// Convert Windows Virtual-Key code (VK_*) to LogicalKey.
pub fn windows_vk_to_logical(vk: u16) -> LogicalKey {
    use LogicalKey::*;
    match vk {
        0x41 => A, 0x42 => B, 0x43 => C, 0x44 => D, 0x45 => E, 0x46 => F,
        0x47 => G, 0x48 => H, 0x49 => I, 0x4A => J, 0x4B => K, 0x4C => L,
        0x4D => M, 0x4E => N, 0x4F => O, 0x50 => P, 0x51 => Q, 0x52 => R,
        0x53 => S, 0x54 => T, 0x55 => U, 0x56 => V, 0x57 => W, 0x58 => X,
        0x59 => Y, 0x5A => Z,
        0x30 => Digit0, 0x31 => Digit1, 0x32 => Digit2, 0x33 => Digit3,
        0x34 => Digit4, 0x35 => Digit5, 0x36 => Digit6, 0x37 => Digit7,
        0x38 => Digit8, 0x39 => Digit9,
        0xBD => Minus, 0xBB => Equal, 0xDB => BracketLeft, 0xDD => BracketRight,
        0xDC => Backslash, 0xBA => Semicolon, 0xDE => Quote, 0xC0 => Backquote,
        0xBC => Comma, 0xBE => Period, 0xBF => Slash,
        0x20 => Space, 0x0D => Enter, 0x09 => Tab, 0x08 => Backspace,
        0x2E => Delete, 0x1B => Escape, 0x2D => Insert, 0x24 => Home,
        0x23 => End, 0x21 => PageUp, 0x22 => PageDown,
        0x25 => ArrowLeft, 0x26 => ArrowUp, 0x27 => ArrowRight, 0x28 => ArrowDown,
        0x70 => F1, 0x71 => F2, 0x72 => F3, 0x73 => F4, 0x74 => F5, 0x75 => F6,
        0x76 => F7, 0x77 => F8, 0x78 => F9, 0x79 => F10, 0x7A => F11, 0x7B => F12,
        0xA0 | 0x10 => ShiftLeft, 0xA1 => ShiftRight,
        0xA2 | 0x11 => ControlLeft, 0xA3 => ControlRight,
        0xA4 | 0x12 => AltLeft, 0xA5 => AltRight,
        0x5B => MetaLeft, 0x5C => MetaRight,
        0x14 => CapsLock,
        0x15 => Raw(RAW_KEY_HANGUL), // VK_HANGUL / VK_KANA
        0xAF => VolumeUp, 0xAE => VolumeDown, 0xAD => VolumeMute,
        0xB3 => MediaPlayPause, 0xB0 => MediaNext, 0xB1 => MediaPrev,
        0x2C => PrintScreen,
        other => Raw(other as u32),
    }
}

/// Convert LogicalKey to Windows Virtual-Key code (VK_*).
pub fn logical_to_windows_vk(key: LogicalKey) -> Option<u16> {
    use LogicalKey::*;
    Some(match key {
        A => 0x41, B => 0x42, C => 0x43, D => 0x44, E => 0x45, F => 0x46,
        G => 0x47, H => 0x48, I => 0x49, J => 0x4A, K => 0x4B, L => 0x4C,
        M => 0x4D, N => 0x4E, O => 0x4F, P => 0x50, Q => 0x51, R => 0x52,
        S => 0x53, T => 0x54, U => 0x55, V => 0x56, W => 0x57, X => 0x58,
        Y => 0x59, Z => 0x5A,
        Digit0 => 0x30, Digit1 => 0x31, Digit2 => 0x32, Digit3 => 0x33,
        Digit4 => 0x34, Digit5 => 0x35, Digit6 => 0x36, Digit7 => 0x37,
        Digit8 => 0x38, Digit9 => 0x39,
        Minus => 0xBD, Equal => 0xBB, BracketLeft => 0xDB, BracketRight => 0xDD,
        Backslash => 0xDC, Semicolon => 0xBA, Quote => 0xDE, Backquote => 0xC0,
        Comma => 0xBC, Period => 0xBE, Slash => 0xBF,
        Space => 0x20, Enter => 0x0D, Tab => 0x09, Backspace => 0x08,
        Delete => 0x2E, Escape => 0x1B, Insert => 0x2D, Home => 0x24,
        End => 0x23, PageUp => 0x21, PageDown => 0x22,
        ArrowLeft => 0x25, ArrowUp => 0x26, ArrowRight => 0x27, ArrowDown => 0x28,
        F1 => 0x70, F2 => 0x71, F3 => 0x72, F4 => 0x73, F5 => 0x74, F6 => 0x75,
        F7 => 0x76, F8 => 0x77, F9 => 0x78, F10 => 0x79, F11 => 0x7A, F12 => 0x7B,
        ShiftLeft => 0xA0, ShiftRight => 0xA1,
        ControlLeft => 0xA2, ControlRight => 0xA3,
        AltLeft => 0xA4, AltRight => 0xA5,
        MetaLeft => 0x5B, MetaRight => 0x5C,
        CapsLock => 0x14,
        VolumeUp => 0xAF, VolumeDown => 0xAE, VolumeMute => 0xAD,
        MediaPlayPause => 0xB3, MediaNext => 0xB0, MediaPrev => 0xB1,
        PrintScreen => 0x2C,
        // Never leak macOS-tagged extended keys (e.g. F18 = 0x4F) as Windows ASCII keys
        Raw(code) if (code & MACOS_EXT_KEY_TAG) != 0 => match (code & 0xFFFF) as u16 {
            0x69 => 0x7C, // VK_F13
            0x6B => 0x7D, // VK_F14
            0x71 => 0x7E, // VK_F15
            0x6A => 0x7F, // VK_F16
            0x40 => 0x80, // VK_F17
            0x4F => 0x81, // VK_F18
            0x50 => 0x82, // VK_F19
            0x5A => 0x83, // VK_F20
            0x66 | 0x68 => RAW_KEY_HANGUL as u16,
            _ => return None,
        },
        Raw(code) if code <= u16::MAX as u32 => code as u16,
        _ => return None,
    })
}

/// Convert DOM KeyboardEvent.code (from Remote Desktop HTML viewer) to LogicalKey.
pub fn dom_code_to_logical(code: &str) -> Option<LogicalKey> {
    use LogicalKey::*;
    Some(match code {
        "KeyA" => A, "KeyB" => B, "KeyC" => C, "KeyD" => D, "KeyE" => E,
        "KeyF" => F, "KeyG" => G, "KeyH" => H, "KeyI" => I, "KeyJ" => J,
        "KeyK" => K, "KeyL" => L, "KeyM" => M, "KeyN" => N, "KeyO" => O,
        "KeyP" => P, "KeyQ" => Q, "KeyR" => R, "KeyS" => S, "KeyT" => T,
        "KeyU" => U, "KeyV" => V, "KeyW" => W, "KeyX" => X, "KeyY" => Y, "KeyZ" => Z,
        "Digit0" => Digit0, "Digit1" => Digit1, "Digit2" => Digit2, "Digit3" => Digit3,
        "Digit4" => Digit4, "Digit5" => Digit5, "Digit6" => Digit6, "Digit7" => Digit7,
        "Digit8" => Digit8, "Digit9" => Digit9,
        "Minus" => Minus, "Equal" => Equal, "BracketLeft" => BracketLeft,
        "BracketRight" => BracketRight, "Backslash" => Backslash,
        "Semicolon" => Semicolon, "Quote" => Quote, "Backquote" => Backquote,
        "Comma" => Comma, "Period" => Period, "Slash" => Slash,
        "Space" => Space, "Enter" | "NumpadEnter" => Enter, "Tab" => Tab,
        "Backspace" => Backspace, "Delete" => Delete, "Escape" => Escape,
        "Insert" => Insert, "Home" => Home, "End" => End,
        "PageUp" => PageUp, "PageDown" => PageDown,
        "ArrowUp" => ArrowUp, "ArrowDown" => ArrowDown,
        "ArrowLeft" => ArrowLeft, "ArrowRight" => ArrowRight,
        "F1" => F1, "F2" => F2, "F3" => F3, "F4" => F4, "F5" => F5, "F6" => F6,
        "F7" => F7, "F8" => F8, "F9" => F9, "F10" => F10, "F11" => F11, "F12" => F12,
        "F13" => Raw(MACOS_EXT_KEY_TAG | 0x69),
        "F14" => Raw(MACOS_EXT_KEY_TAG | 0x6B),
        "F15" => Raw(MACOS_EXT_KEY_TAG | 0x71),
        "F16" => Raw(MACOS_EXT_KEY_TAG | 0x6A),
        "F17" => Raw(MACOS_EXT_KEY_TAG | 0x40),
        "F18" => Raw(MACOS_EXT_KEY_TAG | 0x4F),
        "F19" => Raw(MACOS_EXT_KEY_TAG | 0x50),
        "F20" => Raw(MACOS_EXT_KEY_TAG | 0x5A),
        "Lang1" | "Lang2" | "KanaMode" | "Convert" | "NonConvert" => Raw(RAW_KEY_HANGUL),
        "ShiftLeft" => ShiftLeft, "ShiftRight" => ShiftRight,
        "ControlLeft" => ControlLeft, "ControlRight" => ControlRight,
        "AltLeft" => AltLeft, "AltRight" => AltRight,
        "MetaLeft" | "OSLeft" => MetaLeft, "MetaRight" | "OSRight" => MetaRight,
        "CapsLock" => CapsLock,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_modifier_swaps_between_mac_and_windows() {
        let cfg = SmartKeyMapConfig::default();
        assert_eq!(
            translate_key_for_peer(LogicalKey::MetaLeft, OsType::MacOS, OsType::Windows, &cfg),
            LogicalKey::ControlLeft
        );
        assert_eq!(
            translate_key_for_peer(LogicalKey::ControlLeft, OsType::Windows, OsType::MacOS, &cfg),
            LogicalKey::MetaLeft
        );
        // Same OS keeps original key
        assert_eq!(
            translate_key_for_peer(LogicalKey::MetaLeft, OsType::MacOS, OsType::MacOS, &cfg),
            LogicalKey::MetaLeft
        );
    }

    #[test]
    fn macos_karabiner_f18_and_kana_translate_to_windows_hangul_not_letter_o() {
        let cfg = SmartKeyMapConfig::default();
        // macOS F18 (0x4F) is the most common Karabiner Right-Cmd -> Han/Eng mapping
        let f18 = macos_keycode_to_logical(0x4F);
        assert!(is_macos_ime_trigger_key(f18));
        let translated = translate_key_for_peer(f18, OsType::MacOS, OsType::Windows, &cfg);
        assert_eq!(translated, LogicalKey::Raw(RAW_KEY_HANGUL));
        assert_eq!(logical_to_windows_vk(translated), Some(0x15));

        // Even with IME toggle disabled, F18 must map to VK_F18 (0x81), NEVER letter 'O' (0x4F)!
        let off_cfg = SmartKeyMapConfig {
            swap_cmd_ctrl_across_os: true,
            ime_toggle_mode: ImeToggleMode::Off,
        };
        let passthrough = translate_key_for_peer(f18, OsType::MacOS, OsType::Windows, &off_cfg);
        assert_eq!(logical_to_windows_vk(passthrough), Some(0x81));
    }

    #[test]
    fn keycode_roundtrips() {
        for key in [LogicalKey::A, LogicalKey::Enter, LogicalKey::MetaLeft, LogicalKey::ArrowUp, LogicalKey::F12] {
            let mac = logical_to_macos_keycode(key).unwrap();
            assert_eq!(macos_keycode_to_logical(mac), key);
            let win = logical_to_windows_vk(key).unwrap();
            assert_eq!(windows_vk_to_logical(win), key);
        }
    }
}
