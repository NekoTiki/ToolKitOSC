use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio::time::{interval_at, sleep, Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::Message;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PING_INTERVAL: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_secs(3);

pub enum LinkCommand {
    Send(String),
    Shutdown
}

pub enum Next {
    Continue,
    Again,
    Stop(Option<Duration>)
}

pub trait Listener: Send + Sync + 'static {
    fn hello(&self) -> String;
    fn connecting(&self);
    fn lost(&self, opened: bool) -> Next;
    fn on_text(&self, text: &str) -> Next;
}

enum End {
    Lost { opened: bool },
    Again,
    Stopped(Option<Duration>),
    Done
}

pub fn spawn(url: String, listener: impl Listener) -> mpsc::UnboundedSender<LinkCommand> {
    let (tx, rx) = mpsc::unbounded_channel();
    tauri::async_runtime::spawn(run(url, listener, rx));
    tx
}

async fn run(url: String, listener: impl Listener, mut commands: mpsc::UnboundedReceiver<LinkCommand>) {
    let mut refused = false;
    loop {
        let mut end = session(&url, &listener, &mut commands, refused).await;
        if let End::Lost { opened } = end {
            if let Next::Stop(retry) = listener.lost(opened) {
                end = End::Stopped(retry);
            }
        }
        refused = matches!(end, End::Stopped(_));
        let delay = match end {
            End::Done => return,
            End::Again => continue,
            End::Lost { .. } => RETRY_DELAY,
            End::Stopped(Some(delay)) => delay,
            End::Stopped(None) => {
                while let Some(command) = commands.recv().await {
                    if matches!(command, LinkCommand::Shutdown) {
                        return;
                    }
                }
                return;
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

async fn session(url: &str, listener: &impl Listener, commands: &mut mpsc::UnboundedReceiver<LinkCommand>, refused: bool) -> End {
    let mut socket = match crate::net::connect(url, CONNECT_TIMEOUT).await {
        Ok(socket) => socket,
        Err(err) => {
            tracing::debug!("{url} unreachable: {err}");
            return End::Lost { opened: false };
        }
    };
    if !refused {
        listener.connecting();
    }
    if socket.send(Message::text(listener.hello())).await.is_err() {
        return End::Lost { opened: true };
    }

    let mut ticker = interval_at(Instant::now() + PING_INTERVAL, PING_INTERVAL);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut waiting = false;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if waiting || socket.send(Message::text("ping")).await.is_err() {
                    return End::Lost { opened: true };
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
                        let end = match listener.on_text(text.as_str()) {
                            Next::Continue => continue,
                            Next::Again => End::Again,
                            Next::Stop(retry) => End::Stopped(retry)
                        };
                        let _ = socket.close(None).await;
                        return end;
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return End::Lost { opened: true },
                    Some(Ok(_)) => {}
                }
            }
            command = commands.recv() => match command {
                Some(LinkCommand::Send(text)) => {
                    if socket.send(Message::text(text)).await.is_err() {
                        return End::Lost { opened: true };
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
