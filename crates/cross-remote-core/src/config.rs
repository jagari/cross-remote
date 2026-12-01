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

fn default_language() -> String {
    "auto".to_string()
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
    pub clipboard_sync_enabled: bool,
    pub download_dir: String,
    pub smart_keymap: SmartKeyMapConfig,
    pub edge_switch: EdgeSwitchConfig,
    pub placements: Vec<PeerPlacement>,
    pub trusted_peers: Vec<TrustedPeer>,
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
            clipboard_sync_enabled: true,
            download_dir,
            smart_keymap: SmartKeyMapConfig::default(),
            edge_switch: EdgeSwitchConfig::default(),
            placements: Vec::new(),
            trusted_peers: Vec::new(),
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
