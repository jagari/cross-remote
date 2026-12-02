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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    #[serde(default)]
    pub public_key_b64: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub last_connected_ms: u64,
}

fn default_language() -> String {
    "auto".to_string()
}

fn default_true() -> bool {
    true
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
    pub download_dir: String,
    pub smart_keymap: SmartKeyMapConfig,
    pub edge_switch: EdgeSwitchConfig,
    pub placements: Vec<PeerPlacement>,
    pub trusted_peers: Vec<TrustedPeer>,
    #[serde(default)]
    pub saved_devices: Vec<SavedDevice>,
    pub remote_video: RemoteVideoConfig,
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
            download_dir,
            smart_keymap: SmartKeyMapConfig::default(),
            edge_switch: EdgeSwitchConfig::default(),
            placements: Vec::new(),
            trusted_peers: Vec::new(),
            saved_devices: Vec::new(),
            remote_video: RemoteVideoConfig::default(),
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
            if device.public_key_b64.is_none() {
                device.public_key_b64 = existing.public_key_b64.clone();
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
