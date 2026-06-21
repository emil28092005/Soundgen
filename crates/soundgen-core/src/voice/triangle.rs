//! Triangle wave channel — NES-style bass.
//!
//! 32-step triangle via phase accumulator. Linear, no aliasing reduction
//! (acceptable for 8-bit aesthetic).

use crate::{Generator, Voice};

pub struct TriangleChannel {
    sample_rate: f32,
    freq: f32,
    phase: f32,
    velocity: f32,
    active: bool,
}

impl TriangleChannel {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            freq: 220.0,
            phase: 0.0,
            velocity: 0.0,
            active: false,
        }
    }

    #[inline]
    fn advance(&mut self) {
        self.phase += self.freq / self.sample_rate;
        self.phase = self.phase.fract();
    }

    /// Triangle wave from phase [0, 1).
    #[inline]
    fn triangle(phase: f32) -> f32 {
        if phase < 0.5 {
            4.0 * phase - 1.0 // -1 → 1
        } else {
            3.0 - 4.0 * phase // 1 → -1
        }
    }
}

impl Generator for TriangleChannel {
    #[inline]
    fn tick(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        self.advance();
        Self::triangle(self.phase) * self.velocity
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

impl Voice for TriangleChannel {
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
    fn test_triangle_waveform() {
        assert!((TriangleChannel::triangle(0.0) - (-1.0)).abs() < 1e-6);
        assert!((TriangleChannel::triangle(0.25) - 0.0).abs() < 1e-6);
        assert!((TriangleChannel::triangle(0.5) - 1.0).abs() < 1e-6);
        assert!((TriangleChannel::triangle(0.75) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_triangle_output_range() {
        let mut ch = TriangleChannel::new(44100.0);
        ch.note_on(440.0, 1.0);
        for _ in 0..1000 {
            let s = ch.tick();
            assert!(s >= -1.01 && s <= 1.01);
        }
    }

    #[test]
    fn test_triangle_inactive() {
        let mut ch = TriangleChannel::new(44100.0);
        assert_eq!(ch.tick(), 0.0);
    }
}
