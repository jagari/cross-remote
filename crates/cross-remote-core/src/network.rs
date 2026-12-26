use anyhow::{bail, Context, Result};
use socket2::{SockRef, TcpKeepalive};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::task::JoinSet;
use tokio::time::timeout;
use tracing::{debug, info};

use crate::crypto::{handshake_stream, HandshakeRole, IdentityKeyPair, SessionCipher};
use crate::discovery::{classify_socket_transport, DiscoveredEndpoint};
use crate::p2p::IrohEstablished;
use crate::protocol::{LinkTransport, TransportProtocol};
use crate::quic::{QuicEstablished, QuicNode};

pub struct EstablishedConnection {
    pub stream: TcpStream,
    pub cipher: SessionCipher,
    pub remote_addr: String,
    pub transport: LinkTransport,
}

/// Unified authenticated transport handle:
/// - `Quic`: direct LAN/USB/VPN multi-stream QUIC (lowest latency, zero HoL)
/// - `Iroh`: global WAN NAT-traversing multi-stream QUIC P2P (automatic hole-punching + relay fallback)
/// - `Tcp`: direct TCP fallback or legacy self-hosted TCP Relay
pub enum EstablishedTransport {
    Quic(QuicEstablished),
    Iroh(IrohEstablished),
    Tcp(EstablishedConnection),
}

impl EstablishedTransport {
    pub fn protocol(&self) -> TransportProtocol {
        match self {
            EstablishedTransport::Quic(_) | EstablishedTransport::Iroh(_) => {
                TransportProtocol::Quic
            }
            EstablishedTransport::Tcp(_) => TransportProtocol::Tcp,
        }
    }

    pub fn remote_addr(&self) -> &str {
        match self {
            EstablishedTransport::Quic(q) => &q.remote_addr,
            EstablishedTransport::Iroh(i) => &i.remote_addr,
            EstablishedTransport::Tcp(t) => &t.remote_addr,
        }
    }

    pub fn transport(&self) -> LinkTransport {
        match self {
            EstablishedTransport::Quic(q) => q.transport,
            EstablishedTransport::Iroh(i) => i.transport,
            EstablishedTransport::Tcp(t) => t.transport,
        }
    }

    pub fn peer_public_key_b64(&self) -> &str {
        match self {
            EstablishedTransport::Quic(q) => &q.cipher.peer_public_key_b64,
            EstablishedTransport::Iroh(i) => &i.cipher.peer_public_key_b64,
            EstablishedTransport::Tcp(t) => &t.cipher.peer_public_key_b64,
        }
    }
}

impl From<IrohEstablished> for EstablishedTransport {
    fn from(i: IrohEstablished) -> Self {
        EstablishedTransport::Iroh(i)
    }
}

impl From<EstablishedConnection> for EstablishedTransport {
    fn from(c: EstablishedConnection) -> Self {
        EstablishedTransport::Tcp(c)
    }
}

impl From<QuicEstablished> for EstablishedTransport {
    fn from(q: QuicEstablished) -> Self {
        EstablishedTransport::Quic(q)
    }
}

fn configure_tcp_socket(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let sock_ref = SockRef::from(stream);
    // Cap OS TCP send buffer to 256 KiB so video/file bursts never accumulate
    // multi-second kernel bufferbloat ahead of heartbeats & mouse/key inputs.
    let _ = sock_ref.set_send_buffer_size(256 * 1024);
    let keepalive = TcpKeepalive::new()
        .with_time(Duration::from_secs(10))
        .with_interval(Duration::from_secs(3));
    let _ = sock_ref.set_tcp_keepalive(&keepalive);
}

fn order_and_dedup_endpoints(
    endpoints: &[DiscoveredEndpoint],
    prefer_wired: bool,
) -> Vec<DiscoveredEndpoint> {
    let mut ordered = endpoints.to_vec();
    ordered.sort_by(|a, b| {
        b.verified_reachable
            .cmp(&a.verified_reachable)
            .then_with(|| {
                if prefer_wired {
                    b.transport.priority().cmp(&a.transport.priority())
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| b.last_seen_ms.cmp(&a.last_seen_ms))
    });

    let mut seen = HashSet::new();
    ordered.retain(|ep| seen.insert((ep.ip.clone(), ep.port)));
    ordered
}

/// Connects to a peer over TCP using staggered parallel Happy-Eyeballs racing across all endpoints.
pub async fn connect_smart(
    endpoints: &[DiscoveredEndpoint],
    identity: &IdentityKeyPair,
    prefer_wired: bool,
) -> Result<EstablishedConnection> {
    if endpoints.is_empty() {
        bail!("no endpoints available for peer");
    }

    let ordered = order_and_dedup_endpoints(endpoints, prefer_wired);

    let mut set = JoinSet::new();
    for (idx, ep) in ordered.into_iter().enumerate() {
        let addr_str = format!("{}:{}", ep.ip, ep.port);
        let transport = ep.transport;
        let id_clone = identity.clone();
        let stagger_ms = if idx == 0 {
            0
        } else if idx == 1 {
            150
        } else {
            250
        };

        set.spawn(async move {
            if stagger_ms > 0 {
                tokio::time::sleep(Duration::from_millis(stagger_ms)).await;
            }
            debug!("Attempting TCP connection to {} ({:?})", addr_str, transport);
            connect_direct_addr(&addr_str, transport, &id_clone, Duration::from_secs(3)).await
        });
    }

    let mut last_err = None;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(conn)) => {
                info!("Connected (TCP) to {} via {:?}", conn.remote_addr, conn.transport);
                set.abort_all();
                return Ok(conn);
            }
            Ok(Err(err)) => {
                debug!("TCP endpoint race attempt failed: {}", err);
                last_err = Some(err);
            }
            Err(err) => {
                last_err = Some(anyhow::anyhow!("connect task join error: {}", err));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("all endpoints failed")))
}

/// Dual-transport Happy-Eyeballs connector:
/// - Gives multi-stream **QUIC (UDP)** a 220ms head-start across top endpoints so LAN/VPN/USB
///   peers get zero-HoL multi-stream connections.
/// - Simultaneously staggers **TCP** fallback attempts so UDP-blocked corporate/school networks
///   still connect effortlessly without noticeable delay.
pub async fn connect_smart_dual(
    endpoints: &[DiscoveredEndpoint],
    identity: &IdentityKeyPair,
    prefer_wired: bool,
    quic_node: Option<&QuicNode>,
) -> Result<EstablishedTransport> {
    if endpoints.is_empty() {
        bail!("no endpoints available for peer");
    }

    let ordered = order_and_dedup_endpoints(endpoints, prefer_wired);
    let mut set = JoinSet::new();

    for (idx, ep) in ordered.into_iter().enumerate() {
        let addr_str = format!("{}:{}", ep.ip, ep.port);
        let transport = ep.transport;

        // 1) QUIC attempt (0ms / 120ms / 220ms head-start)
        if let Some(qnode) = quic_node.cloned() {
            let addr_q = addr_str.clone();
            let id_q = identity.clone();
            let q_stagger = match idx {
                0 => 0,
                1 => 120,
                _ => 220,
            };
            set.spawn(async move {
                if q_stagger > 0 {
                    tokio::time::sleep(Duration::from_millis(q_stagger)).await;
                }
                debug!("Attempting QUIC connection to {} ({:?})", addr_q, transport);
                let conn = qnode
                    .connect_str(&addr_q, transport, &id_q, Duration::from_secs(3))
                    .await?;
                Ok::<EstablishedTransport, anyhow::Error>(EstablishedTransport::Quic(conn))
            });
        }

        // 2) TCP fallback attempt (staggered behind QUIC so QUIC wins when UDP is open)
        let id_t = identity.clone();
        let tcp_stagger = if quic_node.is_some() {
            match idx {
                0 => 220,
                1 => 320,
                _ => 420,
            }
        } else {
            match idx {
                0 => 0,
                1 => 150,
                _ => 250,
            }
        };
        set.spawn(async move {
            if tcp_stagger > 0 {
                tokio::time::sleep(Duration::from_millis(tcp_stagger)).await;
            }
            debug!("Attempting TCP fallback to {} ({:?})", addr_str, transport);
            let conn =
                connect_direct_addr(&addr_str, transport, &id_t, Duration::from_secs(3)).await?;
            Ok::<EstablishedTransport, anyhow::Error>(EstablishedTransport::Tcp(conn))
        });
    }

    let mut last_err = None;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(conn)) => {
                info!(
                    "Connected ({}) to {} via {:?}",
                    conn.protocol().label(),
                    conn.remote_addr(),
                    conn.transport()
                );
                set.abort_all();
                return Ok(conn);
            }
            Ok(Err(err)) => {
                debug!("Dual-transport race attempt failed: {}", err);
                last_err = Some(err);
            }
            Err(err) => {
                last_err = Some(anyhow::anyhow!("dual connect task join error: {}", err));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("all endpoints failed")))
}

/// Connects directly to an explicit `host:port` preferring QUIC with automatic TCP fallback.
pub async fn connect_direct_dual(
    addr: &str,
    transport: LinkTransport,
    identity: &IdentityKeyPair,
    connect_timeout: Duration,
    quic_node: Option<&QuicNode>,
) -> Result<EstablishedTransport> {
    let Some(qnode) = quic_node.cloned() else {
        return Ok(EstablishedTransport::Tcp(
            connect_direct_addr(addr, transport, identity, connect_timeout).await?,
        ));
    };

    let mut set = JoinSet::new();

    let addr_q = addr.to_string();
    let id_q = identity.clone();
    set.spawn(async move {
        let conn = qnode
            .connect_str(&addr_q, transport, &id_q, connect_timeout)
            .await?;
        Ok::<EstablishedTransport, anyhow::Error>(EstablishedTransport::Quic(conn))
    });

    let addr_t = addr.to_string();
    let id_t = identity.clone();
    set.spawn(async move {
        tokio::time::sleep(Duration::from_millis(220)).await;
        let conn = connect_direct_addr(&addr_t, transport, &id_t, connect_timeout).await?;
        Ok::<EstablishedTransport, anyhow::Error>(EstablishedTransport::Tcp(conn))
    });

    let mut last_err = None;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(conn)) => {
                set.abort_all();
                return Ok(conn);
            }
            Ok(Err(err)) => last_err = Some(err),
            Err(err) => last_err = Some(anyhow::anyhow!("direct dual task error: {}", err)),
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("failed to connect to {}", addr)))
}

/// Connects directly over TCP to an explicit host:port address (LAN, USB IP, Tailscale, or public IP).
pub async fn connect_direct_addr(
    addr: &str,
    transport: LinkTransport,
    identity: &IdentityKeyPair,
    connect_timeout: Duration,
) -> Result<EstablishedConnection> {
    let mut stream = timeout(connect_timeout, TcpStream::connect(addr))
        .await
        .context("TCP connect timed out")?
        .with_context(|| format!("failed to connect to {}", addr))?;

    configure_tcp_socket(&stream);

    let detected = classify_socket_transport(
        stream.local_addr().ok().map(|a| a.ip()),
        stream
            .peer_addr()
            .map(|a| a.ip())
            .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)),
    );
    let final_transport = if transport != LinkTransport::Unknown {
        transport
    } else {
        detected
    };

    let cipher = timeout(
        Duration::from_secs(5),
        handshake_stream(&mut stream, HandshakeRole::Initiator, identity),
    )
    .await
    .context("E2EE handshake timed out")??;

    Ok(EstablishedConnection {
        stream,
        cipher,
        remote_addr: addr.to_string(),
        transport: final_transport,
    })
}

/// Accepts an incoming TCP connection and completes the E2EE responder handshake.
pub async fn accept_encrypted(
    mut stream: TcpStream,
    peer_addr: SocketAddr,
    identity: &IdentityKeyPair,
) -> Result<EstablishedConnection> {
    configure_tcp_socket(&stream);

    let local_ip = stream.local_addr().ok().map(|a| a.ip());
    let transport = classify_socket_transport(local_ip, peer_addr.ip());

    let cipher = timeout(
        Duration::from_secs(5),
        handshake_stream(&mut stream, HandshakeRole::Responder, identity),
    )
    .await
    .context("incoming E2EE handshake timed out")??;

    Ok(EstablishedConnection {
        stream,
        cipher,
        remote_addr: peer_addr.to_string(),
        transport,
    })
}

/// Decision when a new authenticated connection arrives for a peer while a session is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionReplaceDecision {
    /// New connection is a genuine transport/protocol upgrade (e.g. Wireless -> Wired,
    /// Relay -> Direct P2P, or TCP -> QUIC on equal/better link).
    ReplaceUpgrade,
    /// Normal replacement (different peer, deterministic glare winner, or stale existing link).
    ReplaceNormal,
    /// Losing duplicate from a simultaneous bidirectional connect (glare) or inferior downgrade
    /// while a superior link is freshly active — close new connection politely.
    RejectGlareDuplicate,
}

/// Pure deterministic glare & upgrade resolver preventing ping-pong teardown loops
/// when two trusted peers auto-reconnect to each other simultaneously.
#[allow(clippy::too_many_arguments)]
pub fn decide_session_replacement(
    existing_peer_id: &str,
    new_peer_id: &str,
    existing_transport: LinkTransport,
    existing_protocol: TransportProtocol,
    existing_is_initiator: bool,
    existing_age_ms: u64,
    new_transport: LinkTransport,
    new_protocol: TransportProtocol,
    new_is_initiator: bool,
    local_device_id: &str,
) -> SessionReplaceDecision {
    if existing_peer_id != new_peer_id {
        return SessionReplaceDecision::ReplaceNormal;
    }

    let old_prio = existing_transport.priority();
    let new_prio = new_transport.priority();

    // 1) Genuine transport upgrade (e.g. Relay -> Direct, Wi-Fi -> Ethernet/USB)
    if new_prio > old_prio {
        return SessionReplaceDecision::ReplaceUpgrade;
    }
    // 2) Same transport tier, upgrading TCP -> QUIC multi-stream
    if new_prio == old_prio
        && new_protocol == TransportProtocol::Quic
        && existing_protocol == TransportProtocol::Tcp
    {
        return SessionReplaceDecision::ReplaceUpgrade;
    }

    // 3) Reject accidental downgrade shortly after a superior link came up
    if existing_age_ms < 8_000 {
        if new_prio < old_prio {
            return SessionReplaceDecision::RejectGlareDuplicate;
        }
        if new_prio == old_prio
            && existing_protocol == TransportProtocol::Quic
            && new_protocol == TransportProtocol::Tcp
        {
            return SessionReplaceDecision::RejectGlareDuplicate;
        }
    }

    // 4) Simultaneous bidirectional connect (glare) within 5s window:
    //    Deterministic tie-breaker: the peer with lexicographically smaller device_id
    //    keeps the connection it initiated (the peer with larger device_id keeps responder).
    if existing_age_ms < 5_000 && existing_is_initiator != new_is_initiator {
        let winning_is_initiator = local_device_id < new_peer_id;
        if new_is_initiator == winning_is_initiator {
            return SessionReplaceDecision::ReplaceNormal;
        } else {
            return SessionReplaceDecision::RejectGlareDuplicate;
        }
    }

    // 5) Older existing link (or same-direction reconnect after silent peer restart) -> accept fresh link
    SessionReplaceDecision::ReplaceNormal
}

/// Action required during pairing negotiation (handles symmetric & one-way trust cleanly).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingAction {
    /// Both sides trust each other -> enter session immediately.
    NoPairingNeeded,
    /// Show 6-digit SAS PIN Accept/Decline dialog locally and send `PairDecision`.
    PromptLocal,
    /// Display 6-digit SAS PIN outbound modal and wait for peer's `PairDecision`.
    WaitForPeer,
}

/// Resolves pairing roles cleanly across both v3 (two-way trust aware) and legacy v2 peers,
/// eliminating the 65-second deadlock when only one side deleted/reset its trusted peers list.
pub fn resolve_pairing_action(
    local_trusted: bool,
    peer_trusted_already: bool,
    peer_protocol_version: u16,
    local_approves_default: bool,
) -> PairingAction {
    if peer_protocol_version < 3 {
        // Legacy v2 peer does not report initiator trust honestly
        if local_trusted {
            return PairingAction::NoPairingNeeded;
        }
        return if local_approves_default {
            PairingAction::PromptLocal
        } else {
            PairingAction::WaitForPeer
        };
    }

    match (local_trusted, peer_trusted_already) {
        (true, true) => PairingAction::NoPairingNeeded,
        (false, true) => PairingAction::PromptLocal,
        (true, false) => PairingAction::WaitForPeer,
        (false, false) => {
            if local_approves_default {
                PairingAction::PromptLocal
            } else {
                PairingAction::WaitForPeer
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn connect_smart_races_past_dead_endpoints_fast() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let live_port = listener.local_addr().unwrap().port();
        let server_id = IdentityKeyPair::generate();
        let client_id = IdentityKeyPair::generate();

        let srv = tokio::spawn(async move {
            let (stream, addr) = listener.accept().await.unwrap();
            accept_encrypted(stream, addr, &server_id).await.unwrap()
        });

        let endpoints = vec![
            DiscoveredEndpoint {
                ip: "192.0.2.1".into(), // TEST-NET-1 blackhole
                port: 24800,
                transport: LinkTransport::Ethernet,
                last_seen_ms: 100,
                verified_reachable: false,
            },
            DiscoveredEndpoint {
                ip: "127.0.0.1".into(),
                port: live_port,
                transport: LinkTransport::Wifi,
                last_seen_ms: 100,
                verified_reachable: true,
            },
        ];

        let started = std::time::Instant::now();
        let conn = connect_smart(&endpoints, &client_id, true).await.unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(conn.remote_addr, format!("127.0.0.1:{}", live_port));
        let _ = srv.await.unwrap();
    }

    #[tokio::test]
    async fn connect_smart_dual_prefers_quic_and_falls_back_to_tcp() {
        let server_id = IdentityKeyPair::generate();
        let client_id = IdentityKeyPair::generate();

        // Case 1: Both QUIC and TCP listening -> QUIC must win!
        let quic_srv = QuicNode::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let quic_port = quic_srv.local_addr().unwrap().port();
        let quic_cli = QuicNode::bind("127.0.0.1:0".parse().unwrap()).unwrap();

        let sid1 = server_id.clone();
        let qsrv_clone = quic_srv.clone();
        let accept_task = tokio::spawn(async move {
            let inc = qsrv_clone.accept().await.unwrap();
            qsrv_clone.accept_connection(inc, &sid1).await.unwrap()
        });

        let eps_quic = vec![DiscoveredEndpoint {
            ip: "127.0.0.1".into(),
            port: quic_port,
            transport: LinkTransport::Ethernet,
            last_seen_ms: 100,
            verified_reachable: true,
        }];
        let conn = connect_smart_dual(&eps_quic, &client_id, true, Some(&quic_cli))
            .await
            .unwrap();
        assert_eq!(conn.protocol(), TransportProtocol::Quic);
        let srv_conn = accept_task.await.unwrap();
        assert_eq!(
            match &conn {
                EstablishedTransport::Quic(q) => &q.cipher.sas_pin,
                _ => unreachable!(),
            },
            &srv_conn.cipher.sas_pin
        );

        // Case 2: Only TCP listening (simulates UDP blocked) -> TCP fallback must win!
        let tcp_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tcp_port = tcp_listener.local_addr().unwrap().port();
        let sid2 = server_id.clone();
        let tcp_accept = tokio::spawn(async move {
            let (stream, addr) = tcp_listener.accept().await.unwrap();
            accept_encrypted(stream, addr, &sid2).await.unwrap()
        });

        let eps_tcp = vec![DiscoveredEndpoint {
            ip: "127.0.0.1".into(),
            port: tcp_port,
            transport: LinkTransport::Wifi,
            last_seen_ms: 100,
            verified_reachable: true,
        }];
        let conn2 = connect_smart_dual(&eps_tcp, &client_id, true, Some(&quic_cli))
            .await
            .unwrap();
        assert_eq!(conn2.protocol(), TransportProtocol::Tcp);
        let _ = tcp_accept.await.unwrap();
    }
}
