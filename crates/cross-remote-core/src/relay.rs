use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, SockRef, Socket, TcpKeepalive, Type};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

use crate::crypto::{handshake_stream, HandshakeRole, IdentityKeyPair};
use crate::network::EstablishedConnection;
use crate::protocol::LinkTransport;

pub const STUN_REQ_MAGIC: &[u8; 8] = b"CRSTUNQ1";
pub const STUN_RESP_MAGIC: &[u8; 8] = b"CRSTUNR1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RelayRequest {
    Host { room_code: String },
    Join { room_code: String },
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RelayResponse {
    Waiting { room_code: String },
    Paired,
    Pong,
    Error { message: String },
}

fn configure_relay_tcp(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let sock_ref = SockRef::from(stream);
    let _ = sock_ref.set_send_buffer_size(256 * 1024);
    let keepalive = TcpKeepalive::new()
        .with_time(Duration::from_secs(15))
        .with_interval(Duration::from_secs(5));
    let _ = sock_ref.set_tcp_keepalive(&keepalive);
}

/// Connects through a Cross Remote Relay server for NAT-traversing WAN remote access.
/// Includes periodic keepalive pings while a host waits so dead NAT mappings or server
/// restarts are detected promptly instead of hanging silently.
/// Once the relay pairs both peers, the TCP stream becomes a transparent byte pipe
/// over which a full X25519 + ChaCha20-Poly1305 E2EE handshake is performed.
pub async fn connect_via_relay(
    relay_addr: &str,
    room_code: &str,
    is_host: bool,
    identity: &IdentityKeyPair,
) -> Result<EstablishedConnection> {
    let stream = timeout(Duration::from_secs(6), TcpStream::connect(relay_addr))
        .await
        .context("Relay server connection timed out")?
        .with_context(|| format!("failed to connect to relay {}", relay_addr))?;
    configure_relay_tcp(&stream);

    let mut reader = BufReader::new(stream);
    let normalized_code = room_code.trim().to_uppercase();
    let req = if is_host {
        RelayRequest::Host {
            room_code: normalized_code.clone(),
        }
    } else {
        RelayRequest::Join {
            room_code: normalized_code.clone(),
        }
    };

    let mut line = serde_json::to_string(&req)?;
    line.push('\n');
    reader.get_mut().write_all(line.as_bytes()).await?;
    reader.get_mut().flush().await?;

    // Wait until relay confirms both peers are paired; while hosting, send keepalive pings
    // every 20s so we detect dead relay connections quickly and can auto-rehost.
    let mut ping_interval = tokio::time::interval(Duration::from_secs(20));
    ping_interval.tick().await; // consume immediate tick
    let mut missed_pongs = 0u8;

    loop {
        let mut resp_line = String::new();
        tokio::select! {
            read_res = reader.read_line(&mut resp_line) => {
                let n = read_res?;
                if n == 0 {
                    bail!("relay server closed connection before pairing");
                }
                let resp: RelayResponse =
                    serde_json::from_str(resp_line.trim()).context("invalid relay response")?;
                match resp {
                    RelayResponse::Waiting { .. } => {
                        missed_pongs = 0;
                        continue;
                    }
                    RelayResponse::Pong => {
                        missed_pongs = 0;
                        continue;
                    }
                    RelayResponse::Paired => break,
                    RelayResponse::Error { message } => bail!("relay error: {}", message),
                }
            }
            _ = ping_interval.tick(), if is_host => {
                missed_pongs = missed_pongs.saturating_add(1);
                if missed_pongs >= 3 {
                    bail!("relay keepalive timed out");
                }
                let ping_line = "{\"op\":\"ping\"}\n";
                reader.get_mut().write_all(ping_line.as_bytes()).await?;
                reader.get_mut().flush().await?;
            }
        }
    }

    let mut raw_stream = reader.into_inner();
    let role = if is_host {
        HandshakeRole::Responder
    } else {
        HandshakeRole::Initiator
    };

    let cipher = timeout(
        Duration::from_secs(10),
        handshake_stream(&mut raw_stream, role, identity),
    )
    .await
    .context("E2EE handshake over relay timed out")??;

    Ok(EstablishedConnection {
        stream: raw_stream,
        cipher,
        remote_addr: format!("relay://{}/{}", relay_addr, normalized_code),
        transport: LinkTransport::Relay,
    })
}

/// Queries the Cross Remote Relay's built-in UDP STUN reflector (same host:port as TCP relay)
/// using a fresh UDP socket and returns `(std_udp_socket, observed_external_addr)` so the
/// caller can pass that exact socket directly into `QuicNode::from_std_socket()` with its
/// NAT pinhole already open!
pub async fn probe_stun_socket(relay_addr: &str) -> Result<(std::net::UdpSocket, SocketAddr)> {
    let target: SocketAddr = match relay_addr.parse::<SocketAddr>() {
        Ok(sa) => sa,
        Err(_) => {
            let mut addrs = tokio::net::lookup_host(relay_addr)
                .await
                .with_context(|| format!("failed to resolve STUN host {}", relay_addr))?;
            addrs
                .find(|a| matches!(a.ip(), IpAddr::V4(_)))
                .context("no IPv4 address resolved for STUN server")?
        }
    };

    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    sock.set_reuse_address(true)?;
    let _ = sock.set_send_buffer_size(2 * 1024 * 1024);
    let _ = sock.set_recv_buffer_size(2 * 1024 * 1024);
    sock.set_nonblocking(true)?;
    sock.bind(&SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0).into())?;

    let tokio_sock = UdpSocket::from_std(sock.into())?;
    let mut buf = [0u8; 128];

    // Send up to 2 STUN requests (300ms apart) in case the first UDP packet drops
    let mut observed: Option<SocketAddr> = None;
    for attempt in 0..2 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        tokio_sock.send_to(STUN_REQ_MAGIC, target).await?;
        if let Ok(Ok((len, _))) =
            timeout(Duration::from_millis(900), tokio_sock.recv_from(&mut buf)).await
        {
            if len > STUN_RESP_MAGIC.len() && &buf[..8] == STUN_RESP_MAGIC {
                if let Ok(s) = std::str::from_utf8(&buf[8..len]) {
                    if let Ok(ext_addr) = s.trim().parse::<SocketAddr>() {
                        observed = Some(ext_addr);
                        break;
                    }
                }
            }
        }
    }

    let ext = observed.context("STUN reflex probe timed out")?;
    let std_sock = tokio_sock.into_std()?;
    Ok((std_sock, ext))
}
