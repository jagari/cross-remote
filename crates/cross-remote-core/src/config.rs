use anyhow::{Context, Result};
use directories::ProjectDirs;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

use crate::crypto::IdentityKeyPair;
use crate::keymap::SmartKeyMapConfig;
use crate::layout::{EdgeSwitchConfig, PeerPlacement};
use crate::protocol::{
    OsType, RemoteVideoConfig, DEFAULT_CONTROL_PORT, DEFAULT_DISCOVERY_PORT, DEFAULT_RELAY_PORT,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedPeer {
    pub device_id: String,
    pub name: String,
    pub os: OsType,
    pub public_key_b64: String,
    pub added_at_ms: u64,
    pub last_known_ips: Vec<String>,
}

fn default_cursor_sensitivity() -> f32 {
    0.70
}

fn default_language() -> String {
    "auto".to_string()
}

fn default_true() -> bool {
    true
}

fn default_max_width() -> u32 {
    1920
}

fn default_target_fps() -> u8 {
    60
}

fn default_quality() -> u8 {
    75
}

fn default_sensitivity() -> f32 {
    1.0
}

fn default_scale_mode() -> String {
    "fit".to_string()
}

fn default_audio_output() -> String {
    "client".to_string()
}

fn default_cursor_style() -> String {
    "crosshair".to_string()
}

fn default_display_mode() -> String {
    "windowed".to_string()
}

fn default_auto() -> String {
    "auto".to_string()
}

fn default_renderer() -> String {
    "canvas2d".to_string()
}

/// Global Remote Desktop configuration (can be selectively overridden per saved device).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteDesktopSettings {
    // 1. Basic / Video
    #[serde(default = "default_max_width")]
    pub max_width: u32,
    #[serde(default = "default_target_fps")]
    pub target_fps: u8,
    /// Target bitrate in Mbps (`0` = auto).
    #[serde(default)]
    pub bitrate_mbps: u16,
    #[serde(default = "default_quality")]
    pub quality: u8,
    #[serde(default = "default_true")]
    pub adaptive_fps: bool,
    #[serde(default = "default_true")]
    pub image_smoothing: bool,
    #[serde(default = "default_scale_mode")]
    pub scale_mode: String,

    // 2. Audio
    #[serde(default)]
    pub mute_host_pc: bool,
    #[serde(default = "default_audio_output")]
    pub audio_output: String,

    // 3. Input
    #[serde(default)]
    pub invert_scroll: bool,
    #[serde(default = "default_sensitivity")]
    pub mouse_sensitivity: f32,
    #[serde(default = "default_true")]
    pub capture_system_shortcuts: bool,
    #[serde(default = "default_cursor_style")]
    pub cursor_style: String,

    // 4. UI
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
    #[serde(default = "default_true")]
    pub show_overlay: bool,
    #[serde(default = "default_true")]
    pub show_stats_overlay: bool,
    #[serde(default = "default_true")]
    pub show_warnings: bool,
    #[serde(default = "default_true")]
    pub show_toolbar_hints: bool,

    // 5. Advanced
    #[serde(default = "default_auto")]
    pub video_decoder: String,
    #[serde(default = "default_auto")]
    pub video_codec: String,
    #[serde(default = "default_renderer")]
    pub renderer: String,
    #[serde(default)]
    pub show_perf_metrics: bool,
}

impl Default for RemoteDesktopSettings {
    fn default() -> Self {
        Self {
            max_width: default_max_width(),
            target_fps: default_target_fps(),
            bitrate_mbps: 0,
            quality: default_quality(),
            adaptive_fps: true,
            image_smoothing: true,
            scale_mode: default_scale_mode(),
            mute_host_pc: false,
            audio_output: default_audio_output(),
            invert_scroll: false,
            mouse_sensitivity: default_sensitivity(),
            capture_system_shortcuts: true,
            cursor_style: default_cursor_style(),
            display_mode: default_display_mode(),
            show_overlay: true,
            show_stats_overlay: true,
            show_warnings: true,
            show_toolbar_hints: true,
            video_decoder: default_auto(),
            video_codec: default_auto(),
            renderer: default_renderer(),
            show_perf_metrics: false,
        }
    }
}

/// Optional per-device overrides for Remote Desktop settings.
/// Any `Some(...)` field takes priority over the global `RemoteDesktopSettings`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteDesktopSettingsOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_fps: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate_mbps: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_fps: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_smoothing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute_host_pc: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invert_scroll: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse_sensitivity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_system_shortcuts: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_overlay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_stats_overlay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_warnings: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_toolbar_hints: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_decoder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_codec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_perf_metrics: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedDevice {
    pub id: String,
    pub name: String,
    pub os: OsType,
    #[serde(default)]
    pub addresses: Vec<String>,
    #[serde(default)]
    pub relay_server: Option<String>,
    #[serde(default)]
    pub relay_room_code: Option<String>,
    /// Permanent iroh Global P2P EndpointId for zero-config cross-network (WAN) 1-click connect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p2p_endpoint_id: Option<String>,
    #[serde(default)]
    pub public_key_b64: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub last_connected_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_overrides: Option<RemoteDesktopSettingsOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub device_id: String,
    pub device_name: String,
    #[serde(default = "default_language")]
    pub language: String,
    pub secret_key_b64: String,
    pub control_port: u16,
    pub discovery_port: u16,
    pub relay_server_addr: String,
    pub relay_room_code: String,
    /// Enables global NAT-traversing P2P QUIC (iroh) for 1-click connection across different networks.
    #[serde(default = "default_true")]
    pub p2p_enabled: bool,
    /// Optional self-hosted HTTPS iroh-relay URL (e.g. `https://relay.example.com`).
    /// When empty, uses the built-in free global P2P relay network automatically.
    #[serde(default)]
    pub p2p_relay_url: String,
    pub prefer_wired: bool,
    pub auto_reconnect: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray_on_close: bool,
    #[serde(default = "default_true")]
    pub show_tray_icon: bool,
    #[serde(default = "default_true")]
    pub show_tray_traffic: bool,
    #[serde(default)]
    pub launch_at_login: bool,
    #[serde(default = "default_true")]
    pub global_shortcuts_enabled: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    pub clipboard_sync_enabled: bool,
    #[serde(default = "default_cursor_sensitivity")]
    pub cursor_sensitivity: f32,
    pub download_dir: String,
    pub smart_keymap: SmartKeyMapConfig,
    pub edge_switch: EdgeSwitchConfig,
    pub placements: Vec<PeerPlacement>,
    pub trusted_peers: Vec<TrustedPeer>,
    #[serde(default)]
    pub saved_devices: Vec<SavedDevice>,
    pub remote_video: RemoteVideoConfig,
    #[serde(default)]
    pub remote_desktop_settings: RemoteDesktopSettings,
}

impl AppConfig {
    pub fn generate_default() -> Self {
        let keypair = IdentityKeyPair::generate();
        let host = hostname::get()
            .ok()
            .and_then(|s| s.into_string().ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| match OsType::current() {
                OsType::MacOS => "MacBook".to_string(),
                OsType::Windows => "Windows PC".to_string(),
                OsType::Linux => "Linux Workstation".to_string(),
            });

        let mut rng = rand::thread_rng();
        let room_code = format!(
            "CR-{:04}-{:04}",
            rng.gen_range(1000..9999),
            rng.gen_range(1000..9999)
        );

        let download_dir = directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("CrossRemote")
            .to_string_lossy()
            .to_string();

        Self {
            device_id: Uuid::new_v4().to_string(),
            device_name: host,
            language: default_language(),
            secret_key_b64: keypair.secret_key_b64(),
            control_port: DEFAULT_CONTROL_PORT,
            discovery_port: DEFAULT_DISCOVERY_PORT,
            relay_server_addr: format!("127.0.0.1:{}", DEFAULT_RELAY_PORT),
            relay_room_code: room_code,
            p2p_enabled: true,
            p2p_relay_url: String::new(),
            prefer_wired: true,
            auto_reconnect: true,
            auto_check_updates: true,
            minimize_to_tray_on_close: true,
            show_tray_icon: true,
            show_tray_traffic: true,
            launch_at_login: false,
            global_shortcuts_enabled: true,
            onboarding_completed: false,
            clipboard_sync_enabled: true,
            cursor_sensitivity: default_cursor_sensitivity(),
            download_dir,
            smart_keymap: SmartKeyMapConfig::default(),
            edge_switch: EdgeSwitchConfig::default(),
            placements: Vec::new(),
            trusted_peers: Vec::new(),
            saved_devices: Vec::new(),
            remote_video: RemoteVideoConfig::default(),
            remote_desktop_settings: RemoteDesktopSettings::default(),
        }
    }

    pub fn identity_keypair(&self) -> Result<IdentityKeyPair> {
        IdentityKeyPair::from_secret_b64(&self.secret_key_b64)
    }

    pub fn is_peer_trusted(&self, device_id: &str, public_key_b64: &str) -> bool {
        self.trusted_peers
            .iter()
            .any(|p| p.device_id == device_id && p.public_key_b64 == public_key_b64)
    }

    /// Checks whether a peer's authenticated X25519 static public key is already trusted
    /// (known right after the `CRX1` handshake, even before `Message::Hello` arrives).
    pub fn is_public_key_trusted(&self, public_key_b64: &str) -> bool {
        self.trusted_peers
            .iter()
            .any(|p| p.public_key_b64 == public_key_b64)
    }

    pub fn trust_peer(&mut self, peer: TrustedPeer) {
        self.trusted_peers.retain(|p| p.device_id != peer.device_id);
        self.trusted_peers.push(peer);
    }

    pub fn untrust_peer(&mut self, device_id: &str) {
        self.trusted_peers.retain(|p| p.device_id != device_id);
    }

    pub fn upsert_saved_device(&mut self, mut device: SavedDevice) {
        // Deduplicate and preserve existing addresses/relay info when merging
        if let Some(existing) = self.saved_devices.iter().find(|d| d.id == device.id) {
            for addr in &existing.addresses {
                if !device.addresses.contains(addr) {
                    device.addresses.push(addr.clone());
                }
            }
            if device.relay_server.is_none() {
                device.relay_server = existing.relay_server.clone();
            }
            if device.relay_room_code.is_none() {
                device.relay_room_code = existing.relay_room_code.clone();
            }
            if device.p2p_endpoint_id.is_none() {
                device.p2p_endpoint_id = existing.p2p_endpoint_id.clone();
            }
            if device.public_key_b64.is_none() {
                device.public_key_b64 = existing.public_key_b64.clone();
            }
            if device.remote_overrides.is_none() {
                device.remote_overrides = existing.remote_overrides.clone();
            }
        }
        device.addresses.truncate(6);
        self.saved_devices.retain(|d| d.id != device.id);
        self.saved_devices.insert(0, device);
    }

    pub fn remove_saved_device(&mut self, id: &str) {
        self.saved_devices.retain(|d| d.id != id);
    }

    pub fn config_path() -> Result<PathBuf> {
        let proj = ProjectDirs::from("io", "crossremote", "CrossRemote")
            .context("unable to resolve platform config directory")?;
        Ok(proj.config_dir().join("config.json"))
    }

    pub fn load_or_create() -> Result<Self> {
        let path = Self::config_path()?;
        if path.exists() {
            let text = fs::read_to_string(&path)?;
            if let Ok(cfg) = serde_json::from_str::<Self>(&text) {
                return Ok(cfg);
            }
        }
        let cfg = Self::generate_default();
        cfg.save()?;
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_saved_device_preserves_remote_overrides() {
        let mut cfg = AppConfig::generate_default();
        cfg.upsert_saved_device(SavedDevice {
            id: "dev-1".into(),
            name: "Win PC".into(),
            os: OsType::Windows,
            addresses: vec!["192.168.0.10:24800".into()],
            relay_server: None,
            relay_room_code: None,
            p2p_endpoint_id: Some("p2p-endpoint-123".into()),
            public_key_b64: None,
            pinned: true,
            last_connected_ms: 100,
            remote_overrides: Some(RemoteDesktopSettingsOverride {
                target_fps: Some(30),
                invert_scroll: Some(true),
                ..Default::default()
            }),
        });

        // Reconnect auto-save passes `remote_overrides: None`; existing overrides must survive!
        cfg.upsert_saved_device(SavedDevice {
            id: "dev-1".into(),
            name: "Win PC".into(),
            os: OsType::Windows,
            addresses: vec!["192.168.0.11:24800".into()],
            relay_server: None,
            relay_room_code: None,
            p2p_endpoint_id: None,
            public_key_b64: Some("pk".into()),
            pinned: true,
            last_connected_ms: 200,
            remote_overrides: None,
        });

        let dev = cfg.saved_devices.iter().find(|d| d.id == "dev-1").unwrap();
        let ov = dev.remote_overrides.as_ref().unwrap();
        assert_eq!(ov.target_fps, Some(30));
        assert_eq!(ov.invert_scroll, Some(true));
        assert_eq!(dev.addresses.len(), 2);
    }
}
