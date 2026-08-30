use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc::Sender;

use tokio::sync::oneshot;

#[derive(Debug)]
pub enum DaemonCommand {
    SetImage(String, Option<u32>, Option<oneshot::Sender<String>>),
    SetSpeed(f32, Option<u32>, Option<oneshot::Sender<String>>),
    Clear(Option<u32>, Option<oneshot::Sender<String>>),
    Config(String, String, Option<oneshot::Sender<String>>),
    Quit,
    Ping(Option<oneshot::Sender<String>>),
}

pub fn start_ipc_server(tx: Sender<DaemonCommand>, is_running: Arc<AtomicBool>) {
    let is_running_clone = is_running.clone();
    let tx_server = tx.clone();

    tokio::spawn(async move {
        let listener = TcpListener::bind("127.0.0.1:37854")
            .await
            .expect("Failed to bind TCP listener for IPC");
        println!("IPC Listener running on 127.0.0.1:37854");

        while is_running_clone.load(Ordering::Relaxed) {
            if let Ok((mut socket, _)) = listener.accept().await {
                let tx = tx_server.clone();
                tokio::spawn(async move {
                    let mut buf = [0; 1024];
                    if let Ok(n) = socket.read(&mut buf).await {
                        if n > 0 {
                            let command_str = String::from_utf8_lossy(&buf[..n]);
                            let parts: Vec<&str> = command_str.split('|').collect();

                            let get_mon_id = |s: &str| -> Option<u32> {
                                if s == "ALL" {
                                    None
                                } else {
                                    s.parse::<u32>().ok()
                                }
                            };

                            let (resp_tx, resp_rx) = oneshot::channel();
                            let mut sent = false;

                            if parts[0] == "SET" && parts.len() >= 3 {
                                let mon_id = get_mon_id(parts[2]);
                                let _ = tx
                                    .send(DaemonCommand::SetImage(
                                        parts[1].to_string(),
                                        mon_id,
                                        Some(resp_tx),
                                    ))
                                    .await;
                                sent = true;
                            } else if parts[0] == "SET_SPEED" && parts.len() >= 3 {
                                if let Ok(speed) = parts[1].parse::<f32>() {
                                    let mon_id = get_mon_id(parts[2]);
                                    let _ = tx
                                        .send(DaemonCommand::SetSpeed(speed, mon_id, Some(resp_tx)))
                                        .await;
                                    sent = true;
                                }
                            } else if parts[0] == "CLEAR" && parts.len() >= 2 {
                                let mon_id = get_mon_id(parts[1]);
                                let _ = tx.send(DaemonCommand::Clear(mon_id, Some(resp_tx))).await;
                                sent = true;
                            } else if parts[0] == "CONFIG" && parts.len() >= 3 {
                                let _ = tx
                                    .send(DaemonCommand::Config(
                                        parts[1].to_string(),
                                        parts[2].to_string(),
                                        Some(resp_tx),
                                    ))
                                    .await;
                                sent = true;
                            } else if parts[0] == "QUIT" {
                                let _ = tx.send(DaemonCommand::Quit).await;
                            } else if parts[0] == "PING" {
                                let _ = tx.send(DaemonCommand::Ping(Some(resp_tx))).await;
                                sent = true;
                            }

                            if sent {
                                if let Ok(response) = resp_rx.await {
                                    let _ = socket.write_all(response.as_bytes()).await;
                                } else {
                                    let _ = socket.write_all(b"OK").await;
                                }
                            } else {
                                let _ = socket.write_all(b"OK").await;
                            }
                        }
                    }
                });
            }
        }
    });
}
