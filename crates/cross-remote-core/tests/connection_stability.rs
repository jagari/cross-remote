use cross_remote_core::crypto::IdentityKeyPair;
use cross_remote_core::discovery::{classify_socket_transport, interface_fingerprint, DiscoveryService};
use cross_remote_core::network::{
    decide_session_replacement, resolve_pairing_action, PairingAction, SessionReplaceDecision,
};
use cross_remote_core::p2p::{derive_p2p_endpoint_id, is_valid_p2p_endpoint_id, P2pNode};
use cross_remote_core::protocol::{
    DeviceProfile, FileChunk, FrameEncoding, InputEvent, LinkQuality, LinkTransport, Message,
    OsType, ScreenFrame, TransportProtocol, PROTOCOL_VERSION,
};
use cross_remote_core::quic::QuicNode;
use cross_remote_core::relay::{probe_stun_socket, STUN_REQ_MAGIC, STUN_RESP_MAGIC};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::sync::RwLock;

#[test]
fn glare_tie_breaker_is_symmetric_and_respects_upgrades() {
    let dev_a = "device-aaaa";
    let dev_b = "device-bbbb";

    // Simultaneous Wi-Fi QUIC connect (glare within 5s):
    // Connection 1: A initiated -> B accepted (A=initiator, B=responder)
    // Connection 2: B initiated -> A accepted (B=initiator, A=responder)
    // Suppose A already attached Conn 1 (initiator=true), then Conn 2 (initiator=false) arrives at A:
    let decision_at_a_when_conn2_arrives = decide_session_replacement(
        dev_b,
        dev_b,
        LinkTransport::Wifi,
        TransportProtocol::Quic,
        true, // existing Conn 1: A is initiator
        500,
        LinkTransport::Wifi,
        TransportProtocol::Quic,
        false, // incoming Conn 2: A is responder
        dev_a,
    );
    // Suppose B already attached Conn 2 (initiator=true), then Conn 1 (initiator=false) arrives at B:
    let decision_at_b_when_conn1_arrives = decide_session_replacement(
        dev_a,
        dev_a,
        LinkTransport::Wifi,
        TransportProtocol::Quic,
        true, // existing Conn 2: B is initiator
        500,
        LinkTransport::Wifi,
        TransportProtocol::Quic,
        false, // incoming Conn 1: B is responder
        dev_b,
    );

    // Deterministic convergence: A rejects Conn 2 (keeps Conn 1), B accepts Conn 1 (replaces Conn 2)!
    assert_eq!(
        decision_at_a_when_conn2_arrives,
        SessionReplaceDecision::RejectGlareDuplicate
    );
    assert_eq!(
        decision_at_b_when_conn1_arrives,
        SessionReplaceDecision::ReplaceNormal
    );

    // Genuine Wireless -> Wired upgrade MUST win regardless of glare window
    assert_eq!(
        decide_session_replacement(
            dev_b,
            dev_b,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            true,
            500,
            LinkTransport::Ethernet,
            TransportProtocol::Quic,
            false,
            dev_a,
        ),
        SessionReplaceDecision::ReplaceUpgrade
    );

    // Relay -> Direct P2P QUIC upgrade MUST win
    assert_eq!(
        decide_session_replacement(
            dev_b,
            dev_b,
            LinkTransport::Relay,
            TransportProtocol::Tcp,
            true,
            1000,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            false,
            dev_a,
        ),
        SessionReplaceDecision::ReplaceUpgrade
    );

    // Same-tier TCP -> QUIC upgrade MUST win
    assert_eq!(
        decide_session_replacement(
            dev_b,
            dev_b,
            LinkTransport::Wifi,
            TransportProtocol::Tcp,
            true,
            1000,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            false,
            dev_a,
        ),
        SessionReplaceDecision::ReplaceUpgrade
    );

    // Accidental downgrade (QUIC -> TCP or Ethernet -> Wi-Fi) while freshly connected MUST be rejected
    assert_eq!(
        decide_session_replacement(
            dev_b,
            dev_b,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            true,
            2000,
            LinkTransport::Wifi,
            TransportProtocol::Tcp,
            false,
            dev_a,
        ),
        SessionReplaceDecision::RejectGlareDuplicate
    );
    assert_eq!(
        decide_session_replacement(
            dev_b,
            dev_b,
            LinkTransport::Ethernet,
            TransportProtocol::Quic,
            true,
            2000,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            false,
            dev_a,
        ),
        SessionReplaceDecision::RejectGlareDuplicate
    );

    // Stale existing session (>5s old, e.g. peer restarted before watchdog fired) -> accept reconnect
    assert_eq!(
        decide_session_replacement(
            dev_b,
            dev_b,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            true,
            10_000,
            LinkTransport::Wifi,
            TransportProtocol::Quic,
            false,
            dev_a,
        ),
        SessionReplaceDecision::ReplaceNormal
    );
}

#[test]
fn one_way_trust_pairing_is_always_symmetric_without_deadlock() {
    for a_trusts_b in [false, true] {
        for b_trusts_a in [false, true] {
            for a_approves_default in [false, true] {
                let b_approves_default = !a_approves_default;
                let act_a = resolve_pairing_action(a_trusts_b, b_trusts_a, 3, a_approves_default);
                let act_b = resolve_pairing_action(b_trusts_a, a_trusts_b, 3, b_approves_default);

                if a_trusts_b && b_trusts_a {
                    assert_eq!(act_a, PairingAction::NoPairingNeeded);
                    assert_eq!(act_b, PairingAction::NoPairingNeeded);
                } else {
                    // MUST be strictly complementary: one side prompts, the other waits!
                    assert!(
                        (act_a == PairingAction::PromptLocal && act_b == PairingAction::WaitForPeer)
                            || (act_a == PairingAction::WaitForPeer
                                && act_b == PairingAction::PromptLocal),
                        "Pairing asymmetry deadlock for a_trusts_b={}, b_trusts_a={}: {:?} vs {:?}",
                        a_trusts_b,
                        b_trusts_a,
                        act_a,
                        act_b
                    );
                }
            }
        }
    }
}

#[test]
fn link_quality_and_socket_helpers_behave_accurately() {
    assert_eq!(LinkQuality::from_metrics(5, 1), LinkQuality::Excellent);
    assert_eq!(LinkQuality::from_metrics(35, 12), LinkQuality::Good);
    assert_eq!(LinkQuality::from_metrics(100, 40), LinkQuality::Fair);
    assert_eq!(LinkQuality::from_metrics(220, 90), LinkQuality::Poor);

    // Link-local 169.254.x.x -> UsbDirect; CGNAT 100.64.x.x -> Vpn
    assert_eq!(
        classify_socket_transport(None, IpAddr::V4(Ipv4Addr::new(169, 254, 5, 10))),
        LinkTransport::UsbDirect
    );
    assert_eq!(
        classify_socket_transport(None, IpAddr::V4(Ipv4Addr::new(100, 100, 1, 2))),
        LinkTransport::Vpn
    );
    let _fp = interface_fingerprint();
}

#[tokio::test]
async fn quic_multi_stream_isolates_control_bulk_and_out_of_order_video() {
    let srv_id = IdentityKeyPair::generate();
    let cli_id = IdentityKeyPair::generate();

    let srv_node = QuicNode::bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let srv_addr = srv_node.local_addr().unwrap();
    let cli_node = QuicNode::bind("127.0.0.1:0".parse().unwrap()).unwrap();

    let sid = srv_id.clone();
    let snode = srv_node.clone();
    let srv_handle = tokio::spawn(async move {
        let incoming = snode.accept().await.unwrap();
        snode.accept_connection(incoming, &sid).await.unwrap()
    });

    let cli_conn = cli_node
        .connect(srv_addr, LinkTransport::Ethernet, &cli_id, Duration::from_secs(3))
        .await
        .unwrap();
    let srv_conn = srv_handle.await.unwrap();

    assert_eq!(cli_conn.cipher.sas_pin, srv_conn.cipher.sas_pin);

    // Derive independent Control, Bulk, and Order-Independent Media ciphers
    let (mut cli_bulk_tx, _) = cli_conn.cipher.derive_bulk_pair().unwrap();
    let (cli_media_enc, _) = cli_conn.cipher.derive_media_pair().unwrap();
    let (mut cli_ctrl_tx, _, _, _) = cli_conn.cipher.split();

    let (_, mut srv_bulk_rx) = srv_conn.cipher.derive_bulk_pair().unwrap();
    let (_, srv_media_dec) = srv_conn.cipher.derive_media_pair().unwrap();
    let (_, mut srv_ctrl_rx, _, _) = srv_conn.cipher.split();

    let mut cli_ctrl_send = cli_conn.control_send;
    let mut cli_bulk_send = cli_conn.bulk_send;
    let mut srv_ctrl_recv = srv_conn.control_recv;
    let mut srv_bulk_recv = srv_conn.bulk_recv;

    // 1) Start pumping a large 2 MiB file chunk over Bulk stream while firing 20 Control inputs
    let bulk_task = tokio::spawn(async move {
        let big_payload = vec![0xABu8; 2 * 1024 * 1024];
        cli_bulk_tx
            .send_counted(
                &mut cli_bulk_send,
                &Message::FileChunk(FileChunk {
                    transfer_id: "t-big".into(),
                    offset: 0,
                    data: big_payload,
                }),
            )
            .await
            .unwrap();
    });

    let ctrl_recv_task = tokio::spawn(async move {
        let started = Instant::now();
        for i in 0..20 {
            let (msg, _) = srv_ctrl_rx.recv_counted(&mut srv_ctrl_recv).await.unwrap();
            assert_eq!(
                msg,
                Message::Input(InputEvent::MouseMoveRel {
                    dx: i as f64,
                    dy: -(i as f64)
                })
            );
        }
        started.elapsed()
    });

    for i in 0..20 {
        cli_ctrl_tx
            .send_counted(
                &mut cli_ctrl_send,
                &Message::Input(InputEvent::MouseMoveRel {
                    dx: i as f64,
                    dy: -(i as f64),
                }),
            )
            .await
            .unwrap();
    }

    let ctrl_elapsed = ctrl_recv_task.await.unwrap();
    assert!(
        ctrl_elapsed < Duration::from_secs(2),
        "Control stream was stalled by Bulk stream: {:?}",
        ctrl_elapsed
    );

    // Verify Bulk payload arrived intact on its isolated stream
    let (bulk_msg, _) = srv_bulk_rx.recv_counted(&mut srv_bulk_recv).await.unwrap();
    bulk_task.await.unwrap();
    match bulk_msg {
        Message::FileChunk(c) => {
            assert_eq!(c.transfer_id, "t-big");
            assert_eq!(c.data.len(), 2 * 1024 * 1024);
        }
        other => panic!("expected FileChunk, got {:?}", other),
    }

    // 2) Send video frames OUT OF ORDER (seq = 1, 5, 3) on independent uni-streams and verify
    //    order-independent AEAD decryption + stale-frame skip (seq=3 dropped after seq=5!)
    let cli_qconn = cli_conn.connection.clone();
    let srv_qconn = srv_conn.connection.clone();

    let latest_seq = Arc::new(AtomicU64::new(0));
    let accepted_seqs = Arc::new(tokio::sync::Mutex::new(Vec::<u64>::new()));
    let latest_seq_c = latest_seq.clone();
    let accepted_seqs_c = accepted_seqs.clone();

    let media_rx_task = tokio::spawn(async move {
        for _ in 0..3 {
            let mut uni = srv_qconn.accept_uni().await.unwrap();
            let seq = srv_media_dec.read_seq(&mut uni).await.unwrap();
            if seq <= latest_seq_c.load(Ordering::Relaxed) {
                let _ = uni.stop(0u32.into());
                continue;
            }
            let (msg, _) = srv_media_dec.recv_frame_after_seq(&mut uni, seq).await.unwrap();
            if let Message::ScreenFrame(f) = msg {
                assert_eq!(f.seq, seq);
                latest_seq_c.store(seq, Ordering::Relaxed);
                accepted_seqs_c.lock().await.push(seq);
            }
        }
    });

    for seq in [1u64, 5u64, 3u64] {
        let mut uni = cli_qconn.open_uni().await.unwrap();
        let frame = ScreenFrame {
            seq,
            display_index: 0,
            width: 1920,
            height: 1080,
            encoding: FrameEncoding::Jpeg,
            timestamp_ms: 1000 + seq,
            data: vec![seq as u8; 4096],
        };
        cli_media_enc
            .send_frame(&mut uni, seq, &Message::ScreenFrame(frame))
            .await
            .unwrap();
        uni.finish().unwrap();
        // Give receiver a tiny beat so streams arrive in the exact intentional order 1 -> 5 -> 3
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    tokio::time::timeout(Duration::from_secs(3), media_rx_task)
        .await
        .unwrap()
        .unwrap();

    let got = accepted_seqs.lock().await.clone();
    assert_eq!(got, vec![1, 5], "Stale frame seq=3 must be skipped after seq=5 without AEAD desync");
}

#[tokio::test]
async fn stun_primed_quic_nodes_preserve_nat_socket_and_connect_p2p() {
    // Spin up a mock UDP STUN reflector matching cross-remote-relay's exact protocol
    let stun_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let stun_addr = stun_sock.local_addr().unwrap();
    let stun_task = tokio::spawn(async move {
        let mut buf = [0u8; 128];
        for _ in 0..4 {
            if let Ok((len, src)) = stun_sock.recv_from(&mut buf).await {
                if len >= 8 && &buf[..8] == STUN_REQ_MAGIC {
                    let s = src.to_string();
                    let mut resp = Vec::with_capacity(8 + s.len());
                    resp.extend_from_slice(STUN_RESP_MAGIC);
                    resp.extend_from_slice(s.as_bytes());
                    let _ = stun_sock.send_to(&resp, src).await;
                }
            }
        }
    });

    let (sock_a, ext_a) = probe_stun_socket(&stun_addr.to_string()).await.unwrap();
    let (sock_b, ext_b) = probe_stun_socket(&stun_addr.to_string()).await.unwrap();

    // Wrap exact STUN-pinned sockets into QuicNodes (preserving NAT port mapping!)
    let node_a = QuicNode::from_std_socket(sock_a).unwrap();
    let node_b = QuicNode::from_std_socket(sock_b).unwrap();

    assert_eq!(node_a.local_addr().unwrap().port(), ext_a.port());
    assert_eq!(node_b.local_addr().unwrap().port(), ext_b.port());

    let id_a = IdentityKeyPair::generate();
    let id_b = IdentityKeyPair::generate();

    let nb = node_b.clone();
    let idb = id_b.clone();
    let accept_b = tokio::spawn(async move {
        let inc = nb.accept().await.unwrap();
        nb.accept_connection(inc, &idb).await.unwrap()
    });

    let conn_a = node_a
        .connect(ext_b, LinkTransport::Wifi, &id_a, Duration::from_secs(3))
        .await
        .unwrap();
    let conn_b = accept_b.await.unwrap();

    assert_eq!(conn_a.cipher.sas_pin, conn_b.cipher.sas_pin);
    stun_task.abort();
}

#[tokio::test]
async fn discovery_responds_immediately_to_unicast_active_probe() {
    // Pick an ephemeral free UDP port
    let probe_bind = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let disc_port = probe_bind.local_addr().unwrap().port();
    drop(probe_bind);

    let id = IdentityKeyPair::generate();
    let profile = Arc::new(RwLock::new(DeviceProfile {
        device_id: "host-unit-test".into(),
        name: "Host Unit".into(),
        os: OsType::MacOS,
        protocol_version: PROTOCOL_VERSION,
        displays: vec![],
        control_port: 24800,
        public_key_b64: id.public_key_b64(),
    }));

    let _service = DiscoveryService::start(profile, disc_port).unwrap();

    // Act as a remote peer on another subnet/VPN sending a unicast `is_probe: true` beacon
    let client_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let probe_json = serde_json::json!({
        "magic": "CROSS_REMOTE_BEACON_V1",
        "protocol_version": PROTOCOL_VERSION,
        "device_id": "remote-vpn-peer",
        "name": "VPN Peer",
        "os": "windows",
        "control_port": 24800,
        "public_key_b64": "FAKEKEY==",
        "advertised_addrs": [["100.64.0.2", "vpn"]],
        "is_probe": true
    });
    let target = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), disc_port);
    client_sock
        .send_to(probe_json.to_string().as_bytes(), target)
        .await
        .unwrap();

    let mut buf = [0u8; 4096];
    let (len, _) = tokio::time::timeout(Duration::from_secs(2), client_sock.recv_from(&mut buf))
        .await
        .expect("timed out waiting for immediate unicast probe reply")
        .unwrap();
    let reply: serde_json::Value = serde_json::from_slice(&buf[..len]).unwrap();
    assert_eq!(reply["device_id"], "host-unit-test");
    assert_eq!(reply["is_probe"], false);
}

#[test]
fn p2p_endpoint_id_is_deterministic_and_validated() {
    let id1 = IdentityKeyPair::generate();
    let id2 = IdentityKeyPair::generate();

    let ep1_a = derive_p2p_endpoint_id(&id1).unwrap();
    let ep1_b = derive_p2p_endpoint_id(&id1).unwrap();
    let ep2 = derive_p2p_endpoint_id(&id2).unwrap();

    assert_eq!(ep1_a, ep1_b, "Global P2P ID must be deterministic for an identity key");
    assert_ne!(ep1_a, ep2, "Distinct identity keys must yield distinct Global P2P IDs");
    assert!(is_valid_p2p_endpoint_id(&ep1_a));
    assert!(!is_valid_p2p_endpoint_id("192.168.1.42:24800"));
    assert!(!is_valid_p2p_endpoint_id("CR-1234-5678"));
    assert!(!is_valid_p2p_endpoint_id(""));

    // Priority hierarchy: UsbDirect > Ethernet > Wifi > Vpn > P2p > Relay
    assert!(LinkTransport::Vpn.priority() > LinkTransport::P2p.priority());
    assert!(LinkTransport::P2p.priority() > LinkTransport::Relay.priority());
}

#[tokio::test]
async fn iroh_p2p_node_completes_e2ee_multistream_session() {
    let id_a = IdentityKeyPair::generate();
    let id_b = IdentityKeyPair::generate();

    let node_a = P2pNode::start(&id_a, None).await.unwrap();
    let node_b = P2pNode::start(&id_b, None).await.unwrap();

    assert_eq!(node_a.endpoint_id(), derive_p2p_endpoint_id(&id_a).unwrap());
    assert_eq!(node_b.endpoint_id(), derive_p2p_endpoint_id(&id_b).unwrap());
    assert!(!node_a.is_custom_relay());

    let nb = node_b.clone();
    let idb = id_b.clone();
    let accept_task = tokio::spawn(async move {
        let inc = nb.accept().await.unwrap();
        nb.accept_connection(inc, &idb).await.unwrap()
    });

    // Wait briefly for local socket address discovery on node_b
    let mut target_addr = node_b.addr();
    for _ in 0..20 {
        if target_addr.ip_addrs().next().is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        target_addr = node_b.addr();
    }

    let conn_a = node_a
        .connect_addr(target_addr, &id_a, Duration::from_secs(10))
        .await
        .unwrap();
    let conn_b = accept_task.await.unwrap();

    assert_eq!(conn_a.cipher.sas_pin, conn_b.cipher.sas_pin);
    assert_eq!(conn_a.transport, LinkTransport::P2p);
    assert_eq!(conn_b.transport, LinkTransport::P2p);
    assert_eq!(conn_a.remote_endpoint_id, node_b.endpoint_id());
    assert_eq!(conn_b.remote_endpoint_id, node_a.endpoint_id());

    // Derive Control, Bulk, and Media ciphers
    let (mut a_bulk_tx, _) = conn_a.cipher.derive_bulk_pair().unwrap();
    let (a_media_enc, _) = conn_a.cipher.derive_media_pair().unwrap();
    let (mut a_ctrl_tx, _, _, _) = conn_a.cipher.split();

    let (_, mut b_bulk_rx) = conn_b.cipher.derive_bulk_pair().unwrap();
    let (_, b_media_dec) = conn_b.cipher.derive_media_pair().unwrap();
    let (_, mut b_ctrl_rx, _, _) = conn_b.cipher.split();

    let mut a_ctrl_send = conn_a.control_send;
    let mut a_bulk_send = conn_a.bulk_send;
    let mut b_ctrl_recv = conn_b.control_recv;
    let mut b_bulk_recv = conn_b.bulk_recv;

    // 1) Control stream: exchange Message::P2pIdentity
    a_ctrl_tx
        .send_counted(
            &mut a_ctrl_send,
            &Message::P2pIdentity {
                endpoint_id: node_a.endpoint_id(),
            },
        )
        .await
        .unwrap();
    let (ctrl_msg, _) = b_ctrl_rx.recv_counted(&mut b_ctrl_recv).await.unwrap();
    assert_eq!(
        ctrl_msg,
        Message::P2pIdentity {
            endpoint_id: node_a.endpoint_id()
        }
    );

    // 2) Isolated Bulk stream
    a_bulk_tx
        .send_counted(
            &mut a_bulk_send,
            &Message::FileChunk(FileChunk {
                transfer_id: "p2p-bulk".into(),
                offset: 0,
                data: vec![0x5Au8; 64 * 1024],
            }),
        )
        .await
        .unwrap();
    let (bulk_msg, _) = b_bulk_rx.recv_counted(&mut b_bulk_recv).await.unwrap();
    match bulk_msg {
        Message::FileChunk(c) => {
            assert_eq!(c.transfer_id, "p2p-bulk");
            assert_eq!(c.data.len(), 64 * 1024);
        }
        other => panic!("expected FileChunk, got {:?}", other),
    }

    // 3) Per-frame Media uni-stream
    let mut uni_tx = conn_a.connection.open_uni().await.unwrap();
    let frame = ScreenFrame {
        seq: 42,
        display_index: 0,
        width: 1280,
        height: 720,
        encoding: FrameEncoding::Jpeg,
        timestamp_ms: 9999,
        data: vec![0x7Fu8; 2048],
    };
    a_media_enc
        .send_frame(&mut uni_tx, 42, &Message::ScreenFrame(frame))
        .await
        .unwrap();
    uni_tx.finish().unwrap();

    let mut uni_rx = conn_b.connection.accept_uni().await.unwrap();
    let seq = b_media_dec.read_seq(&mut uni_rx).await.unwrap();
    assert_eq!(seq, 42);
    let (media_msg, _) = b_media_dec
        .recv_frame_after_seq(&mut uni_rx, seq)
        .await
        .unwrap();
    match media_msg {
        Message::ScreenFrame(f) => {
            assert_eq!(f.seq, 42);
            assert_eq!(f.data.len(), 2048);
        }
        other => panic!("expected ScreenFrame, got {:?}", other),
    }

    node_a.close().await;
    node_b.close().await;
}
