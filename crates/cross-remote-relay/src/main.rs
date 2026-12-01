use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Mutex};
use tracing::{info, warn};

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum RelayRequest {
    Host { room_code: String },
    Join { room_code: String },
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum RelayResponse {
    Waiting { room_code: String },
    Paired,
    Error { message: String },
}

type PendingRooms = Arc<Mutex<HashMap<String, oneshot::Sender<TcpStream>>>>;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cross_remote_relay=info".into()),
        )
        .init();

    let bind_addr = env::var("CROSS_REMOTE_RELAY_BIND").unwrap_or_else(|_| "0.0.0.0:24802".into());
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

async fn handle_client(stream: TcpStream, rooms: PendingRooms) -> Result<()> {
    let _ = stream.set_nodelay(true);
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let n = reader.read_line(&mut line).await?;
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

    let mut raw_stream = reader.into_inner();

    match req {
        RelayRequest::Host { room_code } => {
            let code = room_code.trim().to_uppercase();
            let (tx, rx) = oneshot::channel::<TcpStream>();
            {
                let mut map = rooms.lock().await;
                map.insert(code.clone(), tx);
            }
            send_resp(
                &mut raw_stream,
                &RelayResponse::Waiting {
                    room_code: code.clone(),
                },
            )
            .await?;
            info!("Room {} waiting for peer", code);

            match rx.await {
                Ok(mut peer_stream) => {
                    send_resp(&mut raw_stream, &RelayResponse::Paired).await?;
                    send_resp(&mut peer_stream, &RelayResponse::Paired).await?;
                    info!("Room {} paired -> starting transparent E2EE bridge", code);
                    let _ = tokio::io::copy_bidirectional(&mut raw_stream, &mut peer_stream).await;
                    info!("Room {} closed", code);
                }
                Err(_) => {
                    let mut map = rooms.lock().await;
                    map.remove(&code);
                }
            }
        }
        RelayRequest::Join { room_code } => {
            let code = room_code.trim().to_uppercase();
            let host_tx = {
                let mut map = rooms.lock().await;
                map.remove(&code)
            };
            match host_tx {
                Some(tx) => {
                    if tx.send(raw_stream).is_err() {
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
