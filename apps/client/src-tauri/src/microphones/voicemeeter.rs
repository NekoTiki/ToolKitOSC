use std::time::Duration;

use tauri::AppHandle;
use tokio::time::sleep;
use voicemeeter_remote::{Client, Error, Event, Kind, Strip};

use super::{Channel, Mixer};

const RETRY_EVERY: Duration = Duration::from_secs(3);

fn explain(error: &Error) -> &'static str {
    match error {
        Error::NotInstalled => "Voicemeeter isn't installed",
        Error::NotRunning => "Voicemeeter isn't running",
        Error::Library(_) | Error::Login(_) => "Couldn't connect to Voicemeeter. Restart it, or install it again",
        _ => "Voicemeeter sent something unexpected"
    }
}

fn version(kind: Kind) -> &'static str {
    match kind {
        Kind::Standard => "standard",
        Kind::Banana => "banana",
        Kind::Potato => "potato"
    }
}

fn channel(kind: Kind, strip: &Strip) -> Option<Channel> {
    let device = strip.device.as_ref().filter(|_| strip.hardware)?;
    let name = if strip.label.trim().is_empty() { device } else { &strip.label };
    Some(Channel { id: format!("{}{}:{}:{device}", super::VOICEMEETER_ID, version(kind), strip.index), name: name.clone(), muted: strip.muted })
}

fn index(id: &str) -> Option<usize> {
    id.strip_prefix(super::VOICEMEETER_ID)?.split(':').nth(1)?.parse().ok()
}

fn show(app: &AppHandle, mixer: Result<voicemeeter_remote::Mixer, Error>) {
    match mixer {
        Ok(mixer) => super::set_channels(app, Mixer::Voicemeeter, mixer.strips.iter().filter_map(|strip| channel(mixer.kind, strip)).collect()),
        Err(error) => super::disconnected(app, Mixer::Voicemeeter, explain(&error).to_owned())
    }
}

pub async fn run(app: AppHandle) {
    loop {
        let error = match Client::connect().await {
            Ok(client) => session(&app, &client).await,
            Err(error) => error
        };
        tracing::debug!("Voicemeeter unreachable: {error}");
        super::disconnected(&app, Mixer::Voicemeeter, explain(&error).to_owned());
        sleep(RETRY_EVERY).await;
    }
}

async fn session(app: &AppHandle, client: &Client) -> Error {
    let mut events = client.events();
    show(app, client.mixer().await);
    loop {
        for (channel, muted) in super::take_due(app, Mixer::Voicemeeter) {
            let Some(index) = index(&channel.id) else { continue };
            tracing::info!("{} {}", if muted { "Muting" } else { "Unmuting" }, channel.name);
            match client.mute_strip(index, muted).await {
                Ok(()) => super::set_failure(app, Mixer::Voicemeeter, None),
                Err(Error::Closed) => return Error::Closed,
                Err(error) => {
                    tracing::warn!("Voicemeeter didn't change {}: {error}", channel.name);
                    super::set_failure(app, Mixer::Voicemeeter, Some(format!("Voicemeeter couldn't change {}", channel.name)));
                }
            }
        }
        tokio::select! {
            event = events.next() => match event {
                Some(Event::Changed(mixer)) => show(app, Ok(mixer)),
                Some(Event::Stopped) => show(app, Err(Error::NotRunning)),
                Some(Event::Missed(_)) => show(app, client.mixer().await),
                Some(_) => {}
                None => return Error::Closed
            },
            () = super::microphones(app).wakes[Mixer::Voicemeeter as usize].notified() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_microphone_leads_back_to_its_strip() {
        assert_eq!(index("voicemeeter:potato:4:Microphone (USB: Mic)"), Some(4));
        assert_eq!(index("voicemeeter:potato"), None);
        assert_eq!(index("some-wave-link-id"), None);
    }

    #[tokio::test]
    #[ignore = "needs Voicemeeter running"]
    async fn lists_the_microphones_of_the_real_voicemeeter() {
        let mixer = Client::connect().await.unwrap().mixer().await.unwrap();
        let channels: Vec<_> = mixer.strips.iter().filter_map(|strip| channel(mixer.kind, strip)).collect();
        println!("{channels:#?}");
        for channel in channels {
            assert!(mixer.strips[index(&channel.id).unwrap()].hardware);
        }
    }
}
