//! Realtime audio playback via cpal.
//!
//! Pre-renders sound to a buffer and plays it through the default audio device.
//! Suitable for SFX preview and short clips.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// A shared playback buffer with atomic read position.
/// The audio callback reads from this; the main thread fills it.
struct PlaybackState {
    buffer: Vec<f32>,
    position: AtomicUsize,
    channels: u16,
}

/// Realtime audio player. Drop to stop playback.
pub struct AudioPlayer {
    _stream: cpal::Stream,
    state: Arc<PlaybackState>,
}

impl AudioPlayer {
    /// Play interleaved stereo samples through the default audio device.
    pub fn play(samples: &[f32], sample_rate: u32) -> Result<Self, String> {
        Self::play_with_channels(samples, sample_rate, 2)
    }

    /// Play interleaved samples with the given channel count.
    pub fn play_with_channels(
        samples: &[f32],
        sample_rate: u32,
        channels: u16,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("no audio output device available")?;

        let supported_config = device
            .supported_output_configs()
            .map_err(|e| format!("enumerate configs: {}", e))?
            .find(|c| c.channels() == channels)
            .or_else(|| {
                device
                    .supported_output_configs()
                    .ok()
                    .and_then(|mut c| c.next())
            })
            .ok_or("no supported output config")?;

        let config = supported_config
            .with_sample_rate(cpal::SampleRate(sample_rate))
            .config();

        let state = Arc::new(PlaybackState {
            buffer: samples.to_vec(),
            position: AtomicUsize::new(0),
            channels: config.channels,
        });

        let state_clone = Arc::clone(&state);
        let data_type = config.sample_format;

        let stream = match data_type {
            cpal::SampleFormat::F32 => {
                let data_fn = move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    read_samples(&state_clone, data);
                };
                device
                    .build_output_stream(
                        &config,
                        data_fn,
                        |err| eprintln!("audio error: {}", err),
                        None,
                    )
                    .map_err(|e| format!("build stream: {}", e))?
            }
            cpal::SampleFormat::I16 => {
                let data_fn = move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    read_samples_i16(&state_clone, data);
                };
                device
                    .build_output_stream(
                        &config,
                        data_fn,
                        |err| eprintln!("audio error: {}", err),
                        None,
                    )
                    .map_err(|e| format!("build stream: {}", e))?
            }
            cpal::SampleFormat::U16 => {
                let data_fn = move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
                    read_samples_u16(&state_clone, data);
                };
                device
                    .build_output_stream(
                        &config,
                        data_fn,
                        |err| eprintln!("audio error: {}", err),
                        None,
                    )
                    .map_err(|e| format!("build stream: {}", e))?
            }
            _ => return Err("unsupported sample format".to_string()),
        };

        stream.play().map_err(|e| format!("start stream: {}", e))?;

        Ok(Self {
            _stream: stream,
            state,
        })
    }

    /// Check if playback has finished.
    pub fn is_finished(&self) -> bool {
        self.state.position.load(Ordering::Relaxed) >= self.state.buffer.len()
    }

    /// Stop playback.
    pub fn stop(&self) {
        self.state
            .position
            .store(self.state.buffer.len(), Ordering::Relaxed);
    }
}

fn read_samples(state: &PlaybackState, output: &mut [f32]) {
    let mut pos = state.position.load(Ordering::Relaxed);
    for frame in output.chunks_mut(state.channels as usize) {
        if pos >= state.buffer.len() {
            for s in frame.iter_mut() {
                *s = 0.0;
            }
            continue;
        }
        let src_channels = state.channels as usize;
        for (i, s) in frame.iter_mut().enumerate() {
            let src_idx = pos + (i % src_channels);
            *s = if src_idx < state.buffer.len() {
                state.buffer[src_idx]
            } else {
                0.0
            };
        }
        pos += src_channels;
    }
    state.position.store(pos, Ordering::Relaxed);
}

fn read_samples_i16(state: &PlaybackState, output: &mut [i16]) {
    let mut pos = state.position.load(Ordering::Relaxed);
    for frame in output.chunks_mut(state.channels as usize) {
        if pos >= state.buffer.len() {
            for s in frame.iter_mut() {
                *s = 0;
            }
            continue;
        }
        let src_channels = state.channels as usize;
        for (i, s) in frame.iter_mut().enumerate() {
            let src_idx = pos + (i % src_channels);
            *s = if src_idx < state.buffer.len() {
                (state.buffer[src_idx] * 32767.0) as i16
            } else {
                0
            };
        }
        pos += src_channels;
    }
    state.position.store(pos, Ordering::Relaxed);
}

fn read_samples_u16(state: &PlaybackState, output: &mut [u16]) {
    let mut pos = state.position.load(Ordering::Relaxed);
    for frame in output.chunks_mut(state.channels as usize) {
        if pos >= state.buffer.len() {
            for s in frame.iter_mut() {
                *s = 32768;
            }
            continue;
        }
        let src_channels = state.channels as usize;
        for (i, s) in frame.iter_mut().enumerate() {
            let src_idx = pos + (i % src_channels);
            *s = if src_idx < state.buffer.len() {
                ((state.buffer[src_idx] + 1.0) * 32767.0) as u16
            } else {
                32768
            };
        }
        pos += src_channels;
    }
    state.position.store(pos, Ordering::Relaxed);
}

/// Play a single sound spec and block until it finishes.
pub fn play_spec_blocking(spec: &soundgen_fmt::SoundSpec) -> Result<(), String> {
    let samples = soundgen_fmt::render_spec(spec);
    let player = AudioPlayer::play(&samples, spec.sample_rate)?;
    while !player.is_finished() {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}
