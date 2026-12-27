use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::audio::RATE;

const NOTE: f32 = 0.09;
const FADE: f32 = 0.012;
const LOUDNESS: f32 = 0.14;
const DEVICE_DELAY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Listening,
    Done,
    NotDone
}

fn samples(sound: Sound) -> Vec<f32> {
    let notes: &[f32] = match sound {
        Sound::Listening => &[880.0],
        Sound::Done => &[659.3, 987.8],
        Sound::NotDone => &[440.0, 329.6]
    };
    let rate = RATE as f32;
    let length = (NOTE * rate) as usize;
    let note = |pitch: f32| {
        (0..length).map(move |at| {
            let time = at as f32 / rate;
            let edge = (time.min(NOTE - time) / FADE).clamp(0.0, 1.0);
            (time * pitch * std::f32::consts::TAU).sin() * edge * LOUDNESS
        })
    };
    notes.iter().flat_map(|pitch| note(*pitch)).collect()
}

fn reaches_vrchat(device: &str, cable: Option<&str>) -> bool {
    cable == Some(device) || device.to_lowercase().contains("cable input")
}

fn play_now(sound: Sound, cable: Option<&str>) -> Result<(), String> {
    let device = cpal::default_host().default_output_device().ok_or("no default output")?;
    let name = device.description().map_err(|err| err.to_string())?.name().to_owned();
    if reaches_vrchat(&name, cable) {
        return Err(format!("{name} goes to VRChat"));
    }
    let channels = device.default_output_config().map_err(|err| err.to_string())?.channels();
    let config = cpal::StreamConfig { channels, sample_rate: RATE, buffer_size: cpal::BufferSize::Default };
    let samples = samples(sound);
    let lasts = Duration::from_secs_f32(samples.len() as f32 / RATE as f32);
    let mut left = samples.into_iter();
    let stream = device
        .build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                for frame in data.chunks_mut(channels as usize) {
                    frame.fill(left.next().unwrap_or(0.0));
                }
            },
            |err| tracing::debug!("Voice commands sound stopped: {err}"),
            None
        )
        .map_err(|err| err.to_string())?;
    stream.play().map_err(|err| err.to_string())?;
    std::thread::sleep(lasts + DEVICE_DELAY);
    Ok(())
}

pub fn play(sound: Sound, cable: Option<String>) {
    std::thread::spawn(move || {
        if let Err(err) = play_now(sound, cable.as_deref()) {
            tracing::warn!("Voice commands sound not played: {err}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_quiet_and_start_and_end_silent() {
        for sound in [Sound::Listening, Sound::Done, Sound::NotDone] {
            let samples = samples(sound);
            assert!(samples.len() < RATE as usize / 4);
            assert!(samples.iter().all(|sample| sample.abs() <= LOUDNESS));
            assert!(samples.iter().any(|sample| sample.abs() > LOUDNESS / 2.0));
            assert!(samples[0].abs() < 0.001 && samples[samples.len() - 1].abs() < 0.001);
        }
    }

    #[test]
    fn never_plays_into_the_cable_vrchat_hears() {
        assert!(reaches_vrchat("Line 1", Some("Line 1")));
        assert!(reaches_vrchat("CABLE Input (VB-Audio Virtual Cable)", None));
        assert!(!reaches_vrchat("Headphones", Some("Line 1")));
    }

    #[test]
    #[ignore = "plays on the default output"]
    fn plays_every_sound() {
        for sound in [Sound::Listening, Sound::Done, Sound::NotDone] {
            play_now(sound, None).unwrap();
        }
    }
}
