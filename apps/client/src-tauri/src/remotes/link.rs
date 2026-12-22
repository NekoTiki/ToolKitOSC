use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tauri::AppHandle;
use tokio::sync::mpsc;
use tokio::time::{interval_at, sleep, Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::Message;

use super::{After, Status};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PING_INTERVAL: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_secs(3);

pub enum LinkCommand {
    Send(String),
    Shutdown
}

enum End {
    Lost,
    Again,
    Stopped(Status),
    Done
}

pub fn spawn(app: AppHandle, id: String, generation: u64, url: String, auth: String) -> mpsc::UnboundedSender<LinkCommand> {
    let (tx, rx) = mpsc::unbounded_channel();
    tauri::async_runtime::spawn(run(app, id, generation, url, auth, rx));
    tx
}

async fn run(app: AppHandle, id: String, generation: u64, url: String, auth: String, mut commands: mpsc::UnboundedReceiver<LinkCommand>) {
    let mut refused = false;
    loop {
        let end = session(&app, &id, generation, &url, &auth, &mut commands, refused).await;
        refused = matches!(end, End::Stopped(_));
        let delay = match end {
            End::Done => return,
            End::Stopped(status) => {
                super::set_status(&app, &id, generation, status);
                if let Some(delay) = status.retry_after() {
                    delay
                } else {
                    while let Some(command) = commands.recv().await {
                        if matches!(command, LinkCommand::Shutdown) {
                            return;
                        }
                    }
                    return;
                }
            }
            End::Again => continue,
            End::Lost => {
                super::set_status(&app, &id, generation, Status::Lost);
                RETRY_DELAY
            }
        };

        let retry = sleep(delay);
        tokio::pin!(retry);
        loop {
            tokio::select! {
                _ = &mut retry => break,
                command = commands.recv() => match command {
                    Some(LinkCommand::Shutdown) | None => return,
                    Some(LinkCommand::Send(_)) => {}
                }
            }
        }
    }
}

async fn session(
    app: &AppHandle,
    id: &str,
    generation: u64,
    url: &str,
    auth: &str,
    commands: &mut mpsc::UnboundedReceiver<LinkCommand>,
    refused: bool
) -> End {
    let mut socket = match crate::net::connect(url, CONNECT_TIMEOUT).await {
        Ok(socket) => socket,
        Err(err) => {
            tracing::debug!("Remote {url} unreachable: {err}");
            return End::Lost;
        }
    };
    if !refused {
        super::set_status(app, id, generation, Status::Connecting);
    }
    if socket.send(Message::text(auth)).await.is_err() {
        return End::Lost;
    }

    let mut ticker = interval_at(Instant::now() + PING_INTERVAL, PING_INTERVAL);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut waiting = false;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if waiting {
                    return End::Lost;
                }
                if socket.send(Message::text("ping")).await.is_err() {
                    return End::Lost;
                }
                waiting = true;
            }
            message = socket.next() => {
                waiting = false;
                match message {
                    Some(Ok(Message::Text(text))) => {
                        if text.as_str() == "pong" {
                            continue;
                        }
                        match super::on_message(app, id, generation, text.as_str()) {
                            After::Continue => {}
                            After::Again => {
                                let _ = socket.close(None).await;
                                return End::Again;
                            }
                            After::Stop(status) => {
                                let _ = socket.close(None).await;
                                return End::Stopped(status);
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return End::Lost,
                    Some(Ok(_)) => {}
                }
            }
            command = commands.recv() => match command {
                Some(LinkCommand::Send(text)) => {
                    if socket.send(Message::text(text)).await.is_err() {
                        return End::Lost;
                    }
                }
                Some(LinkCommand::Shutdown) | None => {
                    let _ = socket.close(None).await;
                    return End::Done;
                }
            }
        }
    }
}
