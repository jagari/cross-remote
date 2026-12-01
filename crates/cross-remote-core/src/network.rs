use anyhow::{bail, Context, Result};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpStream;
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

/// Connects to a peer by trying endpoints in priority order (USB Direct > Ethernet > Wi-Fi > VPN)
/// with TCP_NODELAY enabled for sub-millisecond input latency.
pub async fn connect_smart(
    endpoints: &[DiscoveredEndpoint],
    identity: &IdentityKeyPair,
    prefer_wired: bool,
) -> Result<EstablishedConnection> {
    if endpoints.is_empty() {
        bail!("no endpoints available for peer");
    }

    let mut ordered = endpoints.to_vec();
    if prefer_wired {
        ordered.sort_by(|a, b| b.transport.priority().cmp(&a.transport.priority()));
    }

    let mut last_err = None;
    for ep in ordered {
        let addr_str = format!("{}:{}", ep.ip, ep.port);
        debug!("Attempting connection to {} ({:?})", addr_str, ep.transport);
        match connect_direct_addr(&addr_str, ep.transport, identity, Duration::from_secs(3)).await {
            Ok(conn) => {
                info!("Connected to {} via {:?}", addr_str, ep.transport);
                return Ok(conn);
            }
            Err(err) => {
                debug!("Endpoint {} failed: {}", addr_str, err);
                last_err = Some(err);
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

    let _ = stream.set_nodelay(true);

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
    let _ = stream.set_nodelay(true);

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
