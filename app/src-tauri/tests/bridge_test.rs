//! Integration test for the VNC WebSocket⇄TCP bridge.
//!
//! Stands up a fake "VNC" TCP server that echoes bytes, starts the
//! bridge pointed at it, connects a WebSocket client, and verifies bytes
//! flow both directions.

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

// Pull in the bridge module directly (it's part of the app lib crate,
// but the bridge is a private module, so we re-declare a thin copy path
// by testing through the public behavior: start() returns a ws url).
use linux_ricer_app_lib::testonly_bridge::{start, BridgeRegistry};

#[tokio::test]
async fn bridge_shuttles_bytes_both_ways() {
    // 1. Fake VNC server: reads a greeting, replies, then echoes.
    let vnc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let vnc_port = vnc.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut sock, _) = vnc.accept().await.unwrap();
        // Send a server-hello (like RFB version string).
        sock.write_all(b"RFB 003.008\n").await.unwrap();
        // Echo whatever the client sends.
        let mut buf = vec![0u8; 1024];
        loop {
            match sock.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    if sock.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    // 2. Start the bridge pointed at the fake VNC server.
    let registry = BridgeRegistry::default();
    let ws_url = start(&registry, "127.0.0.1".to_string(), vnc_port)
        .await
        .expect("bridge start");
    assert!(ws_url.starts_with("ws://127.0.0.1:"));

    // Idempotency: second call returns the same URL.
    let ws_url2 = start(&registry, "127.0.0.1".to_string(), vnc_port)
        .await
        .unwrap();
    assert_eq!(ws_url, ws_url2);

    // 3. Connect a WebSocket client through the bridge.
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("ws connect");

    // 3a. TCP→WS: we should receive the server hello.
    let msg = ws.next().await.expect("hello").expect("hello ok");
    let data = msg.into_data();
    assert_eq!(&data[..], b"RFB 003.008\n", "server hello relayed to ws");

    // 3b. WS→TCP→WS: send bytes, expect them echoed back.
    ws.send(Message::Binary(b"hello-vnc".to_vec()))
        .await
        .unwrap();
    let echoed = ws.next().await.expect("echo").expect("echo ok");
    assert_eq!(&echoed.into_data()[..], b"hello-vnc", "bytes round-tripped");
}
