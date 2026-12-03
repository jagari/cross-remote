use anyhow::{bail, Context, Result};
use base64::Engine;
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Nonce,
};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use sha2::Sha256;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::protocol::{decode_message, encode_message, Message, MAX_FRAME_BYTES};

const HANDSHAKE_MAGIC: &[u8; 4] = b"CRX1";

#[derive(Clone)]
pub struct IdentityKeyPair {
    secret: StaticSecret,
    public: PublicKey,
}

impl IdentityKeyPair {
    pub fn generate() -> Self {
        let secret = StaticSecret::random_from_rng(OsRng);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn from_secret_bytes(bytes: [u8; 32]) -> Self {
        let secret = StaticSecret::from(bytes);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn secret_bytes(&self) -> [u8; 32] {
        self.secret.to_bytes()
    }

    pub fn public_bytes(&self) -> [u8; 32] {
        self.public.to_bytes()
    }

    pub fn public_key_b64(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode(self.public_bytes())
    }

    pub fn secret_key_b64(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode(self.secret_bytes())
    }

    pub fn from_secret_b64(b64: &str) -> Result<Self> {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .context("invalid base64 secret key")?;
        if raw.len() != 32 {
            bail!("secret key must be 32 bytes");
        }
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&raw);
        Ok(Self::from_secret_bytes(arr))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeRole {
    Initiator,
    Responder,
}

pub struct SessionCipher {
    role: HandshakeRole,
    master_secret: [u8; 32],
    salt: [u8; 64],
    send_cipher: ChaCha20Poly1305,
    recv_cipher: ChaCha20Poly1305,
    send_nonce: u64,
    recv_nonce: u64,
    pub sas_pin: String,
    pub peer_public_key_b64: String,
}

impl SessionCipher {
    /// Derives independent send/recv ChaCha20-Poly1305 keys and a 6-digit
    /// Short Authentication String (SAS) PIN from X25519 ECDH shared secret
    /// plus both ephemeral public keys and static identity keys.
    pub fn derive(
        role: HandshakeRole,
        shared_secret: &[u8; 32],
        initiator_pub: &[u8; 32],
        responder_pub: &[u8; 32],
        peer_static_pub: &[u8; 32],
    ) -> Result<Self> {
        let mut salt = [0u8; 64];
        salt[0..32].copy_from_slice(initiator_pub);
        salt[32..64].copy_from_slice(responder_pub);

        let hk = Hkdf::<Sha256>::new(Some(&salt), shared_secret);
        let mut okm = [0u8; 68];
        hk.expand(b"cross-remote-v1-session-keys", &mut okm)
            .map_err(|_| anyhow::anyhow!("HKDF expand failed"))?;

        let mut i2r_key = [0u8; 32];
        let mut r2i_key = [0u8; 32];
        i2r_key.copy_from_slice(&okm[0..32]);
        r2i_key.copy_from_slice(&okm[32..64]);

        let sas_num = u32::from_be_bytes([okm[64], okm[65], okm[66], okm[67]]) % 1_000_000;
        let sas_pin = format!("{:03}-{:03}", sas_num / 1000, sas_num % 1000);

        let (send_key, recv_key) = match role {
            HandshakeRole::Initiator => (i2r_key, r2i_key),
            HandshakeRole::Responder => (r2i_key, i2r_key),
        };

        let send_cipher = ChaCha20Poly1305::new((&send_key).into());
        let recv_cipher = ChaCha20Poly1305::new((&recv_key).into());

        Ok(Self {
            role,
            master_secret: *shared_secret,
            salt,
            send_cipher,
            recv_cipher,
            send_nonce: 0,
            recv_nonce: 0,
            sas_pin,
            peer_public_key_b64: base64::engine::general_purpose::STANDARD.encode(peer_static_pub),
        })
    }

    fn derive_sub_keys(&self, info: &[u8]) -> Result<([u8; 32], [u8; 32])> {
        let hk = Hkdf::<Sha256>::new(Some(&self.salt), &self.master_secret);
        let mut okm = [0u8; 64];
        hk.expand(info, &mut okm)
            .map_err(|_| anyhow::anyhow!("HKDF sub-key expand failed"))?;
        let mut i2r = [0u8; 32];
        let mut r2i = [0u8; 32];
        i2r.copy_from_slice(&okm[0..32]);
        r2i.copy_from_slice(&okm[32..64]);
        Ok(match self.role {
            HandshakeRole::Initiator => (i2r, r2i),
            HandshakeRole::Responder => (r2i, i2r),
        })
    }

    /// Derives an independent directional AEAD pair for a dedicated Bulk stream
    /// (file transfers & large clipboard images) so its nonce counter is decoupled
    /// from the Control/Input stream.
    pub fn derive_bulk_pair(&self) -> Result<(EncryptedSender, EncryptedReceiver)> {
        let (send_key, recv_key) = self.derive_sub_keys(b"cross-remote-v1-bulk-keys")?;
        Ok((
            EncryptedSender {
                cipher: ChaCha20Poly1305::new((&send_key).into()),
                nonce: 0,
            },
            EncryptedReceiver {
                cipher: ChaCha20Poly1305::new((&recv_key).into()),
                nonce: 0,
            },
        ))
    }

    /// Derives order-independent AEAD ciphers for per-frame QUIC unidirectional
    /// video streams (each frame's `seq` supplies the unique AEAD nonce).
    pub fn derive_media_pair(&self) -> Result<(MediaEncryptor, MediaDecryptor)> {
        let (send_key, recv_key) = self.derive_sub_keys(b"cross-remote-v1-media-keys")?;
        Ok((
            MediaEncryptor {
                cipher: ChaCha20Poly1305::new((&send_key).into()),
            },
            MediaDecryptor {
                cipher: ChaCha20Poly1305::new((&recv_key).into()),
            },
        ))
    }

    fn make_nonce(counter: u64) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[4..12].copy_from_slice(&counter.to_be_bytes());
        nonce
    }

    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<Vec<u8>> {
        let nonce_bytes = Self::make_nonce(self.send_nonce);
        self.send_nonce = self
            .send_nonce
            .checked_add(1)
            .context("send nonce overflow")?;
        let ciphertext = self
            .send_cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
            .map_err(|_| anyhow::anyhow!("AEAD encryption failed"))?;
        Ok(ciphertext)
    }

    pub fn decrypt(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>> {
        let nonce_bytes = Self::make_nonce(self.recv_nonce);
        self.recv_nonce = self
            .recv_nonce
            .checked_add(1)
            .context("recv nonce overflow")?;
        let plaintext = self
            .recv_cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext)
            .map_err(|_| anyhow::anyhow!("AEAD decryption failed (tampered or out-of-sync)"))?;
        Ok(plaintext)
    }
}

/// Performs an authenticated ephemeral + static X25519 handshake over split async reader/writer
/// (e.g., QUIC SendStream + RecvStream).
/// Wire format per peer: [4B magic "CRX1"][32B ephemeral pub][32B static identity pub] = 68 bytes.
pub async fn handshake_split<R, W>(
    reader: &mut R,
    writer: &mut W,
    role: HandshakeRole,
    identity: &IdentityKeyPair,
) -> Result<SessionCipher>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let ephemeral_secret = StaticSecret::random_from_rng(OsRng);
    let ephemeral_pub = PublicKey::from(&ephemeral_secret);

    let mut out_buf = [0u8; 68];
    out_buf[0..4].copy_from_slice(HANDSHAKE_MAGIC);
    out_buf[4..36].copy_from_slice(ephemeral_pub.as_bytes());
    out_buf[36..68].copy_from_slice(&identity.public_bytes());

    let mut in_buf = [0u8; 68];
    match role {
        HandshakeRole::Initiator => {
            writer.write_all(&out_buf).await?;
            writer.flush().await?;
            reader.read_exact(&mut in_buf).await?;
        }
        HandshakeRole::Responder => {
            reader.read_exact(&mut in_buf).await?;
            writer.write_all(&out_buf).await?;
            writer.flush().await?;
        }
    }

    if &in_buf[0..4] != HANDSHAKE_MAGIC {
        bail!("invalid handshake magic header");
    }

    let mut peer_eph_bytes = [0u8; 32];
    peer_eph_bytes.copy_from_slice(&in_buf[4..36]);
    let mut peer_static_bytes = [0u8; 32];
    peer_static_bytes.copy_from_slice(&in_buf[36..68]);

    let peer_eph_pub = PublicKey::from(peer_eph_bytes);
    let peer_static_pub = PublicKey::from(peer_static_bytes);

    // Combine ephemeral-ephemeral (forward secrecy) + static-static (identity binding)
    let ss_eph = ephemeral_secret.diffie_hellman(&peer_eph_pub);
    let ss_static = identity.secret.diffie_hellman(&peer_static_pub);

    let mut combined_material = [0u8; 64];
    combined_material[0..32].copy_from_slice(ss_eph.as_bytes());
    combined_material[32..64].copy_from_slice(ss_static.as_bytes());

    let mut master_secret = [0u8; 32];
    let hk = Hkdf::<Sha256>::new(None, &combined_material);
    hk.expand(b"cross-remote-v1-master", &mut master_secret)
        .map_err(|_| anyhow::anyhow!("master secret HKDF failed"))?;

    let (init_pub, resp_pub) = match role {
        HandshakeRole::Initiator => (ephemeral_pub.to_bytes(), peer_eph_bytes),
        HandshakeRole::Responder => (peer_eph_bytes, ephemeral_pub.to_bytes()),
    };

    SessionCipher::derive(role, &master_secret, &init_pub, &resp_pub, &peer_static_bytes)
}

/// Performs an authenticated ephemeral + static X25519 handshake over any async stream.
/// Wire format per peer: [4B magic "CRX1"][32B ephemeral pub][32B static identity pub] = 68 bytes.
pub async fn handshake_stream<S>(
    stream: &mut S,
    role: HandshakeRole,
    identity: &IdentityKeyPair,
) -> Result<SessionCipher>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (mut r, mut w) = tokio::io::split(stream);
    handshake_split(&mut r, &mut w, role, identity).await
}

pub async fn write_encrypted_message<W>(
    writer: &mut W,
    cipher: &mut SessionCipher,
    msg: &Message,
) -> Result<()>
where
    W: AsyncWrite + Unpin,
{
    let raw = encode_message(msg)?;
    let encrypted = cipher.encrypt(&raw)?;
    let len = encrypted.len() as u32;
    writer.write_all(&len.to_be_bytes()).await?;
    writer.write_all(&encrypted).await?;
    writer.flush().await?;
    Ok(())
}

pub async fn read_encrypted_message<R>(
    reader: &mut R,
    cipher: &mut SessionCipher,
) -> Result<Message>
where
    R: AsyncRead + Unpin,
{
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_BYTES + 64 {
        bail!("invalid encrypted frame length: {}", len);
    }
    let mut encrypted = vec![0u8; len];
    reader.read_exact(&mut encrypted).await?;
    let plaintext = cipher.decrypt(&encrypted)?;
    decode_message(&plaintext)
}

/// Split encrypted transport helper for full-duplex tokio tasks.
pub struct EncryptedSender {
    cipher: ChaCha20Poly1305,
    nonce: u64,
}

pub struct EncryptedReceiver {
    cipher: ChaCha20Poly1305,
    nonce: u64,
}

impl SessionCipher {
    pub fn split(self) -> (EncryptedSender, EncryptedReceiver, String, String) {
        (
            EncryptedSender {
                cipher: self.send_cipher,
                nonce: self.send_nonce,
            },
            EncryptedReceiver {
                cipher: self.recv_cipher,
                nonce: self.recv_nonce,
            },
            self.sas_pin,
            self.peer_public_key_b64,
        )
    }
}

impl EncryptedSender {
    pub async fn send<W: AsyncWrite + Unpin>(&mut self, writer: &mut W, msg: &Message) -> Result<()> {
        self.send_counted(writer, msg).await.map(|_| ())
    }

    pub async fn send_counted<W: AsyncWrite + Unpin>(
        &mut self,
        writer: &mut W,
        msg: &Message,
    ) -> Result<usize> {
        let raw = encode_message(msg)?;
        let nonce_bytes = SessionCipher::make_nonce(self.nonce);
        self.nonce = self.nonce.checked_add(1).context("send nonce overflow")?;
        let encrypted = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), raw.as_slice())
            .map_err(|_| anyhow::anyhow!("AEAD encrypt failed"))?;
        let len = encrypted.len() as u32;
        writer.write_all(&len.to_be_bytes()).await?;
        writer.write_all(&encrypted).await?;
        writer.flush().await?;
        Ok(4 + encrypted.len())
    }
}

impl EncryptedReceiver {
    pub async fn recv<R: AsyncRead + Unpin>(&mut self, reader: &mut R) -> Result<Message> {
        self.recv_counted(reader).await.map(|(m, _)| m)
    }

    pub async fn recv_counted<R: AsyncRead + Unpin>(
        &mut self,
        reader: &mut R,
    ) -> Result<(Message, usize)> {
        let mut len_buf = [0u8; 4];
        reader.read_exact(&mut len_buf).await?;
        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 || len > MAX_FRAME_BYTES + 64 {
            bail!("invalid encrypted frame length: {}", len);
        }
        let mut encrypted = vec![0u8; len];
        reader.read_exact(&mut encrypted).await?;
        let nonce_bytes = SessionCipher::make_nonce(self.nonce);
        self.nonce = self.nonce.checked_add(1).context("recv nonce overflow")?;
        let plaintext = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), encrypted.as_slice())
            .map_err(|_| anyhow::anyhow!("AEAD decrypt failed"))?;
        let msg = decode_message(&plaintext)?;
        Ok((msg, 4 + len))
    }
}

/// Order-independent AEAD encryptor for per-frame QUIC unidirectional video streams.
/// Wire format: `[8B seq_be][4B ciphertext_len_be][ciphertext]`
#[derive(Clone)]
pub struct MediaEncryptor {
    cipher: ChaCha20Poly1305,
}

#[derive(Clone)]
pub struct MediaDecryptor {
    cipher: ChaCha20Poly1305,
}

impl MediaEncryptor {
    pub async fn send_frame<W: AsyncWrite + Unpin>(
        &self,
        writer: &mut W,
        seq: u64,
        msg: &Message,
    ) -> Result<usize> {
        let raw = encode_message(msg)?;
        let nonce_bytes = SessionCipher::make_nonce(seq);
        let encrypted = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), raw.as_slice())
            .map_err(|_| anyhow::anyhow!("Media AEAD encrypt failed"))?;
        let len = encrypted.len() as u32;
        writer.write_all(&seq.to_be_bytes()).await?;
        writer.write_all(&len.to_be_bytes()).await?;
        writer.write_all(&encrypted).await?;
        writer.flush().await?;
        Ok(12 + encrypted.len())
    }
}

impl MediaDecryptor {
    /// Reads only the 8-byte sequence header so callers can drop stale frames BEFORE
    /// reading/decrypting a large payload!
    pub async fn read_seq<R: AsyncRead + Unpin>(&self, reader: &mut R) -> Result<u64> {
        let mut seq_buf = [0u8; 8];
        reader.read_exact(&mut seq_buf).await?;
        Ok(u64::from_be_bytes(seq_buf))
    }

    pub async fn recv_frame_after_seq<R: AsyncRead + Unpin>(
        &self,
        reader: &mut R,
        seq: u64,
    ) -> Result<(Message, usize)> {
        let mut len_buf = [0u8; 4];
        reader.read_exact(&mut len_buf).await?;
        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 || len > MAX_FRAME_BYTES + 64 {
            bail!("invalid media encrypted frame length: {}", len);
        }
        let mut encrypted = vec![0u8; len];
        reader.read_exact(&mut encrypted).await?;
        let nonce_bytes = SessionCipher::make_nonce(seq);
        let plaintext = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), encrypted.as_slice())
            .map_err(|_| anyhow::anyhow!("Media AEAD decrypt failed"))?;
        let msg = decode_message(&plaintext)?;
        Ok((msg, 12 + len))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::InputEvent;

    #[tokio::test]
    async fn e2ee_handshake_and_message_roundtrip() {
        let (mut client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let id_a = IdentityKeyPair::generate();
        let id_b = IdentityKeyPair::generate();

        let (res_a, res_b) = tokio::join!(
            handshake_stream(&mut client_stream, HandshakeRole::Initiator, &id_a),
            handshake_stream(&mut server_stream, HandshakeRole::Responder, &id_b),
        );

        let mut cipher_a = res_a.unwrap();
        let mut cipher_b = res_b.unwrap();

        // Both sides derive the exact same 6-digit SAS PIN
        assert_eq!(cipher_a.sas_pin, cipher_b.sas_pin);
        assert_eq!(cipher_a.peer_public_key_b64, id_b.public_key_b64());
        assert_eq!(cipher_b.peer_public_key_b64, id_a.public_key_b64());

        let msg = Message::Input(InputEvent::MouseScroll {
            dx: 0.0,
            dy: -3.0,
            smooth: true,
        });

        let send_fut = write_encrypted_message(&mut client_stream, &mut cipher_a, &msg);
        let recv_fut = read_encrypted_message(&mut server_stream, &mut cipher_b);
        let (s, r) = tokio::join!(send_fut, recv_fut);
        s.unwrap();
        assert_eq!(r.unwrap(), msg);
    }
}
