use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use serde::{Deserialize, Serialize};

const RATE: u32 = 24_000;
const WAV_HEADER: usize = 44;
const DEVICE_DELAY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sound {
    Listening,
    Done,
    NotDone,
    Question
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pack {
    #[default]
    Beeps,
    Marbles,
    Stardust,
    Aurora,
    Wood,
    ThumbPiano,
    Felt,
    Glass
}

macro_rules! pack {
    ($name:literal) => {
        [
            include_bytes!(concat!("sounds/", $name, "-listening.wav")),
            include_bytes!(concat!("sounds/", $name, "-done.wav")),
            include_bytes!(concat!("sounds/", $name, "-not-done.wav")),
            include_bytes!(concat!("sounds/", $name, "-question.wav"))
        ]
    };
}

fn wav(pack: Pack, sound: Sound) -> &'static [u8] {
    let files: [&'static [u8]; 4] = match pack {
        Pack::Beeps => pack!("beeps"),
        Pack::Marbles => pack!("marbles"),
        Pack::Stardust => pack!("stardust"),
        Pack::Aurora => pack!("aurora"),
        Pack::Wood => pack!("wood"),
        Pack::ThumbPiano => pack!("thumb-piano"),
        Pack::Felt => pack!("felt"),
        Pack::Glass => pack!("glass")
    };
    files[sound as usize]
}

fn samples(pack: Pack, sound: Sound) -> Vec<f32> {
    wav(pack, sound)[WAV_HEADER..].chunks_exact(2).map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / f32::from(i16::MAX)).collect()
}

fn reaches_vrchat(device: &str, cable: Option<&str>) -> bool {
    cable == Some(device) || device.to_lowercase().contains("cable input")
}

pub fn play_now(pack: Pack, sound: Sound, cable: Option<&str>) -> Result<(), String> {
    let device = cpal::default_host().default_output_device().ok_or("No default output")?;
    let name = device.description().map_err(|err| err.to_string())?.name().to_owned();
    if reaches_vrchat(&name, cable) {
        return Err(format!("Your default output is {name}, which VRChat hears"));
    }
    let channels = device.default_output_config().map_err(|err| err.to_string())?.channels();
    let config = cpal::StreamConfig { channels, sample_rate: RATE, buffer_size: cpal::BufferSize::Default };
    let samples = samples(pack, sound);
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

pub fn play(pack: Pack, sound: Sound, cable: Option<String>) {
    std::thread::spawn(move || {
        if let Err(err) = play_now(pack, sound, cable.as_deref()) {
            tracing::warn!("Voice commands sound not played: {err}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKS: [Pack; 8] = [Pack::Beeps, Pack::Marbles, Pack::Stardust, Pack::Aurora, Pack::Wood, Pack::ThumbPiano, Pack::Felt, Pack::Glass];
    const SOUNDS: [Sound; 4] = [Sound::Listening, Sound::Done, Sound::NotDone, Sound::Question];

    #[test]
    fn every_sound_is_a_short_mono_recording_that_starts_and_ends_silent() {
        for (pack, sound) in PACKS.into_iter().flat_map(|pack| SOUNDS.map(|sound| (pack, sound))) {
            let file = wav(pack, sound);
            let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
            assert_eq!((&file[..4], &file[36..40], file[22], number(24), file[34]), (&b"RIFF"[..], &b"data"[..], 1, RATE, 16), "{pack:?} {sound:?}");
            let samples = samples(pack, sound);
            assert!(samples.len() < RATE as usize * 5 / 2, "{pack:?} {sound:?}");
            assert!(samples.iter().any(|sample| sample.abs() > 0.1) && samples.iter().all(|sample| sample.abs() < 0.5), "{pack:?} {sound:?}");
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.01, "{pack:?} {sound:?}");
        }
    }

    #[test]
    fn the_four_sounds_of_a_pack_differ() {
        for pack in PACKS {
            for (at, sound) in SOUNDS.into_iter().enumerate() {
                assert!(SOUNDS[..at].iter().all(|other| wav(pack, *other) != wav(pack, sound)), "{pack:?} {sound:?}");
            }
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
        for sound in SOUNDS {
            play_now(Pack::Beeps, sound, None).unwrap();
        }
    }
}
