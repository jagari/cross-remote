use anyhow::Result;
use serde::{Deserialize, Serialize};
use socket2::{SockRef, TcpKeepalive};
use std::collections::HashMap;
use std::env;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{oneshot, Mutex};
use tracing::{debug, info, warn};

const STUN_REQ_MAGIC: &[u8; 8] = b"CRSTUNQ1";
const STUN_RESP_MAGIC: &[u8; 8] = b"CRSTUNR1";
const MAX_PENDING_ROOMS: usize = 10_000;
const MAX_LINE_BYTES: usize = 4096;
const HOST_IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum RelayRequest {
    Host { room_code: String },
    Join { room_code: String },
    Ping,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum RelayResponse {
    Waiting { room_code: String },
    Paired,
    Pong,
    Error { message: String },
}

struct PendingRoom {
    generation: u64,
    tx: oneshot::Sender<TcpStream>,
}

type PendingRooms = Arc<Mutex<HashMap<String, PendingRoom>>>;
static ROOM_GEN: AtomicU64 = AtomicU64::new(1);

fn configure_tcp(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let sock_ref = SockRef::from(stream);
    let _ = sock_ref.set_send_buffer_size(256 * 1024);
    let keepalive = TcpKeepalive::new()
        .with_time(Duration::from_secs(15))
        .with_interval(Duration::from_secs(5));
    let _ = sock_ref.set_tcp_keepalive(&keepalive);
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cross_remote_relay=info".into()),
        )
        .init();

    let bind_addr = env::var("CROSS_REMOTE_RELAY_BIND").unwrap_or_else(|_| "0.0.0.0:24802".into());
    let stun_bind = env::var("CROSS_REMOTE_STUN_BIND").unwrap_or_else(|_| bind_addr.clone());

    // Spawn lightweight UDP STUN reflector on the same port (UDP) so clients can discover
    // their external NAT-mapped IP:port for direct P2P QUIC upgrades.
    let stun_bind_log = stun_bind.clone();
    tokio::spawn(async move {
        match UdpSocket::bind(&stun_bind).await {
            Ok(udp) => {
                info!("Cross Remote UDP STUN reflector listening on {}", stun_bind_log);
                let mut buf = [0u8; 256];
                loop {
                    match udp.recv_from(&mut buf).await {
                        Ok((len, src)) => {
                            if len >= STUN_REQ_MAGIC.len() && &buf[..8] == STUN_REQ_MAGIC {
                                let addr_str = src.to_string();
                                let mut resp = Vec::with_capacity(8 + addr_str.len());
                                resp.extend_from_slice(STUN_RESP_MAGIC);
                                resp.extend_from_slice(addr_str.as_bytes());
                                let _ = udp.send_to(&resp, src).await;
                                debug!("STUN reflected {}", src);
                            }
                        }
                        Err(err) => {
                            warn!("UDP STUN recv error: {}", err);
                            tokio::time::sleep(Duration::from_millis(50)).await;
                        }
                    }
                }
            }
            Err(err) => {
                warn!("Could not bind UDP STUN reflector on {}: {}", stun_bind_log, err);
            }
        }
    });

    let listener = TcpListener::bind(&bind_addr).await?;
    info!(
        "Cross Remote Zero-Knowledge E2EE Relay listening on {}",
        bind_addr
    );

    let rooms: PendingRooms = Arc::new(Mutex::new(HashMap::new()));

    loop {
        let (stream, peer_addr) = listener.accept().await?;
        let rooms = rooms.clone();
        tokio::spawn(async move {
            if let Err(err) = handle_client(stream, rooms).await {
                warn!("Relay client {} ended: {}", peer_addr, err);
            }
        });
    }
}

async fn send_resp(stream: &mut TcpStream, resp: &RelayResponse) -> Result<()> {
    let mut line = serde_json::to_string(resp)?;
    line.push('\n');
    stream.write_all(line.as_bytes()).await?;
    stream.flush().await?;
    Ok(())
}

async fn read_bounded_line(reader: &mut BufReader<TcpStream>, out: &mut String) -> Result<usize> {
    out.clear();
    let n = reader.read_line(out).await?;
    if n > MAX_LINE_BYTES {
        anyhow::bail!("relay line exceeds {} bytes", MAX_LINE_BYTES);
    }
    Ok(n)
}

async fn handle_client(stream: TcpStream, rooms: PendingRooms) -> Result<()> {
    configure_tcp(&stream);
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let n = tokio::time::timeout(Duration::from_secs(10), read_bounded_line(&mut reader, &mut line))
        .await
        .map_err(|_| anyhow::anyhow!("initial request timed out"))??;
    if n == 0 {
        return Ok(());
    }

    let req: RelayRequest = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(e) => {
            let mut s = reader.into_inner();
            let _ = send_resp(
                &mut s,
                &RelayResponse::Error {
                    message: format!("invalid request: {}", e),
                },
            )
            .await;
            return Ok(());
        }
    };

    match req {
        RelayRequest::Ping => {
            let mut s = reader.into_inner();
            let _ = send_resp(&mut s, &RelayResponse::Pong).await;
            return Ok(());
        }
        RelayRequest::Host { room_code } => {
            let code = room_code.trim().to_uppercase();
            if code.is_empty() || code.len() > 64 {
                let mut s = reader.into_inner();
                let _ = send_resp(
                    &mut s,
                    &RelayResponse::Error {
                        message: "invalid room_code".into(),
                    },
                )
                .await;
                return Ok(());
            }

            let generation = ROOM_GEN.fetch_add(1, Ordering::Relaxed);
            let (tx, mut rx) = oneshot::channel::<TcpStream>();
            {
                let mut map = rooms.lock().await;
                if map.len() >= MAX_PENDING_ROOMS && !map.contains_key(&code) {
                    drop(map);
                    let mut s = reader.into_inner();
                    let _ = send_resp(
                        &mut s,
                        &RelayResponse::Error {
                            message: "relay server at room capacity".into(),
                        },
                    )
                    .await;
                    return Ok(());
                }
                map.insert(code.clone(), PendingRoom { generation, tx });
            }

            send_resp(
                reader.get_mut(),
                &RelayResponse::Waiting {
                    room_code: code.clone(),
                },
            )
            .await?;
            info!("Room {} waiting for peer (gen={})", code, generation);

            // Wait for either: (1) a Joiner arriving, (2) Host sending Ping / disconnecting,
            // or (3) idle timeout — ensuring zero ghost rooms!
            let mut peer_opt: Option<TcpStream> = None;
            let mut last_activity = tokio::time::Instant::now();
            loop {
                let remaining = HOST_IDLE_TIMEOUT.saturating_sub(last_activity.elapsed());
                if remaining.is_zero() {
                    info!("Room {} expired due to inactivity", code);
                    break;
                }

                let mut host_line = String::new();
                tokio::select! {
                    joined = &mut rx => {
                        match joined {
                            Ok(peer_stream) => {
                                peer_opt = Some(peer_stream);
                            }
                            Err(_) => {
                                debug!("Room {} replaced by newer host", code);
                            }
                        }
                        break;
                    }
                    read_res = read_bounded_line(&mut reader, &mut host_line) => {
                        match read_res {
                            Ok(0) | Err(_) => {
                                info!("Room {} host disconnected while waiting", code);
                                break;
                            }
                            Ok(_) => {
                                last_activity = tokio::time::Instant::now();
                                if let Ok(RelayRequest::Ping) = serde_json::from_str::<RelayRequest>(host_line.trim()) {
                                    if send_resp(reader.get_mut(), &RelayResponse::Pong).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    _ = tokio::time::sleep(remaining) => {
                        info!("Room {} expired due to inactivity", code);
                        break;
                    }
                }
            }

            if let Some(mut peer_stream) = peer_opt {
                let mut raw_stream = reader.into_inner();
                send_resp(&mut raw_stream, &RelayResponse::Paired).await?;
                send_resp(&mut peer_stream, &RelayResponse::Paired).await?;
                info!("Room {} paired -> starting transparent E2EE bridge", code);
                let _ = tokio::io::copy_bidirectional(&mut raw_stream, &mut peer_stream).await;
                info!("Room {} closed", code);
            } else {
                // Evict only if our generation is still the active entry
                let mut map = rooms.lock().await;
                if map.get(&code).is_some_and(|r| r.generation == generation) {
                    map.remove(&code);
                }
            }
        }
        RelayRequest::Join { room_code } => {
            let mut raw_stream = reader.into_inner();
            let code = room_code.trim().to_uppercase();
            let host_room = {
                let mut map = rooms.lock().await;
                map.remove(&code)
            };
            match host_room {
                Some(entry) => {
                    if entry.tx.send(raw_stream).is_err() {
                        warn!("Room {} host vanished before pairing", code);
                    }
                }
                None => {
                    let _ = send_resp(
                        &mut raw_stream,
                        &RelayResponse::Error {
                            message: format!("room '{}' not found or host offline", code),
                        },
                    )
                    .await;
                }
            }
        }
    }

    Ok(())
}
