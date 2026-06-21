//! Wavetable channel — Game Boy wave-style 32-step wavetable.
//!
//! Each step is a value 0-15 (4-bit), normalized to -1..1.
//! The channel cycles through the wavetable at the given frequency.

use crate::{Generator, Voice};

/// Default Game Boy triangle-like wavetable.
const DEFAULT_WAVE: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4,
    3, 2, 1, 0,
];

pub struct WavetableChannel {
    sample_rate: f32,
    freq: f32,
    phase: f32,
    wave: [f32; 32],
    velocity: f32,
    active: bool,
}

impl WavetableChannel {
    pub fn new(sample_rate: f32) -> Self {
        let mut wave = [0.0f32; 32];
        for (i, &v) in DEFAULT_WAVE.iter().enumerate() {
            wave[i] = (v as f32 / 7.5) - 1.0; // 0-15 → -1..1
        }
        Self {
            sample_rate,
            freq: 440.0,
            phase: 0.0,
            wave,
            velocity: 0.0,
            active: false,
        }
    }

    /// Set a custom wavetable from 4-bit values (0-15).
    pub fn set_wave(&mut self, wave: &[u8; 32]) {
        for (i, &v) in wave.iter().enumerate() {
            self.wave[i] = (v as f32 / 7.5) - 1.0;
        }
    }

    /// Set a custom wavetable from float values (-1..1).
    pub fn set_wave_f32(&mut self, wave: &[f32; 32]) {
        self.wave = *wave;
    }

    #[inline]
    fn advance(&mut self) {
        self.phase += self.freq * 32.0 / self.sample_rate;
        self.phase = self.phase.fract();
    }
}

impl Generator for WavetableChannel {
    #[inline]
    fn tick(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let step = (self.phase * 32.0) as usize % 32;
        let sample = self.wave[step] * self.velocity;
        self.advance();
        sample
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

impl Voice for WavetableChannel {
    fn note_on(&mut self, freq: f32, velocity: f32) {
        self.freq = freq;
        self.velocity = velocity.clamp(0.0, 1.0);
        self.active = true;
    }

    fn note_off(&mut self) {
        self.active = false;
    }

    fn set_frequency(&mut self, freq: f32) {
        self.freq = freq;
    }

    fn is_active(&self) -> bool {
        self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wavetable_output_range() {
        let mut ch = WavetableChannel::new(44100.0);
        ch.note_on(440.0, 1.0);
        for _ in 0..1000 {
            let s = ch.tick();
            assert!(s >= -1.01 && s <= 1.01);
        }
    }

    #[test]
    fn test_wavetable_inactive() {
        let mut ch = WavetableChannel::new(44100.0);
        assert_eq!(ch.tick(), 0.0);
    }

    #[test]
    fn test_custom_wavetable() {
        let mut ch = WavetableChannel::new(44100.0);
        let mut wave = [0u8; 32];
        wave[0] = 15; // peak at step 0
        ch.set_wave(&wave);
        ch.note_on(100.0, 1.0);
        // First sample should be near max (step 0)
        let s = ch.tick();
        assert!(s > 0.5);
    }
}
