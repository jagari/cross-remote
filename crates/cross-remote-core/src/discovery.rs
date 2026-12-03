use anyhow::Result;
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, Notify, RwLock};
use tracing::{debug, trace, warn};

use crate::protocol::{DeviceProfile, LinkTransport, OsType, PROTOCOL_VERSION};

const BEACON_MAGIC: &str = "CROSS_REMOTE_BEACON_V1";
const REVERSE_CONNECT_MAGIC: &str = "CROSS_REMOTE_REV_V1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalInterfaceInfo {
    pub name: String,
    pub ip: Ipv4Addr,
    pub broadcast: Ipv4Addr,
    pub transport: LinkTransport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredEndpoint {
    pub ip: String,
    pub port: u16,
    pub transport: LinkTransport,
    pub last_seen_ms: u64,
    /// True when we directly received a UDP packet from this IP on the local network.
    #[serde(default)]
    pub verified_reachable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub device_id: String,
    pub name: String,
    pub os: OsType,
    pub public_key_b64: String,
    pub control_port: u16,
    pub endpoints: Vec<DiscoveredEndpoint>,
    pub best_transport: LinkTransport,
    pub last_seen_ms: u64,
}

impl DiscoveredPeer {
    pub fn best_endpoint(&self) -> Option<&DiscoveredEndpoint> {
        self.endpoints
            .iter()
            .max_by_key(|ep| (ep.verified_reachable, ep.transport.priority(), ep.last_seen_ms))
    }

    pub fn sort_endpoints(&mut self) {
        self.endpoints.sort_by(|a, b| {
            b.verified_reachable
                .cmp(&a.verified_reachable)
                .then_with(|| b.transport.priority().cmp(&a.transport.priority()))
                .then_with(|| b.last_seen_ms.cmp(&a.last_seen_ms))
        });
        if let Some(best) = self.endpoints.first() {
            self.best_transport = best.transport;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DiscoveryBeacon {
    magic: String,
    protocol_version: u16,
    device_id: String,
    name: String,
    os: OsType,
    control_port: u16,
    public_key_b64: String,
    /// Advertised interface addresses along with their detected transport type.
    advertised_addrs: Vec<(String, LinkTransport)>,
    /// True when sent as a direct unicast probe to a saved/known IP (e.g. Tailscale/VPN
    /// or broadcast-isolated Wi-Fi); receiver replies immediately with a unicast beacon.
    #[serde(default)]
    is_probe: bool,
}

/// UDP signaling packet sent when a direct TCP connect fails (e.g., Windows Firewall blocking
/// inbound TCP on Public/school Wi-Fi). Prompts the peer to initiate an outbound TCP connection
/// back while preserving full E2EE + 6-digit SAS PIN user consent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReverseConnectRequest {
    pub magic: String,
    pub requester_device_id: String,
    pub requester_name: String,
    pub requester_public_key_b64: String,
    pub target_device_id: String,
    pub control_port: u16,
    pub endpoints: Vec<(String, LinkTransport)>,
}

#[derive(Debug, Clone)]
pub struct IncomingReverseConnect {
    pub request: ReverseConnectRequest,
    pub source_ip: IpAddr,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Returns true for virtual, hypervisor, container, Bluetooth, or internal OS interfaces
/// (e.g. Windows `vEthernet (WSL)`, Hyper-V, VirtualBox, VMware, Docker, macOS `awdl0`/`llw0`)
/// that are NOT reachable by another physical computer on the LAN and must not hijack
/// wired transport priority.
pub fn is_virtual_or_internal_interface(name: &str, ip: Ipv4Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return true;
    }

    let lower = name.to_ascii_lowercase();
    lower.contains("vethernet")
        || lower.contains("hyper-v")
        || lower.contains("wsl")
        || lower.contains("vmware")
        || lower.contains("vmnet")
        || lower.contains("virtualbox")
        || lower.contains("vbox")
        || lower.contains("docker")
        || lower.contains("podman")
        || lower.starts_with("br-")
        || lower.starts_with("virbr")
        || lower.starts_with("cni")
        || lower.contains("flannel")
        || lower.contains("bluetooth")
        || lower.starts_with("bnep")
        || lower.contains("npcap")
        || lower.contains("teredo")
        || lower.contains("isatap")
        || lower.contains("pseudo")
        || lower.contains("loopback")
        || lower.starts_with("awdl")
        || lower.starts_with("llw")
        || lower.starts_with("anpi")
        || lower.starts_with("ap1")
        || lower.starts_with("stf")
        || lower.starts_with("gif")
}

/// Classifies a local network interface into USB/Thunderbolt Direct, Wired Ethernet,
/// Wi-Fi, or VPN/Mesh so wired links are always prioritized over wireless.
pub fn classify_interface(name: &str, ip: Ipv4Addr) -> LinkTransport {
    if is_virtual_or_internal_interface(name, ip) {
        return LinkTransport::Unknown;
    }

    let lower = name.to_ascii_lowercase();
    let octets = ip.octets();

    // Explicit USB / Thunderbolt / Bridge interfaces
    if lower.contains("bridge")
        || lower.contains("thunderbolt")
        || lower.contains("usb")
        || lower.contains("rndis")
        || lower.contains("ncm")
        || lower.contains("cdc")
        || lower.contains("ipheth")
    {
        return LinkTransport::UsbDirect;
    }

    // Link-local 169.254.0.0/16 is typically direct USB-C / Thunderbolt / Ethernet cable without DHCP
    if octets[0] == 169 && octets[1] == 254 {
        return LinkTransport::UsbDirect;
    }

    // Tailscale / ZeroTier / WireGuard / VPN interfaces (100.64.0.0/10 CGNAT or tunnel names)
    if (octets[0] == 100 && (64..=127).contains(&octets[1]))
        || lower.starts_with("utun")
        || lower.starts_with("tun")
        || lower.starts_with("tap")
        || lower.contains("tailscale")
        || lower.contains("zerotier")
        || lower.contains("wireguard")
        || lower.starts_with("wg")
        || lower.starts_with("zt")
    {
        return LinkTransport::Vpn;
    }

    // Wi-Fi indicators across macOS, Windows, Linux
    if lower.contains("wi-fi")
        || lower.contains("wifi")
        || lower.contains("wlan")
        || lower.contains("wireless")
        || lower.starts_with("wl")
        || lower.contains("airport")
    {
        return LinkTransport::Wifi;
    }

    // Wired Ethernet indicators
    if lower.contains("ethernet")
        || lower.contains("이더넷")
        || lower.starts_with("eth")
        || lower.starts_with("enp")
        || lower.starts_with("eno")
        || lower.starts_with("ens")
        || lower.contains("realtek")
        || lower.contains("intel")
        || lower.contains("lan")
    {
        return LinkTransport::Ethernet;
    }

    // macOS heuristic: en0 on MacBooks is typically built-in Wi-Fi, while en1..en15
    // are Thunderbolt / USB-C Ethernet adapters or docks.
    #[cfg(target_os = "macos")]
    {
        if lower == "en0" {
            return LinkTransport::Wifi;
        }
        if lower.starts_with("en") {
            return LinkTransport::Ethernet;
        }
    }

    LinkTransport::Unknown
}

/// Enumerates all active non-loopback, non-virtual IPv4 interfaces with their subnet broadcast address.
pub fn list_local_interfaces() -> Vec<LocalInterfaceInfo> {
    let Ok(ifaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for iface in ifaces {
        if iface.is_loopback() {
            continue;
        }
        if let if_addrs::IfAddr::V4(v4) = iface.addr {
            let ip = v4.ip;
            if is_virtual_or_internal_interface(&iface.name, ip) {
                continue;
            }
            let mask = v4.netmask;
            let bcast = v4.broadcast.unwrap_or_else(|| {
                let ip_u32 = u32::from(ip);
                let mask_u32 = u32::from(mask);
                Ipv4Addr::from(ip_u32 | !mask_u32)
            });
            let transport = classify_interface(&iface.name, ip);
            result.push(LocalInterfaceInfo {
                name: iface.name,
                ip,
                broadcast: bcast,
                transport,
            });
        }
    }

    // Sort wired interfaces first
    result.sort_by(|a, b| b.transport.priority().cmp(&a.transport.priority()));
    result
}

/// Deterministic fingerprint of active local network interfaces for detecting
/// Wi-Fi changes, sleep/wake recovery, and USB/Ethernet cable plug/unplug events.
pub fn interface_fingerprint() -> String {
    let mut parts: Vec<String> = list_local_interfaces()
        .into_iter()
        .map(|i| format!("{}:{}:{:?}", i.name, i.ip, i.transport))
        .collect();
    parts.sort();
    parts.join("|")
}

/// Classifies the physical transport of an established socket by matching its local IP
/// (or matching peer subnet) against active local interfaces, avoiding `Unknown` on
/// standard RFC1918 LAN addresses (`192.168.x.x`, `10.x.x.x`).
pub fn classify_socket_transport(local_ip: Option<IpAddr>, peer_ip: IpAddr) -> LinkTransport {
    let ifaces = list_local_interfaces();

    if let Some(IpAddr::V4(local_v4)) = local_ip {
        if !local_v4.is_unspecified() {
            if let Some(found) = ifaces.iter().find(|i| i.ip == local_v4) {
                if found.transport != LinkTransport::Unknown {
                    return found.transport;
                }
            }
        }
    }

    if let IpAddr::V4(peer_v4) = peer_ip {
        let direct = classify_interface("", peer_v4);
        if direct != LinkTransport::Unknown {
            return direct;
        }
        // Fallback: match peer IP to the local interface whose subnet contains it
        let peer_u32 = u32::from(peer_v4);
        for iface in &ifaces {
            let local_u32 = u32::from(iface.ip);
            let bcast_u32 = u32::from(iface.broadcast);
            let host_mask = bcast_u32 ^ local_u32;
            let net_mask = !host_mask;
            if net_mask != 0 && (peer_u32 & net_mask) == (local_u32 & net_mask) {
                return iface.transport;
            }
        }
    }

    LinkTransport::Unknown
}

fn create_reusable_udp_socket(port: u16) -> Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(not(target_os = "windows"))]
    {
        let _ = socket.set_reuse_port(true);
    }
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    let addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port);
    socket.bind(&addr.into())?;
    let std_sock: std::net::UdpSocket = socket.into();
    Ok(UdpSocket::from_std(std_sock)?)
}

pub struct DiscoveryService {
    peers: Arc<RwLock<HashMap<String, DiscoveredPeer>>>,
    updates_tx: broadcast::Sender<Vec<DiscoveredPeer>>,
    reverse_req_tx: broadcast::Sender<IncomingReverseConnect>,
    low_power_mode: Arc<AtomicBool>,
    probe_targets: Arc<RwLock<Vec<String>>>,
    scan_notify: Arc<Notify>,
    socket: Arc<UdpSocket>,
    local_profile: Arc<RwLock<DeviceProfile>>,
    discovery_port: u16,
}

impl DiscoveryService {
    pub fn set_low_power_mode(&self, enabled: bool) {
        self.low_power_mode.store(enabled, Ordering::Relaxed);
    }

    /// Updates direct unicast probe target IPs (from Saved Devices / Trusted Peers)
    /// so peers across VPNs (Tailscale/ZeroTier) or broadcast-blocked Wi-Fi still show online.
    pub async fn set_probe_targets(&self, targets: Vec<String>) {
        let mut unique = Vec::new();
        for raw in targets {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with("relay://") {
                continue;
            }
            let ip_part = trimmed
                .rsplit_once(':')
                .map(|(h, _)| h)
                .unwrap_or(trimmed);
            if ip_part.parse::<Ipv4Addr>().is_ok() {
                let s = ip_part.to_string();
                if !unique.contains(&s) {
                    unique.push(s);
                }
            }
        }
        *self.probe_targets.write().await = unique;
        self.scan_notify.notify_one();
    }

    /// Triggers an immediate discovery broadcast + unicast probe burst
    /// (called on network interface change, wake from sleep, or manual refresh).
    pub fn trigger_immediate_scan(&self) {
        self.scan_notify.notify_one();
    }

    pub fn start(local_profile: Arc<RwLock<DeviceProfile>>, discovery_port: u16) -> Result<Self> {
        let peers = Arc::new(RwLock::new(HashMap::<String, DiscoveredPeer>::new()));
        let (updates_tx, _) = broadcast::channel(32);
        let (reverse_req_tx, _) = broadcast::channel(16);
        let low_power_mode = Arc::new(AtomicBool::new(false));
        let probe_targets = Arc::new(RwLock::new(Vec::<String>::new()));
        let scan_notify = Arc::new(Notify::new());

        let socket = Arc::new(create_reusable_udp_socket(discovery_port)?);

        // Sender task: broadcasts beacon across EVERY active interface (USB/Thunderbolt/Ethernet/Wi-Fi)
        // AND sends direct unicast probes to known saved/VPN peer IPs.
        // Automatically backs off to 5s interval when connected to save CPU/battery,
        // and wakes immediately when `scan_notify` fires on network changes.
        {
            let sock = socket.clone();
            let profile_lock = local_profile.clone();
            let lp = low_power_mode.clone();
            let probes = probe_targets.clone();
            let notify = scan_notify.clone();
            tokio::spawn(async move {
                let mut first_run = true;
                loop {
                    if !first_run {
                        let wait = if lp.load(Ordering::Relaxed) {
                            Duration::from_secs(5)
                        } else {
                            Duration::from_millis(1800)
                        };
                        tokio::select! {
                            _ = tokio::time::sleep(wait) => {}
                            _ = notify.notified() => {}
                        }
                    }
                    first_run = false;

                    let ifaces = list_local_interfaces();
                    let profile = profile_lock.read().await.clone();
                    let advertised_addrs: Vec<(String, LinkTransport)> = ifaces
                        .iter()
                        .map(|i| (i.ip.to_string(), i.transport))
                        .collect();

                    let beacon = DiscoveryBeacon {
                        magic: BEACON_MAGIC.to_string(),
                        protocol_version: PROTOCOL_VERSION,
                        device_id: profile.device_id.clone(),
                        name: profile.name.clone(),
                        os: profile.os,
                        control_port: profile.control_port,
                        public_key_b64: profile.public_key_b64.clone(),
                        advertised_addrs: advertised_addrs.clone(),
                        is_probe: false,
                    };

                    if let Ok(bytes) = serde_json::to_vec(&beacon) {
                        // 1) Limited broadcast 255.255.255.255
                        let global_bcast =
                            SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), discovery_port);
                        let _ = sock.send_to(&bytes, global_bcast).await;

                        // 2) Per-interface subnet broadcast (crucial for USB-C / Thunderbolt / secondary NICs)
                        for iface in &ifaces {
                            let target =
                                SocketAddr::new(IpAddr::V4(iface.broadcast), discovery_port);
                            let _ = sock.send_to(&bytes, target).await;
                        }
                    }

                    // 3) Unicast active probes to saved / VPN peer IPs (works even when UDP broadcast is blocked!)
                    let target_ips = probes.read().await.clone();
                    if !target_ips.is_empty() {
                        let probe_beacon = DiscoveryBeacon {
                            is_probe: true,
                            ..beacon
                        };
                        if let Ok(probe_bytes) = serde_json::to_vec(&probe_beacon) {
                            for ip_str in target_ips {
                                if let Ok(v4) = ip_str.parse::<Ipv4Addr>() {
                                    // Skip our own local IPs
                                    if ifaces.iter().any(|i| i.ip == v4) {
                                        continue;
                                    }
                                    let target = SocketAddr::new(IpAddr::V4(v4), discovery_port);
                                    let _ = sock.send_to(&probe_bytes, target).await;
                                }
                            }
                        }
                    }

                    trace!("Sent discovery beacon to {} interfaces", ifaces.len());
                }
            });
        }

        // Receiver task: listens for beacons AND reverse-connect signaling packets
        {
            let sock = socket.clone();
            let peers_map = peers.clone();
            let profile_lock = local_profile.clone();
            let tx = updates_tx.clone();
            let rev_tx = reverse_req_tx.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                loop {
                    match sock.recv_from(&mut buf).await {
                        Ok((len, src_addr)) => {
                            let slice = &buf[..len];

                            // Check for reverse-connect signaling packet first if not a beacon
                            if let Ok(req) = serde_json::from_slice::<ReverseConnectRequest>(slice) {
                                if req.magic == REVERSE_CONNECT_MAGIC {
                                    let my_id = profile_lock.read().await.device_id.clone();
                                    if req.target_device_id == my_id && req.requester_device_id != my_id {
                                        debug!(
                                            "Received ReverseConnectRequest from {} ({}) via {}",
                                            req.requester_name, req.requester_device_id, src_addr.ip()
                                        );
                                        let _ = rev_tx.send(IncomingReverseConnect {
                                            request: req,
                                            source_ip: src_addr.ip(),
                                        });
                                    }
                                    continue;
                                }
                            }

                            let Ok(beacon) = serde_json::from_slice::<DiscoveryBeacon>(slice) else {
                                continue;
                            };
                            if beacon.magic != BEACON_MAGIC {
                                continue;
                            }
                            let my_id = profile_lock.read().await.device_id.clone();
                            if beacon.device_id == my_id {
                                continue;
                            }

                            // If this arrived as an active unicast probe, immediately send a direct
                            // unicast reply beacon so the requester discovers us even across VPNs or
                            // broadcast-isolated Wi-Fi!
                            if beacon.is_probe {
                                let profile = profile_lock.read().await.clone();
                                let ifaces = list_local_interfaces();
                                let reply = DiscoveryBeacon {
                                    magic: BEACON_MAGIC.to_string(),
                                    protocol_version: PROTOCOL_VERSION,
                                    device_id: profile.device_id,
                                    name: profile.name,
                                    os: profile.os,
                                    control_port: profile.control_port,
                                    public_key_b64: profile.public_key_b64,
                                    advertised_addrs: ifaces
                                        .iter()
                                        .map(|i| (i.ip.to_string(), i.transport))
                                        .collect(),
                                    is_probe: false,
                                };
                                if let Ok(reply_bytes) = serde_json::to_vec(&reply) {
                                    let _ = sock.send_to(&reply_bytes, src_addr).await;
                                }
                            }

                            let ts = now_ms();
                            let src_ip = src_addr.ip().to_string();
                            let inferred_transport = match src_addr.ip() {
                                IpAddr::V4(v4) => {
                                    // Match advertised transport if available, else classify by IP range
                                    beacon
                                        .advertised_addrs
                                        .iter()
                                        .find(|(ip, _)| ip == &src_ip)
                                        .map(|(_, t)| *t)
                                        .unwrap_or_else(|| classify_interface("", v4))
                                }
                                IpAddr::V6(_) => LinkTransport::Unknown,
                            };

                            let mut map = peers_map.write().await;
                            let entry = map.entry(beacon.device_id.clone()).or_insert_with(|| {
                                debug!("Discovered new peer: {} ({:?}) via {}", beacon.name, beacon.os, src_ip);
                                DiscoveredPeer {
                                    device_id: beacon.device_id.clone(),
                                    name: beacon.name.clone(),
                                    os: beacon.os,
                                    public_key_b64: beacon.public_key_b64.clone(),
                                    control_port: beacon.control_port,
                                    endpoints: Vec::new(),
                                    best_transport: inferred_transport,
                                    last_seen_ms: ts,
                                }
                            });

                            entry.name = beacon.name;
                            entry.os = beacon.os;
                            entry.control_port = beacon.control_port;
                            entry.public_key_b64 = beacon.public_key_b64;
                            entry.last_seen_ms = ts;

                            // Upsert directly-observed source IP endpoint (verified_reachable = true)
                            upsert_endpoint(
                                &mut entry.endpoints,
                                src_ip.clone(),
                                beacon.control_port,
                                inferred_transport,
                                ts,
                                true,
                            );

                            // Also register any additional advertised addresses (not yet verified via direct UDP)
                            for (adv_ip, adv_transport) in beacon.advertised_addrs {
                                let is_src = adv_ip == src_ip;
                                upsert_endpoint(
                                    &mut entry.endpoints,
                                    adv_ip,
                                    beacon.control_port,
                                    adv_transport,
                                    ts,
                                    is_src,
                                );
                            }

                            // Prune stale endpoints (> 18s to accommodate low-power 5s beacons)
                            entry.endpoints.retain(|e| ts.saturating_sub(e.last_seen_ms) < 18_000);
                            entry.sort_endpoints();

                            let snapshot: Vec<DiscoveredPeer> = map.values().cloned().collect();
                            let _ = tx.send(snapshot);
                        }
                        Err(err) => {
                            warn!("Discovery socket recv error: {}", err);
                            tokio::time::sleep(Duration::from_millis(200)).await;
                        }
                    }
                }
            });
        }

        // Pruner task: removes peers silent for > 18s
        {
            let peers_map = peers.clone();
            let tx = updates_tx.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(4));
                loop {
                    interval.tick().await;
                    let ts = now_ms();
                    let mut map = peers_map.write().await;
                    let before = map.len();
                    map.retain(|_, peer| ts.saturating_sub(peer.last_seen_ms) < 18_000);
                    if map.len() != before {
                        let snapshot: Vec<DiscoveredPeer> = map.values().cloned().collect();
                        let _ = tx.send(snapshot);
                    }
                }
            });
        }

        Ok(Self {
            peers,
            updates_tx,
            reverse_req_tx,
            low_power_mode,
            probe_targets,
            scan_notify,
            socket,
            local_profile,
            discovery_port,
        })
    }

    /// Sends a UDP reverse-connect request to `target_device_id` (both unicast to known peer IPs
    /// and subnet broadcast) so peers behind an inbound Windows Firewall on Public Wi-Fi can
    /// establish an outbound TCP connection back to us.
    pub async fn send_reverse_connect_request(
        &self,
        target_device_id: &str,
        target_ips: &[String],
    ) -> Result<()> {
        let profile = self.local_profile.read().await.clone();
        let ifaces = list_local_interfaces();
        let endpoints: Vec<(String, LinkTransport)> = ifaces
            .iter()
            .map(|i| (i.ip.to_string(), i.transport))
            .collect();

        let req = ReverseConnectRequest {
            magic: REVERSE_CONNECT_MAGIC.to_string(),
            requester_device_id: profile.device_id,
            requester_name: profile.name,
            requester_public_key_b64: profile.public_key_b64,
            target_device_id: target_device_id.to_string(),
            control_port: profile.control_port,
            endpoints,
        };
        let bytes = serde_json::to_vec(&req)?;

        // Send twice (200ms apart) in case a single UDP datagram is dropped on busy Wi-Fi
        for attempt in 0..2 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            for ip_str in target_ips {
                if let Ok(ip) = ip_str.parse::<IpAddr>() {
                    let target = SocketAddr::new(ip, self.discovery_port);
                    let _ = self.socket.send_to(&bytes, target).await;
                }
            }
            let global_bcast =
                SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), self.discovery_port);
            let _ = self.socket.send_to(&bytes, global_bcast).await;
            for iface in &ifaces {
                let target = SocketAddr::new(IpAddr::V4(iface.broadcast), self.discovery_port);
                let _ = self.socket.send_to(&bytes, target).await;
            }
        }
        Ok(())
    }

    pub async fn get_peers(&self) -> Vec<DiscoveredPeer> {
        let mut list: Vec<DiscoveredPeer> = self.peers.read().await.values().cloned().collect();
        list.sort_by(|a, b| {
            b.best_transport
                .priority()
                .cmp(&a.best_transport.priority())
                .then_with(|| a.name.cmp(&b.name))
        });
        list
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Vec<DiscoveredPeer>> {
        self.updates_tx.subscribe()
    }

    pub fn subscribe_reverse_requests(&self) -> broadcast::Receiver<IncomingReverseConnect> {
        self.reverse_req_tx.subscribe()
    }
}

fn upsert_endpoint(
    endpoints: &mut Vec<DiscoveredEndpoint>,
    ip: String,
    port: u16,
    transport: LinkTransport,
    ts: u64,
    verified_reachable: bool,
) {
    if let Some(existing) = endpoints.iter_mut().find(|e| e.ip == ip && e.port == port) {
        existing.last_seen_ms = ts;
        if verified_reachable {
            existing.verified_reachable = true;
        }
        if transport.priority() > existing.transport.priority() {
            existing.transport = transport;
        }
    } else {
        endpoints.push(DiscoveredEndpoint {
            ip,
            port,
            transport,
            last_seen_ms: ts,
            verified_reachable,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_wired_usb_wifi_vpn_accurately() {
        assert_eq!(classify_interface("bridge0", Ipv4Addr::new(169, 254, 12, 3)), LinkTransport::UsbDirect);
        assert_eq!(classify_interface("Ethernet 2", Ipv4Addr::new(192, 168, 1, 50)), LinkTransport::Ethernet);
        assert_eq!(classify_interface("Wi-Fi", Ipv4Addr::new(192, 168, 1, 51)), LinkTransport::Wifi);
        assert_eq!(classify_interface("utun4", Ipv4Addr::new(100, 101, 20, 5)), LinkTransport::Vpn);
    }

    #[test]
    fn filters_virtual_and_internal_adapters() {
        assert!(is_virtual_or_internal_interface("vEthernet (WSL (Hyper-V firewall))", Ipv4Addr::new(172, 24, 80, 1)));
        assert!(is_virtual_or_internal_interface("vEthernet (Default Switch)", Ipv4Addr::new(172, 20, 10, 1)));
        assert!(is_virtual_or_internal_interface("VirtualBox Host-Only Ethernet Adapter", Ipv4Addr::new(192, 168, 56, 1)));
        assert!(is_virtual_or_internal_interface("VMware Network Adapter VMnet8", Ipv4Addr::new(192, 168, 137, 1)));
        assert!(is_virtual_or_internal_interface("awdl0", Ipv4Addr::new(169, 254, 1, 2)));
        assert_eq!(
            classify_interface("vEthernet (WSL)", Ipv4Addr::new(172, 24, 80, 1)),
            LinkTransport::Unknown
        );
        assert!(!is_virtual_or_internal_interface("Wi-Fi", Ipv4Addr::new(10, 20, 30, 40)));
        assert!(!is_virtual_or_internal_interface("Ethernet", Ipv4Addr::new(192, 168, 0, 10)));
        assert!(!is_virtual_or_internal_interface("bridge0", Ipv4Addr::new(169, 254, 12, 3)));
    }

    #[test]
    fn peer_selects_wired_endpoint_over_wifi_and_prefers_verified_reachable() {
        let mut peer = DiscoveredPeer {
            device_id: "p1".into(),
            name: "Win Desktop".into(),
            os: OsType::Windows,
            public_key_b64: "abc".into(),
            control_port: 24800,
            endpoints: vec![
                DiscoveredEndpoint {
                    ip: "192.168.1.20".into(),
                    port: 24800,
                    transport: LinkTransport::Wifi,
                    last_seen_ms: 200,
                    verified_reachable: true,
                },
                DiscoveredEndpoint {
                    ip: "169.254.10.2".into(),
                    port: 24800,
                    transport: LinkTransport::UsbDirect,
                    last_seen_ms: 100,
                    verified_reachable: true,
                },
            ],
            best_transport: LinkTransport::Wifi,
            last_seen_ms: 200,
        };
        peer.sort_endpoints();
        assert_eq!(peer.best_transport, LinkTransport::UsbDirect);
        assert_eq!(peer.best_endpoint().unwrap().ip, "169.254.10.2");

        // Unverified fake/disconnected wired IP must NOT beat verified Wi-Fi IP
        let mut school_laptop = DiscoveredPeer {
            device_id: "p2".into(),
            name: "Friend Laptop".into(),
            os: OsType::Windows,
            public_key_b64: "def".into(),
            control_port: 24800,
            endpoints: vec![
                DiscoveredEndpoint {
                    ip: "10.20.30.40".into(),
                    port: 24800,
                    transport: LinkTransport::Wifi,
                    last_seen_ms: 200,
                    verified_reachable: true,
                },
                DiscoveredEndpoint {
                    ip: "169.254.99.5".into(),
                    port: 24800,
                    transport: LinkTransport::UsbDirect,
                    last_seen_ms: 200,
                    verified_reachable: false,
                },
            ],
            best_transport: LinkTransport::Unknown,
            last_seen_ms: 200,
        };
        school_laptop.sort_endpoints();
        assert_eq!(school_laptop.best_transport, LinkTransport::Wifi);
        assert_eq!(school_laptop.best_endpoint().unwrap().ip, "10.20.30.40");
    }
}
