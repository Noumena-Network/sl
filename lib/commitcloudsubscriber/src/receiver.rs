/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::collections::HashMap;
use std::marker::Unpin;
use std::net::SocketAddr;
use std::sync::Arc;
use std::thread;
use std::thread::JoinHandle;

use anyhow::Result;
use anyhow::anyhow;
use log::error;
use log::info;
use serde::Deserialize;
use serde::Serialize;
use tokio::io::AsyncRead;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::time::Duration;
use tokio::time::timeout;

use crate::ActionsMap;

const MAX_COMMAND_BYTES: usize = 64 * 1024;
const COMMAND_READ_TIMEOUT: Duration = Duration::from_secs(5);

async fn read_command_bytes(
    socket: &mut (impl AsyncRead + Unpin),
    max_bytes: usize,
    read_timeout: Duration,
) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];

    loop {
        let bytes_read = timeout(read_timeout, socket.read(&mut chunk))
            .await
            .map_err(|_| {
                anyhow!(
                    "CommitCloud command read timed out after {:?}",
                    read_timeout
                )
            })??;

        if bytes_read == 0 {
            break;
        }

        let new_len = buf
            .len()
            .checked_add(bytes_read)
            .ok_or_else(|| anyhow!("CommitCloud command size overflow"))?;
        if new_len > max_bytes {
            return Err(anyhow!("CommitCloud command exceeds {} bytes", max_bytes));
        }

        buf.extend_from_slice(&chunk[..bytes_read]);
    }

    Ok(buf)
}

/// Set of supported commands
/// All unknown commands will be ignored
#[derive(Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum CommandName {
    #[serde(rename = "commitcloud::restart_subscriptions")]
    CommitCloudRestartSubscriptions,
    #[serde(rename = "commitcloud::cancel_subscriptions")]
    CommitCloudCancelSubscriptions,
    #[serde(rename = "commitcloud::start_subscriptions")]
    CommitCloudStartSubscriptions,
}

#[derive(Debug, Deserialize, Default, Serialize)]
pub struct CommandData {
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Command(pub (CommandName, CommandData));

/// Simple cross platform commands receiver working on top of Tcp Socket and json
/// Expected commands are in json format
/// Example: ["commitcloud::restart_subscriptions", {"foo": "bar"}]
/// Example to test: echo '["commitcloud::restart_subscriptions", {}]' | nc localhost 15432
/// with_actions builder is used to configure callbacks
/// The serve function starts the service
pub struct TcpReceiverService {
    port: u16,
    actions: Arc<ActionsMap>,
}

impl TcpReceiverService {
    pub fn new(port: u16, actions: ActionsMap) -> TcpReceiverService {
        TcpReceiverService {
            port,
            actions: Arc::new(actions),
        }
    }

    async fn handler(actions: Arc<ActionsMap>, mut socket: impl AsyncRead + Unpin) -> Result<()> {
        let buf = read_command_bytes(&mut socket, MAX_COMMAND_BYTES, COMMAND_READ_TIMEOUT).await?;

        if buf.is_empty() {
            // Ping connection, client checks if scm daemon is alive
            // TODO: implement proper health_check request
            return Ok(());
        }

        let command: Command = serde_json::from_slice(&buf)?;
        let command_name = serde_json::to_string(&(command.0).0)
            .ok()
            .unwrap_or("unknown".into());

        info!("Received {} command", command_name);

        match actions.get(&((command.0).0)) {
            Some(action) => action(),
            None => info!("No actions found for {}", command_name),
        }

        Ok(())
    }

    pub fn serve(self) -> JoinHandle<Result<()>> {
        thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async move {
                info!("Starting CommitCloud TcpReceiverService");
                let listener =
                    TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], self.port))).await?;
                info!("Listening on port {}", self.port);
                loop {
                    match listener.accept().await {
                        Ok((socket, _)) => {
                            let actions = self.actions.clone();
                            tokio::spawn(async move {
                                if let Err(err) = Self::handler(actions, socket).await {
                                    error!("Failed to handle connection: {err}")
                                }
                            });
                        }
                        Err(err) => error!("{err}"),
                    }
                }
            })
        })
    }
}

#[cfg(test)]
mod test {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;

    use tokio::io::AsyncWriteExt;

    use super::*;

    #[tokio::test]
    async fn oversized_command_is_rejected() {
        let (mut writer, mut reader) = tokio::io::duplex(1024);
        let payload = vec![b'a'; 33];
        let write_task = tokio::spawn(async move {
            writer.write_all(&payload).await.unwrap();
            writer.shutdown().await.unwrap();
        });

        let err = read_command_bytes(&mut reader, 32, Duration::from_secs(1))
            .await
            .expect_err("oversized command should fail");
        assert!(err.to_string().contains("exceeds 32 bytes"));
        write_task.await.unwrap();
    }

    #[tokio::test]
    async fn stalled_command_times_out() {
        let (_writer, mut reader) = tokio::io::duplex(1024);

        let err = read_command_bytes(&mut reader, 32, Duration::from_millis(10))
            .await
            .expect_err("stalled command should time out");
        assert!(err.to_string().contains("timed out"));
    }

    #[tokio::test]
    async fn valid_command_runs_action() {
        let mut actions = ActionsMap::new();
        let called = Arc::new(AtomicUsize::new(0));
        let called_clone = Arc::clone(&called);
        actions.insert(
            CommandName::CommitCloudRestartSubscriptions,
            Box::new(move || {
                called_clone.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let (mut writer, reader) = tokio::io::duplex(1024);
        let payload = b"[\"commitcloud::restart_subscriptions\", {}]".to_vec();
        let write_task = tokio::spawn(async move {
            writer.write_all(&payload).await.unwrap();
            writer.shutdown().await.unwrap();
        });

        TcpReceiverService::handler(Arc::new(actions), reader)
            .await
            .expect("valid command should succeed");
        write_task.await.unwrap();
        assert_eq!(called.load(Ordering::SeqCst), 1);
    }
}
