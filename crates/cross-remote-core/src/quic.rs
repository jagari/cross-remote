use anyhow::{bail, Context, Result};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{ClientConfig, Endpoint, EndpointConfig, Incoming, RecvStream, SendStream, ServerConfig, TransportConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::time::timeout;

use crate::crypto::{handshake_split, HandshakeRole, IdentityKeyPair, SessionCipher};
use crate::discovery::classify_socket_transport;
use crate::protocol::LinkTransport;

pub const QUIC_ALPN: &[u8] = b"cross-remote-v3";
const CHANNEL_TAG_CONTROL: u8 = 0x01;
const CHANNEL_TAG_BULK: u8 = 0x02;

/// An authenticated, multi-stream QUIC connection with isolated Control, Bulk,
/// and per-frame unidirectional Media (Video) streams.
pub struct QuicEstablished {
    pub connection: quinn::Connection,
    pub control_send: SendStream,
    pub control_recv: RecvStream,
    pub bulk_send: SendStream,
    pub bulk_recv: RecvStream,
    pub cipher: SessionCipher,
    pub remote_addr: String,
    pub transport: LinkTransport,
}

/// Accepts any self-signed QUIC TLS certificate at the transport layer;
/// true peer authentication & E2EE happen immediately on Control Stream 0
/// via the X25519 static+ephemeral `CRX1` handshake + 6-digit SAS PIN, and
/// every Control, Bulk, and Media frame is AEAD-encrypted with keys derived
/// from that X25519 master secret.
#[derive(Debug)]
struct SkipServerVerification(Arc<rustls::crypto::CryptoProvider>);

impl SkipServerVerification {
    fn new(provider: Arc<rustls::crypto::CryptoProvider>) -> Arc<Self> {
        Arc::new(Self(provider))
    }
}

impl ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

fn build_transport_config() -> Result<Arc<TransportConfig>> {
    let mut cfg = TransportConfig::default();
    // Keep NAT pinholes & school/campus Wi-Fi state tables warm
    cfg.keep_alive_interval(Some(Duration::from_secs(3)));
    cfg.max_idle_timeout(Some(Duration::from_secs(15).try_into()?));
    cfg.initial_rtt(Duration::from_millis(25));
    cfg.max_concurrent_bidi_streams(16u32.into());
    cfg.max_concurrent_uni_streams(64u32.into());
    // Generous flow control for smooth 60fps desktop streaming + parallel file transfer
    cfg.stream_receive_window((4u32 * 1024 * 1024).into());
    cfg.receive_window((16u32 * 1024 * 1024).into());
    cfg.send_window(8 * 1024 * 1024);
    Ok(Arc::new(cfg))
}

fn build_server_and_client_configs() -> Result<(ServerConfig, ClientConfig)> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let transport = build_transport_config()?;

    // Ephemeral self-signed cert for QUIC TLS 1.3 outer transport
    let cert = rcgen::generate_simple_self_signed(vec!["cross-remote.local".to_string()])
        .context("failed to generate ephemeral QUIC self-signed cert")?;
    let cert_der = CertificateDer::from(cert.cert);
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der()));

    let mut server_tls = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .context("invalid QUIC server TLS versions")?
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .context("failed to build QUIC server TLS config")?;
    server_tls.alpn_protocols = vec![QUIC_ALPN.to_vec()];

    let mut server_cfg = ServerConfig::with_crypto(Arc::new(
        QuicServerConfig::try_from(server_tls).context("failed to convert QUIC server config")?,
    ));
    server_cfg.transport_config(transport.clone());

    let mut client_tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .context("invalid QUIC client TLS versions")?
        .dangerous()
        .with_custom_certificate_verifier(SkipServerVerification::new(provider))
        .with_no_client_auth();
    client_tls.alpn_protocols = vec![QUIC_ALPN.to_vec()];

    let mut client_cfg = ClientConfig::new(Arc::new(
        QuicClientConfig::try_from(client_tls).context("failed to convert QUIC client config")?,
    ));
    client_cfg.transport_config(transport);

    Ok((server_cfg, client_cfg))
}

/// Shared QUIC endpoint acting simultaneously as server (accepting peers) and client
/// (dialing peers + NAT hole punching) on the same bound UDP socket.
#[derive(Clone)]
pub struct QuicNode {
    endpoint: Endpoint,
}

impl QuicNode {
    pub fn bind(bind_addr: SocketAddr) -> Result<Self> {
        let domain = match bind_addr {
            SocketAddr::V4(_) => Domain::IPV4,
            SocketAddr::V6(_) => Domain::IPV6,
        };
        let sock = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
        sock.set_reuse_address(true)?;
        // Larger UDP buffers reduce packet drops during 60fps desktop bursts
        let _ = sock.set_send_buffer_size(2 * 1024 * 1024);
        let _ = sock.set_recv_buffer_size(2 * 1024 * 1024);
        sock.set_nonblocking(true)?;
        sock.bind(&bind_addr.into())
            .with_context(|| format!("failed to bind QUIC UDP socket on {}", bind_addr))?;

        Self::from_std_socket(sock.into())
    }

    /// Creates a `QuicNode` from an existing bound `std::net::UdpSocket` (used for
    /// STUN-primed NAT hole punching where the exact local UDP port / NAT pinhole is preserved).
    pub fn from_std_socket(std_sock: std::net::UdpSocket) -> Result<Self> {
        let (server_cfg, client_cfg) = build_server_and_client_configs()?;
        std_sock.set_nonblocking(true)?;
        let mut endpoint = Endpoint::new(
            EndpointConfig::default(),
            Some(server_cfg),
            std_sock,
            Arc::new(quinn::TokioRuntime),
        )?;
        endpoint.set_default_client_config(client_cfg);
        Ok(Self { endpoint })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.endpoint.local_addr()?)
    }

    pub async fn accept(&self) -> Option<Incoming> {
        self.endpoint.accept().await
    }

    /// Completes an incoming QUIC connection, verifies the `CRX1` E2EE handshake on Control
    /// Stream 0, and accepts the isolated Bulk Stream 1.
    pub async fn accept_connection(
        &self,
        incoming: Incoming,
        identity: &IdentityKeyPair,
    ) -> Result<QuicEstablished> {
        let connection = timeout(Duration::from_secs(5), incoming)
            .await
            .context("incoming QUIC handshake timed out")??;
        let peer_addr = connection.remote_address();
        let local_ip = connection
            .local_ip()
            .or_else(|| self.endpoint.local_addr().ok().map(|a| a.ip()));
        let transport = classify_socket_transport(local_ip, peer_addr.ip());

        // 1) Control stream
        let (mut control_send, mut control_recv) =
            timeout(Duration::from_secs(5), connection.accept_bi())
                .await
                .context("timed out waiting for QUIC control stream")??;
        let mut tag = [0u8; 1];
        timeout(Duration::from_secs(3), control_recv.read_exact(&mut tag))
            .await
            .context("timed out reading control stream tag")??;
        if tag[0] != CHANNEL_TAG_CONTROL {
            bail!("unexpected QUIC control stream tag: {}", tag[0]);
        }

        let cipher = timeout(
            Duration::from_secs(5),
            handshake_split(
                &mut control_recv,
                &mut control_send,
                HandshakeRole::Responder,
                identity,
            ),
        )
        .await
        .context("incoming QUIC E2EE handshake timed out")??;

        // 2) Bulk stream
        let (bulk_send, mut bulk_recv) =
            timeout(Duration::from_secs(5), connection.accept_bi())
                .await
                .context("timed out waiting for QUIC bulk stream")??;
        let mut btag = [0u8; 1];
        timeout(Duration::from_secs(3), bulk_recv.read_exact(&mut btag))
            .await
            .context("timed out reading bulk stream tag")??;
        if btag[0] != CHANNEL_TAG_BULK {
            bail!("unexpected QUIC bulk stream tag: {}", btag[0]);
        }

        Ok(QuicEstablished {
            connection,
            control_send,
            control_recv,
            bulk_send,
            bulk_recv,
            cipher,
            remote_addr: peer_addr.to_string(),
            transport,
        })
    }

    /// Dials an outgoing QUIC connection, performs the `CRX1` E2EE handshake on Control
    /// Stream 0, and opens the isolated Bulk Stream 1.
    pub async fn connect(
        &self,
        addr: SocketAddr,
        transport_hint: LinkTransport,
        identity: &IdentityKeyPair,
        connect_timeout: Duration,
    ) -> Result<QuicEstablished> {
        let connecting = self
            .endpoint
            .connect(addr, "cross-remote.local")
            .with_context(|| format!("failed to initiate QUIC connect to {}", addr))?;
        let connection = timeout(connect_timeout, connecting)
            .await
            .context("QUIC connect timed out")?
            .with_context(|| format!("QUIC handshake failed for {}", addr))?;

        let local_ip = connection
            .local_ip()
            .or_else(|| self.endpoint.local_addr().ok().map(|a| a.ip()));
        let detected = classify_socket_transport(local_ip, addr.ip());
        let transport = if transport_hint != LinkTransport::Unknown {
            transport_hint
        } else {
            detected
        };

        // 1) Control stream
        let (mut control_send, mut control_recv) = connection.open_bi().await?;
        control_send.write_all(&[CHANNEL_TAG_CONTROL]).await?;
        control_send.flush().await?;

        let cipher = timeout(
            Duration::from_secs(5),
            handshake_split(
                &mut control_recv,
                &mut control_send,
                HandshakeRole::Initiator,
                identity,
            ),
        )
        .await
        .context("QUIC E2EE handshake timed out")??;

        // 2) Bulk stream (write 1-byte tag so QUIC delivers stream creation immediately)
        let (mut bulk_send, bulk_recv) = connection.open_bi().await?;
        bulk_send.write_all(&[CHANNEL_TAG_BULK]).await?;
        bulk_send.flush().await?;

        Ok(QuicEstablished {
            connection,
            control_send,
            control_recv,
            bulk_send,
            bulk_recv,
            cipher,
            remote_addr: addr.to_string(),
            transport,
        })
    }

    /// Resolves a `host:port` string and connects over QUIC.
    pub async fn connect_str(
        &self,
        addr_str: &str,
        transport_hint: LinkTransport,
        identity: &IdentityKeyPair,
        connect_timeout: Duration,
    ) -> Result<QuicEstablished> {
        let addr: SocketAddr = match addr_str.parse::<SocketAddr>() {
            Ok(sa) => sa,
            Err(_) => {
                let mut addrs = tokio::net::lookup_host(addr_str)
                    .await
                    .with_context(|| format!("failed to resolve {}", addr_str))?;
                // Prefer IPv4 since our endpoint is bound to 0.0.0.0
                addrs
                    .find(|a| matches!(a.ip(), IpAddr::V4(_)))
                    .context("no IPv4 address resolved for QUIC target")?
            }
        };
        self.connect(addr, transport_hint, identity, connect_timeout)
            .await
    }
}
