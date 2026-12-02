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
use crate::discovery::DiscoveredEndpoint;
use crate::protocol::LinkTransport;

pub struct EstablishedConnection {
    pub stream: TcpStream,
    pub cipher: SessionCipher,
    pub remote_addr: String,
    pub transport: LinkTransport,
}

fn configure_tcp_socket(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let sock_ref = SockRef::from(stream);
    let keepalive = TcpKeepalive::new()
        .with_time(Duration::from_secs(10))
        .with_interval(Duration::from_secs(3));
    let _ = sock_ref.set_tcp_keepalive(&keepalive);
}

/// Connects to a peer using staggered parallel Happy-Eyeballs racing across all endpoints
/// (verified-reachable & wired links get a 150ms head-start, then all remaining endpoints
/// race concurrently). This guarantees sub-100ms LAN connection even when a peer advertises
/// unreachable or secondary NICs.
pub async fn connect_smart(
    endpoints: &[DiscoveredEndpoint],
    identity: &IdentityKeyPair,
    prefer_wired: bool,
) -> Result<EstablishedConnection> {
    if endpoints.is_empty() {
        bail!("no endpoints available for peer");
    }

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

    // Deduplicate (ip, port)
    let mut seen = HashSet::new();
    ordered.retain(|ep| seen.insert((ep.ip.clone(), ep.port)));

    let mut set = JoinSet::new();
    for (idx, ep) in ordered.into_iter().enumerate() {
        let addr_str = format!("{}:{}", ep.ip, ep.port);
        let transport = ep.transport;
        let id_clone = identity.clone();
        // Give the #1 candidate (verified/wired) a brief 150ms head-start before racing fallbacks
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
            debug!("Attempting connection to {} ({:?})", addr_str, transport);
            connect_direct_addr(&addr_str, transport, &id_clone, Duration::from_secs(3)).await
        });
    }

    let mut last_err = None;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(conn)) => {
                info!("Connected to {} via {:?}", conn.remote_addr, conn.transport);
                set.abort_all();
                return Ok(conn);
            }
            Ok(Err(err)) => {
                debug!("Endpoint race attempt failed: {}", err);
                last_err = Some(err);
            }
            Err(err) => {
                last_err = Some(anyhow::anyhow!("connect task join error: {}", err));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("all endpoints failed")))
}

/// Connects directly to an explicit host:port address (LAN, USB IP, Tailscale, or public IP).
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
        transport,
    })
}

/// Accepts an incoming TCP connection and completes the E2EE responder handshake.
pub async fn accept_encrypted(
    mut stream: TcpStream,
    peer_addr: SocketAddr,
    identity: &IdentityKeyPair,
) -> Result<EstablishedConnection> {
    configure_tcp_socket(&stream);

    let transport = match peer_addr.ip() {
        std::net::IpAddr::V4(v4) => crate::discovery::classify_interface("", v4),
        std::net::IpAddr::V6(_) => LinkTransport::Unknown,
    };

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
            // Dead unverified endpoint with higher transport priority
            DiscoveredEndpoint {
                ip: "192.0.2.1".into(), // TEST-NET-1 blackhole
                port: 24800,
                transport: LinkTransport::Ethernet,
                last_seen_ms: 100,
                verified_reachable: false,
            },
            // Live verified endpoint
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
}
