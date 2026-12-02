use cross_remote_core::crypto::{read_encrypted_message, write_encrypted_message, IdentityKeyPair};
use cross_remote_core::discovery::DiscoveredEndpoint;
use cross_remote_core::network::{accept_encrypted, connect_smart};
use cross_remote_core::protocol::{
    ClipboardPayload, EdgeDirection, InputEvent, LinkTransport, LogicalKey, Message,
};
use cross_remote_core::relay::connect_via_relay;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Mutex};

#[tokio::test]
async fn smart_connector_prioritizes_wired_and_completes_e2ee_session() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let server_id = IdentityKeyPair::generate();
    let client_id = IdentityKeyPair::generate();

    let server_task = tokio::spawn(async move {
        let (stream, addr) = listener.accept().await.unwrap();
        let mut conn = accept_encrypted(stream, addr, &server_id).await.unwrap();
        let msg = read_encrypted_message(&mut conn.stream, &mut conn.cipher)
            .await
            .unwrap();
        write_encrypted_message(
            &mut conn.stream,
            &mut conn.cipher,
            &Message::Clipboard(ClipboardPayload::Text("Synced from Windows".into())),
        )
        .await
        .unwrap();
        (conn.cipher.sas_pin, msg)
    });

    // Put an unreachable Wi-Fi IP first and the live USB-Direct endpoint second;
    // connect_smart(prefer_wired = true) must choose USB-Direct immediately.
    let endpoints = vec![
        DiscoveredEndpoint {
            ip: "192.0.2.1".into(), // TEST-NET unreachable
            port: 24800,
            transport: LinkTransport::Wifi,
            last_seen_ms: 999,
            verified_reachable: false,
        },
        DiscoveredEndpoint {
            ip: "127.0.0.1".into(),
            port,
            transport: LinkTransport::UsbDirect,
            last_seen_ms: 100,
            verified_reachable: true,
        },
    ];

    let mut client_conn = connect_smart(&endpoints, &client_id, true).await.unwrap();
    assert_eq!(client_conn.transport, LinkTransport::UsbDirect);

    let sent = Message::EnterScreen {
        from_edge: EdgeDirection::Right,
        edge_pos_norm: 0.42,
        target_display_id: Some(0),
    };
    write_encrypted_message(&mut client_conn.stream, &mut client_conn.cipher, &sent)
        .await
        .unwrap();
    let reply = read_encrypted_message(&mut client_conn.stream, &mut client_conn.cipher)
        .await
        .unwrap();

    let (server_pin, server_received) = server_task.await.unwrap();
    assert_eq!(client_conn.cipher.sas_pin, server_pin);
    assert_eq!(server_received, sent);
    assert_eq!(
        reply,
        Message::Clipboard(ClipboardPayload::Text("Synced from Windows".into()))
    );
}

#[tokio::test]
async fn relay_bridge_provides_transparent_e2ee_tunnel() {
    // Spin up an in-process relay server matching cross-remote-relay protocol
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay_addr = relay_listener.local_addr().unwrap().to_string();
    let rooms: Arc<Mutex<HashMap<String, oneshot::Sender<TcpStream>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    let relay_rooms = rooms.clone();
    let relay_task = tokio::spawn(async move {
        for _ in 0..2 {
            let (stream, _) = relay_listener.accept().await.unwrap();
            let rooms = relay_rooms.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).await.unwrap();
                let val: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
                let op = val["op"].as_str().unwrap();
                let code = val["room_code"].as_str().unwrap().to_string();
                let mut raw = reader.into_inner();
                if op == "host" {
                    let (tx, rx) = oneshot::channel();
                    rooms.lock().await.insert(code.clone(), tx);
                    raw.write_all(
                        format!("{{\"status\":\"waiting\",\"room_code\":\"{}\"}}\n", code)
                            .as_bytes(),
                    )
                    .await
                    .unwrap();
                    let mut peer = rx.await.unwrap();
                    raw.write_all(b"{\"status\":\"paired\"}\n").await.unwrap();
                    peer.write_all(b"{\"status\":\"paired\"}\n").await.unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut raw, &mut peer).await;
                } else {
                    let tx = rooms.lock().await.remove(&code).unwrap();
                    let _ = tx.send(raw);
                }
            });
        }
    });

    let host_id = IdentityKeyPair::generate();
    let client_id = IdentityKeyPair::generate();
    let addr_host = relay_addr.clone();
    let host_fut = tokio::spawn(async move {
        let mut conn = connect_via_relay(&addr_host, "CR-7777-8888", true, &host_id)
            .await
            .unwrap();
        let msg = read_encrypted_message(&mut conn.stream, &mut conn.cipher)
            .await
            .unwrap();
        (conn.cipher.sas_pin, conn.transport, msg)
    });

    // Give host a moment to register room
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;

    let mut client_conn = connect_via_relay(&relay_addr, "CR-7777-8888", false, &client_id)
        .await
        .unwrap();
    let key_msg = Message::Input(InputEvent::Key {
        key: LogicalKey::C,
        pressed: true,
    });
    write_encrypted_message(&mut client_conn.stream, &mut client_conn.cipher, &key_msg)
        .await
        .unwrap();

    let (host_pin, host_transport, host_got) = host_fut.await.unwrap();
    assert_eq!(client_conn.transport, LinkTransport::Relay);
    assert_eq!(host_transport, LinkTransport::Relay);
    assert_eq!(client_conn.cipher.sas_pin, host_pin);
    assert_eq!(host_got, key_msg);

    relay_task.abort();
}
