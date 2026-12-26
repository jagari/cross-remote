use anyhow::{bail, Context, Result};
use hkdf::Hkdf;
use iroh::endpoint::{presets, Connection, Incoming, QuicTransportConfig, RecvStream, SendStream};
use iroh::{Endpoint, EndpointId, RelayMode, RelayUrl, SecretKey};
use sha2::Sha256;
use std::str::FromStr;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::time::timeout;
use tracing::info;

use crate::crypto::{handshake_split, HandshakeRole, IdentityKeyPair, SessionCipher};
use crate::protocol::LinkTransport;

pub const IROH_ALPN: &[u8] = b"cross-remote-p2p-v1";
const CHANNEL_TAG_CONTROL: u8 = 0x01;
const CHANNEL_TAG_BULK: u8 = 0x02;

/// An authenticated, multi-stream global P2P QUIC connection established via `iroh`
/// (automatic UDP NAT hole-punching + built-in or custom self-hosted relay fallback).
pub struct IrohEstablished {
    pub connection: Connection,
    pub control_send: SendStream,
    pub control_recv: RecvStream,
    pub bulk_send: SendStream,
    pub bulk_recv: RecvStream,
    pub cipher: SessionCipher,
    pub remote_endpoint_id: String,
    pub remote_addr: String,
    pub transport: LinkTransport,
}

/// Deterministically derives a permanent `iroh::SecretKey` from the device's existing
/// Cross Remote X25519 identity secret so the device's Global P2P ID never changes across restarts.
pub fn derive_iroh_secret_key(identity: &IdentityKeyPair) -> Result<SecretKey> {
    let hk = Hkdf::<Sha256>::new(Some(b"cross-remote-p2p-salt"), &identity.secret_bytes());
    let mut seed = [0u8; 32];
    hk.expand(b"cross-remote-v1-iroh-ed25519", &mut seed)
        .map_err(|_| anyhow::anyhow!("HKDF expand failed for iroh secret key"))?;
    Ok(SecretKey::from_bytes(&seed))
}

/// Returns the device's permanent Global P2P ID (`iroh::EndpointId`) derived from its identity key.
pub fn derive_p2p_endpoint_id(identity: &IdentityKeyPair) -> Result<String> {
    Ok(derive_iroh_secret_key(identity)?.public().to_string())
}

/// Validates whether a user-entered string is a valid Cross Remote Global P2P ID (`iroh::EndpointId`).
pub fn is_valid_p2p_endpoint_id(raw: &str) -> bool {
    EndpointId::from_str(raw.trim()).is_ok()
}

fn short_id(id: &str) -> String {
    if id.len() > 14 {
        format!("{}…{}", &id[..8], &id[id.len() - 4..])
    } else {
        id.to_string()
    }
}

/// Hybrid Global P2P node backed by `iroh 1.6`:
/// - Default (`custom_relay_url = None`): uses built-in free global relays + Pkarr/DNS discovery +
///   automatic UDP NAT hole-punching & UPnP/NAT-PMP port mapping (zero server setup!).
/// - Custom (`custom_relay_url = Some("https://...")`): routes signaling/fallback exclusively
///   through the user's own `iroh-relay` server (e.g., Seoul region) while keeping full P2P hole-punching!
#[derive(Clone)]
pub struct P2pNode {
    endpoint: Endpoint,
    custom_relay_active: bool,
}

impl P2pNode {
    pub async fn start(
        identity: &IdentityKeyPair,
        custom_relay_url: Option<&str>,
    ) -> Result<Self> {
        let secret_key = derive_iroh_secret_key(identity)?;

        let mut transport_cfg = QuicTransportConfig::builder()
            .keep_alive_interval(Duration::from_secs(3))
            .max_concurrent_bidi_streams(16u32.into())
            .max_concurrent_uni_streams(64u32.into());
        if let Ok(idle) = Duration::from_secs(15).try_into() {
            transport_cfg = transport_cfg.max_idle_timeout(Some(idle));
        }

        let mut builder = Endpoint::builder(presets::N0)
            .secret_key(secret_key)
            .alpns(vec![IROH_ALPN.to_vec()])
            .transport_config(transport_cfg.build());

        let mut custom_relay_active = false;
        if let Some(raw_url) = custom_relay_url {
            let trimmed = raw_url.trim();
            if !trimmed.is_empty() {
                let parsed = RelayUrl::from_str(trimmed).with_context(|| {
                    format!(
                        "invalid custom P2P relay URL '{}' (expected https://host)",
                        trimmed
                    )
                })?;
                builder = builder.relay_mode(RelayMode::custom([parsed]));
                custom_relay_active = true;
            }
        }

        let endpoint = builder
            .bind()
            .await
            .context("failed to bind iroh Global P2P endpoint")?;

        info!(
            "Cross Remote Global P2P endpoint ready (id={}, custom_relay={})",
            short_id(&endpoint.id().to_string()),
            custom_relay_active
        );

        Ok(Self {
            endpoint,
            custom_relay_active,
        })
    }

    pub fn endpoint_id(&self) -> String {
        self.endpoint.id().to_string()
    }

    pub fn is_custom_relay(&self) -> bool {
        self.custom_relay_active
    }

    pub fn addr(&self) -> iroh::EndpointAddr {
        self.endpoint.addr()
    }

    pub async fn wait_online(&self, max_wait: Duration) -> bool {
        timeout(max_wait, self.endpoint.online()).await.is_ok()
    }

    pub async fn network_change(&self) {
        self.endpoint.network_change().await;
    }

    pub async fn accept(&self) -> Option<Incoming> {
        self.endpoint.accept().await
    }

    /// Accepts an incoming `iroh` P2P QUIC connection, verifies our X25519 `CRX1` E2EE handshake
    /// on Control Stream 0, and accepts the isolated Bulk Stream 1.
    pub async fn accept_connection(
        &self,
        incoming: Incoming,
        identity: &IdentityKeyPair,
    ) -> Result<IrohEstablished> {
        let connection = timeout(Duration::from_secs(12), incoming)
            .await
            .context("incoming P2P handshake timed out")??;
        let remote_id = connection.remote_id().to_string();

        // 1) Control bi-stream
        let (mut control_send, mut control_recv) =
            timeout(Duration::from_secs(8), connection.accept_bi())
                .await
                .context("timed out waiting for P2P control stream")??;
        let mut tag = [0u8; 1];
        timeout(Duration::from_secs(5), control_recv.read_exact(&mut tag))
            .await
            .context("timed out reading P2P control stream tag")??;
        if tag[0] != CHANNEL_TAG_CONTROL {
            bail!("unexpected P2P control stream tag: {}", tag[0]);
        }

        let cipher = timeout(
            Duration::from_secs(8),
            handshake_split(
                &mut control_recv,
                &mut control_send,
                HandshakeRole::Responder,
                identity,
            ),
        )
        .await
        .context("incoming P2P E2EE handshake timed out")??;

        // 2) Bulk bi-stream
        let (bulk_send, mut bulk_recv) =
            timeout(Duration::from_secs(8), connection.accept_bi())
                .await
                .context("timed out waiting for P2P bulk stream")??;
        let mut btag = [0u8; 1];
        timeout(Duration::from_secs(5), bulk_recv.read_exact(&mut btag))
            .await
            .context("timed out reading P2P bulk stream tag")??;
        if btag[0] != CHANNEL_TAG_BULK {
            bail!("unexpected P2P bulk stream tag: {}", btag[0]);
        }

        Ok(IrohEstablished {
            connection,
            control_send,
            control_recv,
            bulk_send,
            bulk_recv,
            cipher,
            remote_addr: format!("p2p://{}", short_id(&remote_id)),
            remote_endpoint_id: remote_id,
            transport: LinkTransport::P2p,
        })
    }

    /// Connects to a peer anywhere on the Internet by its permanent Global P2P ID (`EndpointId`)
    /// or full `EndpointAddr` (for local/test direct dialing).
    pub async fn connect_addr(
        &self,
        addr: impl Into<iroh::EndpointAddr>,
        identity: &IdentityKeyPair,
        connect_timeout: Duration,
    ) -> Result<IrohEstablished> {
        let ep_addr: iroh::EndpointAddr = addr.into();
        let remote_id = ep_addr.id.to_string();

        let connection = timeout(connect_timeout, self.endpoint.connect(ep_addr, IROH_ALPN))
            .await
            .context("Global P2P connect timed out (peer offline or unreachable)")?
            .with_context(|| format!("Global P2P connect failed for {}", short_id(&remote_id)))?;

        // 1) Control bi-stream
        let (mut control_send, mut control_recv) = connection.open_bi().await?;
        control_send.write_all(&[CHANNEL_TAG_CONTROL]).await?;
        control_send.flush().await?;

        let cipher = timeout(
            Duration::from_secs(8),
            handshake_split(
                &mut control_recv,
                &mut control_send,
                HandshakeRole::Initiator,
                identity,
            ),
        )
        .await
        .context("Global P2P E2EE handshake timed out")??;

        // 2) Bulk bi-stream
        let (mut bulk_send, bulk_recv) = connection.open_bi().await?;
        bulk_send.write_all(&[CHANNEL_TAG_BULK]).await?;
        bulk_send.flush().await?;

        Ok(IrohEstablished {
            connection,
            control_send,
            control_recv,
            bulk_send,
            bulk_recv,
            cipher,
            remote_addr: format!("p2p://{}", short_id(&remote_id)),
            remote_endpoint_id: remote_id,
            transport: LinkTransport::P2p,
        })
    }

    /// Connects to a peer by its permanent Global P2P ID string (`iroh::EndpointId`).
    pub async fn connect_by_id(
        &self,
        peer_endpoint_id: &str,
        identity: &IdentityKeyPair,
        connect_timeout: Duration,
    ) -> Result<IrohEstablished> {
        let id = EndpointId::from_str(peer_endpoint_id.trim())
            .with_context(|| format!("invalid Global P2P ID: {}", peer_endpoint_id.trim()))?;
        self.connect_addr(id, identity, connect_timeout).await
    }

    pub async fn close(&self) {
        self.endpoint.close().await;
    }
}
