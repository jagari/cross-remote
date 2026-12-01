use anyhow::Result;
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, RwLock};
use tracing::{debug, trace, warn};

use crate::protocol::{DeviceProfile, LinkTransport, OsType, PROTOCOL_VERSION};

const BEACON_MAGIC: &str = "CROSS_REMOTE_BEACON_V1";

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
            .max_by_key(|ep| (ep.transport.priority(), ep.last_seen_ms))
    }

    pub fn sort_endpoints(&mut self) {
        self.endpoints.sort_by(|a, b| {
            b.transport
                .priority()
                .cmp(&a.transport.priority())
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
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Classifies a local network interface into USB/Thunderbolt Direct, Wired Ethernet,
/// Wi-Fi, or VPN/Mesh so wired links are always prioritized over wireless.
pub fn classify_interface(name: &str, ip: Ipv4Addr) -> LinkTransport {
    let lower = name.to_ascii_lowercase();
    let octets = ip.octets();

    // Link-local 169.254.0.0/16 is typically direct USB-C / Thunderbolt / Ethernet cable without DHCP
    if octets[0] == 169 && octets[1] == 254 {
        return LinkTransport::UsbDirect;
    }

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

/// Enumerates all active non-loopback IPv4 interfaces with their subnet broadcast address.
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
    low_power_mode: Arc<AtomicBool>,
}

impl DiscoveryService {
    pub fn set_low_power_mode(&self, enabled: bool) {
        self.low_power_mode.store(enabled, Ordering::Relaxed);
    }

    pub fn start(local_profile: Arc<RwLock<DeviceProfile>>, discovery_port: u16) -> Result<Self> {
        let peers = Arc::new(RwLock::new(HashMap::<String, DiscoveredPeer>::new()));
        let (updates_tx, _) = broadcast::channel(32);
        let low_power_mode = Arc::new(AtomicBool::new(false));

        let socket = Arc::new(create_reusable_udp_socket(discovery_port)?);

        // Sender task: broadcasts beacon across EVERY active interface (USB/Thunderbolt/Ethernet/Wi-Fi).
        // Automatically backs off to 5s interval when connected to save CPU/battery.
        {
            let sock = socket.clone();
            let profile_lock = local_profile.clone();
            let lp = low_power_mode.clone();
            tokio::spawn(async move {
                loop {
                    let wait = if lp.load(Ordering::Relaxed) {
                        Duration::from_secs(5)
                    } else {
                        Duration::from_millis(1800)
                    };
                    tokio::time::sleep(wait).await;
                    let ifaces = list_local_interfaces();
                    let profile = profile_lock.read().await.clone();
                    let advertised_addrs: Vec<(String, LinkTransport)> = ifaces
                        .iter()
                        .map(|i| (i.ip.to_string(), i.transport))
                        .collect();

                    let beacon = DiscoveryBeacon {
                        magic: BEACON_MAGIC.to_string(),
                        protocol_version: PROTOCOL_VERSION,
                        device_id: profile.device_id,
                        name: profile.name,
                        os: profile.os,
                        control_port: profile.control_port,
                        public_key_b64: profile.public_key_b64,
                        advertised_addrs,
                    };

                    let Ok(bytes) = serde_json::to_vec(&beacon) else {
                        continue;
                    };

                    // 1) Limited broadcast 255.255.255.255
                    let global_bcast = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), discovery_port);
                    let _ = sock.send_to(&bytes, global_bcast).await;

                    // 2) Per-interface subnet broadcast (crucial for USB-C / Thunderbolt / secondary NICs)
                    for iface in &ifaces {
                        let target = SocketAddr::new(IpAddr::V4(iface.broadcast), discovery_port);
                        let _ = sock.send_to(&bytes, target).await;
                    }
                    trace!("Sent discovery beacon to {} interfaces", ifaces.len());
                }
            });
        }

        // Receiver task: listens for beacons and merges multi-homed endpoints per peer
        {
            let sock = socket.clone();
            let peers_map = peers.clone();
            let profile_lock = local_profile.clone();
            let tx = updates_tx.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                loop {
                    match sock.recv_from(&mut buf).await {
                        Ok((len, src_addr)) => {
                            let Ok(beacon) = serde_json::from_slice::<DiscoveryBeacon>(&buf[..len]) else {
                                continue;
                            };
                            if beacon.magic != BEACON_MAGIC {
                                continue;
                            }
                            let my_id = profile_lock.read().await.device_id.clone();
                            if beacon.device_id == my_id {
                                continue;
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

                            // Upsert source IP endpoint
                            upsert_endpoint(&mut entry.endpoints, src_ip, beacon.control_port, inferred_transport, ts);

                            // Also register any additional advertised addresses (e.g. wired NICs)
                            for (adv_ip, adv_transport) in beacon.advertised_addrs {
                                upsert_endpoint(&mut entry.endpoints, adv_ip, beacon.control_port, adv_transport, ts);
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
            low_power_mode,
        })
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
}

fn upsert_endpoint(
    endpoints: &mut Vec<DiscoveredEndpoint>,
    ip: String,
    port: u16,
    transport: LinkTransport,
    ts: u64,
) {
    if let Some(existing) = endpoints.iter_mut().find(|e| e.ip == ip && e.port == port) {
        existing.last_seen_ms = ts;
        if transport.priority() > existing.transport.priority() {
            existing.transport = transport;
        }
    } else {
        endpoints.push(DiscoveredEndpoint {
            ip,
            port,
            transport,
            last_seen_ms: ts,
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
    fn peer_selects_wired_endpoint_over_wifi() {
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
                },
                DiscoveredEndpoint {
                    ip: "169.254.10.2".into(),
                    port: 24800,
                    transport: LinkTransport::UsbDirect,
                    last_seen_ms: 100,
                },
            ],
            best_transport: LinkTransport::Wifi,
            last_seen_ms: 200,
        };
        peer.sort_endpoints();
        assert_eq!(peer.best_transport, LinkTransport::UsbDirect);
        assert_eq!(peer.best_endpoint().unwrap().ip, "169.254.10.2");
    }
}
