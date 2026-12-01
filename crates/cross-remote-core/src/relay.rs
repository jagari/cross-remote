use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::crypto::{handshake_stream, HandshakeRole, IdentityKeyPair};
use crate::network::EstablishedConnection;
use crate::protocol::LinkTransport;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RelayRequest {
    Host { room_code: String },
    Join { room_code: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RelayResponse {
    Waiting { room_code: String },
    Paired,
    Error { message: String },
}

/// Connects through a Cross Remote Relay server for NAT-traversing WAN remote access.
/// Once the relay pairs both peers, the TCP stream becomes a transparent byte pipe
/// over which a full X25519 + ChaCha20-Poly1305 E2EE handshake is performed.
/// The relay server never sees any plaintext input, clipboard, or screen frames.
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
    let _ = stream.set_nodelay(true);

    let mut reader = BufReader::new(stream);
    let req = if is_host {
        RelayRequest::Host {
            room_code: room_code.trim().to_uppercase(),
        }
    } else {
        RelayRequest::Join {
            room_code: room_code.trim().to_uppercase(),
        }
    };

    let mut line = serde_json::to_string(&req)?;
    line.push('\n');
    reader.get_mut().write_all(line.as_bytes()).await?;
    reader.get_mut().flush().await?;

    // Wait until relay confirms both peers are paired
    loop {
        let mut resp_line = String::new();
        let n = reader.read_line(&mut resp_line).await?;
        if n == 0 {
            bail!("relay server closed connection before pairing");
        }
        let resp: RelayResponse =
            serde_json::from_str(resp_line.trim()).context("invalid relay response")?;
        match resp {
            RelayResponse::Waiting { .. } => continue,
            RelayResponse::Paired => break,
            RelayResponse::Error { message } => bail!("relay error: {}", message),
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
        remote_addr: format!("relay://{}/{}", relay_addr, room_code.trim().to_uppercase()),
        transport: LinkTransport::Relay,
    })
}
