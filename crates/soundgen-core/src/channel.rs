//! Channel renderer — wraps a voice with envelope, frequency sweep, and filter.
//!
//! Produces stereo samples (left, right) with volume and pan applied.

use crate::effect::{Envelope, Filter, Sweep, Vibrato};
use crate::generator::{Generator, Voice};
use crate::voice::VoiceKind;

pub struct ChannelRenderer {
    voice: VoiceKind,
    envelope: Envelope,
    freq_sweep: Option<Sweep>,
    /// Frequency used when there's no sweep (static frequency).
    initial_frequency: f32,
    filter: Option<Filter>,
    filter_sweep: Option<Sweep>,
    vibrato: Option<Vibrato>,
    volume: f32,
    pan: f32,
}

impl ChannelRenderer {
    pub fn new(voice: VoiceKind, sample_rate: f32) -> Self {
        Self {
            voice,
            envelope: Envelope::new(sample_rate),
            freq_sweep: None,
            initial_frequency: 440.0,
            filter: None,
            filter_sweep: None,
            vibrato: None,
            volume: 1.0,
            pan: 0.0,
        }
    }

    pub fn with_envelope(mut self, envelope: Envelope) -> Self {
        self.envelope = envelope;
        self
    }

    pub fn with_freq_sweep(mut self, sweep: Sweep) -> Self {
        self.freq_sweep = Some(sweep);
        self
    }

    /// Set the static frequency (used when no sweep is present).
    pub fn with_initial_frequency(mut self, freq: f32) -> Self {
        self.initial_frequency = freq;
        self
    }

    pub fn with_filter(mut self, filter: Filter) -> Self {
        self.filter = Some(filter);
        self
    }

    pub fn with_filter_sweep(mut self, sweep: Sweep) -> Self {
        self.filter_sweep = Some(sweep);
        self
    }

    /// Set vibrato (LFO frequency modulation).
    pub fn with_vibrato(mut self, vibrato: Vibrato) -> Self {
        self.vibrato = Some(vibrato);
        self
    }

    pub fn with_volume(mut self, volume: f32) -> Self {
        self.volume = volume.clamp(0.0, 1.0);
        self
    }

    pub fn with_pan(mut self, pan: f32) -> Self {
        self.pan = pan.clamp(-1.0, 1.0);
        self
    }

    /// Trigger note on + envelope + sweeps.
    pub fn trigger(&mut self) {
        let freq = self
            .freq_sweep
            .as_ref()
            .map(|s| s.current())
            .unwrap_or(self.initial_frequency);
        self.voice.note_on(freq, 1.0);
        self.envelope.trigger();
        if let Some(s) = &mut self.freq_sweep {
            s.trigger();
        }
        if let Some(s) = &mut self.filter_sweep {
            s.trigger();
        }
        if let Some(v) = &mut self.vibrato {
            v.trigger();
        }
    }

    /// Release the envelope (note off).
    pub fn release(&mut self) {
        self.envelope.release();
    }

    /// Set the voice frequency directly (overrides any sweep).
    pub fn set_frequency(&mut self, freq: f32) {
        if self.freq_sweep.is_none() {
            self.voice.set_frequency(freq);
        }
    }

    /// Produce one stereo sample (left, right).
    #[inline]
    pub fn tick(&mut self) -> (f32, f32) {
        // Update frequency from sweep
        let mut current_freq = self.initial_frequency;
        if let Some(sweep) = &mut self.freq_sweep {
            current_freq = sweep.tick();
        }

        // Apply vibrato (LFO frequency modulation)
        if let Some(vib) = &mut self.vibrato {
            let ratio = vib.tick();
            current_freq *= ratio;
        }

        self.voice.set_frequency(current_freq);

        // Tick voice
        let mut sample = self.voice.tick();

        // Update filter cutoff from sweep
        if let (Some(filter), Some(fsweep)) = (&mut self.filter, &mut self.filter_sweep) {
            let cutoff = fsweep.tick();
            filter.set_cutoff(cutoff);
        }

        // Apply filter
        if let Some(filter) = &mut self.filter {
            sample = filter.process(sample);
        }

        // Apply envelope
        let env = self.envelope.tick();
        sample *= env * self.volume;

        // Equal-power pan
        let pan_norm = (self.pan + 1.0) * 0.5;
        let left_gain = (1.0 - pan_norm).sqrt();
        let right_gain = pan_norm.sqrt();

        (sample * left_gain, sample * right_gain)
    }

    pub fn is_finished(&self) -> bool {
        self.envelope.is_finished()
    }

    pub fn reset(&mut self) {
        self.voice.reset();
        self.envelope.reset();
        if let Some(s) = &mut self.freq_sweep {
            s.reset();
        }
        if let Some(s) = &mut self.filter_sweep {
            s.reset();
        }
        if let Some(f) = &mut self.filter {
            f.reset();
        }
        if let Some(v) = &mut self.vibrato {
            v.reset();
        }
    }
}

/// Render multiple channel renderers to interleaved stereo Vec (L, R, L, R, ...).
pub fn render_channels(channels: &mut [ChannelRenderer], n_samples: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(n_samples * 2);
    for _ in 0..n_samples {
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        for ch in channels.iter_mut() {
            let (l, r) = ch.tick();
            left += l;
            right += r;
        }
        // Soft clip
        out.push(left.tanh());
        out.push(right.tanh());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::{DutyCycle, PulseChannel};

    #[test]
    fn test_channel_renderer_basic() {
        let voice = VoiceKind::Pulse(PulseChannel::new(44100.0, DutyCycle::D50));
        let mut ch = ChannelRenderer::new(voice, 44100.0).with_volume(0.5);
        ch.trigger();
        // Envelope starts at 0 in attack phase; tick a few times to get non-zero
        let mut found_signal = false;
        for _ in 0..100 {
            let (l, r) = ch.tick();
            if l.abs() > 0.0 || r.abs() > 0.0 {
                found_signal = true;
                break;
            }
        }
        assert!(found_signal);
    }

    #[test]
    fn test_channel_renderer_envelope_decays() {
        let voice = VoiceKind::Pulse(PulseChannel::new(44100.0, DutyCycle::D50));
        let mut ch = ChannelRenderer::new(voice, 44100.0)
            .with_envelope(Envelope::adsr(44100.0, 0.0, 0.0, 0.0, 0.01));
        ch.trigger();
        // With sustain=0 and 0 decay, envelope drops to 0 immediately
        let (_l, _r) = ch.tick();
        // After attack (0s) → decay (0s) → sustain (0), should be silent
        let (l2, r2) = ch.tick();
        assert!(l2.abs() < 0.01 && r2.abs() < 0.01);
    }

    #[test]
    fn test_render_channels_length() {
        let voice = VoiceKind::Pulse(PulseChannel::new(44100.0, DutyCycle::D50));
        let mut ch = ChannelRenderer::new(voice, 44100.0).with_volume(0.5);
        ch.trigger();
        let out = render_channels(&mut [ch], 500);
        assert_eq!(out.len(), 1000);
    }
}
