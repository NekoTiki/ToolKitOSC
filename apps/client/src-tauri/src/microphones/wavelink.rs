use std::time::Duration;

use tauri::AppHandle;
use tokio::time::sleep;
use ::wavelink::{Client, Error, Event};

use super::{Channel, Mixer};

const RETRY_EVERY: Duration = Duration::from_secs(3);

fn explain(error: &Error) -> &'static str {
    match error {
        Error::NotFound => "Wave Link 3 wasn't found. If it's open, restart it.",
        Error::Connect(_) | Error::Closed => "Wave Link isn't running",
        Error::Timeout => "Wave Link doesn't answer",
        _ => "Wave Link sent something unexpected"
    }
}

fn microphones(channels: Vec<::wavelink::Channel>) -> Vec<Channel> {
    channels
        .into_iter()
        .filter(::wavelink::Channel::is_microphone)
        .map(|channel| Channel { id: channel.id, name: channel.name, muted: channel.is_muted })
        .collect()
}

pub async fn run(app: AppHandle) {
    loop {
        let error = match Client::connect().await {
            Ok(client) => {
                tracing::info!("Connected to Wave Link");
                let error = session(&app, &client).await;
                tracing::info!("Wave Link disconnected: {error}");
                error
            }
            Err(error) => {
                tracing::debug!("Wave Link unreachable: {error}");
                error
            }
        };
        super::disconnected(&app, Mixer::WaveLink, explain(&error).to_owned());
        sleep(RETRY_EVERY).await;
    }
}

async fn session(app: &AppHandle, client: &Client) -> Error {
    let mut events = client.events();
    match client.channels().await {
        Ok(channels) => super::set_channels(app, Mixer::WaveLink, microphones(channels)),
        Err(error) => return error
    }
    loop {
        for (channel, muted) in super::take_due(app, Mixer::WaveLink) {
            tracing::info!("{} {}", if muted { "Muting" } else { "Unmuting" }, channel.name);
            match client.mute_channel(&channel.id, muted).await {
                Ok(()) => super::set_failure(app, Mixer::WaveLink, None),
                Err(Error::Closed) => return Error::Closed,
                Err(error) => {
                    tracing::warn!("Wave Link didn't change {}: {error}", channel.name);
                    super::set_failure(app, Mixer::WaveLink, Some(format!("Wave Link couldn't change {}", channel.name)));
                }
            }
        }
        tokio::select! {
            event = events.next() => match event {
                Some(Event::ChannelsChanged(channels)) => super::set_channels(app, Mixer::WaveLink, microphones(channels)),
                Some(Event::ChannelChanged(change)) => {
                    if let Some(muted) = change.is_muted {
                        super::set_muted(app, Mixer::WaveLink, &change.id, muted);
                    }
                }
                Some(Event::Missed(_)) => match client.channels().await {
                    Ok(channels) => super::set_channels(app, Mixer::WaveLink, microphones(channels)),
                    Err(error) => return error
                },
                Some(_) => {}
                None => return Error::Closed
            },
            () = super::microphones(app).wakes[Mixer::WaveLink as usize].notified() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_hardware_channels_are_microphones() {
        let channels = serde_json::from_value(serde_json::json!([
            { "id": "system", "name": "System", "type": "Software", "isMuted": false, "level": 1 },
            { "id": "rode", "name": "RODE NT-USB", "type": "Hardware", "isMuted": true, "level": 1 }
        ]))
        .unwrap();
        assert_eq!(microphones(channels), [Channel { id: "rode".into(), name: "RODE NT-USB".into(), muted: true }]);
    }

    #[tokio::test]
    #[ignore = "needs Wave Link running"]
    async fn lists_the_microphones_of_the_real_wave_link() {
        let channels = microphones(Client::connect().await.unwrap().channels().await.unwrap());
        println!("{channels:#?}");
        assert!(!channels.is_empty());
    }
}
