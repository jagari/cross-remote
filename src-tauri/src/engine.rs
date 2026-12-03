use anyhow::{bail, Context, Result};
use cross_remote_core::config::{AppConfig, SavedDevice, TrustedPeer};
use cross_remote_core::discovery::{
    classify_interface, list_local_interfaces, now_ms, DiscoveredEndpoint, DiscoveredPeer,
    DiscoveryService, LocalInterfaceInfo,
};
use cross_remote_core::keymap::translate_key_for_peer;
use cross_remote_core::layout::{
    compute_entry_coordinates, has_neighbor_on_edge, EdgeSwitchDetector, PeerPlacement,
    ScreenBounds,
};
use cross_remote_core::network::{
    accept_encrypted, connect_direct_addr, connect_smart, EstablishedConnection,
};
use cross_remote_core::protocol::{
    ClipboardPayload, DeviceProfile, EdgeDirection, FileChunk, FileTransferOffer, InputEvent,
    LinkTransport, LogicalKey, Message, MouseButton, OsType, RemoteVideoConfig, ScreenFrame,
    PROTOCOL_VERSION,
};
use cross_remote_core::relay::connect_via_relay;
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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    pub transport_label: String,
    pub is_wired: bool,
    pub rtt_ms: Option<u32>,
    pub sas_pin: Option<String>,
    pub controlling_peer: bool,
    pub peer_controlling_us: bool,
    pub remote_desktop_active: bool,
    pub relay_hosting: bool,
}

impl Default for SessionSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            peer: None,
            remote_addr: None,
            transport: None,
            transport_label: "Disconnected".into(),
            is_wired: false,
            rtt_ms: None,
            sas_pin: None,
            controlling_peer: false,
            peer_controlling_us: false,
            remote_desktop_active: false,
            relay_hosting: false,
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
    pub control_port: u16,
    pub discovery_port: u16,
    pub connected: bool,
    pub transport_label: String,
    pub rtt_ms: Option<u32>,
    pub input_events_sent: u64,
    pub input_events_received: u64,
    pub frames_sent: u64,
    pub frames_dropped: u64,
    pub reconnect_count: u64,
    pub wired_upgrade_count: u64,
    pub permissions: PermissionStatus,
    pub interfaces: Vec<LocalInterfaceInfo>,
    pub recent_logs: Vec<DiagnosticLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalStatus {
    pub profile: DeviceProfile,
    pub interfaces: Vec<LocalInterfaceInfo>,
    pub permissions: PermissionStatus,
    pub config: AppConfig,
    pub session: SessionSnapshot,
    pub discovered_peers: Vec<DiscoveredPeer>,
    pub clipboard_history: Vec<ClipboardHistoryItem>,
    pub transfers: Vec<TransferItem>,
}

struct ActiveSessionHandle {
    session_id: u64,
    /// Priority lane for discrete input (clicks/keys/scroll), control, clipboard, and files.
    tx: mpsc::Sender<Message>,
    /// Coalesced relative mouse delta accumulator (prevents 1000Hz Wi-Fi TCP packet flooding).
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
    next_session_id: Arc<AtomicU64>,
    pending_reverse_connect: Arc<Mutex<Option<PendingReverseConnect>>>,
    pending_pairings: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
    input_grabbed: Arc<AtomicBool>,
    shortcuts_enabled: Arc<AtomicBool>,
    edge_detector: Arc<Mutex<EdgeSwitchDetector>>,
    clipboard_bridge: Arc<Mutex<ClipboardBridge>>,
    clipboard_history: Arc<RwLock<VecDeque<ClipboardHistoryItem>>>,
    transfers: Arc<RwLock<HashMap<String, TransferItem>>>,
    incoming_files: Arc<Mutex<HashMap<String, IncomingFileState>>>,
    outgoing_files: Arc<Mutex<HashMap<String, OutgoingFileState>>>,
    remote_capture_stop: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    remote_video_cfg: Arc<RwLock<RemoteVideoConfig>>,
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
    /// Last connected peer ID for automatic backoff reconnection on unexpected drops.
    last_peer_id_for_reconnect: Arc<RwLock<Option<String>>>,
    intentional_disconnect: Arc<AtomicBool>,
    /// Diagnostics & telemetry counters.
    started_at: Instant,
    tcp_listener_ok: Arc<AtomicBool>,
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
    diagnostic_logs: Arc<RwLock<VecDeque<DiagnosticLogEntry>>>,
}

impl EngineState {
    pub fn initialize(app: AppHandle) -> Result<Arc<Self>> {
        let config = AppConfig::load_or_create().unwrap_or_else(|_| AppConfig::generate_default());
        let keypair = config.identity_keypair()?;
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
        let remote_video_cfg = Arc::new(RwLock::new(config.remote_video.clone()));

        let engine = Arc::new(Self {
            app,
            config: Arc::new(RwLock::new(config)),
            local_profile,
            discovery,
            session_snapshot: Arc::new(RwLock::new(SessionSnapshot::default())),
            active_session: Arc::new(Mutex::new(None)),
            next_session_id: Arc::new(AtomicU64::new(1)),
            pending_reverse_connect: Arc::new(Mutex::new(None)),
            pending_pairings: Arc::new(Mutex::new(HashMap::new())),
            input_grabbed: Arc::new(AtomicBool::new(false)),
            shortcuts_enabled,
            edge_detector,
            clipboard_bridge: Arc::new(Mutex::new(ClipboardBridge::new())),
            clipboard_history: Arc::new(RwLock::new(VecDeque::with_capacity(30))),
            transfers: Arc::new(RwLock::new(HashMap::new())),
            incoming_files: Arc::new(Mutex::new(HashMap::new())),
            outgoing_files: Arc::new(Mutex::new(HashMap::new())),
            remote_capture_stop: Arc::new(Mutex::new(None)),
            remote_video_cfg,
            latest_remote_jpeg: Arc::new(RwLock::new(None)),
            relay_host_stop: Arc::new(Mutex::new(None)),
            peer_entry_state: Arc::new(Mutex::new(None)),
            outgoing_pressed_keys: Arc::new(Mutex::new(HashSet::new())),
            outgoing_pressed_buttons: Arc::new(Mutex::new(HashSet::new())),
            injected_pressed_keys: Arc::new(Mutex::new(HashSet::new())),
            injected_pressed_buttons: Arc::new(Mutex::new(HashSet::new())),
            last_peer_id_for_reconnect: Arc::new(RwLock::new(None)),
            intentional_disconnect: Arc::new(AtomicBool::new(false)),
            started_at: Instant::now(),
            tcp_listener_ok: Arc::new(AtomicBool::new(false)),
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
            diagnostic_logs: Arc::new(RwLock::new(VecDeque::with_capacity(80))),
        });

        engine.spawn_discovery_forwarder();
        engine.spawn_reverse_connect_listener();
        engine.spawn_tcp_listener();
        engine.spawn_input_hook_loop();
        engine.spawn_clipboard_watcher();
        engine.spawn_display_watcher();
        engine.spawn_auto_update_checker();
        engine.spawn_tray_monitor_loop();

        Ok(engine)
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
            let mut last_auto_attempt = Instant::now() - Duration::from_secs(30);
            let mut last_wired_upgrade = Instant::now() - Duration::from_secs(30);

            while let Ok(peers) = rx.recv().await {
                let _ = engine.app.emit("peers-updated", &peers);

                let snap = engine.session_snapshot.read().await.clone();

                // 1) Automatic Wired Hot-Upgrade: if currently on Wi-Fi/wireless and a VERIFIED wired
                //    USB-C / Ethernet path appears for the same peer, upgrade ONLY using wired endpoints
                //    (never fall back to Wi-Fi and never interrupt while cursor is actively crossed!).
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
                                        eng.record_log(
                                            "info",
                                            format!("Verified wired link detected for {} — upgrading", dev_name),
                                        )
                                        .await;
                                        if let Ok(conn) = connect_smart(&wired_endpoints, &identity, true).await {
                                            if conn.transport.is_wired()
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

                // 2) Zero-click auto-reconnect for trusted devices when disconnected
                if !snap.connected && last_auto_attempt.elapsed() >= Duration::from_secs(10) {
                    let (auto_reconnect, trusted_ids): (bool, Vec<(String, String)>) = {
                        let cfg = engine.config.read().await;
                        (
                            cfg.auto_reconnect,
                            cfg.trusted_peers
                                .iter()
                                .map(|p| (p.device_id.clone(), p.public_key_b64.clone()))
                                .collect(),
                        )
                    };
                    if auto_reconnect && !engine.intentional_disconnect.load(Ordering::Relaxed) {
                        if let Some(target) = peers.iter().find(|p| {
                            trusted_ids
                                .iter()
                                .any(|(id, pk)| id == &p.device_id && pk == &p.public_key_b64)
                        }) {
                            last_auto_attempt = Instant::now();
                            let dev_id = target.device_id.clone();
                            let eng = engine.clone();
                            tauri::async_runtime::spawn(async move {
                                info!("Auto-reconnecting to trusted peer {}", dev_id);
                                if eng.connect_discovered_peer(&dev_id).await.is_ok() {
                                    eng.reconnect_count.fetch_add(1, Ordering::Relaxed);
                                }
                            });
                        }
                    }
                }
            }
        });
    }

    /// Handles incoming UDP ReverseConnectRequests (sent when a peer couldn't reach our TCP port
    /// due to an inbound firewall on Public/school Wi-Fi). Initiates an outbound TCP connection
    /// back to the requester while ALWAYS enforcing full E2EE + 6-digit SAS PIN user approval.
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
                    eng.record_log(
                        "info",
                        format!(
                            "Reverse-connect requested by {} — opening outbound TCP",
                            req_name
                        ),
                    )
                    .await;
                    match connect_smart(&endpoints, &identity, prefer_wired).await {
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

    fn spawn_tcp_listener(self: &Arc<Self>) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let port = engine.config.read().await.control_port;
            let bind_addr = format!("0.0.0.0:{}", port);
            let listener = match TcpListener::bind(&bind_addr).await {
                Ok(l) => {
                    engine.tcp_listener_ok.store(true, Ordering::Relaxed);
                    info!("Cross Remote control listener bound on {}", bind_addr);
                    engine.record_log("info", format!("Control listener active on {}", bind_addr)).await;
                    l
                }
                Err(err) => {
                    engine.tcp_listener_ok.store(false, Ordering::Relaxed);
                    error!("Failed to bind TCP listener on {}: {}", bind_addr, err);
                    engine.record_log("error", format!("TCP bind failed on {}: {}", bind_addr, err)).await;
                    return;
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
                                    if let Err(err) = eng.attach_connection(conn, false, false).await {
                                        warn!("Incoming session ended: {}", err);
                                    }
                                }
                                Err(err) => {
                                    warn!("Failed incoming handshake from {}: {}", peer_addr, err);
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
            while let Some(ev) = async_rx.recv().await {
                match ev {
                    CapturedLocalInput::LocalCursorPos { x, y } => {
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
                        engine.input_events_sent.fetch_add(1, Ordering::Relaxed);
                        engine.enqueue_mouse_move_rel(dx, dy).await;
                    }
                    CapturedLocalInput::MouseButton { button, pressed } => {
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

    /// Exponential backoff auto-reconnect loop launched when an active session drops unexpectedly
    /// (e.g. Wi-Fi blip or laptop sleep/wake).
    fn spawn_backoff_reconnect(self: &Arc<Self>, peer_id: String) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let delays = [2u64, 4, 8, 12, 15];
            for (attempt, delay) in delays.iter().enumerate() {
                tokio::time::sleep(Duration::from_secs(*delay)).await;
                if engine.intentional_disconnect.load(Ordering::Relaxed)
                    || engine.session_snapshot.read().await.connected
                {
                    return;
                }
                let auto_reconnect = engine.config.read().await.auto_reconnect;
                if !auto_reconnect {
                    return;
                }
                engine
                    .record_log(
                        "info",
                        format!("Reconnect attempt {} for peer {}...", attempt + 1, peer_id),
                    )
                    .await;
                if engine.connect_saved_device(&peer_id).await.is_ok() {
                    engine.reconnect_count.fetch_add(1, Ordering::Relaxed);
                    let peer_name = engine
                        .session_snapshot
                        .read()
                        .await
                        .peer
                        .as_ref()
                        .map(|p| p.name.clone());
                    engine.emit_toast("success", "reconnected", peer_name);
                    return;
                }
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
        let peers = self.discovery.get_peers().await;
        let peer = peers
            .into_iter()
            .find(|p| p.device_id == device_id)
            .context("selected device is no longer online")?;

        let (identity, prefer_wired) = {
            let cfg = self.config.read().await;
            (cfg.identity_keypair()?, cfg.prefer_wired)
        };

        match connect_smart(&peer.endpoints, &identity, prefer_wired).await {
            Ok(conn) => {
                self.attach_connection(conn, true, false).await?;
                Ok(self.session_snapshot.read().await.clone())
            }
            Err(direct_err) => {
                // Direct TCP failed (common when peer's Windows Firewall blocks inbound TCP
                // on Public/school Wi-Fi). Automatically request a reverse outbound TCP
                // connection from the peer over LAN discovery UDP!
                let target_ips: Vec<String> = peer.endpoints.iter().map(|e| e.ip.clone()).collect();
                self.record_log(
                    "warn",
                    format!(
                        "Direct TCP to {} failed ({}); trying reverse-connect over LAN UDP",
                        peer.name, direct_err
                    ),
                )
                .await;

                let (arrived_tx, arrived_rx) = oneshot::channel::<()>();
                let (wait_tx, wait_rx) = oneshot::channel::<Result<SessionSnapshot>>();
                *self.pending_reverse_connect.lock().await = Some(PendingReverseConnect {
                    target_device_id: peer.device_id.clone(),
                    started_at: Instant::now(),
                    arrived_tx: Some(arrived_tx),
                    connected_tx: Some(wait_tx),
                });

                let _ = self
                    .discovery
                    .send_reverse_connect_request(&peer.device_id, &target_ips)
                    .await;

                // Phase 1: wait up to 6s for the peer's outbound TCP reverse connection to arrive.
                // Phase 2: once arrived, allow up to 68s for 6-digit SAS PIN pairing approval.
                if tokio::time::timeout(Duration::from_secs(6), arrived_rx)
                    .await
                    .is_ok()
                {
                    match tokio::time::timeout(Duration::from_secs(68), wait_rx).await {
                        Ok(Ok(Ok(snap))) => return Ok(snap),
                        Ok(Ok(Err(err))) => return Err(err),
                        _ => {}
                    }
                }

                // Clear stale pending reverse-connect waiter if it's still ours
                {
                    let mut guard = self.pending_reverse_connect.lock().await;
                    if guard
                        .as_ref()
                        .is_some_and(|p| p.target_device_id == peer.device_id)
                    {
                        *guard = None;
                    }
                }

                bail!(
                    "Could not connect to {} ({}). If on school/public Wi-Fi, allow Cross Remote in Windows Firewall (Public network) or try connecting from the Windows PC.",
                    peer.name,
                    direct_err
                );
            }
        }
    }

    pub async fn connect_manual_ip(self: &Arc<Self>, address: &str) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        let full_addr = if address.contains(':') {
            address.trim().to_string()
        } else {
            let port = self.config.read().await.control_port;
            format!("{}:{}", address.trim(), port)
        };

        let transport = full_addr
            .split(':')
            .next()
            .and_then(|ip| ip.parse::<std::net::Ipv4Addr>().ok())
            .map(|v4| classify_interface("", v4))
            .unwrap_or(LinkTransport::Unknown);

        let identity = self.config.read().await.identity_keypair()?;
        let conn = connect_direct_addr(&full_addr, transport, &identity, Duration::from_secs(5)).await?;
        self.attach_connection(conn, true, false).await?;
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
        self.attach_connection(conn, true, false).await?;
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
        let updated = {
            let mut cfg = self.config.write().await;
            cfg.saved_devices.retain(|d| d.id != device.id);
            cfg.saved_devices.insert(0, device);
            cfg.save()?;
            cfg.clone()
        };
        let _ = self.app.emit("config-updated", &updated);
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
        Ok(updated)
    }

    pub async fn connect_saved_device(self: &Arc<Self>, id: &str) -> Result<SessionSnapshot> {
        self.intentional_disconnect.store(false, Ordering::Relaxed);
        let saved = self
            .config
            .read()
            .await
            .saved_devices
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .context("saved device not found")?;

        let peers = self.discovery.get_peers().await;
        if peers.iter().any(|p| p.device_id == saved.id) {
            if let Ok(snap) = self.connect_discovered_peer(&saved.id).await {
                return Ok(snap);
            }
        }

        let (identity, prefer_wired, default_port) = {
            let cfg = self.config.read().await;
            (cfg.identity_keypair()?, cfg.prefer_wired, cfg.control_port)
        };

        let mut endpoints: Vec<DiscoveredEndpoint> = Vec::new();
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
            endpoints.push(DiscoveredEndpoint {
                ip,
                port,
                transport,
                last_seen_ms: now_ms(),
                verified_reachable: false,
            });
        }

        let mut last_err: Option<anyhow::Error> = None;
        if !endpoints.is_empty() {
            match connect_smart(&endpoints, &identity, prefer_wired).await {
                Ok(conn) => {
                    self.attach_connection(conn, true, false).await?;
                    return Ok(self.session_snapshot.read().await.clone());
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }

        if let (Some(relay_addr), Some(room_code)) =
            (saved.relay_server.as_deref(), saved.relay_room_code.as_deref())
        {
            if !relay_addr.trim().is_empty() && !room_code.trim().is_empty() {
                return self.connect_via_relay_code(relay_addr, room_code).await;
            }
        }

        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("device is offline or unreachable")))
    }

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
            tokio::select! {
                _ = &mut stop_rx => {
                    info!("Relay host waiting cancelled");
                }
                res = connect_via_relay(&relay_addr, &room_code, true, &identity) => {
                    match res {
                        Ok(conn) => {
                            if let Err(err) = engine.attach_connection(conn, false, false).await {
                                warn!("Relay hosted session failed: {}", err);
                            }
                        }
                        Err(err) => {
                            warn!("Relay host error: {}", err);
                            let _ = engine.app.emit("engine-error", format!("Relay error: {}", err));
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

    async fn attach_connection(
        self: &Arc<Self>,
        conn: EstablishedConnection,
        tcp_is_initiator: bool,
        is_reverse_dial: bool,
    ) -> Result<()> {
        let EstablishedConnection {
            stream,
            cipher,
            remote_addr,
            mut transport,
        } = conn;

        let (mut enc_tx, mut enc_rx, sas_pin, peer_pub_b64) = cipher.split();
        let (mut read_half, mut write_half) = stream.into_split();

        let my_profile = {
            let mut p = self.local_profile.write().await;
            p.displays = list_displays();
            p.clone()
        };

        let (peer_profile, peer_link_transport) = if tcp_is_initiator {
            enc_tx
                .send(
                    &mut write_half,
                    &Message::Hello {
                        profile: my_profile.clone(),
                        trusted_already: false,
                        link_transport: transport,
                    },
                )
                .await?;
            match enc_rx.recv(&mut read_half).await? {
                Message::Hello {
                    profile,
                    link_transport,
                    ..
                } => (profile, link_transport),
                other => bail!("expected Hello from peer, got {:?}", other),
            }
        } else {
            let (incoming, incoming_transport) = match enc_rx.recv(&mut read_half).await? {
                Message::Hello {
                    profile,
                    link_transport,
                    ..
                } => (profile, link_transport),
                other => bail!("expected Hello from initiator, got {:?}", other),
            };
            enc_tx
                .send(
                    &mut write_half,
                    &Message::Hello {
                        profile: my_profile.clone(),
                        trusted_already: self
                            .config
                            .read()
                            .await
                            .is_peer_trusted(&incoming.device_id, &peer_pub_b64),
                        link_transport: transport,
                    },
                )
                .await?;
            (incoming, incoming_transport)
        };

        if transport == LinkTransport::Unknown && peer_link_transport != LinkTransport::Unknown {
            transport = peer_link_transport;
        }

        // Check whether this incoming TCP connection answers a ReverseConnectRequest we sent
        let mut reverse_connected_tx: Option<oneshot::Sender<Result<SessionSnapshot>>> = None;
        if !tcp_is_initiator {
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

        if peer_profile.protocol_version != PROTOCOL_VERSION {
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

        // Determine who must display the Accept/Decline pairing dialog when untrusted:
        // - Direct TCP: the TCP listener (!tcp_is_initiator) approves.
        // - Reverse-connect: the reverse TCP dialer (is_reverse_dial) approves so the user
        //   whose device was requested ALWAYS gives explicit consent with the 6-digit SAS PIN!
        let local_approves_pairing = if is_reverse_dial {
            true
        } else if reverse_connected_tx.is_some() {
            false
        } else {
            !tcp_is_initiator
        };

        if !already_trusted {
            if local_approves_pairing {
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
            } else {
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

        // Only tear down the previous session AFTER the new connection has passed E2EE & pairing!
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
            if !remote_addr.starts_with("relay://") {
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

        *self.last_peer_id_for_reconnect.write().await = Some(peer_profile.device_id.clone());
        self.discovery.set_low_power_mode(true);
        self.record_log(
            "info",
            format!(
                "Connected to {} via {} ({})",
                peer_profile.name,
                transport.label(),
                remote_addr
            ),
        )
        .await;

        // Multi-tier priority lanes:
        // 1) Heartbeat lane (Ping/Pong - never starved)
        // 2) Discrete control/click/key/clipboard/file lane
        // 3) Coalesced relative mouse delta slot (eliminates 1000Hz Wi-Fi TCP bufferbloat)
        // 4) Single-slot drop-oldest video frame lane
        let session_id = self.next_session_id.fetch_add(1, Ordering::SeqCst);
        let (ping_tx, mut ping_rx) = mpsc::channel::<Message>(32);
        let (msg_tx, mut msg_rx) = mpsc::channel::<Message>(256);
        let pending_mouse_delta = Arc::new(std::sync::Mutex::new((0.0f64, 0.0f64)));
        let mouse_notify = Arc::new(Notify::new());
        let latest_frame = Arc::new(Mutex::new(None::<ScreenFrame>));
        let frame_notify = Arc::new(Notify::new());
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

        *self.active_session.lock().await = Some(ActiveSessionHandle {
            session_id,
            tx: msg_tx.clone(),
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
            snap.transport_label = transport.label().to_string();
            snap.is_wired = transport.is_wired();
            snap.sas_pin = Some(sas_pin);
            snap.controlling_peer = false;
            snap.peer_controlling_us = false;
            snap.remote_desktop_active = false;
            self.emit_session(&snap);
            snap.clone()
        };

        if let Some(tx) = reverse_connected_tx.take() {
            let _ = tx.send(Ok(snapshot_clone));
        }

        let is_logical_initiator = if is_reverse_dial {
            false
        } else {
            tcp_is_initiator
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

        // Reset session traffic counters on new session
        self.bytes_sent.store(0, Ordering::Relaxed);
        self.bytes_recv.store(0, Ordering::Relaxed);
        self.tx_bytes_per_sec.store(0, Ordering::Relaxed);
        self.rx_bytes_per_sec.store(0, Ordering::Relaxed);
        self.refresh_tray_now().await;

        // Priority-biased writer task: Heartbeat > Discrete Control/Clicks/Keys > Coalesced Mouse > Video
        let writer_mouse_delta = pending_mouse_delta.clone();
        let writer_mouse_notify = mouse_notify.clone();
        let writer_frame_slot = latest_frame.clone();
        let writer_notify = frame_notify.clone();
        let writer_frames_sent = self.frames_sent.clone();
        let writer_bytes_sent = self.bytes_sent.clone();
        let writer_handle = tauri::async_runtime::spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    maybe_ping = ping_rx.recv() => {
                        let Some(msg) = maybe_ping else { break };
                        match enc_tx.send_counted(&mut write_half, &msg).await {
                            Ok(n) => {
                                writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                            }
                            Err(err) => {
                                debug!("Heartbeat writer closed: {}", err);
                                break;
                            }
                        }
                    }
                    maybe_msg = msg_rx.recv() => {
                        let Some(msg) = maybe_msg else { break };
                        // Flush any accumulated mouse delta right before a click/scroll/key so
                        // button presses land at the exact latest cursor position!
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
                                match enc_tx
                                    .send_counted(&mut write_half, &Message::Input(InputEvent::MouseMoveRel { dx, dy }))
                                    .await
                                {
                                    Ok(n) => {
                                        writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                                    }
                                    Err(err) => {
                                        debug!("Mouse flush before button closed: {}", err);
                                        break;
                                    }
                                }
                            }
                        }
                        match enc_tx.send_counted(&mut write_half, &msg).await {
                            Ok(n) => {
                                writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                            }
                            Err(err) => {
                                debug!("Priority writer closed: {}", err);
                                break;
                            }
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
                            match enc_tx
                                .send_counted(&mut write_half, &Message::Input(InputEvent::MouseMoveRel { dx, dy }))
                                .await
                            {
                                Ok(n) => {
                                    writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                                }
                                Err(err) => {
                                    debug!("Mouse writer closed: {}", err);
                                    break;
                                }
                            }
                        }
                    }
                    _ = writer_notify.notified() => {
                        let frame_opt = writer_frame_slot.lock().await.take();
                        if let Some(frame) = frame_opt {
                            match enc_tx.send_counted(&mut write_half, &Message::ScreenFrame(frame)).await {
                                Ok(n) => {
                                    writer_bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
                                }
                                Err(err) => {
                                    debug!("Video writer closed: {}", err);
                                    break;
                                }
                            }
                            writer_frames_sent.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            }
        });

        // Heartbeat + 12s dead-peer watchdog (resilient to campus/public Wi-Fi jitter spikes)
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
                    warn!("Peer heartbeat timed out ({}ms silent) — closing dead session", silent_ms);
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

        // Reader task (guarded by `session_id` so a replaced session NEVER cleans up a newer session!)
        let reader_engine = self.clone();
        let reader_tx = msg_tx.clone();
        let reader_ping_tx = ping_tx.clone();
        let reader_pong_ref = last_pong_ms.clone();
        let reader_bytes_recv = self.bytes_recv.clone();
        tauri::async_runtime::spawn(async move {
            let mut dropped_unexpectedly = false;
            let mut replaced_by_newer = false;
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        replaced_by_newer = true;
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
                                    .handle_peer_message(msg, &reader_tx, &reader_ping_tx, session_id)
                                    .await;
                            }
                            Err(err) => {
                                info!("Peer stream closed: {}", err);
                                dropped_unexpectedly = true;
                                break;
                            }
                        }
                    }
                }
            }
            ping_handle.abort();
            writer_handle.abort();

            if !replaced_by_newer {
                reader_engine.cleanup_after_disconnect(Some(session_id)).await;
            }

            if dropped_unexpectedly && !reader_engine.intentional_disconnect.load(Ordering::Relaxed) {
                reader_engine.emit_toast("warning", "connection_lost", None);
                if let Some(pid) = reader_engine.last_peer_id_for_reconnect.read().await.clone() {
                    reader_engine.spawn_backoff_reconnect(pid);
                }
            }
        });

        Ok(())
    }

    async fn handle_peer_message(
        self: &Arc<Self>,
        msg: Message,
        reply_tx: &mpsc::Sender<Message>,
        ping_reply_tx: &mpsc::Sender<Message>,
        session_id: u64,
    ) {
        match msg {
            Message::Ping { seq, sent_at_ms } => {
                let _ = ping_reply_tx.send(Message::Pong { seq, sent_at_ms }).await;
            }
            Message::Pong { sent_at_ms, .. } => {
                let rtt = now_ms().saturating_sub(sent_at_ms) as u32;
                let mut snap = self.session_snapshot.write().await;
                snap.rtt_ms = Some(rtt);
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
                self.handle_file_offer(offer, reply_tx).await;
            }
            Message::FileAccept {
                transfer_id,
                accepted,
            } => {
                if accepted {
                    self.spawn_file_upload(transfer_id, reply_tx.clone()).await;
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
            Message::Disconnect { .. } => {
                self.intentional_disconnect.store(true, Ordering::Relaxed);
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
        self.send_to_peer(Message::UpdateVideoConfig(cfg)).await;
        Ok(())
    }

    pub async fn stop_remote_desktop(&self) -> Result<()> {
        self.send_to_peer(Message::StopRemoteDesktop).await;
        let mut snap = self.session_snapshot.write().await;
        snap.remote_desktop_active = false;
        self.emit_session(&snap);
        Ok(())
    }

    pub async fn send_remote_input(&self, event: InputEvent) -> Result<()> {
        let ev = match event {
            InputEvent::Key { key, pressed } => {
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

            let mut offset = 0u64;
            let mut buf = vec![0u8; 256 * 1024];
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
        let tx = {
            self.active_session
                .lock()
                .await
                .as_ref()
                .map(|s| s.tx.clone())
        };
        if let Some(sender) = tx {
            let _ = sender.send(msg).await;
        }
    }

    pub async fn disconnect(&self) {
        self.intentional_disconnect.store(true, Ordering::Relaxed);
        self.flush_outgoing_inputs().await;
        self.send_to_peer(Message::Disconnect {
            reason: "User disconnected".into(),
        })
        .await;
        self.teardown_current_session().await;
        self.cleanup_after_disconnect(None).await;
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

        // Apply global shortcuts flag immediately
        self.shortcuts_enabled
            .store(new_cfg.global_shortcuts_enabled, Ordering::Relaxed);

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
            control_port: cfg.control_port,
            discovery_port: cfg.discovery_port,
            connected: snap.connected,
            transport_label: snap.transport_label,
            rtt_ms: snap.rtt_ms,
            input_events_sent: self.input_events_sent.load(Ordering::Relaxed),
            input_events_received: self.input_events_received.load(Ordering::Relaxed),
            frames_sent: self.frames_sent.load(Ordering::Relaxed),
            frames_dropped: self.frames_dropped.load(Ordering::Relaxed),
            reconnect_count: self.reconnect_count.load(Ordering::Relaxed),
            wired_upgrade_count: self.wired_upgrade_count.load(Ordering::Relaxed),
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
