//! Microphone capture and voice playback using CPAL.
//!
//! Devices are only opened when the player first pushes to talk. If no input
//! or output device exists, [`VoiceManager::start`] returns an error so the
//! caller can show one chat notice and keep the game running. When voice is
//! disabled in settings, no device is opened at all.

use cpal::{
    Device, Sample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use common::player_comm::{CommChannel, VOICE_MAX_RANGE};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

const MAX_CAPTURE_SAMPLES: usize = 48_000;
const MAX_PLAYBACK_SAMPLES: usize = 96_000;

pub struct VoiceManager {
    capture_stream: Option<Stream>,
    playback_stream: Option<Stream>,
    captured: Arc<Mutex<VecDeque<i16>>>,
    playback: Arc<Mutex<VecDeque<f32>>>,
    warned_unavailable: bool,
    talking: bool,
    channel: CommChannel,
}

impl Default for VoiceManager {
    fn default() -> Self { Self::new() }
}

impl VoiceManager {
    pub fn new() -> Self {
        Self {
            capture_stream: None,
            playback_stream: None,
            captured: Arc::new(Mutex::new(VecDeque::new())),
            playback: Arc::new(Mutex::new(VecDeque::new())),
            warned_unavailable: false,
            talking: false,
            channel: CommChannel::default(),
        }
    }

    pub fn talking(&self) -> bool { self.talking }

    /// Returns true the first time capture/playback is unavailable, so the
    /// caller can say so once in chat.
    pub fn mark_unavailable_once(&mut self) -> bool {
        if self.warned_unavailable {
            false
        } else {
            self.warned_unavailable = true;
            true
        }
    }

    fn ensure_streams(&mut self) -> Result<(), ()> {
        if self.capture_stream.is_some() && self.playback_stream.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let input = host.default_input_device().ok_or(())?;
        let output = host.default_output_device().ok_or(())?;

        if self.capture_stream.is_none() {
            self.capture_stream = Some(build_capture(&input, self.captured.clone())?);
        }
        if self.playback_stream.is_none() {
            self.playback_stream = Some(build_playback(&output, self.playback.clone())?);
        }
        Ok(())
    }

    /// Start push-to-talk capture. Returns false when no microphone or audio
    /// device is available (or the stream cannot be built).
    pub fn start_talking(&mut self, channel: CommChannel) -> bool {
        self.channel = channel;
        if self.ensure_streams().is_err() {
            self.talking = false;
            return false;
        }
        self.talking = true;
        true
    }

    pub fn stop_talking(&mut self) {
        self.talking = false;
        if let Ok(mut queue) = self.captured.lock() {
            queue.clear();
        }
    }

    pub fn channel(&self) -> CommChannel { self.channel }

    /// Drain captured mono samples for sending as a voice frame.
    pub fn drain_captured(&mut self) -> Vec<i16> {
        if !self.talking {
            return Vec::new();
        }
        let Ok(mut queue) = self.captured.lock() else {
            return Vec::new();
        };
        let count = queue.len().min(9600);
        queue.drain(..count).collect()
    }

    /// Queue received voice samples for playback at the given gain.
    pub fn play_frame(&mut self, samples: &[i16], gain: f32) {
        if samples.is_empty() || gain <= 0.0 {
            return;
        }
        let Ok(mut queue) = self.playback.lock() else {
            return;
        };
        for &sample in samples {
            if queue.len() >= MAX_PLAYBACK_SAMPLES {
                queue.pop_front();
            }
            queue.push_back((sample as f32 / i16::MAX as f32) * gain);
        }
    }

    pub fn clear_playback(&mut self) {
        if let Ok(mut queue) = self.playback.lock() {
            queue.clear();
        }
    }
}

fn pick_config(config: SupportedStreamConfig) -> (StreamConfig, SampleFormat) {
    (config.config(), config.sample_format())
}

fn build_capture(device: &Device, captured: Arc<Mutex<VecDeque<i16>>>) -> Result<Stream, ()> {
    let (config, format) = pick_config(device.default_input_config().map_err(|_| ())?);
    let channels = config.channels as usize;
    match format {
        SampleFormat::F32 => build_input::<f32>(device, config, channels, captured),
        SampleFormat::I16 => build_input::<i16>(device, config, channels, captured),
        SampleFormat::I32 => build_input::<i32>(device, config, channels, captured),
        SampleFormat::U16 => build_input::<u16>(device, config, channels, captured),
        _ => Err(()),
    }
}

fn build_input<T>(
    device: &Device,
    config: StreamConfig,
    channels: usize,
    captured: Arc<Mutex<VecDeque<i16>>>,
) -> Result<Stream, ()>
where
    T: SizedSample,
    f32: cpal::FromSample<T>,
{
    let stream = device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let Ok(mut queue) = captured.lock() else {
                    return;
                };
                let channels = channels.max(1);
                for frame in data.chunks(channels) {
                    let sum: f32 = frame
                        .iter()
                        .map(|sample| f32::from_sample(*sample))
                        .sum();
                    let value = (sum / channels as f32).clamp(-1.0, 1.0);
                    if queue.len() >= MAX_CAPTURE_SAMPLES {
                        queue.pop_front();
                    }
                    queue.push_back((value * i16::MAX as f32) as i16);
                }
            },
            |_err| {},
            None,
        )
        .map_err(|_| ())?;
    stream.play().map_err(|_| ())?;
    Ok(stream)
}

fn build_playback(device: &Device, playback: Arc<Mutex<VecDeque<f32>>>) -> Result<Stream, ()> {
    let (config, format) = pick_config(device.default_output_config().map_err(|_| ())?);
    let channels = config.channels as usize;
    match format {
        SampleFormat::F32 => build_output::<f32>(device, config, channels, playback),
        SampleFormat::I16 => build_output::<i16>(device, config, channels, playback),
        SampleFormat::I32 => build_output::<i32>(device, config, channels, playback),
        SampleFormat::U16 => build_output::<u16>(device, config, channels, playback),
        _ => Err(()),
    }
}

fn build_output<T>(
    device: &Device,
    config: StreamConfig,
    channels: usize,
    playback: Arc<Mutex<VecDeque<f32>>>,
) -> Result<Stream, ()>
where
    T: SizedSample + cpal::FromSample<f32>,
{
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let channels = channels.max(1);
                let Ok(mut queue) = playback.lock() else {
                    for sample in data.iter_mut() {
                        *sample = T::from_sample(0.0);
                    }
                    return;
                };
                for frame in data.chunks_mut(channels) {
                    let value = queue.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0);
                    for sample in frame.iter_mut() {
                        *sample = T::from_sample(value);
                    }
                }
            },
            |_err| {},
            None,
        )
        .map_err(|_| ())?;
    stream.play().map_err(|_| ())?;
    Ok(stream)
}

/// Maximum distance used by the client when local prediction is needed.
pub fn max_voice_range() -> f32 { VOICE_MAX_RANGE }
