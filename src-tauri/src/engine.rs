use anyhow::{bail, Context, Result};
use cross_remote_core::config::{AppConfig, SavedDevice, TrustedPeer};
use cross_remote_core::discovery::{
    classify_interface, interface_fingerprint, list_local_interfaces, now_ms, DiscoveredEndpoint,
    DiscoveredPeer, DiscoveryService, LocalInterfaceInfo,
};
use cross_remote_core::keymap::{translate_key_for_peer, RAW_KEY_HANGUL};
use cross_remote_core::layout::{
    compute_entry_coordinates, has_neighbor_on_edge, EdgeSwitchDetector, PeerPlacement,
    ScreenBounds,
};
use cross_remote_core::network::{
    accept_encrypted, connect_direct_dual, connect_smart_dual, decide_session_replacement,
    resolve_pairing_action, EstablishedTransport, PairingAction, SessionReplaceDecision,
};
use cross_remote_core::p2p::{derive_p2p_endpoint_id, is_valid_p2p_endpoint_id, P2pNode};
use cross_remote_core::protocol::{
    ClipboardPayload, DeviceProfile, EdgeDirection, FileChunk, FileTransferOffer, InputEvent,
    LinkQuality, LinkTransport, LogicalKey, Message, MouseButton, OsType, RemoteVideoConfig,
    ScreenFrame, TransportProtocol, MIN_COMPATIBLE_PROTOCOL_VERSION, PROTOCOL_VERSION,
};
use cross_remote_core::quic::QuicNode;
use cross_remote_core::relay::{connect_via_relay, probe_stun_socket};
use cross_remote_native::clipboard::ClipboardBridge;
use cross_remote_native::encoder::AdaptiveFrameEncoder;
use cross_remote_native::{
    capture_display, check_permissions, enter_cursor_grab, exit_cursor_grab, get_cursor_position,
    inject_input, list_displays, set_launch_at_login, start_input_hook, warp_cursor,
    CapturedLocalInput, PermissionStatus,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot, Mutex, Notify, RwLock};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub connected: bool,
    pub peer: Option<DeviceProfile>,
    pub remote_addr: Option<String>,
    pub transport: Option<LinkTransport>,
    pub transport_protocol: Option<TransportProtocol>,
    pub transport_label: String,
    pub is_wired: bool,
    pub rtt_ms: Option<u32>,
    pub jitter_ms: Option<u32>,
    pub link_quality: Option<LinkQuality>,
    pub sas_pin: Option<String>,
    pub controlling_peer: bool,
    pub peer_controlling_us: bool,
    pub remote_desktop_active: bool,
    pub relay_hosting: bool,
    pub reconnecting: bool,
    pub reconnect_attempt: u32,
}

impl Default for SessionSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            peer: None,
            remote_addr: None,
            transport: None,
            transport_protocol: None,
            transport_label: "Disconnected".into(),
            is_wired: false,
            rtt_ms: None,
            jitter_ms: None,
            link_quality: None,
            sas_pin: None,
            controlling_peer: false,
            peer_controlling_us: false,
            remote_desktop_active: false,
            relay_hosting: false,
            reconnecting: false,
            reconnect_attempt: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingPrompt {
    pub request_id: String,
    pub peer_name: String,
    pub peer_os: OsType,
    pub peer_device_id: String,
    pub remote_addr: String,
    pub transport: LinkTransport,
    pub sas_pin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFrameMeta {
    pub seq: u64,
    pub display_index: u32,
    pub width: u32,
    pub height: u32,
    pub timestamp_ms: u64,
    pub byte_len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardHistoryItem {
    pub id: String,
    pub direction: String,
    pub kind: String,
    pub preview: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferItem {
    pub transfer_id: String,
    pub file_name: String,
    pub direction: String,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub status: String,
    pub saved_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToastNotice {
    pub kind: String, // "info" | "success" | "warning"
    pub code: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticLogEntry {
    pub timestamp_ms: u64,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsReport {
    pub app_version: String,
    pub os: OsType,
    pub uptime_secs: u64,
    pub tcp_listener_ok: bool,
    pub quic_listener_ok: bool,
    pub p2p_online: bool,
    pub p2p_custom_relay: bool,
    pub p2p_endpoint_id: String,
    pub control_port: u16,
    pub discovery_port: u16,
    pub connected: bool,
    pub transport_label: String,
    pub transport_protocol: Option<TransportProtocol>,
    pub rtt_ms: Option<u32>,
    pub jitter_ms: Option<u32>,
    pub link_quality: Option<LinkQuality>,
    pub input_events_sent: u64,
    pub input_events_received: u64,
    pub frames_sent: u64,
    pub frames_dropped: u64,
    pub reconnect_count: u64,
    pub wired_upgrade_count: u64,
    pub p2p_upgrade_count: u64,
    pub permissions: PermissionStatus,
    pub interfaces: Vec<LocalInterfaceInfo>,
    pub recent_logs: Vec<DiagnosticLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalStatus {
    pub profile: DeviceProfile,
    pub p2p_endpoint_id: String,
    pub p2p_online: bool,
    pub p2p_custom_relay: bool,
    pub interfaces: Vec<LocalInterfaceInfo>,
    pub permissions: PermissionStatus,
    pub config: AppConfig,
    pub session: SessionSnapshot,
    pub discovered_peers: Vec<DiscoveredPeer>,
    pub clipboard_history: Vec<ClipboardHistoryItem>,
    pub transfers: Vec<TransferItem>,
}

/// Abstracts `quinn::Connection` (LAN/USB/VPN direct QUIC) and `iroh::endpoint::Connection`
/// (Global WAN P2P QUIC) so both share the exact same 3-channel zero-HoL media pipeline.
#[derive(Clone)]
enum MultiStreamConn {
    Quinn(quinn::Connection),
    Iroh(iroh::endpoint::Connection),
}

enum MultiUniSend {
    Quinn(quinn::SendStream),
    Iroh(iroh::endpoint::SendStream),
}

enum MultiUniRecv {
    Quinn(quinn::RecvStream),
    Iroh(iroh::endpoint::RecvStream),
}

impl MultiStreamConn {
    async fn open_uni(&self) -> Result<MultiUniSend> {
        match self {
            MultiStreamConn::Quinn(c) => Ok(MultiUniSend::Quinn(c.open_uni().await?)),
            MultiStreamConn::Iroh(c) => Ok(MultiUniSend::Iroh(c.open_uni().await?)),
        }
    }

    async fn accept_uni(&self) -> Result<MultiUniRecv> {
        match self {
            MultiStreamConn::Quinn(c) => Ok(MultiUniRecv::Quinn(c.accept_uni().await?)),
            MultiStreamConn::Iroh(c) => Ok(MultiUniRecv::Iroh(c.accept_uni().await?)),
        }
    }

    fn close(&self, reason: &[u8]) {
        match self {
            MultiStreamConn::Quinn(c) => c.close(0u32.into(), reason),
            MultiStreamConn::Iroh(c) => c.close(0u32.into(), reason),
        }
    }
}

impl MultiUniSend {
    async fn send_media(
        &mut self,
        enc: &cross_remote_core::crypto::MediaEncryptor,
        seq: u64,
        msg: &Message,
    ) -> Result<usize> {
        match self {
            MultiUniSend::Quinn(s) => enc.send_frame(s, seq, msg).await,
            MultiUniSend::Iroh(s) => enc.send_frame(s, seq, msg).await,
        }
    }

    fn finish(&mut self) {
        match self {
            MultiUniSend::Quinn(s) => {
                let _ = s.finish();
            }
            MultiUniSend::Iroh(s) => {
                let _ = s.finish();
            }
        }
    }

    fn reset(&mut self) {
        match self {
            MultiUniSend::Quinn(s) => {
                let _ = s.reset(0u32.into());
            }
            MultiUniSend::Iroh(s) => {
                let _ = s.reset(0u32.into());
            }
        }
    }
}

impl MultiUniRecv {
    async fn read_seq(&mut self, dec: &cross_remote_core::crypto::MediaDecryptor) -> Result<u64> {
        match self {
            MultiUniRecv::Quinn(r) => dec.read_seq(r).await,
            MultiUniRecv::Iroh(r) => dec.read_seq(r).await,
        }
    }

    async fn recv_frame_after_seq(
        &mut self,
        dec: &cross_remote_core::crypto::MediaDecryptor,
        seq: u64,
    ) -> Result<(Message, usize)> {
        match self {
            MultiUniRecv::Quinn(r) => dec.recv_frame_after_seq(r, seq).await,
            MultiUniRecv::Iroh(r) => dec.recv_frame_after_seq(r, seq).await,
        }
    }

    fn stop(&mut self) {
        match self {
            MultiUniRecv::Quinn(r) => {
                let _ = r.stop(0u32.into());
            }
            MultiUniRecv::Iroh(r) => {
                let _ = r.stop(0u32.into());
            }
        }
    }
}

struct ActiveSessionHandle {
    session_id: u64,
    peer_device_id: String,
    established_at: Instant,
    transport: LinkTransport,
    protocol: TransportProtocol,
    is_initiator: bool,
    /// High-priority lane for discrete input (clicks/keys/scroll), control, and text clipboard.
    tx: mpsc::Sender<Message>,
    /// Isolated bulk lane (dedicated QUIC Bulk stream or lower-priority TCP lane) for files & large images.
    bulk_tx: mpsc::Sender<Message>,
    /// Coalesced relative mouse delta accumulator (prevents 1000Hz Wi-Fi packet flooding).
    pending_mouse_delta: Arc<std::sync::Mutex<(f64, f64)>>,
    mouse_notify: Arc<Notify>,
    /// Single-slot drop-oldest buffer for video frames (prevents Head-of-Line input lag!).
    latest_frame: Arc<Mutex<Option<ScreenFrame>>>,
    frame_notify: Arc<Notify>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

struct PendingReverseConnect {
    target_device_id: String,
    started_at: Instant,
    arrived_tx: Option<oneshot::Sender<()>>,
    connected_tx: Option<oneshot::Sender<Result<SessionSnapshot>>>,
}

struct IncomingFileState {
    file: File,
    path: PathBuf,
    total_bytes: u64,
    received_bytes: u64,
    expected_sha256: String,
    hasher: Sha256,
}

struct OutgoingFileState {
    path: PathBuf,
    total_bytes: u64,
}

pub struct EngineState {
    pub app: AppHandle,
    pub config: Arc<RwLock<AppConfig>>,
    pub local_profile: Arc<RwLock<DeviceProfile>>,
    pub discovery: Arc<DiscoveryService>,
    pub session_snapshot: Arc<RwLock<SessionSnapshot>>,
    active_session: Arc<Mutex<Option<ActiveSessionHandle>>>,
    /// Serializes final glare-resolution + teardown + session commit so concurrent
    /// incoming/outgoing attaches can never race or double-teardown.
    session_attach_lock: Arc<Mutex<()>>,
    /// Shared QUIC endpoint (server + client on UDP `control_port`).
    quic_node: Arc<RwLock<Option<QuicNode>>>,
    /// Permanent deterministic iroh Global P2P ID (`EndpointId`) for this device.
    local_p2p_id: String,
    /// Hybrid Global P2P endpoint (`iroh`: built-in free global relays or custom self-hosted relay).
    p2p_node: Arc<RwLock<Option<P2pNode>>>,
    p2p_online: Arc<AtomicBool>,
    p2p_custom_relay: Arc<AtomicBool>,
    p2p_restart_notify: Arc<Notify>,
    /// Ephemeral STUN-primed QUIC node used when upgrading a Relay session to direct P2P QUIC.
    p2p_punch_node: Arc<Mutex<Option<(u64, QuicNode)>>>,
    next_session_id: Arc<AtomicU64>,
    pending_reverse_connect: Arc<Mutex<Option<PendingReverseConnect>>>,
    pending_pairings: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
    input_grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    /// Outgoing relative cursor speed multiplier stored as integer percent (e.g. 70 = 0.70x).
    cursor_sensitivity_pct: Arc<AtomicU32>,
    edge_detector: Arc<Mutex<EdgeSwitchDetector>>,
    clipboard_bridge: Arc<Mutex<ClipboardBridge>>,
    clipboard_history: Arc<RwLock<VecDeque<ClipboardHistoryItem>>>,
    transfers: Arc<RwLock<HashMap<String, TransferItem>>>,
    incoming_files: Arc<Mutex<HashMap<String, IncomingFileState>>>,
    outgoing_files: Arc<Mutex<HashMap<String, OutgoingFileState>>>,
    remote_capture_stop: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    remote_video_cfg: Arc<RwLock<RemoteVideoConfig>>,
    /// Remembers active viewer's `(peer_device_id, config)` across unexpected drops so
    /// Remote Desktop resumes automatically on reconnect.
    desired_remote_video: Arc<RwLock<Option<(String, RemoteVideoConfig)>>>,
    /// Zero-Base64 binary JPEG slot read directly by the frontend via `tauri::ipc::Response`.
    latest_remote_jpeg: Arc<RwLock<Option<Vec<u8>>>>,
    relay_host_stop: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    /// Tracks `(return_edge, entered_display_id, controller_return_display_id, entered_at, last_move_at, virtual_x, virtual_y)` when peer controls us.
    peer_entry_state: Arc<Mutex<Option<(EdgeDirection, Option<u32>, Option<u32>, Instant, Instant, f64, f64)>>>,
    /// Stuck-key guard: track keys/buttons currently pressed on either direction.
    outgoing_pressed_keys: Arc<Mutex<HashSet<LogicalKey>>>,
    outgoing_pressed_buttons: Arc<Mutex<HashSet<MouseButton>>>,
    injected_pressed_keys: Arc<Mutex<HashSet<LogicalKey>>>,
    injected_pressed_buttons: Arc<Mutex<HashSet<MouseButton>>>,
    /// Last connected peer ID for automatic unified ConnectionSupervisor reconnection.
    last_peer_id_for_reconnect: Arc<RwLock<Option<String>>>,
    intentional_disconnect: Arc<AtomicBool>,
    connecting_in_progress: Arc<AtomicBool>,
    reconnect_wake: Arc<Notify>,
    /// Smoothed RTT & RFC 3550-style jitter tracking (in milliseconds * 16 fixed-point for jitter).
    last_rtt_sample_ms: Arc<AtomicU64>,
    ewma_jitter_x16: Arc<AtomicU64>,
    /// Diagnostics & telemetry counters.
    started_at: Instant,
    tcp_listener_ok: Arc<AtomicBool>,
    quic_listener_ok: Arc<AtomicBool>,
    input_events_sent: Arc<AtomicU64>,
    input_events_received: Arc<AtomicU64>,
    frames_sent: Arc<AtomicU64>,
    frames_dropped: Arc<AtomicU64>,
    bytes_sent: Arc<AtomicU64>,
    bytes_recv: Arc<AtomicU64>,
    tx_bytes_per_sec: Arc<AtomicU64>,
    rx_bytes_per_sec: Arc<AtomicU64>,
    reconnect_count: Arc<AtomicU64>,
    wired_upgrade_count: Arc<AtomicU64>,
    p2p_upgrade_count: Arc<AtomicU64>,
    diagnostic_logs: Arc<RwLock<VecDeque<DiagnosticLogEntry>>>,
}

impl EngineState {
    pub fn initialize(app: AppHandle) -> Result<Arc<Self>> {
        let config = AppConfig::load_or_create().unwrap_or_else(|_| AppConfig::generate_default());
        let keypair = config.identity_keypair()?;
        let local_p2p_id = derive_p2p_endpoint_id(&keypair).unwrap_or_default();
        let displays = list_displays();

        let profile = DeviceProfile {
            device_id: config.device_id.clone(),
            name: config.device_name.clone(),
            os: OsType::current(),
            protocol_version: PROTOCOL_VERSION,
            displays: displays.clone(),
            control_port: config.control_port,
            public_key_b64: keypair.public_key_b64(),
        };

        let local_profile = Arc::new(RwLock::new(profile));
        let discovery_port = config.discovery_port;
        let discovery = Arc::new(tauri::async_runtime::block_on(async {
            DiscoveryService::start(local_profile.clone(), discovery_port)
        })?);

        let edge_detector = Arc::new(Mutex::new(EdgeSwitchDetector::new(
            displays,
            config.placements.clone(),
            config.edge_switch.clone(),
        )));

        let shortcuts_enabled = Arc::new(AtomicBool::new(config.global_shortcuts_enabled));
        let cursor_sensitivity_pct = Arc::new(AtomicU32::new(
            (config.cursor_sensitivity.clamp(0.25, 2.0) * 100.0).round() as u32,
        ));
        let remote_video_cfg = Arc::new(RwLock::new(config.remote_video.clone()));

        let engine = Arc::new(Self {
            app,
            config: Arc::new(RwLock::new(config)),
            local_profile,
            discovery,
            session_snapshot: Arc::new(RwLock::new(SessionSnapshot::default())),
            active_session: Arc::new(Mutex::new(None)),
            session_attach_lock: Arc::new(Mutex::new(())),
            quic_node: Arc::new(RwLock::new(None)),
            local_p2p_id,
            p2p_node: Arc::new(RwLock::new(None)),
            p2p_online: Arc::new(AtomicBool::new(false)),
            p2p_custom_relay: Arc::new(AtomicBool::new(false)),
            p2p_restart_notify: Arc::new(Notify::new()),
            p2p_punch_node: Arc::new(Mutex::new(None)),
            next_session_id: Arc::new(AtomicU64::new(1)),
            pending_reverse_connect: Arc::new(Mutex::new(None)),
            pending_pairings: Arc::new(Mutex::new(HashMap::new())),
            input_grabbed: Arc::new(AtomicBool::new(false)),
            shortcuts_enabled,
            cursor_sensitivity_pct,
            edge_detector,
            clipboard_bridge: Arc::new(Mutex::new(ClipboardBridge::new())),
            clipboard_history: Arc::new(RwLock::new(VecDeque::with_capacity(30))),
            transfers: Arc::new(RwLock::new(HashMap::new())),
            incoming_files: Arc::new(Mutex::new(HashMap::new())),
            outgoing_files: Arc::new(Mutex::new(HashMap::new())),
            remote_capture_stop: Arc::new(Mutex::new(None)),
            remote_video_cfg,
            desired_remote_video: Arc::new(RwLock::new(None)),
            latest_remote_jpeg: Arc::new(RwLock::new(None)),
            relay_host_stop: Arc::new(Mutex::new(None)),
            peer_entry_state: Arc::new(Mutex::new(None)),
            outgoing_pressed_keys: Arc::new(Mutex::new(HashSet::new())),
            outgoing_pressed_buttons: Arc::new(Mutex::new(HashSet::new())),
            injected_pressed_keys: Arc::new(Mutex::new(HashSet::new())),
            injected_pressed_buttons: Arc::new(Mutex::new(HashSet::new())),
            last_peer_id_for_reconnect: Arc::new(RwLock::new(None)),
            intentional_disconnect: Arc::new(AtomicBool::new(false)),
            connecting_in_progress: Arc::new(AtomicBool::new(false)),
            reconnect_wake: Arc::new(Notify::new()),
            last_rtt_sample_ms: Arc::new(AtomicU64::new(0)),
            ewma_jitter_x16: Arc::new(AtomicU64::new(0)),
            started_at: Instant::now(),
            tcp_listener_ok: Arc::new(AtomicBool::new(false)),
            quic_listener_ok: Arc::new(AtomicBool::new(false)),
            input_events_sent: Arc::new(AtomicU64::new(0)),
            input_events_received: Arc::new(AtomicU64::new(0)),
            frames_sent: Arc::new(AtomicU64::new(0)),
            frames_dropped: Arc::new(AtomicU64::new(0)),
            bytes_sent: Arc::new(AtomicU64::new(0)),
            bytes_recv: Arc::new(AtomicU64::new(0)),
            tx_bytes_per_sec: Arc::new(AtomicU64::new(0)),
            rx_bytes_per_sec: Arc::new(AtomicU64::new(0)),
            reconnect_count: Arc::new(AtomicU64::new(0)),
            wired_upgrade_count: Arc::new(AtomicU64::new(0)),
            p2p_upgrade_count: Arc::new(AtomicU64::new(0)),
            diagnostic_logs: Arc::new(RwLock::new(VecDeque::with_capacity(80))),
        });

        // Push initial saved/trusted IPs into Discovery for active unicast probing (VPN/Tailscale/school Wi-Fi)
        {
            let eng = engine.clone();
            tauri::async_runtime::spawn(async move {
                eng.sync_discovery_probe_targets().await;
            });
        }

        engine.spawn_quic_listener();
        engine.spawn_tcp_listener();
        engine.spawn_p2p_listener();
        engine.spawn_discovery_forwarder();
        engine.spawn_network_watcher();
        engine.spawn_connection_supervisor();
        engine.spawn_reverse_connect_listener();
        engine.spawn_input_hook_loop();
        engine.spawn_clipboard_watcher();
        engine.spawn_display_watcher();
        engine.spawn_auto_update_checker();
        engine.spawn_tray_monitor_loop();

        Ok(engine)
    }

    async fn sync_discovery_probe_targets(&self) {
        let targets: Vec<String> = {
            let cfg = self.config.read().await;
            let mut list = Vec::new();
            for sd in &cfg.saved_devices {
                for a in &sd.addresses {
                    list.push(a.clone());
                }
            }
            for tp in &cfg.trusted_peers {
                for a in &tp.last_known_ips {
                    list.push(a.clone());
                }
            }
            list
        };
        self.discovery.set_probe_targets(targets).await;
    }

    async fn current_quic_node(&self) -> Option<QuicNode> {
        self.quic_node.read().await.clone()
    }

    async fn current_p2p_node(&self) -> Option<P2pNode> {
        self.p2p_node.read().await.clone()
    }

    /// Hybrid Global P2P listener (`iroh`):
    /// Automatically stays online using built-in free global relays (or a user-specified custom
    /// HTTPS iroh-relay URL) so paired computers can connect from any network in the world with 1 click!
    fn spawn_p2p_listener(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut retry_secs = 2u64;
            loop {
                let (enabled, custom_url, identity) = {
                    let cfg = engine.config.read().await;
                    let Ok(id) = cfg.identity_keypair() else {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        continue;
                    };
                    (cfg.p2p_enabled, cfg.p2p_relay_url.clone(), id)
                };

                if !enabled {
                    engine.p2p_online.store(false, Ordering::Relaxed);
                    engine.p2p_custom_relay.store(false, Ordering::Relaxed);
                    if let Some(old) = engine.p2p_node.write().await.take() {
                        old.close().await;
                    }
                    let _ = engine.app.emit(
                        "p2p-status-updated",
                        serde_json::json!({ "online": false, "custom_relay": false }),
                    );
                    engine.p2p_restart_notify.notified().await;
                    continue;
                }

                let custom_opt = if custom_url.trim().is_empty() {
                    None
                } else {
                    Some(custom_url.trim())
                };

                match P2pNode::start(&identity, custom_opt).await {
                    Ok(node) => {
                        retry_secs = 2;
                        let is_custom = node.is_custom_relay();
                        *engine.p2p_node.write().await = Some(node.clone());
                        engine.p2p_custom_relay.store(is_custom, Ordering::Relaxed);

                        // Mark P2P online once relay/DNS registration completes in background
                        let online_eng = engine.clone();
                        let online_node = node.clone();
                        tauri::async_runtime::spawn(async move {
                            let ok = online_node.wait_online(Duration::from_secs(10)).await;
                            online_eng.p2p_online.store(ok, Ordering::Relaxed);
                            let _ = online_eng.app.emit(
                                "p2p-status-updated",
                                serde_json::json!({ "online": ok, "custom_relay": is_custom }),
                            );
                            if ok {
                                online_eng
                                    .record_log(
                                        "info",
                                        format!(
                                            "Global P2P online ({})",
                                            if is_custom { "custom relay" } else { "built-in global relay" }
                                        ),
                                    )
                                    .await;
                            }
                        });

                        loop {
                            tokio::select! {
                                _ = engine.p2p_restart_notify.notified() => {
                                    info!("Restarting Global P2P endpoint after config change");
                                    break;
                                }
                                maybe_inc = node.accept() => {
                                    let Some(incoming) = maybe_inc else {
                                        break;
                                    };
                                    let eng = engine.clone();
                                    let n = node.clone();
                                    tauri::async_runtime::spawn(async move {
                                        let Ok(id) = eng.config.read().await.identity_keypair() else {
                                            return;
                                        };
                                        match n.accept_connection(incoming, &id).await {
                                            Ok(iconn) => {
                                                if let Err(err) = eng
                                                    .attach_connection(
                                                        EstablishedTransport::Iroh(iconn),
                                                        false,
                                                        false,
                                                    )
                                                    .await
                                                {
                                                    warn!("Incoming Global P2P session ended: {}", err);
                                                }
                                            }
                                            Err(err) => {
                                                warn!("Failed incoming Global P2P handshake: {}", err);
                                            }
                                        }
                                    });
                                }
                            }
                        }

                        engine.p2p_online.store(false, Ordering::Relaxed);
                        *engine.p2p_node.write().await = None;
                        node.close().await;
                    }
                    Err(err) => {
                        engine.p2p_online.store(false, Ordering::Relaxed);
                        warn!(
                            "Global P2P start failed (retrying in {}s): {}",
                            retry_secs, err
                        );
                        engine
                            .record_log(
                                "warn",
                                format!("Global P2P start failed (retry {}s): {}", retry_secs, err),
                            )
                            .await;
                        tokio::select! {
                            _ = engine.p2p_restart_notify.notified() => {
                                retry_secs = 2;
                            }
                            _ = tokio::time::sleep(Duration::from_secs(retry_secs)) => {
                                retry_secs = (retry_secs * 2).min(20);
                            }
                        }
                    }
                }
            }
        });
    }

    async fn record_log(&self, level: &str, message: impl Into<String>) {
        let msg = message.into();
        let mut q = self.diagnostic_logs.write().await;
        q.push_front(DiagnosticLogEntry {
            timestamp_ms: now_ms(),
            level: level.into(),
            message: msg,
        });
        while q.len() > 60 {
            q.pop_back();
        }
    }

    fn emit_toast(&self, kind: &str, code: &str, detail: Option<String>) {
        let _ = self.app.emit(
            "toast-notice",
            ToastNotice {
                kind: kind.into(),
                code: code.into(),
                detail,
            },
        );
    }

    fn emit_session(&self, snap: &SessionSnapshot) {
        let _ = self.app.emit("session-updated", snap);
    }

    fn emit_transfers(&self, list: Vec<TransferItem>) {
        let _ = self.app.emit("transfers-updated", list);
    }

    async fn push_clipboard_history(&self, direction: &str, kind: &str, preview: String) {
        let item = ClipboardHistoryItem {
            id: Uuid::new_v4().to_string(),
            direction: direction.into(),
            kind: kind.into(),
            preview,
            timestamp_ms: now_ms(),
        };
        let list = {
            let mut q = self.clipboard_history.write().await;
            q.push_front(item);
            while q.len() > 25 {
                q.pop_back();
            }
            q.iter().cloned().collect::<Vec<_>>()
        };
        let _ = self.app.emit("clipboard-updated", list);
    }

    /// Release all tracked pressed keys & mouse buttons on the remote peer to prevent stuck keys.
    async fn flush_outgoing_inputs(&self) {
        let keys: Vec<LogicalKey> = self.outgoing_pressed_keys.lock().await.drain().collect();
        let btns: Vec<MouseButton> = self.outgoing_pressed_buttons.lock().await.drain().collect();
        for key in keys {
            self.send_to_peer(Message::Input(InputEvent::Key {
                key,
                pressed: false,
            }))
            .await;
        }
        for button in btns {
            self.send_to_peer(Message::Input(InputEvent::MouseButton {
                button,
                pressed: false,
            }))
            .await;
        }
    }

    /// Release all tracked injected keys & mouse buttons on our local OS.
    async fn flush_injected_inputs(&self) {
        let displays = self.local_profile.read().await.displays.clone();
        let keys: Vec<LogicalKey> = self.injected_pressed_keys.lock().await.drain().collect();
        let btns: Vec<MouseButton> = self.injected_pressed_buttons.lock().await.drain().collect();
        for key in keys {
            let _ = inject_input(InputEvent::Key { key, pressed: false }, &displays);
        }
        for button in btns {
            let _ = inject_input(
                InputEvent::MouseButton {
                    button,
                    pressed: false,
                },
                &displays,
            );
        }
    }

    fn spawn_discovery_forwarder(self: &Arc<Self>) {
        let engine = self.clone();
        let mut rx = self.discovery.subscribe();
        tauri::async_runtime::spawn(async move {
            let mut last_wired_upgrade = Instant::now() - Duration::from_secs(30);

            while let Ok(peers) = rx.recv().await {
                let _ = engine.app.emit("peers-updated", &peers);

                let snap = engine.session_snapshot.read().await.clone();

                // 1) Automatic Wired Hot-Upgrade: if currently on Wi-Fi/wireless/relay and a VERIFIED wired
                //    USB-C / Ethernet path appears for the same peer, upgrade using wired endpoints
                //    (preferring QUIC, never interrupting while cursor is actively crossed!).
                if snap.connected
                    && !snap.is_wired
                    && !snap.controlling_peer
                    && !snap.peer_controlling_us
                    && last_wired_upgrade.elapsed() >= Duration::from_secs(20)
                {
                    let prefer_wired = engine.config.read().await.prefer_wired;
                    if prefer_wired {
                        if let Some(active_peer) = &snap.peer {
                            if let Some(disc) = peers.iter().find(|p| {
                                p.device_id == active_peer.device_id
                                    && p.endpoints
                                        .iter()
                                        .any(|ep| ep.verified_reachable && ep.transport.is_wired())
                            }) {
                                let wired_endpoints: Vec<DiscoveredEndpoint> = disc
                                    .endpoints
                                    .iter()
                                    .filter(|ep| ep.verified_reachable && ep.transport.is_wired())
                                    .cloned()
                                    .collect();
                                if !wired_endpoints.is_empty() {
                                    last_wired_upgrade = Instant::now();
                                    let dev_name = disc.name.clone();
                                    let eng = engine.clone();
                                    tauri::async_runtime::spawn(async move {
                                        let Ok(identity) = eng.config.read().await.identity_keypair() else {
                                            return;
                                        };
                                        let qnode = eng.current_quic_node().await;
                                        eng.record_log(
                                            "info",
                                            format!("Verified wired link detected for {} — upgrading", dev_name),
                                        )
                                        .await;
                                        if let Ok(conn) = connect_smart_dual(
                                            &wired_endpoints,
                                            &identity,
                                            true,
                                            qnode.as_ref(),
                                        )
                                        .await
                                        {
                                            if conn.transport().is_wired()
                                                && eng.attach_connection(conn, true, false).await.is_ok()
                                            {
                                                eng.wired_upgrade_count.fetch_add(1, Ordering::Relaxed);
                                                eng.emit_toast("success", "wired_upgraded", Some(dev_name));
                                            }
                                        }
                                    });
                                }
                            }
                        }
                    }
                }

                // 2) If disconnected and any trusted peer just became visible, wake the
                //    unified ConnectionSupervisor immediately (zero waiting for backoff timer!).
                if !snap.connected && !engine.intentional_disconnect.load(Ordering::Relaxed) {
                    let (auto_reconnect, has_trusted_online) = {
                        let cfg = engine.config.read().await;
                        let matched = peers.iter().any(|p| {
                            cfg.trusted_peers
                                .iter()
                                .any(|tp| tp.device_id == p.device_id && tp.public_key_b64 == p.public_key_b64)
                        });
                        (cfg.auto_reconnect, matched)
                    };
                    if auto_reconnect && has_trusted_online {
                        engine.reconnect_wake.notify_one();
                    }
                }
            }
        });
    }

    /// Watches local network interfaces every 2s so Wi-Fi transitions, sleep/wake recovery,
    /// and USB-C/Ethernet cable plugs immediately trigger discovery + reconnection without
    /// waiting for slow polling timers.
    fn spawn_network_watcher(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut prev_fp = interface_fingerprint();
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            interval.tick().await; // skip initial
            loop {
                interval.tick().await;
                let cur_fp = interface_fingerprint();
                if cur_fp != prev_fp {
                    prev_fp = cur_fp;
                    info!("Network interface change detected — bursting discovery & waking supervisor");
                    engine
                        .record_log("info", "Network change detected — refreshing discovery & routes")
                        .await;
                    engine.discovery.trigger_immediate_scan();
                    if let Some(p2p) = engine.current_p2p_node().await {
                        p2p.network_change().await;
                    }
                    if engine.session_snapshot.read().await.connected {
                        // Probe active link immediately so QUIC migrates cleanly or a dead TCP
                        // socket fails fast instead of waiting for the full 12s watchdog.
                        engine
                            .send_to_peer(Message::Ping {
                                seq: 0,
                                sent_at_ms: now_ms(),
                            })
                            .await;
                    } else if !engine.intentional_disconnect.load(Ordering::Relaxed) {
                        engine.reconnect_wake.notify_one();
                    }
                }
            }
        });
    }

    /// Single unified reconnection & auto-connect supervisor.
    /// Eliminates competing reconnect loops, uses indefinite capped exponential backoff
    /// (1s -> 2s -> 4s -> 8s -> 15s -> 30s), wakes immediately on network change or peer beacon,
    /// and surfaces live `reconnecting` / `reconnect_attempt` telemetry to the UI.
    fn spawn_connection_supervisor(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut attempt: u32 = 0;
            loop {
                let connected = engine.session_snapshot.read().await.connected;
                let intentional = engine.intentional_disconnect.load(Ordering::Relaxed);
                let auto_reconnect = engine.config.read().await.auto_reconnect;

                if connected || intentional || !auto_reconnect {
                    if attempt > 0 {
                        attempt = 0;
                        let mut snap = engine.session_snapshot.write().await;
                        if snap.reconnecting || snap.reconnect_attempt > 0 {
                            snap.reconnecting = false;
                            snap.reconnect_attempt = 0;
                            engine.emit_session(&snap);
                        }
                    }
                    // Sleep until woken by disconnect, discovery, or network change (with 5s fallback)
                    tokio::select! {
                        _ = engine.reconnect_wake.notified() => {}
                        _ = tokio::time::sleep(Duration::from_secs(5)) => {}
                    }
                    continue;
                }

                // Determine target peer: prefer last connected peer, otherwise any online trusted peer
                let last_pid = engine.last_peer_id_for_reconnect.read().await.clone();
                let target_peer_id = if let Some(pid) = last_pid {
                    Some(pid)
                } else {
                    let peers = engine.discovery.get_peers().await;
                    let cfg = engine.config.read().await;
                    peers
                        .iter()
                        .find(|p| {
                            cfg.trusted_peers.iter().any(|tp| {
                                tp.device_id == p.device_id && tp.public_key_b64 == p.public_key_b64
                            })
                        })
                        .map(|p| p.device_id.clone())
                };

                let Some(peer_id) = target_peer_id else {
                    if attempt > 0 {
                        attempt = 0;
                        let mut snap = engine.session_snapshot.write().await;
                        snap.reconnecting = false;
                        snap.reconnect_attempt = 0;
                        engine.emit_session(&snap);
                    }
                    tokio::select! {
                        _ = engine.reconnect_wake.notified() => {}
                        _ = tokio::time::sleep(Duration::from_secs(4)) => {}
                    }
                    continue;
                };

                // Backoff delay: 1s, 2s, 4s, 8s, 15s, 30s (capped indefinitely)
                let delay_secs: u64 = match attempt {
                    0 => 1,
                    1 => 2,
                    2 => 4,
                    3 => 8,
                    4 => 15,
                    _ => 30,
                };

                let woke_early = tokio::select! {
                    _ = engine.reconnect_wake.notified() => true,
                    _ = tokio::time::sleep(Duration::from_secs(delay_secs)) => false,
                };
                if woke_early && attempt > 1 {
                    // Network or beacon changed — reset backoff aggressiveness
                    attempt = 0;
                }

                // Re-check state after wait
                if engine.session_snapshot.read().await.connected
                    || engine.intentional_disconnect.load(Ordering::Relaxed)
                    || !engine.config.read().await.auto_reconnect
                {
                    continue;
                }

                // Guard against overlapping manual or concurrent reconnect calls
                if engine
                    .connecting_in_progress
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_err()
                {
                    continue;
                }

                attempt = attempt.saturating_add(1);
                {
                    let mut snap = engine.session_snapshot.write().await;
                    snap.reconnecting = true;
                    snap.reconnect_attempt = attempt;
                    engine.emit_session(&snap);
                }

                engine
                    .record_log(
                        "info",
                        format!("Supervisor reconnect attempt #{} for peer {}...", attempt, peer_id),
                    )
                    .await;

                // Try saved-device full cascade (Discovery -> Saved IPs -> Reverse -> Relay),
                // falling back to direct discovered peer if not yet in saved_devices.
                let res = match engine.connect_saved_device_internal(&peer_id).await {
                    Ok(snap) => Ok(snap),
                    Err(_) => engine.connect_discovered_peer_internal(&peer_id).await,
                };

                engine.connecting_in_progress.store(false, Ordering::SeqCst);

                match res {
                    Ok(snap) => {
                        attempt = 0;
                        engine.reconnect_count.fetch_add(1, Ordering::Relaxed);
                        let peer_name = snap.peer.as_ref().map(|p| p.name.clone());
                        engine.emit_toast("success", "reconnected", peer_name);
                    }
                    Err(err) => {
                        debug!("Supervisor reconnect attempt #{} failed: {}", attempt, err);
                    }
                }
            }
        });
    }

    /// Handles incoming UDP ReverseConnectRequests (sent when a peer couldn't reach our port
    /// due to an inbound firewall on Public/school Wi-Fi). Initiates an outbound QUIC/TCP
    /// connection back to the requester while ALWAYS enforcing full E2EE + 6-digit SAS PIN consent.
    fn spawn_reverse_connect_listener(self: &Arc<Self>) {
        let engine = self.clone();
        let mut rx = self.discovery.subscribe_reverse_requests();
        tauri::async_runtime::spawn(async move {
            let mut last_attempt_by_peer: HashMap<String, Instant> = HashMap::new();
            while let Ok(incoming) = rx.recv().await {
                let req = incoming.request;
                // Deduplicate bursts (sender sends 2 datagrams 200ms apart)
                if let Some(prev) = last_attempt_by_peer.get(&req.requester_device_id) {
                    if prev.elapsed() < Duration::from_secs(3) {
                        continue;
                    }
                }
                last_attempt_by_peer.insert(req.requester_device_id.clone(), Instant::now());

                // Skip if already actively connected to this exact peer
                {
                    let snap = engine.session_snapshot.read().await;
                    if snap.connected
                        && snap
                            .peer
                            .as_ref()
                            .is_some_and(|p| p.device_id == req.requester_device_id)
                    {
                        continue;
                    }
                }

                let ts = now_ms();
                let mut endpoints = Vec::new();
                let src_ip_str = incoming.source_ip.to_string();
                let src_transport = match incoming.source_ip {
                    std::net::IpAddr::V4(v4) => req
                        .endpoints
                        .iter()
                        .find(|(ip, _)| ip == &src_ip_str)
                        .map(|(_, t)| *t)
                        .unwrap_or_else(|| classify_interface("", v4)),
                    std::net::IpAddr::V6(_) => LinkTransport::Unknown,
                };
                endpoints.push(DiscoveredEndpoint {
                    ip: src_ip_str.clone(),
                    port: req.control_port,
                    transport: src_transport,
                    last_seen_ms: ts,
                    verified_reachable: true,
                });
                for (ip, tr) in req.endpoints {
                    if ip != src_ip_str {
                        endpoints.push(DiscoveredEndpoint {
                            ip,
                            port: req.control_port,
                            transport: tr,
                            last_seen_ms: ts,
                            verified_reachable: false,
                        });
                    }
                }

                let eng = engine.clone();
                let req_name = req.requester_name.clone();
                tauri::async_runtime::spawn(async move {
                    let (identity, prefer_wired) = {
                        let cfg = eng.config.read().await;
                        match cfg.identity_keypair() {
                            Ok(id) => (id, cfg.prefer_wired),
                            Err(_) => return,
                        }
                    };
                    let qnode = eng.current_quic_node().await;
                    eng.record_log(
                        "info",
                        format!(
                            "Reverse-connect requested by {} — opening outbound QUIC/TCP",
                            req_name
                        ),
                    )
                    .await;
                    match connect_smart_dual(&endpoints, &identity, prefer_wired, qnode.as_ref()).await {
                        Ok(conn) => {
                            if let Err(err) = eng.attach_connection(conn, true, true).await {
                                warn!("Reverse-connect session failed: {}", err);
                            }
                        }
                        Err(err) => {
                            warn!("Reverse-connect dial to {} failed: {}", req_name, err);
                        }
                    }
                });
            }
        });
    }

    /// Self-healing QUIC (UDP) listener on `0.0.0.0:{control_port}`.
    /// Retries binding automatically on transient startup port conflicts instead of dying permanently.
    fn spawn_quic_listener(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut retry_secs = 1u64;
            loop {
                let port = engine.config.read().await.control_port;
                let bind_addr: std::net::SocketAddr = format!("0.0.0.0:{}", port)
                    .parse()
                    .unwrap_or_else(|_| "0.0.0.0:24800".parse().unwrap());
                match QuicNode::bind(bind_addr) {
                    Ok(node) => {
                        *engine.quic_node.write().await = Some(node.clone());
                        engine.quic_listener_ok.store(true, Ordering::Relaxed);
                        info!("Cross Remote QUIC multi-stream listener bound on UDP {}", bind_addr);
                        engine
                            .record_log("info", format!("QUIC listener active on UDP {}", bind_addr))
                            .await;

                        while let Some(incoming) = node.accept().await {
                            let eng = engine.clone();
                            let n = node.clone();
                            tauri::async_runtime::spawn(async move {
                                let identity = match eng.config.read().await.identity_keypair() {
                                    Ok(id) => id,
                                    Err(_) => return,
                                };
                                match n.accept_connection(incoming, &identity).await {
                                    Ok(qconn) => {
                                        if let Err(err) = eng
                                            .attach_connection(
                                                EstablishedTransport::Quic(qconn),
                                                false,
                                                false,
                                            )
                                            .await
                                        {
                                            warn!("Incoming QUIC session ended: {}", err);
                                        }
                                    }
                                    Err(err) => {
                                        warn!("Failed incoming QUIC handshake: {}", err);
                                    }
                                }
                            });
                        }
                        engine.quic_listener_ok.store(false, Ordering::Relaxed);
                        *engine.quic_node.write().await = None;
                        retry_secs = 2;
                    }
                    Err(err) => {
                        engine.quic_listener_ok.store(false, Ordering::Relaxed);
                        warn!(
                            "Failed to bind QUIC UDP listener on {} (retrying in {}s): {}",
                            bind_addr, retry_secs, err
                        );
                        engine
                            .record_log(
                                "warn",
                                format!("QUIC UDP bind failed on {} (retry in {}s): {}", bind_addr, retry_secs, err),
                            )
                            .await;
                        tokio::time::sleep(Duration::from_secs(retry_secs)).await;
                        retry_secs = (retry_secs * 2).min(15);
                    }
                }
            }
        });
    }

    /// Self-healing TCP fallback listener on `0.0.0.0:{control_port}`.
    fn spawn_tcp_listener(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut retry_secs = 1u64;
            loop {
                let port = engine.config.read().await.control_port;
                let bind_addr = format!("0.0.0.0:{}", port);
                let listener = match TcpListener::bind(&bind_addr).await {
                    Ok(l) => {
                        engine.tcp_listener_ok.store(true, Ordering::Relaxed);
                        info!("Cross Remote TCP fallback listener bound on {}", bind_addr);
                        engine
                            .record_log("info", format!("TCP listener active on {}", bind_addr))
                            .await;
                        l
                    }
                    Err(err) => {
                        engine.tcp_listener_ok.store(false, Ordering::Relaxed);
                        error!(
                            "Failed to bind TCP listener on {} (retrying in {}s): {}",
                            bind_addr, retry_secs, err
                        );
                        engine
                            .record_log(
                                "error",
                                format!("TCP bind failed on {} (retry in {}s): {}", bind_addr, retry_secs, err),
                            )
                            .await;
                        tokio::time::sleep(Duration::from_secs(retry_secs)).await;
                        retry_secs = (retry_secs * 2).min(15);
                        continue;
                    }
                };

                loop {
                    match listener.accept().await {
                        Ok((stream, peer_addr)) => {
                            let eng = engine.clone();
                            tauri::async_runtime::spawn(async move {
                                let identity = match eng.config.read().await.identity_keypair() {
                                    Ok(id) => id,
                                    Err(_) => return,
                                };
                                match accept_encrypted(stream, peer_addr, &identity).await {
                                    Ok(conn) => {
                                        if let Err(err) = eng
                                            .attach_connection(
                                                EstablishedTransport::Tcp(conn),
                                                false,
                                                false,
                                            )
                                            .await
                                        {
                                            warn!("Incoming TCP session ended: {}", err);
                                        }
                                    }
                                    Err(err) => {
                                        warn!("Failed incoming TCP handshake from {}: {}", peer_addr, err);
                                    }
                                }
                            });
                        }
                        Err(err) => {
                            warn!("TCP accept error: {}", err);
                            tokio::time::sleep(Duration::from_millis(200)).await;
                        }
                    }
                }
            }
        });
    }

    fn spawn_input_hook_loop(self: &Arc<Self>) {
        let (sync_tx, sync_rx) = std::sync::mpsc::sync_channel::<CapturedLocalInput>(512);
        if let Err(err) = start_input_hook(
            self.input_grabbed.clone(),
            self.shortcuts_enabled.clone(),
            sync_tx,
        ) {
            warn!("Could not start OS input hook: {}", err);
            return;
        }

        let (async_tx, mut async_rx) = mpsc::channel::<CapturedLocalInput>(512);
        std::thread::Builder::new()
            .name("cross-remote-input-bridge".into())
            .spawn(move || {
                while let Ok(ev) = sync_rx.recv() {
                    if async_tx.blocking_send(ev).is_err() {
                        break;
                    }
                }
            })
            .ok();

        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            // Tracks pending macOS Han/Eng (한영 전환) tap keys (CapsLock / Right Cmd / Left Cmd)
            // so clean standalone taps trigger Windows VK_HANGUL while combos (Cmd+C, Cmd+Click)
            // and long-held Caps Lock continue to work naturally.
            let mut ime_tap_pending: Option<(LogicalKey, Instant, bool /* tainted */, bool /* deferred_down */)> = None;

            while let Some(ev) = async_rx.recv().await {
                match ev {
                    CapturedLocalInput::LocalCursorPos { x, y } => {
                        ime_tap_pending = None;
                        // Only evaluate edge switching when actively connected to a peer
                        let active_peer_id = {
                            let snap = engine.session_snapshot.read().await;
                            if snap.connected && !snap.controlling_peer {
                                snap.peer.as_ref().map(|p| p.device_id.clone())
                            } else {
                                None
                            }
                        };
                        if let Some(pid) = active_peer_id {
                            let trigger = {
                                let mut det = engine.edge_detector.lock().await;
                                det.evaluate_for_peer(&pid, x, y, Instant::now())
                            };
                            if let Some(t) = trigger {
                                engine
                                    .hand_off_cursor_to_peer(
                                        t.edge,
                                        t.edge_pos_norm,
                                        t.target_display_id,
                                    )
                                    .await;
                            }
                        }
                    }
                    CapturedLocalInput::MouseMoveRel { dx, dy } => {
                        let scale =
                            (engine.cursor_sensitivity_pct.load(Ordering::Relaxed) as f64) / 100.0;
                        engine.input_events_sent.fetch_add(1, Ordering::Relaxed);
                        engine.enqueue_mouse_move_rel(dx * scale, dy * scale).await;
                    }
                    CapturedLocalInput::MouseButton { button, pressed } => {
                        if let Some((pending_key, _, ref mut tainted, ref mut deferred_down)) =
                            ime_tap_pending
                        {
                            *tainted = true;
                            if *deferred_down {
                                *deferred_down = false;
                                let mapped = engine.map_outgoing_key(pending_key).await;
                                engine.outgoing_pressed_keys.lock().await.insert(mapped);
                                engine
                                    .send_to_peer(Message::Input(InputEvent::Key {
                                        key: mapped,
                                        pressed: true,
                                    }))
                                    .await;
                            }
                        }
                        {
                            let mut set = engine.outgoing_pressed_buttons.lock().await;
                            if pressed {
                                set.insert(button);
                            } else {
                                set.remove(&button);
                            }
                        }
                        engine.input_events_sent.fetch_add(1, Ordering::Relaxed);
                        engine
                            .send_to_peer(Message::Input(InputEvent::MouseButton {
                                button,
                                pressed,
                            }))
                            .await;
                    }
                    CapturedLocalInput::MouseScroll { dx, dy, smooth } => {
                        if let Some((_, _, ref mut tainted, _)) = ime_tap_pending {
                            *tainted = true;
                        }
                        engine.input_events_sent.fetch_add(1, Ordering::Relaxed);
                        engine
                            .send_to_peer(Message::Input(InputEvent::MouseScroll {
                                dx,
                                dy,
                                smooth,
                            }))
                            .await;
                    }
                    CapturedLocalInput::Key { key, pressed } => {
                        let peer_os = engine
                            .session_snapshot
                            .read()
                            .await
                            .peer
                            .as_ref()
                            .map(|p| p.os)
                            .unwrap_or(OsType::current());
                        let km_cfg = engine.config.read().await.smart_keymap.clone();
                        let mac_to_win =
                            OsType::current() == OsType::MacOS && peer_os == OsType::Windows;

                        if mac_to_win {
                            let is_caps_ime = key == LogicalKey::CapsLock
                                && km_cfg.ime_toggle_mode.uses_caps_lock();
                            let is_cmd_ime = (key == LogicalKey::MetaRight
                                && km_cfg.ime_toggle_mode.uses_right_cmd_tap())
                                || (key == LogicalKey::MetaLeft
                                    && km_cfg.ime_toggle_mode.uses_left_cmd_tap());

                            if is_caps_ime {
                                if pressed {
                                    if ime_tap_pending.as_ref().map(|(k, _, _, _)| *k)
                                        != Some(LogicalKey::CapsLock)
                                    {
                                        ime_tap_pending =
                                            Some((LogicalKey::CapsLock, Instant::now(), false, false));
                                    }
                                    continue;
                                } else if let Some((LogicalKey::CapsLock, started, tainted, _)) =
                                    ime_tap_pending.take()
                                {
                                    let send_key = if !tainted
                                        && started.elapsed() < Duration::from_millis(450)
                                    {
                                        LogicalKey::Raw(RAW_KEY_HANGUL)
                                    } else {
                                        LogicalKey::CapsLock
                                    };
                                    engine.input_events_sent.fetch_add(2, Ordering::Relaxed);
                                    engine
                                        .send_to_peer(Message::Input(InputEvent::Key {
                                            key: send_key,
                                            pressed: true,
                                        }))
                                        .await;
                                    engine
                                        .send_to_peer(Message::Input(InputEvent::Key {
                                            key: send_key,
                                            pressed: false,
                                        }))
                                        .await;
                                    continue;
                                }
                            } else if is_cmd_ime {
                                if pressed {
                                    // If Cmd<->Ctrl swap is ON, send Ctrl down immediately (0ms latency for Cmd+C/V!).
                                    // If swap is OFF, defer Win key down so standalone tap won't pop open Windows Start menu.
                                    let defer = !km_cfg.swap_cmd_ctrl_across_os;
                                    ime_tap_pending = Some((key, Instant::now(), false, defer));
                                    if defer {
                                        continue;
                                    }
                                } else if let Some((pending_key, started, tainted, deferred)) =
                                    ime_tap_pending.take()
                                {
                                    if pending_key == key {
                                        if !deferred {
                                            let mapped = engine.map_outgoing_key(key).await;
                                            engine.outgoing_pressed_keys.lock().await.remove(&mapped);
                                            engine.input_events_sent.fetch_add(1, Ordering::Relaxed);
                                            engine
                                                .send_to_peer(Message::Input(InputEvent::Key {
                                                    key: mapped,
                                                    pressed: false,
                                                }))
                                                .await;
                                        }
                                        if !tainted
                                            && started.elapsed() < Duration::from_millis(380)
                                        {
                                            engine.input_events_sent.fetch_add(2, Ordering::Relaxed);
                                            engine
                                                .send_to_peer(Message::Input(InputEvent::Key {
                                                    key: LogicalKey::Raw(RAW_KEY_HANGUL),
                                                    pressed: true,
                                                }))
                                                .await;
                                            engine
                                                .send_to_peer(Message::Input(InputEvent::Key {
                                                    key: LogicalKey::Raw(RAW_KEY_HANGUL),
                                                    pressed: false,
                                                }))
                                                .await;
                                        }
                                        continue;
                                    } else {
                                        // Restore unrelated pending key
                                        ime_tap_pending = Some((pending_key, started, true, deferred));
                                    }
                                }
                            } else if let Some((pending_key, _, ref mut tainted, ref mut deferred)) =
                                ime_tap_pending
                            {
                                *tainted = true;
                                if *deferred {
                                    *deferred = false;
                                    let mapped = engine.map_outgoing_key(pending_key).await;
                                    engine.outgoing_pressed_keys.lock().await.insert(mapped);
                                    engine
                                        .send_to_peer(Message::Input(InputEvent::Key {
                                            key: mapped,
                                            pressed: true,
                                        }))
                                        .await;
                                }
                            }
                        }

                        let mapped = engine.map_outgoing_key(key).await;
                        {
                            let mut set = engine.outgoing_pressed_keys.lock().await;
                            if pressed {
                                set.insert(mapped);
                            } else {
                                set.remove(&mapped);
                            }
                        }
                        engine.input_events_sent.fetch_add(1, Ordering::Relaxed);
                        engine
                            .send_to_peer(Message::Input(InputEvent::Key {
                                key: mapped,
                                pressed,
                            }))
                            .await;
                    }
                    CapturedLocalInput::EmergencyRelease => {
                        engine.reclaim_local_cursor(None).await;
                        engine.emit_toast("info", "cursor_reclaimed", None);
                    }
                    CapturedLocalInput::ToggleSwitchCursor => {
                        let snap = engine.session_snapshot.read().await.clone();
                        if !snap.connected {
                            continue;
                        }
                        if snap.controlling_peer {
                            engine.reclaim_local_cursor(None).await;
                            engine.emit_toast("info", "cursor_local", None);
                        } else {
                            let (edge, target_disp) = if let Some(peer) = &snap.peer {
                                engine
                                    .config
                                    .read()
                                    .await
                                    .placements
                                    .iter()
                                    .find(|p| p.peer_device_id == peer.device_id)
                                    .map(|p| (p.edge, p.target_display_id))
                                    .unwrap_or((EdgeDirection::Right, None))
                            } else {
                                (EdgeDirection::Right, None)
                            };
                            engine.hand_off_cursor_to_peer(edge, 0.5, target_disp).await;
                            engine.emit_toast(
                                "info",
                                "cursor_remote",
                                snap.peer.map(|p| p.name),
                            );
                        }
                    }
                    CapturedLocalInput::ToggleScreenLock => {
                        if let Ok(locked) = engine.toggle_screen_lock().await {
                            engine.emit_toast(
                                "info",
                                if locked { "screen_locked" } else { "screen_unlocked" },
                                None,
                            );
                        }
                    }
                }
            }
        });
    }

    fn spawn_clipboard_watcher(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(850));
            loop {
                interval.tick().await;
                if !engine.session_snapshot.read().await.connected {
                    continue;
                }
                if !engine.config.read().await.clipboard_sync_enabled {
                    continue;
                }

                let changed = {
                    let mut bridge = engine.clipboard_bridge.lock().await;
                    bridge.poll_change().ok().flatten()
                };

                if let Some(payload) = changed {
                    let (kind, preview) = match &payload {
                        ClipboardPayload::Text(s) => {
                            let p = s.chars().take(120).collect::<String>();
                            ("text", p)
                        }
                        ClipboardPayload::ImagePng { width, height, .. } => {
                            ("image", format!("Image {}×{} px", width, height))
                        }
                    };
                    engine.send_to_peer(Message::Clipboard(payload)).await;
                    engine.push_clipboard_history("sent", kind, preview).await;
                }
            }
        });
    }

    fn spawn_display_watcher(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            loop {
                interval.tick().await;
                let latest = list_displays();
                let changed = {
                    let mut prof = engine.local_profile.write().await;
                    if prof.displays != latest {
                        prof.displays = latest.clone();
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    engine
                        .edge_detector
                        .lock()
                        .await
                        .update_displays(latest.clone());
                    let prof_snapshot = engine.local_profile.read().await.clone();
                    let _ = engine.app.emit("profile-updated", &prof_snapshot);
                    engine
                        .record_log("info", format!("Local display layout updated ({} monitor(s))", latest.len()))
                        .await;
                    if engine.session_snapshot.read().await.connected {
                        engine
                            .send_to_peer(Message::DisplaysUpdated { displays: latest })
                            .await;
                    }
                }
            }
        });
    }

    fn spawn_auto_update_checker(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            let enabled = engine.config.read().await.auto_check_updates;
            if !enabled {
                return;
            }
            match crate::updater::check_for_updates().await {
                Ok(info) if info.update_available => {
                    info!(
                        "New Cross Remote version available: v{} (current v{})",
                        info.latest_version, info.current_version
                    );
                    let _ = engine.app.emit("update-available", &info);
                }
                Ok(_) => debug!("Cross Remote is up to date"),
                Err(err) => debug!("Background update check skipped: {}", err),
            }
        });
    }

    async fn map_outgoing_key(&self, key: LogicalKey) -> LogicalKey {
        let cfg = self.config.read().await.smart_keymap.clone();
        let peer_os = self
            .session_snapshot
            .read()
            .await
            .peer
            .as_ref()
            .map(|p| p.os)
            .unwrap_or(OsType::current());
        translate_key_for_peer(key, OsType::current(), peer_os, &cfg)
    }

    pub async fn hand_off_cursor_to_peer(
        &self,
        edge: EdgeDirection,
        edge_pos_norm: f64,
        target_display_id: Option<u32>,
    ) {
        let connected = self.session_snapshot.read().await.connected;
        if !connected {
            return;
        }
        // Anchor cursor to display center BEFORE enabling input_grabbed so the warp move
        // is never misinterpreted as a user delta.
        enter_cursor_grab();
        self.input_grabbed.store(true, Ordering::SeqCst);
        self.send_to_peer(Message::EnterScreen {
            from_edge: edge,
            edge_pos_norm,
            target_display_id,
        })
        .await;

        let mut snap = self.session_snapshot.write().await;
        snap.controlling_peer = true;
        self.emit_session(&snap);
    }

    pub async fn reclaim_local_cursor(&self, warp_to: Option<(f64, f64)>) {
        self.flush_outgoing_inputs().await;
        self.input_grabbed.store(false, Ordering::SeqCst);
        exit_cursor_grab();
        if let Some((x, y)) = warp_to {
            let _ = warp_cursor(x, y);
        }
        {
            let mut det = self.edge_detector.lock().await;
            det.set_cooldown(Duration::from_millis(300));
        }
        let mut snap = self.session_snapshot.write().await;
        snap.controlling_peer = false;
        self.emit_session(&snap);
    }

    pub async fn connect_discovered_peer(self: &Arc<Self>, device_id: &str) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        self.connect_discovered_peer_internal(device_id).await
    }

    async fn connect_discovered_peer_internal(
        self: &Arc<Self>,
        device_id: &str,
    ) -> Result<SessionSnapshot> {
        let peers = self.discovery.get_peers().await;
        let peer = peers
            .into_iter()
            .find(|p| p.device_id == device_id)
            .context("selected device is no longer online")?;

        let (identity, prefer_wired) = {
            let cfg = self.config.read().await;
            (cfg.identity_keypair()?, cfg.prefer_wired)
        };
        let qnode = self.current_quic_node().await;

        match connect_smart_dual(&peer.endpoints, &identity, prefer_wired, qnode.as_ref()).await {
            Ok(conn) => {
                self.attach_connection(conn, true, false).await?;
                Ok(self.session_snapshot.read().await.clone())
            }
            Err(direct_err) => {
                // Direct QUIC/TCP failed (common when peer's Windows Firewall blocks inbound
                // traffic on Public/school Wi-Fi). Request a reverse outbound QUIC/TCP connection
                // over LAN discovery UDP while preserving full E2EE + 6-digit SAS PIN consent.
                let target_ips: Vec<String> = peer.endpoints.iter().map(|e| e.ip.clone()).collect();
                self.record_log(
                    "warn",
                    format!(
                        "Direct QUIC/TCP to {} failed ({}); trying reverse-connect over LAN UDP",
                        peer.name, direct_err
                    ),
                )
                .await;

                if let Some(res) = self
                    .try_reverse_connect(&peer.device_id, &target_ips, Duration::from_secs(6))
                    .await
                {
                    return res;
                }

                bail!(
                    "Could not connect to {} ({}). If on school/public Wi-Fi, allow Cross Remote in Windows Firewall (Public network) or try connecting from the Windows PC.",
                    peer.name,
                    direct_err
                );
            }
        }
    }

    async fn try_reverse_connect(
        &self,
        target_device_id: &str,
        target_ips: &[String],
        arrive_timeout: Duration,
    ) -> Option<Result<SessionSnapshot>> {
        let (arrived_tx, arrived_rx) = oneshot::channel::<()>();
        let (wait_tx, wait_rx) = oneshot::channel::<Result<SessionSnapshot>>();
        *self.pending_reverse_connect.lock().await = Some(PendingReverseConnect {
            target_device_id: target_device_id.to_string(),
            started_at: Instant::now(),
            arrived_tx: Some(arrived_tx),
            connected_tx: Some(wait_tx),
        });

        let _ = self
            .discovery
            .send_reverse_connect_request(target_device_id, target_ips)
            .await;

        // Phase 1: wait for the peer's outbound reverse connection to arrive.
        // Phase 2: once arrived, allow up to 68s for 6-digit SAS PIN pairing approval.
        if tokio::time::timeout(arrive_timeout, arrived_rx)
            .await
            .is_ok()
        {
            if let Ok(Ok(res)) = tokio::time::timeout(Duration::from_secs(68), wait_rx).await {
                return Some(res);
            }
        }

        let mut guard = self.pending_reverse_connect.lock().await;
        if guard
            .as_ref()
            .is_some_and(|p| p.target_device_id == target_device_id)
        {
            *guard = None;
        }
        None
    }

    pub async fn connect_manual_ip(self: &Arc<Self>, address: &str) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        let trimmed = address.trim();
        // Smart auto-detection: if the user pasted a Global P2P ID into the direct connect box,
        // route straight through Global P2P QUIC!
        if is_valid_p2p_endpoint_id(trimmed) {
            return self.connect_p2p_id(trimmed).await;
        }
        let full_addr = if trimmed.contains(':') {
            trimmed.to_string()
        } else {
            let port = self.config.read().await.control_port;
            format!("{}:{}", trimmed, port)
        };

        let transport = full_addr
            .split(':')
            .next()
            .and_then(|ip| ip.parse::<std::net::Ipv4Addr>().ok())
            .map(|v4| classify_interface("", v4))
            .unwrap_or(LinkTransport::Unknown);

        let identity = self.config.read().await.identity_keypair()?;
        let qnode = self.current_quic_node().await;
        let conn = connect_direct_dual(
            &full_addr,
            transport,
            &identity,
            Duration::from_secs(5),
            qnode.as_ref(),
        )
        .await?;
        self.attach_connection(conn, true, false).await?;
        Ok(self.session_snapshot.read().await.clone())
    }

    /// Connects to any peer across different networks (NAT <-> NAT) using its permanent
    /// Global P2P ID (`iroh::EndpointId`) with automatic UDP hole-punching + relay fallback.
    pub async fn connect_p2p_id(self: &Arc<Self>, endpoint_id: &str) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        self.connect_p2p_id_internal(endpoint_id).await
    }

    async fn connect_p2p_id_internal(
        self: &Arc<Self>,
        endpoint_id: &str,
    ) -> Result<SessionSnapshot> {
        let trimmed = endpoint_id.trim();
        if trimmed == self.local_p2p_id {
            bail!("Cannot connect to this computer itself");
        }
        let p2p = self
            .current_p2p_node()
            .await
            .context("Global P2P is disabled or still initializing")?;
        let identity = self.config.read().await.identity_keypair()?;
        self.record_log("info", format!("Dialing Global P2P ID {}...", &trimmed[..trimmed.len().min(10)]))
            .await;
        let conn = p2p
            .connect_by_id(trimmed, &identity, Duration::from_secs(14))
            .await?;
        self.attach_connection(EstablishedTransport::Iroh(conn), true, false)
            .await?;
        Ok(self.session_snapshot.read().await.clone())
    }

    pub async fn connect_via_relay_code(
        self: &Arc<Self>,
        relay_addr: &str,
        room_code: &str,
    ) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        let identity = self.config.read().await.identity_keypair()?;
        let conn = connect_via_relay(relay_addr, room_code, false, &identity).await?;
        self.attach_connection(EstablishedTransport::Tcp(conn), true, false)
            .await?;
        let snap = self.session_snapshot.read().await.clone();
        if let Some(peer) = &snap.peer {
            let mut cfg = self.config.write().await;
            if let Some(sd) = cfg.saved_devices.iter_mut().find(|d| d.id == peer.device_id) {
                sd.relay_server = Some(relay_addr.trim().to_string());
                sd.relay_room_code = Some(room_code.trim().to_uppercase());
                let _ = cfg.save();
                let _ = self.app.emit("config-updated", &*cfg);
            }
        }
        Ok(snap)
    }

    pub async fn save_device(&self, mut device: SavedDevice) -> Result<AppConfig> {
        if device.id.trim().is_empty() {
            device.id = Uuid::new_v4().to_string();
        }
        device.addresses = device
            .addresses
            .into_iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect();
        device.p2p_endpoint_id = device
            .p2p_endpoint_id
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        let updated = {
            let mut cfg = self.config.write().await;
            cfg.saved_devices.retain(|d| d.id != device.id);
            cfg.saved_devices.insert(0, device);
            cfg.save()?;
            cfg.clone()
        };
        let _ = self.app.emit("config-updated", &updated);
        self.sync_discovery_probe_targets().await;
        Ok(updated)
    }

    pub async fn remove_saved_device(&self, id: &str) -> Result<AppConfig> {
        let updated = {
            let mut cfg = self.config.write().await;
            cfg.remove_saved_device(id);
            cfg.save()?;
            cfg.clone()
        };
        let _ = self.app.emit("config-updated", &updated);
        self.sync_discovery_probe_targets().await;
        Ok(updated)
    }

    pub async fn connect_saved_device(self: &Arc<Self>, id: &str) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        self.connect_saved_device_internal(id).await
    }

    async fn connect_saved_device_internal(self: &Arc<Self>, id: &str) -> Result<SessionSnapshot> {
        let saved = self
            .config
            .read()
            .await
            .saved_devices
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .context("saved device not found")?;

        // 1) If peer is currently discovered online, use fresh verified endpoints (QUIC -> TCP -> Reverse)
        let peers = self.discovery.get_peers().await;
        if peers.iter().any(|p| p.device_id == saved.id) {
            if let Ok(snap) = self.connect_discovered_peer_internal(&saved.id).await {
                return Ok(snap);
            }
        }

        let (identity, prefer_wired, default_port) = {
            let cfg = self.config.read().await;
            (cfg.identity_keypair()?, cfg.prefer_wired, cfg.control_port)
        };
        let qnode = self.current_quic_node().await;

        let mut endpoints: Vec<DiscoveredEndpoint> = Vec::new();
        let mut saved_ips: Vec<String> = Vec::new();
        for raw in &saved.addresses {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with("relay://") {
                continue;
            }
            let (ip, port) = if let Some((host, p)) = trimmed.rsplit_once(':') {
                (host.to_string(), p.parse::<u16>().unwrap_or(default_port))
            } else {
                (trimmed.to_string(), default_port)
            };
            let transport = ip
                .parse::<std::net::Ipv4Addr>()
                .map(|v4| classify_interface("", v4))
                .unwrap_or(LinkTransport::Unknown);
            saved_ips.push(ip.clone());
            endpoints.push(DiscoveredEndpoint {
                ip,
                port,
                transport,
                last_seen_ms: now_ms(),
                verified_reachable: false,
            });
        }

        // 2) Try saved LAN/USB/VPN IPs directly (QUIC primary + TCP fallback)
        let mut last_err: Option<anyhow::Error> = None;
        if !endpoints.is_empty() {
            match connect_smart_dual(&endpoints, &identity, prefer_wired, qnode.as_ref()).await {
                Ok(conn) => {
                    self.attach_connection(conn, true, false).await?;
                    return Ok(self.session_snapshot.read().await.clone());
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }

            // 3) Unicast UDP reverse-connect fallback to saved IPs (works across routed VLAN/VPN
            //    or broadcast-blocked Wi-Fi even if the peer wasn't discovered via broadcast!)
            if let Some(Ok(snap)) = self
                .try_reverse_connect(&saved.id, &saved_ips, Duration::from_secs(2))
                .await
            {
                return Ok(snap);
            }
        }

        // 4) Global P2P QUIC (iroh: works across completely different networks with 1 click!)
        if let Some(p2p_id) = saved.p2p_endpoint_id.as_deref() {
            if !p2p_id.trim().is_empty() && self.current_p2p_node().await.is_some() {
                match self.connect_p2p_id_internal(p2p_id).await {
                    Ok(snap) => return Ok(snap),
                    Err(err) => {
                        last_err = Some(err);
                    }
                }
            }
        }

        // 5) Legacy self-hosted TCP Cloud Relay fallback
        if let (Some(relay_addr), Some(room_code)) =
            (saved.relay_server.as_deref(), saved.relay_room_code.as_deref())
        {
            if !relay_addr.trim().is_empty() && !room_code.trim().is_empty() {
                return self.connect_via_relay_code(relay_addr, room_code).await;
            }
        }

        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("device is offline or unreachable")))
    }

    /// Persistent Always-On Relay Host supervisor:
    /// Keeps the host registered on the relay server across disconnects, idle expirations,
    /// and relay restarts until the user explicitly calls `stop_relay_hosting()`.
    pub async fn start_relay_hosting(self: &Arc<Self>) -> Result<()> {
        self.stop_relay_hosting().await;
        let (relay_addr, room_code, identity) = {
            let cfg = self.config.read().await;
            (
                cfg.relay_server_addr.clone(),
                cfg.relay_room_code.clone(),
                cfg.identity_keypair()?,
            )
        };

        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        *self.relay_host_stop.lock().await = Some(stop_tx);
        {
            let mut snap = self.session_snapshot.write().await;
            snap.relay_hosting = true;
            self.emit_session(&snap);
        }

        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut backoff_secs = 2u64;
            loop {
                if stop_rx.try_recv().is_ok() {
                    info!("Relay persistent host cancelled");
                    break;
                }

                // Wait quietly while an active session is already connected
                if engine.session_snapshot.read().await.connected {
                    tokio::select! {
                        _ = &mut stop_rx => {
                            info!("Relay persistent host cancelled");
                            break;
                        }
                        _ = tokio::time::sleep(Duration::from_secs(2)) => continue,
                    }
                }

                // Refresh relay_addr & room_code dynamically in case user updated settings
                let (cur_relay_addr, cur_room_code) = {
                    let cfg = engine.config.read().await;
                    (
                        if cfg.relay_server_addr.trim().is_empty() {
                            relay_addr.clone()
                        } else {
                            cfg.relay_server_addr.clone()
                        },
                        if cfg.relay_room_code.trim().is_empty() {
                            room_code.clone()
                        } else {
                            cfg.relay_room_code.clone()
                        },
                    )
                };

                engine
                    .record_log(
                        "info",
                        format!("Relay host waiting on {} (room {})", cur_relay_addr, cur_room_code),
                    )
                    .await;

                tokio::select! {
                    _ = &mut stop_rx => {
                        info!("Relay persistent host cancelled");
                        break;
                    }
                    res = connect_via_relay(&cur_relay_addr, &cur_room_code, true, &identity) => {
                        match res {
                            Ok(conn) => {
                                backoff_secs = 2;
                                if let Err(err) = engine
                                    .attach_connection(EstablishedTransport::Tcp(conn), false, false)
                                    .await
                                {
                                    warn!("Relay hosted session failed: {}", err);
                                }
                                // Brief pause before re-registering room once session ends
                                tokio::select! {
                                    _ = &mut stop_rx => break,
                                    _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                                }
                            }
                            Err(err) => {
                                warn!("Relay host error (retrying in {}s): {}", backoff_secs, err);
                                engine
                                    .record_log("warn", format!("Relay host retry in {}s: {}", backoff_secs, err))
                                    .await;
                                tokio::select! {
                                    _ = &mut stop_rx => break,
                                    _ = tokio::time::sleep(Duration::from_secs(backoff_secs)) => {}
                                }
                                backoff_secs = (backoff_secs * 2).min(20);
                            }
                        }
                    }
                }
            }
            let mut snap = engine.session_snapshot.write().await;
            snap.relay_hosting = false;
            engine.emit_session(&snap);
        });

        Ok(())
    }

    pub async fn stop_relay_hosting(&self) {
        if let Some(tx) = self.relay_host_stop.lock().await.take() {
            let _ = tx.send(());
        }
        let mut snap = self.session_snapshot.write().await;
        snap.relay_hosting = false;
        self.emit_session(&snap);
    }

    pub async fn respond_pairing(&self, request_id: &str, accepted: bool) -> Result<()> {
        let tx = self.pending_pairings.lock().await.remove(request_id);
        if let Some(sender) = tx {
            let _ = sender.send(accepted);
        }
        Ok(())
    }

    async fn teardown_current_session(&self) {
        if let Some(mut handle) = self.active_session.lock().await.take() {
            if let Some(stop) = handle.shutdown_tx.take() {
                let _ = stop.send(());
            }
        }
        self.stop_screen_streaming_loop().await;
        self.flush_injected_inputs().await;
        self.reclaim_local_cursor(None).await;
    }

    fn attach_connection<'a>(
        self: &'a Arc<Self>,
        conn: EstablishedTransport,
        is_initiator: bool,
        is_reverse_dial: bool,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
        let protocol = conn.protocol();
        let (
            mut read_half,
            mut write_half,
            mut enc_tx,
            mut enc_rx,
            sas_pin,
            peer_pub_b64,
            remote_addr,
            mut transport,
            incoming_p2p_endpoint_id,
            quic_extras,
        ): (
            Box<dyn tokio::io::AsyncRead + Unpin + Send>,
            Box<dyn tokio::io::AsyncWrite + Unpin + Send>,
            cross_remote_core::crypto::EncryptedSender,
            cross_remote_core::crypto::EncryptedReceiver,
            String,
            String,
            String,
            LinkTransport,
            Option<String>,
            Option<(
                MultiStreamConn,
                Box<dyn tokio::io::AsyncWrite + Unpin + Send>,
                Box<dyn tokio::io::AsyncRead + Unpin + Send>,
                cross_remote_core::crypto::EncryptedSender,
                cross_remote_core::crypto::EncryptedReceiver,
                cross_remote_core::crypto::MediaEncryptor,
                cross_remote_core::crypto::MediaDecryptor,
            )>,
        ) = match conn {
            EstablishedTransport::Quic(q) => {
                let (bulk_tx_c, bulk_rx_c) = q.cipher.derive_bulk_pair()?;
                let (media_enc, media_dec) = q.cipher.derive_media_pair()?;
                let (c_tx, c_rx, sas, pk) = q.cipher.split();
                (
                    Box::new(q.control_recv),
                    Box::new(q.control_send),
                    c_tx,
                    c_rx,
                    sas,
                    pk,
                    q.remote_addr,
                    q.transport,
                    None,
                    Some((
                        MultiStreamConn::Quinn(q.connection),
                        Box::new(q.bulk_send),
                        Box::new(q.bulk_recv),
                        bulk_tx_c,
                        bulk_rx_c,
                        media_enc,
                        media_dec,
                    )),
                )
            }
            EstablishedTransport::Iroh(i) => {
                let (bulk_tx_c, bulk_rx_c) = i.cipher.derive_bulk_pair()?;
                let (media_enc, media_dec) = i.cipher.derive_media_pair()?;
                let (c_tx, c_rx, sas, pk) = i.cipher.split();
                let remote_p2p = i.remote_endpoint_id.clone();
                (
                    Box::new(i.control_recv),
                    Box::new(i.control_send),
                    c_tx,
                    c_rx,
                    sas,
                    pk,
                    i.remote_addr,
                    i.transport,
                    Some(remote_p2p),
                    Some((
                        MultiStreamConn::Iroh(i.connection),
                        Box::new(i.bulk_send),
                        Box::new(i.bulk_recv),
                        bulk_tx_c,
                        bulk_rx_c,
                        media_enc,
                        media_dec,
                    )),
                )
            }
            EstablishedTransport::Tcp(t) => {
                let (c_tx, c_rx, sas, pk) = t.cipher.split();
                let (r, w) = t.stream.into_split();
                (
                    Box::new(r),
                    Box::new(w),
                    c_tx,
                    c_rx,
                    sas,
                    pk,
                    t.remote_addr,
                    t.transport,
                    None,
                    None,
                )
            }
        };

        let my_profile = {
            let mut p = self.local_profile.write().await;
            p.displays = list_displays();
            p.clone()
        };

        // Check trust by authenticated X25519 static public key BEFORE sending Hello so
        // BOTH sides report honest `trusted_already` (eliminates one-way trust 65s deadlock!).
        let local_trusted_by_key = self
            .config
            .read()
            .await
            .is_public_key_trusted(&peer_pub_b64);

        let (peer_profile, peer_link_transport, peer_trusted_already) = if is_initiator {
            tokio::time::timeout(
                Duration::from_secs(5),
                enc_tx.send(
                    &mut write_half,
                    &Message::Hello {
                        profile: my_profile.clone(),
                        trusted_already: local_trusted_by_key,
                        link_transport: transport,
                    },
                ),
            )
            .await
            .context("Hello send timed out")??;
            match tokio::time::timeout(Duration::from_secs(5), enc_rx.recv(&mut read_half))
                .await
                .context("Hello recv timed out")??
            {
                Message::Hello {
                    profile,
                    trusted_already,
                    link_transport,
                } => (profile, link_transport, trusted_already),
                other => bail!("expected Hello from peer, got {:?}", other),
            }
        } else {
            let (incoming, incoming_transport, incoming_trusted) =
                match tokio::time::timeout(Duration::from_secs(5), enc_rx.recv(&mut read_half))
                    .await
                    .context("Hello recv timed out")??
                {
                    Message::Hello {
                        profile,
                        trusted_already,
                        link_transport,
                    } => (profile, link_transport, trusted_already),
                    other => bail!("expected Hello from initiator, got {:?}", other),
                };
            let local_trusted_exact = self
                .config
                .read()
                .await
                .is_peer_trusted(&incoming.device_id, &peer_pub_b64);
            tokio::time::timeout(
                Duration::from_secs(5),
                enc_tx.send(
                    &mut write_half,
                    &Message::Hello {
                        profile: my_profile.clone(),
                        trusted_already: local_trusted_exact,
                        link_transport: transport,
                    },
                ),
            )
            .await
            .context("Hello reply timed out")??;
            (incoming, incoming_transport, incoming_trusted)
        };

        if transport == LinkTransport::Unknown && peer_link_transport != LinkTransport::Unknown {
            transport = peer_link_transport;
        }

        // Check whether this incoming connection answers a ReverseConnectRequest we sent
        let mut reverse_connected_tx: Option<oneshot::Sender<Result<SessionSnapshot>>> = None;
        if !is_initiator {
            let mut guard = self.pending_reverse_connect.lock().await;
            if let Some(pending) = guard.as_mut() {
                if pending.target_device_id == peer_profile.device_id
                    && pending.started_at.elapsed() < Duration::from_secs(15)
                {
                    if let Some(arrived) = pending.arrived_tx.take() {
                        let _ = arrived.send(());
                    }
                    reverse_connected_tx = pending.connected_tx.take();
                    *guard = None;
                }
            }
        }

        if peer_profile.device_id == my_profile.device_id {
            bail!("Cannot connect to this computer itself");
        }

        if peer_profile.protocol_version < MIN_COMPATIBLE_PROTOCOL_VERSION
            || peer_profile.protocol_version > PROTOCOL_VERSION
        {
            let err_msg = format!(
                "App version mismatch (local protocol v{}, {} uses v{}). Please update Cross Remote to the latest version on both computers.",
                PROTOCOL_VERSION,
                peer_profile.name,
                peer_profile.protocol_version
            );
            if let Some(tx) = reverse_connected_tx.take() {
                let _ = tx.send(Err(anyhow::anyhow!("{}", err_msg)));
            }
            bail!("{}", err_msg);
        }

        let already_trusted = self
            .config
            .read()
            .await
            .is_peer_trusted(&peer_profile.device_id, &peer_pub_b64);

        let local_approves_default = if is_reverse_dial {
            true
        } else if reverse_connected_tx.is_some() {
            false
        } else {
            !is_initiator
        };

        let pairing_action = resolve_pairing_action(
            already_trusted,
            peer_trusted_already,
            peer_profile.protocol_version,
            local_approves_default,
        );

        match pairing_action {
            PairingAction::NoPairingNeeded => {}
            PairingAction::PromptLocal => {
                let request_id = Uuid::new_v4().to_string();
                let (decision_tx, decision_rx) = oneshot::channel::<bool>();
                self.pending_pairings
                    .lock()
                    .await
                    .insert(request_id.clone(), decision_tx);

                let prompt = PairingPrompt {
                    request_id: request_id.clone(),
                    peer_name: peer_profile.name.clone(),
                    peer_os: peer_profile.os,
                    peer_device_id: peer_profile.device_id.clone(),
                    remote_addr: remote_addr.clone(),
                    transport,
                    sas_pin: sas_pin.clone(),
                };
                let _ = self.app.emit("pairing-request", &prompt);

                let approved = tokio::time::timeout(Duration::from_secs(60), decision_rx)
                    .await
                    .ok()
                    .and_then(|r| r.ok())
                    .unwrap_or(false);

                enc_tx
                    .send(
                        &mut write_half,
                        &Message::PairDecision {
                            accepted: approved,
                            pin_confirmed: sas_pin.clone(),
                        },
                    )
                    .await?;

                if !approved {
                    bail!("pairing declined by local user");
                }
            }
            PairingAction::WaitForPeer => {
                let _ = self.app.emit(
                    "pairing-outbound-pin",
                    serde_json::json!({
                        "peer_name": peer_profile.name,
                        "sas_pin": sas_pin,
                    }),
                );
                let decision =
                    tokio::time::timeout(Duration::from_secs(65), enc_rx.recv(&mut read_half))
                        .await;
                match decision {
                    Ok(Ok(Message::PairDecision { accepted: true, .. })) => {}
                    Ok(Ok(Message::PairDecision {
                        accepted: false, ..
                    })) => {
                        if let Some(tx) = reverse_connected_tx.take() {
                            let _ = tx.send(Err(anyhow::anyhow!("peer declined pairing request")));
                        }
                        bail!("peer declined pairing request");
                    }
                    _ => {
                        if let Some(tx) = reverse_connected_tx.take() {
                            let _ = tx.send(Err(anyhow::anyhow!("pairing confirmation timed out")));
                        }
                        bail!("pairing confirmation timed out");
                    }
                }
            }
        }

        if !already_trusted {
            let mut cfg = self.config.write().await;
            cfg.trust_peer(TrustedPeer {
                device_id: peer_profile.device_id.clone(),
                name: peer_profile.name.clone(),
                os: peer_profile.os,
                public_key_b64: peer_pub_b64.clone(),
                added_at_ms: now_ms(),
                last_known_ips: vec![remote_addr.clone()],
            });
            if !cfg
                .placements
                .iter()
                .any(|p| p.peer_device_id == peer_profile.device_id)
            {
                let primary_peer_disp = peer_profile
                    .displays
                    .iter()
                    .find(|d| d.is_primary)
                    .or_else(|| peer_profile.displays.first())
                    .map(|d| d.id);
                cfg.placements.push(PeerPlacement {
                    peer_device_id: peer_profile.device_id.clone(),
                    edge: EdgeDirection::Right,
                    offset_ratio: 0.0,
                    local_display_id: None,
                    target_display_id: primary_peer_disp,
                });
            }
            let placements_clone = cfg.placements.clone();
            let _ = cfg.save();
            drop(cfg);

            self.edge_detector
                .lock()
                .await
                .update_placements(placements_clone);
        } else {
            let mut cfg = self.config.write().await;
            if !cfg
                .placements
                .iter()
                .any(|p| p.peer_device_id == peer_profile.device_id)
            {
                let primary_peer_disp = peer_profile
                    .displays
                    .iter()
                    .find(|d| d.is_primary)
                    .or_else(|| peer_profile.displays.first())
                    .map(|d| d.id);
                cfg.placements.push(PeerPlacement {
                    peer_device_id: peer_profile.device_id.clone(),
                    edge: EdgeDirection::Right,
                    offset_ratio: 0.0,
                    local_display_id: None,
                    target_display_id: primary_peer_disp,
                });
                let placements_clone = cfg.placements.clone();
                let _ = cfg.save();
                drop(cfg);
                self.edge_detector
                    .lock()
                    .await
                    .update_placements(placements_clone);
            }
        }

        // Critical serialized commit section: glare tie-breaker + teardown + atomic session swap!
        let _attach_guard = self.session_attach_lock.lock().await;
        let mut upgraded_from_relay = false;
        {
            let active_guard = self.active_session.lock().await;
            if let Some(existing) = active_guard.as_ref() {
                let decision = decide_session_replacement(
                    &existing.peer_device_id,
                    &peer_profile.device_id,
                    existing.transport,
                    existing.protocol,
                    existing.is_initiator,
                    existing.established_at.elapsed().as_millis() as u64,
                    transport,
                    protocol,
                    is_initiator,
                    &my_profile.device_id,
                );
                match decision {
                    SessionReplaceDecision::RejectGlareDuplicate => {
                        info!(
                            "Closing duplicate/glare {:?}/{} link for {} (keeping existing {:?}/{})",
                            transport,
                            protocol.label(),
                            peer_profile.name,
                            existing.transport,
                            existing.protocol.label()
                        );
                        self.record_log(
                            "info",
                            format!(
                                "Resolved simultaneous connect for {} — kept existing {}/{}",
                                peer_profile.name,
                                existing.transport.label(),
                                existing.protocol.label()
                            ),
                        )
                        .await;
                        if let Some((qconn, _, _, _, _, _, _)) = quic_extras {
                            qconn.close(b"glare-duplicate");
                        }
                        if let Some(tx) = reverse_connected_tx.take() {
                            let snap = self.session_snapshot.read().await.clone();
                            let _ = tx.send(Ok(snap));
                        }
                        return Ok(());
                    }
                    SessionReplaceDecision::ReplaceUpgrade => {
                        if existing.transport == LinkTransport::Relay
                            && transport != LinkTransport::Relay
                        {
                            upgraded_from_relay = true;
                        }
                    }
                    SessionReplaceDecision::ReplaceNormal => {}
                }
            }
        }

        // Only tear down the previous session AFTER E2EE, pairing, AND glare resolution succeed!
        self.teardown_current_session().await;

        // Clean up any legacy phantom "default-peer" placement entries
        {
            let mut cfg = self.config.write().await;
            let before = cfg.placements.len();
            cfg.placements.retain(|p| p.peer_device_id != "default-peer");
            if cfg.placements.len() != before {
                let placements_clone = cfg.placements.clone();
                let _ = cfg.save();
                drop(cfg);
                self.edge_detector
                    .lock()
                    .await
                    .update_placements(placements_clone);
            }
        }

        // Auto-save connected peer in Saved Devices
        {
            let mut addrs = Vec::new();
            if !remote_addr.starts_with("relay://") && !remote_addr.starts_with("p2p://") {
                addrs.push(remote_addr.clone());
            }
            if let Some(disc) = self
                .discovery
                .get_peers()
                .await
                .into_iter()
                .find(|p| p.device_id == peer_profile.device_id)
            {
                for ep in disc.endpoints {
                    let full = format!("{}:{}", ep.ip, ep.port);
                    if !addrs.contains(&full) {
                        addrs.push(full);
                    }
                }
            }
            let updated_cfg = {
                let mut cfg = self.config.write().await;
                let existing_name = cfg
                    .saved_devices
                    .iter()
                    .find(|d| d.id == peer_profile.device_id)
                    .map(|d| d.name.clone());
                let existing_pinned = cfg
                    .saved_devices
                    .iter()
                    .find(|d| d.id == peer_profile.device_id)
                    .map(|d| d.pinned)
                    .unwrap_or(false);
                cfg.upsert_saved_device(SavedDevice {
                    id: peer_profile.device_id.clone(),
                    name: existing_name.unwrap_or_else(|| peer_profile.name.clone()),
                    os: peer_profile.os,
                    addresses: addrs,
                    p2p_endpoint_id: incoming_p2p_endpoint_id.clone(),
                    relay_server: None,
                    relay_room_code: None,
                    public_key_b64: Some(peer_pub_b64.clone()),
                    pinned: existing_pinned,
                    last_connected_ms: now_ms(),
                    remote_overrides: None,
                });
                let _ = cfg.save();
                cfg.clone()
            };
            let _ = self.app.emit("config-updated", &updated_cfg);
        }
        self.sync_discovery_probe_targets().await;

        *self.last_peer_id_for_reconnect.write().await = Some(peer_profile.device_id.clone());
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        self.discovery.set_low_power_mode(true);
        self.last_rtt_sample_ms.store(0, Ordering::Relaxed);
        self.ewma_jitter_x16.store(0, Ordering::Relaxed);

        self.record_log(
            "info",
            format!(
                "Connected ({}) to {} via {} ({})",
                protocol.label(),
                peer_profile.name,
                transport.label(),
                remote_addr
            ),
        )
        .await;

        if upgraded_from_relay {
            self.p2p_upgrade_count.fetch_add(1, Ordering::Relaxed);
            self.emit_toast("success", "p2p_upgraded", Some(peer_profile.name.clone()));
        }

        // Multi-tier priority lanes:
        // - QUIC: Control Bi-Stream (Heartbeat > Control/Input > Mouse), Isolated Bulk Bi-Stream
        //   (Files & large images), Per-Frame Media Uni-Streams (zero HoL blocking!)
        // - TCP Fallback: Hardened single-stream writer (Heartbeat > Control/Input > Mouse > Bulk > Video)
        //   with 256 KiB SO_SNDBUF + 5s write timeout.
        let session_id = self.next_session_id.fetch_add(1, Ordering::SeqCst);
        let (ping_tx, mut ping_rx) = mpsc::channel::<Message>(32);
        let (msg_tx, mut msg_rx) = mpsc::channel::<Message>(256);
        let (bulk_tx, mut bulk_rx) = mpsc::channel::<Message>(128);
        let pending_mouse_delta = Arc::new(std::sync::Mutex::new((0.0f64, 0.0f64)));
        let mouse_notify = Arc::new(Notify::new());
        let latest_frame = Arc::new(Mutex::new(None::<ScreenFrame>));
        let frame_notify = Arc::new(Notify::new());
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

        *self.active_session.lock().await = Some(ActiveSessionHandle {
            session_id,
            peer_device_id: peer_profile.device_id.clone(),
            established_at: Instant::now(),
            transport,
            protocol,
            is_initiator,
            tx: msg_tx.clone(),
            bulk_tx: bulk_tx.clone(),
            pending_mouse_delta: pending_mouse_delta.clone(),
            mouse_notify: mouse_notify.clone(),
            latest_frame: latest_frame.clone(),
            frame_notify: frame_notify.clone(),
            shutdown_tx: Some(shutdown_tx),
        });

        let snapshot_clone = {
            let mut snap = self.session_snapshot.write().await;
            snap.connected = true;
            snap.peer = Some(peer_profile.clone());
            snap.remote_addr = Some(remote_addr.clone());
            snap.transport = Some(transport);
            snap.transport_protocol = Some(protocol);
            snap.transport_label = format!("{} ({})", transport.label(), protocol.label());
            snap.is_wired = transport.is_wired();
            snap.rtt_ms = None;
            snap.jitter_ms = None;
            snap.link_quality = None;
            snap.sas_pin = Some(sas_pin);
            snap.controlling_peer = false;
            snap.peer_controlling_us = false;
            snap.remote_desktop_active = false;
            snap.reconnecting = false;
            snap.reconnect_attempt = 0;
            self.emit_session(&snap);
            snap.clone()
        };

        drop(_attach_guard);

        if let Some(tx) = reverse_connected_tx.take() {
            let _ = tx.send(Ok(snapshot_clone));
        }

        let is_logical_initiator = if is_reverse_dial {
            false
        } else {
            is_initiator
        };
        if is_logical_initiator {
            let placement_opt = self
                .config
                .read()
                .await
                .placements
                .iter()
                .find(|p| p.peer_device_id == peer_profile.device_id)
                .cloned();
            if let Some(p) = placement_opt {
                let _ = msg_tx
                    .send(Message::LayoutSync {
                        edge: p.edge,
                        offset_ratio: p.offset_ratio,
                        sender_display_id: p.local_display_id,
                        receiver_display_id: p.target_display_id,
                        sender_displays: my_profile.displays.clone(),
                    })
                    .await;
            }
        }

        // Share our permanent Global P2P ID with v4+ peers so both devices automatically
        // remember each other for 1-click cross-network WAN reconnection later!
        if peer_profile.protocol_version >= 4 {
            let _ = msg_tx
                .send(Message::P2pIdentity {
                    endpoint_id: self.local_p2p_id.clone(),
                })
                .await;
        }

        // Seamless Remote Desktop auto-resume: if the user had Remote Desktop open for this
        // peer before an unexpected drop or Wired/P2P hot-upgrade, restore streaming immediately!
        {
            let desired_opt = self.desired_remote_video.read().await.clone();
            if let Some((desired_pid, desired_cfg)) = desired_opt {
                if desired_pid == peer_profile.device_id {
                    let _ = msg_tx.send(Message::StartRemoteDesktop(desired_cfg)).await;
                    let mut snap = self.session_snapshot.write().await;
                    snap.remote_desktop_active = true;
                    self.emit_session(&snap);
                    self.record_log("info", "Auto-resumed Remote Desktop stream on reconnected session")
                        .await;
                }
            }
        }

        // Reset session traffic counters on new session
        self.bytes_sent.store(0, Ordering::Relaxed);
        self.bytes_recv.store(0, Ordering::Relaxed);
        self.tx_bytes_per_sec.store(0, Ordering::Relaxed);
        self.rx_bytes_per_sec.store(0, Ordering::Relaxed);
        self.refresh_tray_now().await;

        // Shared Heartbeat + 12s dead-peer watchdog
        let last_pong_ms = Arc::new(AtomicU64::new(now_ms()));
        let (watchdog_tx, mut watchdog_rx) = oneshot::channel::<()>();
        let hb_ping_tx = ping_tx.clone();
        let ping_pong_ref = last_pong_ms.clone();
        let ping_handle = tauri::async_runtime::spawn(async move {
            let mut seq = 0u64;
            let mut interval = tokio::time::interval(Duration::from_millis(2500));
            loop {
                interval.tick().await;
                let silent_ms = now_ms().saturating_sub(ping_pong_ref.load(Ordering::Relaxed));
                if silent_ms > 12_000 {
                    warn!(
                        "Peer heartbeat timed out ({}ms silent) — closing dead session",
                        silent_ms
                    );
                    let _ = watchdog_tx.send(());
                    break;
                }
                seq += 1;
                if hb_ping_tx
                    .send(Message::Ping {
                        seq,
                        sent_at_ms: now_ms(),
                    })
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });

        let mut sibling_handles: Vec<tauri::async_runtime::JoinHandle<()>> = vec![ping_handle];
        let mut quic_conn_for_close: Option<MultiStreamConn> = None;
        let writer_failed = Arc::new(Notify::new());

        if let Some((
            qconn,
            mut bulk_send,
            mut bulk_recv,
            mut bulk_enc_tx,
            mut bulk_enc_rx,
            media_enc,
            media_dec,
        )) = quic_extras
        {
            quic_conn_for_close = Some(qconn.clone());

            // 1) QUIC Control/Input Writer (completely isolated from Bulk & Video!)
            let writer_mouse_delta = pending_mouse_delta.clone();
            let writer_mouse_notify = mouse_notify.clone();
            let writer_bytes_sent = self.bytes_sent.clone();
            let wf_ctrl = writer_failed.clone();
            sibling_handles.push(tauri::async_runtime::spawn(async move {
                loop {
                    tokio::select! {
                        biased;
                        maybe_ping = ping_rx.recv() => {
                            let Some(msg) = maybe_ping else { break };
                            match tokio::time::timeout(
                                Duration::from_secs(5),
                                enc_tx.send_counted(&mut write_half, &msg),
                            ).await {
                                Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                _ => { wf_ctrl.notify_one(); break; }
                            }
                        }
                        maybe_msg = msg_rx.recv() => {
                            let Some(msg) = maybe_msg else { break };
                            if matches!(
                                msg,
                                Message::Input(InputEvent::MouseButton { .. })
                                    | Message::Input(InputEvent::MouseScroll { .. })
                                    | Message::LeaveScreen { .. }
                            ) {
                                let (dx, dy) = {
                                    let mut d = writer_mouse_delta.lock().unwrap_or_else(|e| e.into_inner());
                                    let vals = *d;
                                    *d = (0.0, 0.0);
                                    vals
                                };
                                if dx != 0.0 || dy != 0.0 {
                                    match tokio::time::timeout(
                                        Duration::from_secs(5),
                                        enc_tx.send_counted(
                                            &mut write_half,
                                            &Message::Input(InputEvent::MouseMoveRel { dx, dy }),
                                        ),
                                    ).await {
                                        Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                        _ => { wf_ctrl.notify_one(); break; }
                                    }
                                }
                            }
                            match tokio::time::timeout(
                                Duration::from_secs(5),
                                enc_tx.send_counted(&mut write_half, &msg),
                            ).await {
                                Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                _ => { wf_ctrl.notify_one(); break; }
                            }
                        }
                        _ = writer_mouse_notify.notified() => {
                            let (dx, dy) = {
                                let mut d = writer_mouse_delta.lock().unwrap_or_else(|e| e.into_inner());
                                let vals = *d;
                                *d = (0.0, 0.0);
                                vals
                            };
                            if dx != 0.0 || dy != 0.0 {
                                match tokio::time::timeout(
                                    Duration::from_secs(5),
                                    enc_tx.send_counted(
                                        &mut write_half,
                                        &Message::Input(InputEvent::MouseMoveRel { dx, dy }),
                                    ),
                                ).await {
                                    Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                    _ => { wf_ctrl.notify_one(); break; }
                                }
                            }
                        }
                    }
                }
            }));

            // 2) QUIC Bulk Writer (dedicated stream for Files & large Clipboard PNGs)
            let bulk_bytes_sent = self.bytes_sent.clone();
            sibling_handles.push(tauri::async_runtime::spawn(async move {
                while let Some(msg) = bulk_rx.recv().await {
                    match tokio::time::timeout(
                        Duration::from_secs(15),
                        bulk_enc_tx.send_counted(&mut bulk_send, &msg),
                    )
                    .await
                    {
                        Ok(Ok(n)) => {
                            bulk_bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                        }
                        _ => break,
                    }
                }
            }));

            // 3) QUIC Bulk Reader
            let bulk_reader_engine = self.clone();
            let bulk_reply_tx = msg_tx.clone();
            let bulk_bulk_reply_tx = bulk_tx.clone();
            let bulk_ping_tx = ping_tx.clone();
            let bulk_pong_ref = last_pong_ms.clone();
            let bulk_bytes_recv = self.bytes_recv.clone();
            sibling_handles.push(tauri::async_runtime::spawn(async move {
                while let Ok((msg, n)) = bulk_enc_rx.recv_counted(&mut bulk_recv).await {
                    bulk_bytes_recv.fetch_add(n as u64, Ordering::Relaxed);
                    bulk_pong_ref.store(now_ms(), Ordering::Relaxed);
                    bulk_reader_engine
                        .handle_peer_message(
                            msg,
                            &bulk_reply_tx,
                            &bulk_bulk_reply_tx,
                            &bulk_ping_tx,
                            session_id,
                        )
                        .await;
                }
            }));

            // 4) QUIC Per-Frame Media Writer (independent uni-stream per frame -> ZERO HoL blocking!)
            let video_qconn = qconn.clone();
            let video_slot = latest_frame.clone();
            let video_notify = frame_notify.clone();
            let video_bytes_sent = self.bytes_sent.clone();
            let video_frames_sent = self.frames_sent.clone();
            let video_frames_dropped = self.frames_dropped.clone();
            sibling_handles.push(tauri::async_runtime::spawn(async move {
                let in_flight = Arc::new(tokio::sync::Semaphore::new(2));
                loop {
                    video_notify.notified().await;
                    let Some(frame) = video_slot.lock().await.take() else {
                        continue;
                    };
                    let Ok(permit) = in_flight.clone().try_acquire_owned() else {
                        video_frames_dropped.fetch_add(1, Ordering::Relaxed);
                        continue;
                    };
                    let conn_c = video_qconn.clone();
                    let enc_c = media_enc.clone();
                    let bs_c = video_bytes_sent.clone();
                    let fs_c = video_frames_sent.clone();
                    tauri::async_runtime::spawn(async move {
                        let _permit = permit;
                        if let Ok(mut uni) = conn_c.open_uni().await {
                            let seq = frame.seq;
                            if let Ok(Ok(n)) = tokio::time::timeout(
                                Duration::from_secs(3),
                                uni.send_media(&enc_c, seq, &Message::ScreenFrame(frame)),
                            )
                            .await
                            {
                                uni.finish();
                                bs_c.fetch_add(n as u64, Ordering::Relaxed);
                                fs_c.fetch_add(1, Ordering::Relaxed);
                            } else {
                                uni.reset();
                            }
                        }
                    });
                }
            }));

            // 5) QUIC Per-Frame Media Reader (drops stale out-of-order frames before decryption!)
            let media_qconn = qconn.clone();
            let media_engine = self.clone();
            let media_bytes_recv = self.bytes_recv.clone();
            let media_pong_ref = last_pong_ms.clone();
            let latest_rx_seq = Arc::new(AtomicU64::new(0));
            sibling_handles.push(tauri::async_runtime::spawn(async move {
                while let Ok(mut uni_recv) = media_qconn.accept_uni().await {
                    let dec_c = media_dec.clone();
                    let eng_c = media_engine.clone();
                    let br_c = media_bytes_recv.clone();
                    let pr_c = media_pong_ref.clone();
                    let seq_tracker = latest_rx_seq.clone();
                    tauri::async_runtime::spawn(async move {
                        let Ok(seq) = uni_recv.read_seq(&dec_c).await else {
                            return;
                        };
                        let prev = seq_tracker.load(Ordering::Relaxed);
                        if seq <= prev {
                            uni_recv.stop();
                            return;
                        }
                        if let Ok((Message::ScreenFrame(frame), n)) =
                            uni_recv.recv_frame_after_seq(&dec_c, seq).await
                        {
                            br_c.fetch_add(n as u64, Ordering::Relaxed);
                            pr_c.store(now_ms(), Ordering::Relaxed);
                            let mut cur = seq_tracker.load(Ordering::Relaxed);
                            while seq > cur {
                                match seq_tracker.compare_exchange_weak(
                                    cur,
                                    seq,
                                    Ordering::SeqCst,
                                    Ordering::Relaxed,
                                ) {
                                    Ok(_) => {
                                        let meta = RemoteFrameMeta {
                                            seq: frame.seq,
                                            display_index: frame.display_index,
                                            width: frame.width,
                                            height: frame.height,
                                            timestamp_ms: frame.timestamp_ms,
                                            byte_len: frame.data.len(),
                                        };
                                        *eng_c.latest_remote_jpeg.write().await = Some(frame.data);
                                        let _ = eng_c.app.emit("remote-frame-meta", meta);
                                        break;
                                    }
                                    Err(actual) => cur = actual,
                                }
                            }
                        }
                    });
                }
            }));
        } else {
            // Hardened TCP fallback writer: Heartbeat > Control/Input > Mouse > Bulk > Video
            // Every write has a 5s deadline so a dead half-open TCP socket never stalls forever.
            let writer_mouse_delta = pending_mouse_delta.clone();
            let writer_mouse_notify = mouse_notify.clone();
            let writer_frame_slot = latest_frame.clone();
            let writer_notify = frame_notify.clone();
            let writer_frames_sent = self.frames_sent.clone();
            let writer_bytes_sent = self.bytes_sent.clone();
            let wf_tcp = writer_failed.clone();
            sibling_handles.push(tauri::async_runtime::spawn(async move {
                loop {
                    tokio::select! {
                        biased;
                        maybe_ping = ping_rx.recv() => {
                            let Some(msg) = maybe_ping else { break };
                            match tokio::time::timeout(
                                Duration::from_secs(5),
                                enc_tx.send_counted(&mut write_half, &msg),
                            ).await {
                                Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                _ => { wf_tcp.notify_one(); break; }
                            }
                        }
                        maybe_msg = msg_rx.recv() => {
                            let Some(msg) = maybe_msg else { break };
                            if matches!(
                                msg,
                                Message::Input(InputEvent::MouseButton { .. })
                                    | Message::Input(InputEvent::MouseScroll { .. })
                                    | Message::LeaveScreen { .. }
                            ) {
                                let (dx, dy) = {
                                    let mut d = writer_mouse_delta.lock().unwrap_or_else(|e| e.into_inner());
                                    let vals = *d;
                                    *d = (0.0, 0.0);
                                    vals
                                };
                                if dx != 0.0 || dy != 0.0 {
                                    match tokio::time::timeout(
                                        Duration::from_secs(5),
                                        enc_tx.send_counted(
                                            &mut write_half,
                                            &Message::Input(InputEvent::MouseMoveRel { dx, dy }),
                                        ),
                                    ).await {
                                        Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                        _ => { wf_tcp.notify_one(); break; }
                                    }
                                }
                            }
                            match tokio::time::timeout(
                                Duration::from_secs(5),
                                enc_tx.send_counted(&mut write_half, &msg),
                            ).await {
                                Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                _ => { wf_tcp.notify_one(); break; }
                            }
                        }
                        _ = writer_mouse_notify.notified() => {
                            let (dx, dy) = {
                                let mut d = writer_mouse_delta.lock().unwrap_or_else(|e| e.into_inner());
                                let vals = *d;
                                *d = (0.0, 0.0);
                                vals
                            };
                            if dx != 0.0 || dy != 0.0 {
                                match tokio::time::timeout(
                                    Duration::from_secs(5),
                                    enc_tx.send_counted(
                                        &mut write_half,
                                        &Message::Input(InputEvent::MouseMoveRel { dx, dy }),
                                    ),
                                ).await {
                                    Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                    _ => { wf_tcp.notify_one(); break; }
                                }
                            }
                        }
                        maybe_bulk = bulk_rx.recv() => {
                            let Some(msg) = maybe_bulk else { break };
                            match tokio::time::timeout(
                                Duration::from_secs(8),
                                enc_tx.send_counted(&mut write_half, &msg),
                            ).await {
                                Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                _ => { wf_tcp.notify_one(); break; }
                            }
                        }
                        _ = writer_notify.notified() => {
                            let frame_opt = writer_frame_slot.lock().await.take();
                            if let Some(frame) = frame_opt {
                                match tokio::time::timeout(
                                    Duration::from_secs(5),
                                    enc_tx.send_counted(&mut write_half, &Message::ScreenFrame(frame)),
                                ).await {
                                    Ok(Ok(n)) => { writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed); }
                                    _ => { wf_tcp.notify_one(); break; }
                                }
                                writer_frames_sent.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }
            }));
        }

        // If connected over Cloud Relay with a v3+ peer, attempt a transparent STUN-assisted
        // UDP hole-punch upgrade to direct P2P QUIC in the background!
        if transport == LinkTransport::Relay && peer_profile.protocol_version >= 3 {
            self.spawn_relay_p2p_upgrade_offer(session_id, remote_addr.clone(), msg_tx.clone());
        }

        // Control Reader task (guarded by `session_id` so a replaced session NEVER cleans up a newer session!)
        let reader_engine = self.clone();
        let reader_tx = msg_tx.clone();
        let reader_bulk_tx = bulk_tx.clone();
        let reader_ping_tx = ping_tx.clone();
        let reader_pong_ref = last_pong_ms.clone();
        let reader_bytes_recv = self.bytes_recv.clone();
        let wf_reader = writer_failed.clone();
        tauri::async_runtime::spawn(async move {
            let mut dropped_unexpectedly = false;
            let mut replaced_by_newer = false;
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        replaced_by_newer = true;
                        break;
                    }
                    _ = wf_reader.notified() => {
                        dropped_unexpectedly = true;
                        reader_engine
                            .record_log("warn", "Writer stalled/failed (5s deadline) — closing dead link and reconnecting")
                            .await;
                        break;
                    }
                    _ = &mut watchdog_rx => {
                        dropped_unexpectedly = true;
                        reader_engine
                            .record_log("warn", "Heartbeat timeout (12s) — recovering cursor and reconnecting")
                            .await;
                        break;
                    }
                    res = enc_rx.recv_counted(&mut read_half) => {
                        match res {
                            Ok((msg, n)) => {
                                reader_bytes_recv.fetch_add(n as u64, Ordering::Relaxed);
                                reader_pong_ref.store(now_ms(), Ordering::Relaxed);
                                reader_engine
                                    .handle_peer_message(
                                        msg,
                                        &reader_tx,
                                        &reader_bulk_tx,
                                        &reader_ping_tx,
                                        session_id,
                                    )
                                    .await;
                            }
                            Err(err) => {
                                info!("Peer control stream closed: {}", err);
                                dropped_unexpectedly = true;
                                break;
                            }
                        }
                    }
                }
            }

            for h in sibling_handles {
                h.abort();
            }
            if let Some(qconn) = quic_conn_for_close {
                qconn.close(b"session-ended");
            }
            // Clear any P2P punch node owned by this session
            {
                let mut p = reader_engine.p2p_punch_node.lock().await;
                if p.as_ref().is_some_and(|(sid, _)| *sid == session_id) {
                    *p = None;
                }
            }

            if !replaced_by_newer {
                reader_engine.cleanup_after_disconnect(Some(session_id)).await;
            }

            if dropped_unexpectedly && !reader_engine.intentional_disconnect.load(Ordering::Relaxed) {
                reader_engine.emit_toast("warning", "connection_lost", None);
                // Wake unified ConnectionSupervisor immediately!
                reader_engine.reconnect_wake.notify_one();
            }
        });

        Ok(())
        })
    }

    /// Probes our external NAT-mapped UDP address via the Relay server's built-in STUN reflector,
    /// binds an ephemeral `QuicNode` on that exact NAT-pinned UDP socket, accepts incoming P2P
    /// QUIC attempts, and sends `Message::PunchOffer` over the active Relay control channel.
    fn spawn_relay_p2p_upgrade_offer(
        self: &Arc<Self>,
        session_id: u64,
        relay_remote_addr: String,
        control_tx: mpsc::Sender<Message>,
    ) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            // Parse host:port out of "relay://host:port/ROOM"
            let relay_host = relay_remote_addr
                .strip_prefix("relay://")
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("");
            if relay_host.is_empty() {
                return;
            }

            let Ok((std_sock, ext_addr)) = probe_stun_socket(relay_host).await else {
                debug!("STUN probe skipped/unavailable for {}", relay_host);
                return;
            };
            let Ok(punch_node) = QuicNode::from_std_socket(std_sock) else {
                return;
            };
            let local_port = punch_node.local_addr().map(|a| a.port()).unwrap_or(0);
            let local_udp_addrs: Vec<String> = list_local_interfaces()
                .into_iter()
                .filter(|_| local_port > 0)
                .map(|i| format!("{}:{}", i.ip, local_port))
                .collect();

            *engine.p2p_punch_node.lock().await = Some((session_id, punch_node.clone()));
            engine
                .record_log(
                    "info",
                    format!("STUN observed external UDP {} — offering P2P QUIC upgrade", ext_addr),
                )
                .await;

            // Accept incoming P2P QUIC connection on this NAT-pinned socket for up to 12s
            let accept_eng = engine.clone();
            let accept_node = punch_node.clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(Some(incoming)) =
                    tokio::time::timeout(Duration::from_secs(12), accept_node.accept()).await
                {
                    if let Ok(identity) = accept_eng.config.read().await.identity_keypair() {
                        if let Ok(qconn) = accept_node.accept_connection(incoming, &identity).await {
                            let _ = accept_eng
                                .attach_connection(EstablishedTransport::Quic(qconn), false, false)
                                .await;
                        }
                    }
                }
            });

            let _ = control_tx
                .send(Message::PunchOffer {
                    external_udp_addr: Some(ext_addr.to_string()),
                    local_udp_addrs,
                })
                .await;
        });
    }

    async fn handle_peer_message(
        self: &Arc<Self>,
        msg: Message,
        reply_tx: &mpsc::Sender<Message>,
        bulk_reply_tx: &mpsc::Sender<Message>,
        ping_reply_tx: &mpsc::Sender<Message>,
        session_id: u64,
    ) {
        match msg {
            Message::Ping { seq, sent_at_ms } => {
                let _ = ping_reply_tx.send(Message::Pong { seq, sent_at_ms }).await;
            }
            Message::Pong { sent_at_ms, .. } => {
                let rtt = now_ms().saturating_sub(sent_at_ms) as u32;
                let prev_rtt = self.last_rtt_sample_ms.swap(rtt as u64, Ordering::Relaxed);
                let jitter_ms = if prev_rtt == 0 {
                    0
                } else {
                    let diff = (rtt as i64 - prev_rtt as i64).unsigned_abs();
                    // RFC 3550 EWMA: J = J + (|D| - J) / 16 (stored scaled by 16)
                    let prev_j16 = self.ewma_jitter_x16.load(Ordering::Relaxed);
                    let next_j16 = prev_j16.saturating_sub(prev_j16 / 16).saturating_add(diff);
                    self.ewma_jitter_x16.store(next_j16, Ordering::Relaxed);
                    (next_j16 / 16) as u32
                };
                let quality = LinkQuality::from_metrics(rtt, jitter_ms);
                let mut snap = self.session_snapshot.write().await;
                snap.rtt_ms = Some(rtt);
                snap.jitter_ms = Some(jitter_ms);
                snap.link_quality = Some(quality);
                self.emit_session(&snap);
            }
            Message::EnterScreen {
                from_edge,
                edge_pos_norm,
                target_display_id,
            } => {
                let displays = self.local_profile.read().await.displays.clone();
                let peer_id = self
                    .session_snapshot
                    .read()
                    .await
                    .peer
                    .as_ref()
                    .map(|p| p.device_id.clone());
                let (preferred_local_disp, return_target_disp) = if let Some(pid) = peer_id {
                    self.config
                        .read()
                        .await
                        .placements
                        .iter()
                        .find(|p| p.peer_device_id == pid)
                        .map(|p| (p.local_display_id, p.target_display_id))
                        .unwrap_or((None, None))
                } else {
                    (None, None)
                };
                let chosen_display_id = target_display_id.or(preferred_local_disp);
                let bounds = ScreenBounds::resolve_display_bounds(&displays, chosen_display_id);
                let (x, y) = compute_entry_coordinates(bounds, from_edge, edge_pos_norm);
                let _ = warp_cursor(x, y);
                let now = Instant::now();
                *self.peer_entry_state.lock().await = Some((
                    from_edge.opposite(),
                    chosen_display_id,
                    return_target_disp,
                    now,
                    now,
                    x,
                    y,
                ));
                let mut snap = self.session_snapshot.write().await;
                snap.peer_controlling_us = true;
                self.emit_session(&snap);
            }
            Message::LeaveScreen {
                exit_edge,
                edge_pos_norm,
                target_display_id,
            } => {
                let displays = self.local_profile.read().await.displays.clone();
                let bounds = ScreenBounds::resolve_display_bounds(&displays, target_display_id);
                let (x, y) = compute_entry_coordinates(bounds, exit_edge, edge_pos_norm);
                self.reclaim_local_cursor(Some((x, y))).await;
            }
            Message::LayoutSync {
                edge,
                offset_ratio,
                sender_display_id,
                receiver_display_id,
                sender_displays,
            } => {
                let peer_id = {
                    let mut snap = self.session_snapshot.write().await;
                    if let Some(peer) = snap.peer.as_mut() {
                        if !sender_displays.is_empty() {
                            peer.displays = sender_displays;
                        }
                        let pid = peer.device_id.clone();
                        self.emit_session(&snap);
                        Some(pid)
                    } else {
                        None
                    }
                };
                if let Some(pid) = peer_id {
                    let mirrored = PeerPlacement {
                        peer_device_id: pid.clone(),
                        edge,
                        offset_ratio,
                        local_display_id: sender_display_id,
                        target_display_id: receiver_display_id,
                    }
                    .mirrored_for(pid.clone());

                    let updated_cfg = {
                        let mut cfg = self.config.write().await;
                        cfg.placements.retain(|p| p.peer_device_id != pid);
                        cfg.placements.push(mirrored);
                        let _ = cfg.save();
                        cfg.clone()
                    };
                    self.edge_detector
                        .lock()
                        .await
                        .update_placements(updated_cfg.placements.clone());
                    let _ = self.app.emit("config-updated", &updated_cfg);
                    self.record_log("info", "Synced mirrored display layout from peer").await;
                }
            }
            Message::DisplaysUpdated { displays } => {
                let mut snap = self.session_snapshot.write().await;
                if let Some(peer) = snap.peer.as_mut() {
                    peer.displays = displays;
                    self.emit_session(&snap);
                }
            }
            Message::Input(event) => {
                self.input_events_received.fetch_add(1, Ordering::Relaxed);
                match event {
                    InputEvent::Key { key, pressed } => {
                        let mut set = self.injected_pressed_keys.lock().await;
                        if pressed {
                            set.insert(key);
                        } else {
                            set.remove(&key);
                        }
                    }
                    InputEvent::MouseButton { button, pressed } => {
                        let mut set = self.injected_pressed_buttons.lock().await;
                        if pressed {
                            set.insert(button);
                        } else {
                            set.remove(&button);
                        }
                    }
                    _ => {}
                }

                let displays = self.local_profile.read().await.displays.clone();
                let _ = inject_input(event, &displays);

                if let InputEvent::MouseMoveRel { dx, dy } = event {
                    let mut guard = self.peer_entry_state.lock().await;
                    if let Some((
                        edge,
                        entered_disp_id,
                        return_target_disp,
                        entered_at,
                        last_move_at,
                        vx,
                        vy,
                    )) = guard.as_mut()
                    {
                        let edge_val = *edge;
                        let entered_id = *entered_disp_id;
                        let return_target = *return_target_disp;
                        let desktop_bounds = ScreenBounds::from_displays(&displays);

                        // Only resync virtual cursor from OS cursor after a brief idle pause (>150ms)
                        // so async SendInput/CGEventPost lag never snaps `*vx, *vy` backwards mid-stroke.
                        if last_move_at.elapsed() > Duration::from_millis(150) {
                            if let Some((os_x, os_y)) = get_cursor_position() {
                                *vx = os_x;
                                *vy = os_y;
                            }
                        }
                        *last_move_at = Instant::now();
                        let next_x = *vx + dx;
                        let next_y = *vy + dy;
                        *vx = next_x.clamp(desktop_bounds.min_x as f64, (desktop_bounds.max_x - 1) as f64);
                        *vy = next_y.clamp(desktop_bounds.min_y as f64, (desktop_bounds.max_y - 1) as f64);

                        // Avoid immediate bounce-back within 250ms of entering
                        if entered_at.elapsed() >= Duration::from_millis(250) {
                            // If the entered monitor has another local monitor adjacent on `edge_val`,
                            // allow moving freely onto that monitor and return at the outer desktop edge.
                            let target_disp = entered_id
                                .and_then(|id| displays.iter().find(|d| d.id == id))
                                .or_else(|| displays.iter().find(|d| d.is_primary))
                                .or_else(|| displays.first());
                            let return_bounds = match target_disp {
                                Some(d) if !has_neighbor_on_edge(&displays, d, edge_val) => {
                                    ScreenBounds::from_display(d)
                                }
                                _ => desktop_bounds,
                            };

                            let crossed_back = match edge_val {
                                EdgeDirection::Left => next_x < return_bounds.min_x as f64 && dx < 0.0,
                                EdgeDirection::Right => next_x > (return_bounds.max_x - 1) as f64 && dx > 0.0,
                                EdgeDirection::Top => next_y < return_bounds.min_y as f64 && dy < 0.0,
                                EdgeDirection::Bottom => next_y > (return_bounds.max_y - 1) as f64 && dy > 0.0,
                            };

                            if crossed_back {
                                let edge_pos_norm = match edge_val {
                                    EdgeDirection::Left | EdgeDirection::Right => {
                                        ((*vy - return_bounds.min_y as f64) / return_bounds.height())
                                            .clamp(0.02, 0.98)
                                    }
                                    EdgeDirection::Top | EdgeDirection::Bottom => {
                                        ((*vx - return_bounds.min_x as f64) / return_bounds.width())
                                            .clamp(0.02, 0.98)
                                    }
                                };
                                *guard = None;
                                drop(guard);
                                self.flush_injected_inputs().await;
                                {
                                    let mut snap = self.session_snapshot.write().await;
                                    snap.peer_controlling_us = false;
                                    self.emit_session(&snap);
                                }
                                let _ = reply_tx
                                    .send(Message::LeaveScreen {
                                        exit_edge: edge_val,
                                        edge_pos_norm,
                                        target_display_id: return_target,
                                    })
                                    .await;
                            }
                        }
                    }
                }
            }
            Message::Clipboard(payload) => {
                if self.config.read().await.clipboard_sync_enabled {
                    let (kind, preview) = match &payload {
                        ClipboardPayload::Text(s) => {
                            ("text", s.chars().take(120).collect::<String>())
                        }
                        ClipboardPayload::ImagePng { width, height, .. } => {
                            ("image", format!("Image {}×{} px", width, height))
                        }
                    };
                    let mut bridge = self.clipboard_bridge.lock().await;
                    if let Err(err) = bridge.apply_remote(&payload) {
                        warn!("Failed to apply remote clipboard: {}", err);
                    } else {
                        drop(bridge);
                        self.push_clipboard_history("received", kind, preview).await;
                    }
                }
            }
            Message::StartRemoteDesktop(cfg) => {
                *self.remote_video_cfg.write().await = cfg;
                self.start_screen_streaming_loop().await;
            }
            Message::UpdateVideoConfig(cfg) => {
                *self.remote_video_cfg.write().await = cfg;
            }
            Message::StopRemoteDesktop => {
                self.stop_screen_streaming_loop().await;
            }
            Message::ScreenFrame(frame) => {
                let meta = RemoteFrameMeta {
                    seq: frame.seq,
                    display_index: frame.display_index,
                    width: frame.width,
                    height: frame.height,
                    timestamp_ms: frame.timestamp_ms,
                    byte_len: frame.data.len(),
                };
                *self.latest_remote_jpeg.write().await = Some(frame.data);
                let _ = self.app.emit("remote-frame-meta", meta);
            }
            Message::FileOffer(offer) => {
                self.handle_file_offer(offer, bulk_reply_tx).await;
            }
            Message::FileAccept {
                transfer_id,
                accepted,
            } => {
                if accepted {
                    self.spawn_file_upload(transfer_id, bulk_reply_tx.clone())
                        .await;
                } else {
                    self.update_transfer_status(
                        &transfer_id,
                        "failed",
                        None,
                        Some("Declined by peer".into()),
                    )
                    .await;
                }
            }
            Message::FileChunk(chunk) => {
                self.handle_file_chunk(chunk).await;
            }
            Message::FileComplete {
                transfer_id,
                ok,
                error,
            } => {
                self.handle_file_complete(transfer_id, ok, error).await;
            }
            Message::PunchOffer {
                external_udp_addr,
                local_udp_addrs,
            } => {
                // Only attempt direct P2P QUIC upgrade when currently riding on Cloud Relay
                let on_relay = self
                    .session_snapshot
                    .read()
                    .await
                    .transport
                    == Some(LinkTransport::Relay);
                if on_relay {
                    let eng = self.clone();
                    tauri::async_runtime::spawn(async move {
                        // Wait briefly for our own STUN probe to pin our NAT UDP socket so both
                        // peers punch from their STUN-observed ports!
                        let mut punch_node = None;
                        for _ in 0..8 {
                            {
                                let guard = eng.p2p_punch_node.lock().await;
                                if let Some((_, n)) = guard.as_ref().filter(|(sid, _)| *sid == session_id) {
                                    punch_node = Some(n.clone());
                                    break;
                                }
                            }
                            tokio::time::sleep(Duration::from_millis(150)).await;
                        }
                        let node = match punch_node {
                            Some(n) => Some(n),
                            None => eng.current_quic_node().await,
                        };
                        let Some(node) = node else { return };
                        let Ok(identity) = eng.config.read().await.identity_keypair() else {
                            return;
                        };

                        let mut targets: Vec<String> = Vec::new();
                        if let Some(ext) = external_udp_addr {
                            targets.push(ext);
                        }
                        for l in local_udp_addrs {
                            if !targets.contains(&l) {
                                targets.push(l);
                            }
                        }

                        // Up to 3 staggered punch bursts (400ms apart) for simultaneous NAT traversal
                        for attempt in 0..3 {
                            if attempt > 0 {
                                tokio::time::sleep(Duration::from_millis(400)).await;
                            }
                            if eng.session_snapshot.read().await.transport
                                != Some(LinkTransport::Relay)
                            {
                                return; // already upgraded!
                            }
                            for addr in &targets {
                                if let Ok(qconn) = node
                                    .connect_str(
                                        addr,
                                        LinkTransport::Wifi,
                                        &identity,
                                        Duration::from_millis(1200),
                                    )
                                    .await
                                {
                                    let _ = eng
                                        .attach_connection(
                                            EstablishedTransport::Quic(qconn),
                                            true,
                                            false,
                                        )
                                        .await;
                                    return;
                                }
                            }
                        }
                    });
                }
            }
            Message::P2pIdentity { endpoint_id } => {
                let trimmed = endpoint_id.trim();
                if is_valid_p2p_endpoint_id(trimmed) {
                    let peer_id = self
                        .session_snapshot
                        .read()
                        .await
                        .peer
                        .as_ref()
                        .map(|p| p.device_id.clone());
                    if let Some(pid) = peer_id {
                        let updated_cfg = {
                            let mut cfg = self.config.write().await;
                            if let Some(sd) = cfg.saved_devices.iter_mut().find(|d| d.id == pid) {
                                if sd.p2p_endpoint_id.as_deref() != Some(trimmed) {
                                    sd.p2p_endpoint_id = Some(trimmed.to_string());
                                    let _ = cfg.save();
                                    Some(cfg.clone())
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        };
                        if let Some(cfg_clone) = updated_cfg {
                            let _ = self.app.emit("config-updated", &cfg_clone);
                            self.record_log(
                                "info",
                                format!(
                                    "Saved peer Global P2P ID ({}...)",
                                    &trimmed[..trimmed.len().min(10)]
                                ),
                            )
                            .await;
                        }
                    }
                }
            }
            Message::Disconnect { .. } => {
                self.intentional_disconnect.store(true, Ordering::Relaxed);
                *self.desired_remote_video.write().await = None;
                self.cleanup_after_disconnect(Some(session_id)).await;
            }
            _ => {}
        }
    }

    /// Adaptive low-power screen capture loop:
    /// - Captures pre-scaled RGB24 + SIMD JPEG encodes in a single blocking pass (zero intermediate RGBA/resize copy).
    /// - Pushes into the single-slot drop-oldest video buffer so input never lags.
    /// - Automatically shifts down to 5 FPS after 2.5s of static screen to save CPU & battery,
    ///   instantly snapping back to full target FPS on any motion.
    async fn start_screen_streaming_loop(self: &Arc<Self>) {
        self.stop_screen_streaming_loop().await;
        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        *self.remote_capture_stop.lock().await = Some(stop_tx);

        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let encoder = Arc::new(std::sync::Mutex::new(AdaptiveFrameEncoder::new()));
            let mut first = true;
            let mut last_motion_at = Instant::now();

            loop {
                if stop_rx.try_recv().is_ok() {
                    break;
                }
                let cfg = engine.remote_video_cfg.read().await.clone();
                let target_fps = cfg.target_fps.clamp(5, 60) as u64;
                let effective_fps =
                    if cfg.adaptive && last_motion_at.elapsed() > Duration::from_millis(2500) {
                        5u64.min(target_fps)
                    } else {
                        target_fps
                    };
                let frame_budget = Duration::from_millis(1000 / effective_fps);
                let started = Instant::now();

                let enc_ref = encoder.clone();
                let force_key = first;
                let cfg_clone = cfg.clone();
                let encoded_res = tokio::task::spawn_blocking(move || {
                    let raw = capture_display(cfg_clone.display_index, cfg_clone.max_width)?;
                    let mut enc = enc_ref
                        .lock()
                        .map_err(|_| anyhow::anyhow!("encoder mutex poisoned"))?;
                    enc.encode_if_changed(raw, &cfg_clone, force_key)
                })
                .await;

                match encoded_res {
                    Ok(Ok(Some(frame))) => {
                        first = false;
                        last_motion_at = Instant::now();
                        if !engine.enqueue_video_frame(frame).await {
                            break;
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(err)) => {
                        debug!("Capture/encode skipped: {}", err);
                        tokio::time::sleep(Duration::from_millis(120)).await;
                    }
                    Err(_) => break,
                }

                let elapsed = started.elapsed();
                if elapsed < frame_budget {
                    tokio::time::sleep(frame_budget - elapsed).await;
                }
            }
            debug!("Screen capture streaming loop stopped");
        });
    }

    pub async fn take_latest_remote_jpeg(&self) -> Vec<u8> {
        self.latest_remote_jpeg
            .read()
            .await
            .clone()
            .unwrap_or_default()
    }

    async fn enqueue_video_frame(&self, frame: ScreenFrame) -> bool {
        let slot_opt = {
            self.active_session
                .lock()
                .await
                .as_ref()
                .map(|s| (s.latest_frame.clone(), s.frame_notify.clone()))
        };
        let Some((slot, notify)) = slot_opt else {
            return false;
        };
        {
            let mut guard = slot.lock().await;
            if guard.is_some() {
                self.frames_dropped.fetch_add(1, Ordering::Relaxed);
            }
            *guard = Some(frame);
        }
        notify.notify_one();
        true
    }

    async fn stop_screen_streaming_loop(&self) {
        if let Some(tx) = self.remote_capture_stop.lock().await.take() {
            let _ = tx.send(());
        }
    }

    pub async fn start_remote_desktop(&self, cfg: RemoteVideoConfig) -> Result<()> {
        {
            let mut app_cfg = self.config.write().await;
            app_cfg.remote_video = cfg.clone();
            let _ = app_cfg.save();
        }
        if let Some(pid) = self
            .session_snapshot
            .read()
            .await
            .peer
            .as_ref()
            .map(|p| p.device_id.clone())
        {
            *self.desired_remote_video.write().await = Some((pid, cfg.clone()));
        }
        self.send_to_peer(Message::StartRemoteDesktop(cfg)).await;
        let mut snap = self.session_snapshot.write().await;
        snap.remote_desktop_active = true;
        self.emit_session(&snap);
        Ok(())
    }

    pub async fn update_remote_video_config(&self, cfg: RemoteVideoConfig) -> Result<()> {
        {
            let mut app_cfg = self.config.write().await;
            app_cfg.remote_video = cfg.clone();
            let _ = app_cfg.save();
        }
        {
            let mut desired = self.desired_remote_video.write().await;
            if let Some((_, ref mut saved_cfg)) = *desired {
                *saved_cfg = cfg.clone();
            }
        }
        self.send_to_peer(Message::UpdateVideoConfig(cfg)).await;
        Ok(())
    }

    pub async fn stop_remote_desktop(&self) -> Result<()> {
        *self.desired_remote_video.write().await = None;
        self.send_to_peer(Message::StopRemoteDesktop).await;
        let mut snap = self.session_snapshot.write().await;
        snap.remote_desktop_active = false;
        self.emit_session(&snap);
        Ok(())
    }

    pub async fn send_remote_input(&self, event: InputEvent) -> Result<()> {
        let ev = match event {
            InputEvent::Key { key, pressed } => {
                let peer_os = self
                    .session_snapshot
                    .read()
                    .await
                    .peer
                    .as_ref()
                    .map(|p| p.os)
                    .unwrap_or(OsType::current());
                let km_cfg = self.config.read().await.smart_keymap.clone();
                if OsType::current() == OsType::MacOS
                    && peer_os == OsType::Windows
                    && key == LogicalKey::CapsLock
                    && km_cfg.ime_toggle_mode.uses_caps_lock()
                {
                    if pressed {
                        self.input_events_sent.fetch_add(2, Ordering::Relaxed);
                        self.send_to_peer(Message::Input(InputEvent::Key {
                            key: LogicalKey::Raw(RAW_KEY_HANGUL),
                            pressed: true,
                        }))
                        .await;
                        self.send_to_peer(Message::Input(InputEvent::Key {
                            key: LogicalKey::Raw(RAW_KEY_HANGUL),
                            pressed: false,
                        }))
                        .await;
                    }
                    return Ok(());
                }
                let mapped = self.map_outgoing_key(key).await;
                InputEvent::Key {
                    key: mapped,
                    pressed,
                }
            }
            other => other,
        };
        self.input_events_sent.fetch_add(1, Ordering::Relaxed);
        self.send_to_peer(Message::Input(ev)).await;
        Ok(())
    }

    pub async fn send_file(&self, file_path: String) -> Result<TransferItem> {
        let path = PathBuf::from(&file_path);
        let meta = fs::metadata(&path).await.context("file not found")?;
        if !meta.is_file() {
            bail!("only files can be transferred directly");
        }

        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unnamed.bin".into());
        let total_bytes = meta.len();

        let mut f = File::open(&path).await?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = f.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let sha256_hex = format!("{:x}", hasher.finalize());

        let transfer_id = Uuid::new_v4().to_string();
        let item = TransferItem {
            transfer_id: transfer_id.clone(),
            file_name: file_name.clone(),
            direction: "upload".into(),
            total_bytes,
            transferred_bytes: 0,
            status: "pending".into(),
            saved_path: Some(file_path.clone()),
            error: None,
        };

        self.outgoing_files.lock().await.insert(
            transfer_id.clone(),
            OutgoingFileState { path, total_bytes },
        );
        self.upsert_transfer(item.clone()).await;

        self.send_to_peer(Message::FileOffer(FileTransferOffer {
            transfer_id,
            file_name,
            total_bytes,
            sha256_hex,
        }))
        .await;

        Ok(item)
    }

    async fn handle_file_offer(&self, offer: FileTransferOffer, reply_tx: &mpsc::Sender<Message>) {
        let download_dir = PathBuf::from(self.config.read().await.download_dir.clone());
        let _ = fs::create_dir_all(&download_dir).await;

        let safe_name = offer
            .file_name
            .replace(['/', '\\'], "_")
            .trim_start_matches('.')
            .to_string();
        let dest = download_dir.join(if safe_name.is_empty() {
            "received_file.bin".into()
        } else {
            safe_name
        });

        match File::create(&dest).await {
            Ok(file) => {
                self.incoming_files.lock().await.insert(
                    offer.transfer_id.clone(),
                    IncomingFileState {
                        file,
                        path: dest.clone(),
                        total_bytes: offer.total_bytes,
                        received_bytes: 0,
                        expected_sha256: offer.sha256_hex,
                        hasher: Sha256::new(),
                    },
                );
                self.upsert_transfer(TransferItem {
                    transfer_id: offer.transfer_id.clone(),
                    file_name: offer.file_name,
                    direction: "download".into(),
                    total_bytes: offer.total_bytes,
                    transferred_bytes: 0,
                    status: "transferring".into(),
                    saved_path: Some(dest.to_string_lossy().to_string()),
                    error: None,
                })
                .await;
                let _ = reply_tx
                    .send(Message::FileAccept {
                        transfer_id: offer.transfer_id,
                        accepted: true,
                    })
                    .await;
            }
            Err(err) => {
                warn!("Cannot create incoming file {:?}: {}", dest, err);
                let _ = reply_tx
                    .send(Message::FileAccept {
                        transfer_id: offer.transfer_id,
                        accepted: false,
                    })
                    .await;
            }
        }
    }

    async fn spawn_file_upload(self: &Arc<Self>, transfer_id: String, tx: mpsc::Sender<Message>) {
        let Some(state) = self.outgoing_files.lock().await.remove(&transfer_id) else {
            return;
        };
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            engine
                .update_transfer_status(&transfer_id, "transferring", Some(0), None)
                .await;

            let mut file = match File::open(&state.path).await {
                Ok(f) => f,
                Err(err) => {
                    engine
                        .update_transfer_status(&transfer_id, "failed", None, Some(err.to_string()))
                        .await;
                    let _ = tx
                        .send(Message::FileComplete {
                            transfer_id,
                            ok: false,
                            error: Some(err.to_string()),
                        })
                        .await;
                    return;
                }
            };

            let chunk_size = if engine.session_snapshot.read().await.transport_protocol
                == Some(TransportProtocol::Quic)
            {
                256 * 1024
            } else {
                // Finer 64 KiB interleaving on TCP fallback so Ping & Input never stall behind a file chunk
                64 * 1024
            };
            let mut offset = 0u64;
            let mut buf = vec![0u8; chunk_size];
            loop {
                match file.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = FileChunk {
                            transfer_id: transfer_id.clone(),
                            offset,
                            data: buf[..n].to_vec(),
                        };
                        if tx.send(Message::FileChunk(chunk)).await.is_err() {
                            engine
                                .update_transfer_status(
                                    &transfer_id,
                                    "failed",
                                    Some(offset),
                                    Some("Connection lost".into()),
                                )
                                .await;
                            return;
                        }
                        offset += n as u64;
                        engine
                            .update_transfer_status(&transfer_id, "transferring", Some(offset), None)
                            .await;
                    }
                    Err(err) => {
                        engine
                            .update_transfer_status(
                                &transfer_id,
                                "failed",
                                Some(offset),
                                Some(err.to_string()),
                            )
                            .await;
                        return;
                    }
                }
            }

            let _ = tx
                .send(Message::FileComplete {
                    transfer_id: transfer_id.clone(),
                    ok: true,
                    error: None,
                })
                .await;
            engine
                .update_transfer_status(&transfer_id, "completed", Some(state.total_bytes), None)
                .await;
        });
    }

    async fn handle_file_chunk(&self, chunk: FileChunk) {
        let mut guard = self.incoming_files.lock().await;
        if let Some(st) = guard.get_mut(&chunk.transfer_id) {
            if st.file.write_all(&chunk.data).await.is_ok() {
                st.hasher.update(&chunk.data);
                st.received_bytes += chunk.data.len() as u64;
                let recvd = st.received_bytes;
                drop(guard);
                self.update_transfer_status(&chunk.transfer_id, "transferring", Some(recvd), None)
                    .await;
            }
        }
    }

    async fn handle_file_complete(&self, transfer_id: String, ok: bool, error: Option<String>) {
        if let Some(mut st) = self.incoming_files.lock().await.remove(&transfer_id) {
            let _ = st.file.flush().await;
            if !ok {
                self.update_transfer_status(&transfer_id, "failed", Some(st.received_bytes), error)
                    .await;
                return;
            }
            let actual_sha = format!("{:x}", st.hasher.finalize());
            if actual_sha == st.expected_sha256 {
                self.update_transfer_status(&transfer_id, "completed", Some(st.total_bytes), None)
                    .await;
                self.emit_toast(
                    "success",
                    "file_received",
                    st.path.file_name().map(|n| n.to_string_lossy().to_string()),
                );
            } else {
                self.update_transfer_status(
                    &transfer_id,
                    "failed",
                    Some(st.received_bytes),
                    Some("SHA-256 integrity mismatch".into()),
                )
                .await;
                let _ = fs::remove_file(&st.path).await;
            }
        }
    }

    async fn upsert_transfer(&self, item: TransferItem) {
        let list = {
            let mut map = self.transfers.write().await;
            map.insert(item.transfer_id.clone(), item);
            map.values().cloned().collect::<Vec<_>>()
        };
        self.emit_transfers(list);
    }

    async fn update_transfer_status(
        &self,
        transfer_id: &str,
        status: &str,
        transferred: Option<u64>,
        error: Option<String>,
    ) {
        let list = {
            let mut map = self.transfers.write().await;
            if let Some(it) = map.get_mut(transfer_id) {
                it.status = status.into();
                if let Some(b) = transferred {
                    it.transferred_bytes = b;
                }
                if error.is_some() {
                    it.error = error;
                }
            }
            map.values().cloned().collect::<Vec<_>>()
        };
        self.emit_transfers(list);
    }

    /// Coalesces rapid relative mouse moves into the active session's pending delta slot
    /// so 125–1000Hz mice never flood TCP or starve heartbeats on jittery Wi-Fi.
    pub async fn enqueue_mouse_move_rel(&self, dx: f64, dy: f64) {
        let slot_opt = {
            self.active_session
                .lock()
                .await
                .as_ref()
                .map(|s| (s.pending_mouse_delta.clone(), s.mouse_notify.clone()))
        };
        if let Some((delta_slot, notify)) = slot_opt {
            {
                let mut d = delta_slot.lock().unwrap_or_else(|e| e.into_inner());
                d.0 += dx;
                d.1 += dy;
            }
            notify.notify_one();
        }
    }

    pub async fn send_to_peer(&self, msg: Message) {
        let is_bulk = msg.is_bulk();
        let tx = {
            self.active_session.lock().await.as_ref().map(|s| {
                if is_bulk {
                    s.bulk_tx.clone()
                } else {
                    s.tx.clone()
                }
            })
        };
        if let Some(sender) = tx {
            let _ = sender.send(msg).await;
        }
    }

    pub async fn disconnect(&self) {
        self.intentional_disconnect.store(true, Ordering::Relaxed);
        *self.desired_remote_video.write().await = None;
        self.flush_outgoing_inputs().await;
        self.send_to_peer(Message::Disconnect {
            reason: "User disconnected".into(),
        })
        .await;
        self.teardown_current_session().await;
        self.cleanup_after_disconnect(None).await;
        self.reconnect_wake.notify_one();
    }

    async fn cleanup_after_disconnect(&self, expected_session_id: Option<u64>) {
        // Guard against race conditions where a replaced/older reader task exits AFTER a
        // newer session has already been attached!
        {
            let mut active = self.active_session.lock().await;
            if let Some(expected) = expected_session_id {
                if let Some(current) = active.as_ref() {
                    if current.session_id != expected {
                        debug!(
                            "Skipping stale session {} cleanup (active session is {})",
                            expected, current.session_id
                        );
                        return;
                    }
                } else {
                    return;
                }
            }
            *active = None;
        }
        self.stop_screen_streaming_loop().await;
        self.flush_injected_inputs().await;
        self.reclaim_local_cursor(None).await;
        *self.peer_entry_state.lock().await = None;
        self.discovery.set_low_power_mode(false);
        self.tx_bytes_per_sec.store(0, Ordering::Relaxed);
        self.rx_bytes_per_sec.store(0, Ordering::Relaxed);
        let relay_hosting = self.session_snapshot.read().await.relay_hosting;
        let mut snap = SessionSnapshot::default();
        snap.relay_hosting = relay_hosting;
        *self.session_snapshot.write().await = snap.clone();
        self.emit_session(&snap);
        self.refresh_tray_now().await;
    }

    pub async fn tray_snapshot(&self) -> crate::tray::TraySnapshot {
        let cfg = self.config.read().await;
        let snap = self.session_snapshot.read().await;
        let transport_key = snap.transport.map(|t| match t {
            LinkTransport::UsbDirect => "usb_direct".to_string(),
            LinkTransport::Ethernet => "ethernet".to_string(),
            LinkTransport::Wifi => "wifi".to_string(),
            LinkTransport::Vpn => "vpn".to_string(),
            LinkTransport::P2p => "p2p".to_string(),
            LinkTransport::Relay => "relay".to_string(),
            LinkTransport::Unknown => "unknown".to_string(),
        });
        let total =
            self.bytes_sent.load(Ordering::Relaxed) + self.bytes_recv.load(Ordering::Relaxed);
        crate::tray::TraySnapshot {
            language: cfg.language.clone(),
            show_tray_icon: cfg.show_tray_icon,
            show_tray_traffic: cfg.show_tray_traffic,
            screen_locked: cfg.edge_switch.locked,
            connected: snap.connected,
            peer_name: snap.peer.as_ref().map(|p| p.name.clone()),
            transport_key,
            rtt_ms: snap.rtt_ms,
            tx_bytes_per_sec: self.tx_bytes_per_sec.load(Ordering::Relaxed),
            rx_bytes_per_sec: self.rx_bytes_per_sec.load(Ordering::Relaxed),
            total_bytes: total,
        }
    }

    pub async fn refresh_tray_now(&self) {
        let snap = self.tray_snapshot().await;
        crate::tray::refresh_tray(&self.app, &snap);
    }

    fn spawn_tray_monitor_loop(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(1500));
            let mut prev_sent = 0u64;
            let mut prev_recv = 0u64;
            let mut last_snap: Option<crate::tray::TraySnapshot> = None;
            loop {
                interval.tick().await;
                let cur_sent = engine.bytes_sent.load(Ordering::Relaxed);
                let cur_recv = engine.bytes_recv.load(Ordering::Relaxed);
                let d_sent = cur_sent.saturating_sub(prev_sent);
                let d_recv = cur_recv.saturating_sub(prev_recv);
                prev_sent = cur_sent;
                prev_recv = cur_recv;

                // Convert 1.5s delta to bytes/sec
                let tx_bps = (d_sent * 1000) / 1500;
                let rx_bps = (d_recv * 1000) / 1500;
                engine.tx_bytes_per_sec.store(tx_bps, Ordering::Relaxed);
                engine.rx_bytes_per_sec.store(rx_bps, Ordering::Relaxed);

                let snap = engine.tray_snapshot().await;
                if last_snap.as_ref() != Some(&snap) {
                    crate::tray::refresh_tray(&engine.app, &snap);
                    last_snap = Some(snap);
                }
            }
        });
    }

    pub async fn toggle_tray_traffic(&self) -> Result<bool> {
        let mut cfg = self.config.read().await.clone();
        cfg.show_tray_traffic = !cfg.show_tray_traffic;
        let enabled = cfg.show_tray_traffic;
        self.update_config(cfg).await?;
        Ok(enabled)
    }

    pub async fn update_config(&self, new_cfg: AppConfig) -> Result<AppConfig> {
        let old_cfg = self.config.read().await.clone();
        new_cfg.save()?;

        // Apply tray icon visibility change immediately
        if old_cfg.show_tray_icon != new_cfg.show_tray_icon {
            if let Some(tray) = self.app.tray_by_id(crate::tray::MAIN_TRAY_ID) {
                let _ = tray.set_visible(new_cfg.show_tray_icon);
            }
        }

        // Apply OS login autostart toggle immediately
        if old_cfg.launch_at_login != new_cfg.launch_at_login {
            if let Err(err) = set_launch_at_login(new_cfg.launch_at_login) {
                warn!("Failed to update launch-at-login: {}", err);
                self.record_log("warn", format!("Launch-at-login update failed: {}", err))
                    .await;
            }
        }

        // Apply global shortcuts flag & cursor sensitivity immediately
        self.shortcuts_enabled
            .store(new_cfg.global_shortcuts_enabled, Ordering::Relaxed);
        self.cursor_sensitivity_pct.store(
            (new_cfg.cursor_sensitivity.clamp(0.25, 2.0) * 100.0).round() as u32,
            Ordering::Relaxed,
        );

        {
            let mut det = self.edge_detector.lock().await;
            det.update_placements(new_cfg.placements.clone());
            det.update_config(new_cfg.edge_switch.clone());
        }
        {
            let mut prof = self.local_profile.write().await;
            prof.name = new_cfg.device_name.clone();
            prof.control_port = new_cfg.control_port;
        }
        *self.config.write().await = new_cfg.clone();

        // Mirror layout changes immediately to connected peer
        let active_peer_id = self
            .session_snapshot
            .read()
            .await
            .peer
            .as_ref()
            .map(|p| p.device_id.clone());
        if let Some(pid) = active_peer_id {
            let old_p = old_cfg.placements.iter().find(|p| p.peer_device_id == pid);
            let new_p = new_cfg.placements.iter().find(|p| p.peer_device_id == pid);
            if let Some(np) = new_p {
                if old_p != Some(np) {
                    let sender_displays = self.local_profile.read().await.displays.clone();
                    self.send_to_peer(Message::LayoutSync {
                        edge: np.edge,
                        offset_ratio: np.offset_ratio,
                        sender_display_id: np.local_display_id,
                        receiver_display_id: np.target_display_id,
                        sender_displays,
                    })
                    .await;
                }
            }
        }

        let _ = self.app.emit("config-updated", &new_cfg);
        self.sync_discovery_probe_targets().await;
        if old_cfg.auto_reconnect != new_cfg.auto_reconnect && new_cfg.auto_reconnect {
            self.reconnect_wake.notify_one();
        }
        if old_cfg.p2p_enabled != new_cfg.p2p_enabled
            || old_cfg.p2p_relay_url.trim() != new_cfg.p2p_relay_url.trim()
        {
            self.p2p_restart_notify.notify_one();
        }
        if old_cfg.language != new_cfg.language
            || old_cfg.show_tray_traffic != new_cfg.show_tray_traffic
            || old_cfg.show_tray_icon != new_cfg.show_tray_icon
            || old_cfg.edge_switch.locked != new_cfg.edge_switch.locked
        {
            self.refresh_tray_now().await;
        }
        Ok(new_cfg)
    }

    pub async fn toggle_screen_lock(&self) -> Result<bool> {
        let mut cfg = self.config.read().await.clone();
        cfg.edge_switch.locked = !cfg.edge_switch.locked;
        let locked = cfg.edge_switch.locked;
        self.update_config(cfg).await?;
        Ok(locked)
    }

    pub async fn get_diagnostics(&self) -> DiagnosticsReport {
        let cfg = self.config.read().await.clone();
        let snap = self.session_snapshot.read().await.clone();
        DiagnosticsReport {
            app_version: crate::updater::current_version().to_string(),
            os: OsType::current(),
            uptime_secs: self.started_at.elapsed().as_secs(),
            tcp_listener_ok: self.tcp_listener_ok.load(Ordering::Relaxed),
            quic_listener_ok: self.quic_listener_ok.load(Ordering::Relaxed),
            p2p_online: self.p2p_online.load(Ordering::Relaxed),
            p2p_custom_relay: self.p2p_custom_relay.load(Ordering::Relaxed),
            p2p_endpoint_id: self.local_p2p_id.clone(),
            control_port: cfg.control_port,
            discovery_port: cfg.discovery_port,
            connected: snap.connected,
            transport_label: snap.transport_label,
            transport_protocol: snap.transport_protocol,
            rtt_ms: snap.rtt_ms,
            jitter_ms: snap.jitter_ms,
            link_quality: snap.link_quality,
            input_events_sent: self.input_events_sent.load(Ordering::Relaxed),
            input_events_received: self.input_events_received.load(Ordering::Relaxed),
            frames_sent: self.frames_sent.load(Ordering::Relaxed),
            frames_dropped: self.frames_dropped.load(Ordering::Relaxed),
            reconnect_count: self.reconnect_count.load(Ordering::Relaxed),
            wired_upgrade_count: self.wired_upgrade_count.load(Ordering::Relaxed),
            p2p_upgrade_count: self.p2p_upgrade_count.load(Ordering::Relaxed),
            permissions: check_permissions(),
            interfaces: list_local_interfaces(),
            recent_logs: self.diagnostic_logs.read().await.iter().cloned().collect(),
        }
    }

    pub async fn get_status(&self) -> LocalStatus {
        let mut profile = self.local_profile.read().await.clone();
        profile.displays = list_displays();
        LocalStatus {
            profile,
            p2p_endpoint_id: self.local_p2p_id.clone(),
            p2p_online: self.p2p_online.load(Ordering::Relaxed),
            p2p_custom_relay: self.p2p_custom_relay.load(Ordering::Relaxed),
            interfaces: list_local_interfaces(),
            permissions: check_permissions(),
            config: self.config.read().await.clone(),
            session: self.session_snapshot.read().await.clone(),
            discovered_peers: self.discovery.get_peers().await,
            clipboard_history: self.clipboard_history.read().await.iter().cloned().collect(),
            transfers: self.transfers.read().await.values().cloned().collect(),
        }
    }
}
