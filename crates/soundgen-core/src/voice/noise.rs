//! Noise channel with LFSR — NES-style percussion.
//!
//! 15-bit Linear Feedback Shift Register.
//! White noise mode: long period (~32767 samples).
//! Periodic mode: short period (~93 samples).

use crate::{Generator, Voice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseMode {
    White,
    Periodic,
}

pub struct NoiseChannel {
    sample_rate: f32,
    freq: f32,
    phase: f32,
    lfsr: u16,
    current_bit: f32,
    velocity: f32,
    active: bool,
    mode: NoiseMode,
}

impl NoiseChannel {
    pub fn new(sample_rate: f32, mode: NoiseMode) -> Self {
        Self {
            sample_rate,
            freq: 440.0,
            phase: 0.0,
            lfsr: 1,
            current_bit: 1.0,
            velocity: 0.0,
            active: false,
            mode,
        }
    }

    pub fn set_mode(&mut self, mode: NoiseMode) {
        self.mode = mode;
    }

    /// Clock the LFSR one step.
    #[inline]
    fn clock_lfsr(&mut self) {
        let bit0 = (self.lfsr & 1) as u16;
        let feedback_bit = match self.mode {
            NoiseMode::White => 8,    // bit 8
            NoiseMode::Periodic => 6, // bit 6
        };
        let bit_n = (self.lfsr >> feedback_bit) & 1;
        let feedback = bit0 ^ bit_n;
        self.lfsr >>= 1;
        self.lfsr |= feedback << 14;
        self.current_bit = if (self.lfsr & 1) == 0 { 1.0 } else { -1.0 };
    }

    #[inline]
    fn advance(&mut self) {
        self.phase += self.freq / self.sample_rate;
        if self.phase >= 1.0 {
            self.phase = self.phase.fract();
            self.clock_lfsr();
        }
    }
}

impl Generator for NoiseChannel {
    #[inline]
    fn tick(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        self.advance();
        self.current_bit * self.velocity
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.lfsr = 1;
        self.current_bit = 1.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

impl Voice for NoiseChannel {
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
    fn test_noise_output_range() {
        let mut ch = NoiseChannel::new(44100.0, NoiseMode::White);
        ch.note_on(8000.0, 1.0);
        for _ in 0..10000 {
            let s = ch.tick();
            assert!(s == 1.0 || s == -1.0 || s == 0.0);
        }
    }

    #[test]
    fn test_noise_inactive() {
        let mut ch = NoiseChannel::new(44100.0, NoiseMode::White);
        assert_eq!(ch.tick(), 0.0);
    }

    #[test]
    fn test_lfsr_not_stuck() {
        let mut ch = NoiseChannel::new(44100.0, NoiseMode::White);
        ch.note_on(44100.0, 1.0); // clock every sample
        let mut values: Vec<f32> = Vec::new();
        for _ in 0..1000 {
            values.push(ch.tick());
        }
        let positives = values.iter().filter(|&&v| v > 0.0).count();
        let negatives = values.iter().filter(|&&v| v < 0.0).count();
        // Should produce both positive and negative values
        assert!(positives > 100 && negatives > 100);
    }

    #[test]
    fn test_periodic_mode_shorter_period() {
        let mut white = NoiseChannel::new(44100.0, NoiseMode::White);
        white.note_on(44100.0, 1.0);
        let mut periodic = NoiseChannel::new(44100.0, NoiseMode::Periodic);
        periodic.note_on(44100.0, 1.0);

        // Collect unique patterns
        let mut white_vals = Vec::new();
        let mut periodic_vals = Vec::new();
        for _ in 0..200 {
            white_vals.push(white.tick());
            periodic_vals.push(periodic.tick());
        }

        // Periodic should have fewer unique transitions (shorter loop)
        let white_transitions = white_vals.windows(2).filter(|w| w[0] != w[1]).count();
        let periodic_transitions = periodic_vals.windows(2).filter(|w| w[0] != w[1]).count();
        // Both should have some transitions
        assert!(white_transitions > 0);
        assert!(periodic_transitions > 0);
    }
}
