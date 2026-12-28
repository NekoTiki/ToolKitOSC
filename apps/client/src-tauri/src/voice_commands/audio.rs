use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub const RATE: u32 = 48_000;

pub struct Microphone {
    pub name: String,
    _stream: cpal::Stream,
    failed: Arc<AtomicBool>
}

impl Microphone {
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

pub fn open(mic: Option<&str>, samples: Sender<Vec<i16>>) -> Result<Microphone, String> {
    let host = cpal::default_host();
    let input = match mic {
        Some(wanted) => host
            .input_devices()
            .map_err(|err| err.to_string())?
            .find(|device| device.description().is_ok_and(|description| description.name() == wanted)),
        None => host.default_input_device()
    }
    .ok_or("The microphone wasn't found")?;
    let couldnt = |err: String| format!("Couldn't open the microphone: {err}");
    let channels = input.default_input_config().map_err(|err| couldnt(err.to_string()))?.channels();
    let config = cpal::StreamConfig { channels, sample_rate: RATE, buffer_size: cpal::BufferSize::Default };
    let name = input.description().map(|description| description.name().to_owned()).unwrap_or_default();
    let failed = Arc::new(AtomicBool::new(false));
    let on_error = failed.clone();
    let stream = input
        .build_input_stream(
            config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                let mono = data.chunks(channels as usize).map(|frame| (frame.iter().sum::<f32>() / frame.len() as f32 * f32::from(i16::MAX)) as i16);
                let _ = samples.send(mono.collect());
            },
            move |err| {
                if crate::voicefx::audio::still_plays(err.kind()) {
                    tracing::debug!("Voice commands microphone: {err}");
                    return;
                }
                tracing::warn!("Voice commands microphone stopped: {err}");
                on_error.store(true, Ordering::Relaxed);
            },
            None
        )
        .map_err(|err| couldnt(err.to_string()))?;
    stream.play().map_err(|err| couldnt(err.to_string()))?;
    Ok(Microphone { name, _stream: stream, failed })
}
