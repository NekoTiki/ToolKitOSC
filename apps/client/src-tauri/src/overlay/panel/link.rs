//! The localhost WebSocket the panel connects to. It only listens on 127.0.0.1, and only a
//! connection that opens with the one-time token passed on the panel's command line is answered.
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tauri::AppHandle;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;

use super::{overlay, refresh};
use crate::wrist::protocol::{State, ToApp};

/// While the panel is connected, its state is checked this often: toy levels, the leash and touch
/// change without an event of their own, and the count of the last minute goes down by itself.
const LIVE_EVERY: Duration = Duration::from_millis(100);

const FOLLOW_GAP: Duration = Duration::from_millis(400);

struct Following<'a> {
    app: &'a AppHandle,
    control: Option<(Toy, Instant)>
}

enum Toy {
    Own(Value),
    Theirs(String, Value)
}

impl Following<'_> {
    fn level(&mut self, remote: Option<&str>, group_id: &str, control_id: &str, level: Option<f64>) {
        let toy = level.and_then(|level| match remote {
            Some(id) => crate::remotes::panel::follow(self.app, id, group_id, control_id, level).map(|control| Toy::Theirs(id.to_owned(), control)),
            None => super::pinned::follow(self.app, group_id, control_id, level).map(Toy::Own)
        });
        match toy {
            Some(control) => self.control = Some((control, Instant::now())),
            None => self.stop()
        }
    }

    fn stop(&mut self) {
        match self.control.take() {
            Some((Toy::Own(control), _)) => super::pinned::let_go(self.app, &control),
            Some((Toy::Theirs(id, control), _)) => crate::remotes::panel::let_go(self.app, &id, &control),
            None => {}
        }
    }

    async fn quiet(&self) {
        match &self.control {
            Some((_, at)) => tokio::time::sleep_until(*at + FOLLOW_GAP).await,
            None => std::future::pending().await
        }
    }
}

impl Drop for Following<'_> {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Opens the socket. Called when the add-on starts.
pub async fn listen(app: AppHandle) {
    let listener = match TcpListener::bind("127.0.0.1:0").await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!("Panel: couldn't open the local socket: {err}");
            return;
        }
    };
    let port = listener.local_addr().map(|addr| addr.port()).unwrap_or_default();
    let token = format!("{:032x}", rand::random::<u128>());
    {
        let mut panel = overlay(&app).panel.lock().unwrap();
        panel.listening = Some((port, token.clone()));
        panel.wake = Some(watch::channel(()).0);
    }
    while let Ok((stream, _)) = listener.accept().await {
        let app = app.clone();
        let token = token.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(err) = serve(&app, stream, &token).await {
                tracing::debug!("Panel link closed: {err}");
            }
        });
    }
}

async fn serve(app: &AppHandle, stream: tokio::net::TcpStream, token: &str) -> Result<(), String> {
    let socket = tokio_tungstenite::accept_async(stream).await.map_err(|e| e.to_string())?;
    let (mut write, mut read) = socket.split();
    let hello = tokio::time::timeout(Duration::from_secs(5), read.next()).await.map_err(|_| "no hello")?;
    let Some(Ok(Message::Text(text))) = hello else {
        return Err("no hello".into());
    };
    if !matches!(serde_json::from_str(&text), Ok(ToApp::Hello { token: sent }) if sent == token) {
        return Err("wrong token".into());
    }
    let mut wake = overlay(app).panel.lock().unwrap().wake.as_ref().ok_or("the add-on is off")?.subscribe();
    let mut live = tokio::time::interval(LIVE_EVERY);
    let mut sent: Option<State> = None;
    let mut following = Following { app, control: None };
    loop {
        tokio::select! {
            _ = live.tick() => {}
            _ = following.quiet() => {
                tracing::warn!("Panel: a recording went quiet, stopping its toy");
                following.stop();
            }
            woken = wake.changed() => {
                woken.map_err(|_| "the add-on stopped")?;
                wake.borrow_and_update();
            }
            message = read.next() => {
                match message {
                    Some(Ok(Message::Text(text))) => match serde_json::from_str::<ToApp>(&text) {
                        Ok(action) => act(app, action, &mut following),
                        Err(err) => tracing::warn!("Panel: unknown message: {err}")
                    },
                    Some(Ok(_)) => {}
                    _ => return Ok(())
                }
                continue;
            }
        }
        let state = super::state::build(app);
        if sent.as_ref() != Some(&state) {
            write.send(Message::text(serde_json::to_string(&state).unwrap())).await.map_err(|e| e.to_string())?;
            sent = Some(state);
        }
    }
}

/// Something pressed on the panel.
fn act(app: &AppHandle, action: ToApp, following: &mut Following) {
    let inner = if let ToApp::Remote { action, .. } = &action { action } else { &action };
    if !matches!(inner, ToApp::Live { .. } | ToApp::Record { .. } | ToApp::Touch { .. }) {
        tracing::info!("Panel: {action:?}");
    }
    match &action {
        ToApp::Live { group_id, control_id, level } => following.level(None, group_id, control_id, *level),
        ToApp::Touch { group_id, control_id, position, motors, hold } => super::pinned::touch(app, group_id, control_id, *position, motors, *hold),
        ToApp::Sensation { group_id, control_id, sensation, muscles } => {
            super::pinned::play_sensation(app, group_id, control_id, *sensation, muscles);
            refresh(app);
        }
        ToApp::Record { group_id, control_id, samples } => {
            if super::pinned::play_recording(app, group_id, control_id, samples) {
                following.control = None;
            } else {
                following.stop();
            }
            refresh(app);
        }
        ToApp::Control { group_id, control_id, level, pick, time } => {
            super::pinned::press(app, group_id, control_id, *level, *pick, *time);
            refresh(app);
        }
        ToApp::Settings { panel, hud, notify } => super::super::set_settings(app, panel, hud, notify),
        ToApp::Favorite { control_id, on } => {
            if super::pinned::set_pinned(app, control_id, *on).is_ok() {
                super::super::settings_changed(app);
            }
        }
        ToApp::TestToast => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(err) = super::super::notify::send(&app, "ToolKitOSC", "Viewer actions will show up here").await {
                    tracing::warn!("Panel: test toast: {err}");
                }
            });
        }
        // The connection picks it up once its server starts.
        ToApp::LaunchIntiface => {
            if let Err(err) = crate::intiface::launch_now(app) {
                tracing::warn!("Panel: couldn't start Intiface Central: {err}");
            }
        }
        ToApp::Placed { at, wrist_at } => super::super::set_place(app, *at, *wrist_at),
        ToApp::Calibrated { fix, seen } => super::super::calibrated(app, *fix, *seen),
        ToApp::HeadsetCharged { level } => super::super::headset_charged(app, *level),
        ToApp::Stop => crate::setup::stop::stop_now(app),
        ToApp::Resume => crate::setup::stop::resume(app),
        // A profile deleted since is ignored.
        ToApp::Profile { id } => {
            if let Err(err) = crate::setup::switch_profile(app, id.clone()) {
                tracing::debug!("Panel: couldn't switch the profile: {err}");
            }
        }
        ToApp::Wear { avatar_id } => crate::wardrobe::panel::wear(app, avatar_id),
        ToApp::Hello { .. } => {}
        ToApp::Remote { id, action } => match &**action {
            ToApp::Live { group_id, control_id, level } => following.level(Some(id), group_id, control_id, *level),
            ToApp::Record { group_id, control_id, samples } => {
                if crate::remotes::panel::play_recording(app, id, group_id, control_id, samples) {
                    following.control = None;
                } else {
                    following.stop();
                }
            }
            action => crate::remotes::panel::act(app, id, action)
        },
        ToApp::RemoteBind { slot, group_id, control_id } => {
            if let Err(err) = crate::remotes::avatar::bind(app, slot, Some((group_id.clone(), control_id.clone()))) {
                tracing::debug!("Panel: couldn't bind {slot}: {err}");
            }
        }
        ToApp::RemoteClear { slot } => {
            if let Err(err) = crate::remotes::avatar::bind(app, slot, None) {
                tracing::debug!("Panel: couldn't clear {slot}: {err}");
            }
        }
        ToApp::AnswerToy { id, yes } => {
            if let Err(err) = crate::toys::holds::answer(app, *id, *yes) {
                tracing::debug!("Panel: couldn't answer {id}: {err}");
            }
        }
        ToApp::AnswerSync { id, yes } => {
            if let Err(err) = crate::toys::sync::answer(app, id, *yes) {
                tracing::debug!("Panel: couldn't answer {id}: {err}");
            }
        }
        ToApp::Answer { peer_id, answer } => {
            if let Err(err) = crate::server::answer_request(app, peer_id, *answer) {
                tracing::debug!("Panel: couldn't answer {peer_id}: {err}");
            }
        }
    }
}
