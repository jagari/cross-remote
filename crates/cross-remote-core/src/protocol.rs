use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 4;
pub const MIN_COMPATIBLE_PROTOCOL_VERSION: u16 = 2;
pub const DEFAULT_CONTROL_PORT: u16 = 24800;
pub const DEFAULT_DISCOVERY_PORT: u16 = 24801;
pub const DEFAULT_RELAY_PORT: u16 = 24802;
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024; // 16 MiB safety cap

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportProtocol {
    Quic,
    Tcp,
}

impl TransportProtocol {
    pub fn label(self) -> &'static str {
        match self {
            TransportProtocol::Quic => "QUIC",
            TransportProtocol::Tcp => "TCP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkQuality {
    Excellent,
    Good,
    Fair,
    Poor,
}

impl LinkQuality {
    pub fn from_metrics(rtt_ms: u32, jitter_ms: u32) -> Self {
        if rtt_ms <= 20 && jitter_ms <= 8 {
            LinkQuality::Excellent
        } else if rtt_ms <= 60 && jitter_ms <= 25 {
            LinkQuality::Good
        } else if rtt_ms <= 140 && jitter_ms <= 60 {
            LinkQuality::Fair
        } else {
            LinkQuality::Poor
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsType {
    MacOS,
    Windows,
    Linux,
}

impl OsType {
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            OsType::MacOS
        }
        #[cfg(target_os = "windows")]
        {
            OsType::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            OsType::Linux
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkTransport {
    UsbDirect,
    Ethernet,
    Wifi,
    Vpn,
    Relay,
    Unknown,
    /// Global NAT-traversing QUIC P2P via iroh (automatic UDP hole-punching + relay fallback).
    P2p,
}

impl LinkTransport {
    /// Higher value = preferred route (wired always beats wireless, LAN beats WAN P2P, P2P beats legacy TCP relay).
    pub fn priority(self) -> u8 {
        match self {
            LinkTransport::UsbDirect => 100,
            LinkTransport::Ethernet => 90,
            LinkTransport::Wifi => 60,
            LinkTransport::Vpn => 50,
            LinkTransport::P2p => 45,
            LinkTransport::Relay => 20,
            LinkTransport::Unknown => 10,
        }
    }

    pub fn is_wired(self) -> bool {
        matches!(self, LinkTransport::UsbDirect | LinkTransport::Ethernet)
    }

    pub fn label(self) -> &'static str {
        match self {
            LinkTransport::UsbDirect => "USB / Thunderbolt Direct",
            LinkTransport::Ethernet => "Wired Ethernet",
            LinkTransport::Wifi => "Wi-Fi",
            LinkTransport::Vpn => "VPN / Mesh",
            LinkTransport::P2p => "Global P2P (QUIC)",
            LinkTransport::Relay => "Cloud Relay",
            LinkTransport::Unknown => "Network",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub device_id: String,
    pub name: String,
    pub os: OsType,
    pub protocol_version: u16,
    pub displays: Vec<DisplayInfo>,
    pub control_port: u16,
    pub public_key_b64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeDirection {
    Left,
    Right,
    Top,
    Bottom,
}

impl EdgeDirection {
    pub fn opposite(self) -> Self {
        match self {
            EdgeDirection::Left => EdgeDirection::Right,
            EdgeDirection::Right => EdgeDirection::Left,
            EdgeDirection::Top => EdgeDirection::Bottom,
            EdgeDirection::Bottom => EdgeDirection::Top,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogicalKey {
    // Letters
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    // Digits
    Digit0, Digit1, Digit2, Digit3, Digit4,
    Digit5, Digit6, Digit7, Digit8, Digit9,
    // Punctuation & symbols
    Minus, Equal, BracketLeft, BracketRight, Backslash,
    Semicolon, Quote, Backquote, Comma, Period, Slash,
    // Whitespace & editing
    Space, Enter, Tab, Backspace, Delete, Escape,
    Insert, Home, End, PageUp, PageDown,
    // Arrows
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    // Function keys
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    // Modifiers
    ShiftLeft, ShiftRight,
    ControlLeft, ControlRight,
    AltLeft, AltRight,
    MetaLeft, MetaRight, // Command on macOS, Win on Windows
    CapsLock,
    // Media & System
    VolumeUp, VolumeDown, VolumeMute,
    MediaPlayPause, MediaNext, MediaPrev,
    PrintScreen,
    // Fallback raw OS scancode
    Raw(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum InputEvent {
    MouseMoveRel { dx: f64, dy: f64 },
    /// Normalized 0.0..=1.0 coordinates across the target display.
    MouseMoveAbs { x_norm: f64, y_norm: f64, display_index: u32 },
    MouseButton { button: MouseButton, pressed: bool },
    MouseScroll { dx: f64, dy: f64, smooth: bool },
    Key { key: LogicalKey, pressed: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipboardPayload {
    Text(String),
    ImagePng { width: u32, height: u32, png_bytes: Vec<u8> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameEncoding {
    Jpeg,
    Png,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteVideoConfig {
    pub display_index: u32,
    pub target_fps: u8,
    pub quality: u8,
    pub max_width: u32,
    pub adaptive: bool,
}

impl Default for RemoteVideoConfig {
    fn default() -> Self {
        Self {
            display_index: 0,
            target_fps: 30,
            quality: 75,
            max_width: 1920,
            adaptive: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenFrame {
    pub seq: u64,
    pub display_index: u32,
    pub width: u32,
    pub height: u32,
    pub encoding: FrameEncoding,
    pub timestamp_ms: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferOffer {
    pub transfer_id: String,
    pub file_name: String,
    pub total_bytes: u64,
    pub sha256_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChunk {
    pub transfer_id: String,
    pub offset: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    SeamlessKm,
    RemoteDesktop,
    Hybrid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Message {
    /// Initial profile exchange after E2EE handshake completes.
    Hello {
        profile: DeviceProfile,
        trusted_already: bool,
        link_transport: LinkTransport,
    },
    /// Pairing decision for unknown peers (verified via 6-digit SAS PIN).
    PairDecision {
        accepted: bool,
        pin_confirmed: String,
    },
    Ping {
        seq: u64,
        sent_at_ms: u64,
    },
    Pong {
        seq: u64,
        sent_at_ms: u64,
    },
    /// Seamless edge-switch: controller hands cursor over to peer.
    EnterScreen {
        from_edge: EdgeDirection,
        /// 0.0..=1.0 position along the crossed edge.
        edge_pos_norm: f64,
        /// Optional specific monitor ID on the receiving peer to enter on (None = primary/edge monitor).
        target_display_id: Option<u32>,
    },
    /// Peer notifies controller that cursor exited back toward controller.
    LeaveScreen {
        exit_edge: EdgeDirection,
        edge_pos_norm: f64,
        /// Optional monitor ID on the controller to return onto.
        target_display_id: Option<u32>,
    },
    /// Real-time mirror sync when either side changes display placement in the UI.
    LayoutSync {
        /// Edge on the sender side where the receiver sits.
        edge: EdgeDirection,
        offset_ratio: f32,
        sender_display_id: Option<u32>,
        receiver_display_id: Option<u32>,
        sender_displays: Vec<DisplayInfo>,
    },
    /// Real-time notification when OS monitor arrangement or count changes on either computer.
    DisplaysUpdated {
        displays: Vec<DisplayInfo>,
    },
    Input(InputEvent),
    Clipboard(ClipboardPayload),
    StartRemoteDesktop(RemoteVideoConfig),
    UpdateVideoConfig(RemoteVideoConfig),
    StopRemoteDesktop,
    ScreenFrame(ScreenFrame),
    FileOffer(FileTransferOffer),
    FileAccept {
        transfer_id: String,
        accepted: bool,
    },
    FileChunk(FileChunk),
    FileComplete {
        transfer_id: String,
        ok: bool,
        error: Option<String>,
    },
    ModeUpdate(SessionMode),
    Error {
        code: String,
        message: String,
    },
    Disconnect {
        reason: String,
    },
    /// v3+: Advertises STUN-reflexive and local UDP addresses over an existing session
    /// (e.g., Cloud Relay) to coordinate a direct P2P QUIC hole-punch upgrade.
    PunchOffer {
        external_udp_addr: Option<String>,
        local_udp_addrs: Vec<String>,
    },
    /// v4+: Shares the peer's permanent iroh Global P2P EndpointId so future connections
    /// across completely different networks work with 1 click (zero IP / zero room code).
    P2pIdentity {
        endpoint_id: String,
    },
}

impl Message {
    /// Returns true for high-volume transfer messages that should be routed onto
    /// the dedicated QUIC Bulk stream (isolated from Input/Heartbeat latency).
    pub fn is_bulk(&self) -> bool {
        matches!(
            self,
            Message::FileOffer(_)
                | Message::FileAccept { .. }
                | Message::FileChunk(_)
                | Message::FileComplete { .. }
                | Message::Clipboard(ClipboardPayload::ImagePng { .. })
        )
    }
}

pub fn encode_message(msg: &Message) -> anyhow::Result<Vec<u8>> {
    let payload = bincode::serialize(msg)?;
    if payload.len() > MAX_FRAME_BYTES {
        anyhow::bail!(
            "Message exceeds maximum frame size ({} > {} bytes)",
            payload.len(),
            MAX_FRAME_BYTES
        );
    }
    Ok(payload)
}

pub fn decode_message(bytes: &[u8]) -> anyhow::Result<Message> {
    if bytes.len() > MAX_FRAME_BYTES {
        anyhow::bail!("Frame exceeds max size");
    }
    Ok(bincode::deserialize(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_protocol_messages() {
        let msg = Message::Input(InputEvent::MouseMoveRel { dx: 12.5, dy: -4.25 });
        let bytes = encode_message(&msg).unwrap();
        let decoded = decode_message(&bytes).unwrap();
        assert_eq!(msg, decoded);
    }

    #[test]
    fn wired_transports_outrank_wireless() {
        assert!(LinkTransport::UsbDirect.priority() > LinkTransport::Ethernet.priority());
        assert!(LinkTransport::Ethernet.priority() > LinkTransport::Wifi.priority());
        assert!(LinkTransport::Wifi.priority() > LinkTransport::Relay.priority());
        assert!(LinkTransport::UsbDirect.is_wired());
        assert!(LinkTransport::Ethernet.is_wired());
        assert!(!LinkTransport::Wifi.is_wired());
    }
}
