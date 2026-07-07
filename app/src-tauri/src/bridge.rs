//! WebSocket ⇄ TCP bridge for the live VNC preview.
//!
//! noVNC (running in the app's webview) speaks the RFB protocol over a
//! WebSocket. QEMU's VNC server speaks RFB over a raw TCP socket. This
//! bridge is the ~few lines of glue between them: accept a WebSocket
//! connection, dial the VM's VNC TCP port, and shuttle bytes both ways.
//!
//! One bridge listener per (host, port) VNC target, bound to an
//! ephemeral local port. `ws://127.0.0.1:<port>` is handed to noVNC.

use std::collections::HashMap;
use std::sync::Mutex;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::Message;

/// Tracks already-started bridges so repeated `start_vnc_bridge` calls
/// for the same VM reuse one listener instead of leaking sockets.
#[derive(Default)]
pub struct BridgeRegistry {
    // (vnc_host, vnc_port) -> ws url
    inner: Mutex<HashMap<(String, u16), String>>,
}

impl BridgeRegistry {
    pub fn get(&self, host: &str, port: u16) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .get(&(host.to_string(), port))
            .cloned()
    }

    pub fn insert(&self, host: String, port: u16, url: String) {
        self.inner.lock().unwrap().insert((host, port), url);
    }
}

/// Start a bridge for the given VNC target. Returns the `ws://` URL noVNC
/// should connect to. Idempotent per (host, port).
pub async fn start(
    registry: &BridgeRegistry,
    vnc_host: String,
    vnc_port: u16,
) -> Result<String, String> {
    if let Some(url) = registry.get(&vnc_host, vnc_port) {
        return Ok(url);
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("bind bridge listener: {e}"))?;
    let ws_port = listener
        .local_addr()
        .map_err(|e| format!("resolve bridge port: {e}"))?
        .port();
    let url = format!("ws://127.0.0.1:{ws_port}");

    let host_for_task = vnc_host.clone();
    tokio::spawn(async move {
        accept_loop(listener, host_for_task, vnc_port).await;
    });

    registry.insert(vnc_host, vnc_port, url.clone());
    Ok(url)
}

/// Accept WebSocket connections forever, proxying each to the VNC target.
async fn accept_loop(listener: TcpListener, vnc_host: String, vnc_port: u16) {
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(x) => x,
            Err(_) => continue,
        };
        let host = vnc_host.clone();
        tokio::spawn(async move {
            let _ = proxy_conn(stream, host, vnc_port).await;
        });
    }
}

/// Proxy a single WebSocket client to the VNC TCP socket, both directions.
async fn proxy_conn(stream: TcpStream, vnc_host: String, vnc_port: u16) -> Result<(), String> {
    // Echo the "binary" subprotocol if the client requested it (older
    // noVNC builds do; modern ones don't care).
    let select_binary = |req: &Request, mut resp: Response| {
        if let Some(protos) = req.headers().get("sec-websocket-protocol") {
            if let Ok(s) = protos.to_str() {
                if s.split(',').any(|p| p.trim() == "binary") {
                    resp.headers_mut()
                        .insert("sec-websocket-protocol", "binary".parse().unwrap());
                }
            }
        }
        Ok(resp)
    };

    let ws = tokio_tungstenite::accept_hdr_async(stream, select_binary)
        .await
        .map_err(|e| format!("ws handshake: {e}"))?;

    let tcp = TcpStream::connect((vnc_host.as_str(), vnc_port))
        .await
        .map_err(|e| format!("connect vnc {vnc_host}:{vnc_port}: {e}"))?;
    let (mut tcp_read, mut tcp_write) = tcp.into_split();
    let (mut ws_sink, mut ws_stream) = ws.split();

    // WebSocket → TCP (RFB bytes the client sends: mouse, keyboard, …)
    let ws_to_tcp = tokio::spawn(async move {
        while let Some(msg) = ws_stream.next().await {
            match msg {
                Ok(Message::Binary(data)) => {
                    if tcp_write.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {} // ignore text/ping/pong
            }
        }
    });

    // TCP → WebSocket (framebuffer updates the VM sends back)
    let tcp_to_ws = tokio::spawn(async move {
        let mut buf = vec![0u8; 65536];
        loop {
            match tcp_read.read(&mut buf).await {
                Ok(0) => break, // VNC closed
                Ok(n) => {
                    if ws_sink
                        .send(Message::Binary(buf[..n].to_vec()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    // When either direction ends, drop both.
    let _ = tokio::join!(ws_to_tcp, tcp_to_ws);
    Ok(())
}
