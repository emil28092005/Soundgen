//! DPCM channel — 8-bit sample playback (NES DPCM-style).
//!
//! Plays back pre-decoded PCM samples at a variable clock rate.
//! Supports looping and pitch control via the clock frequency.

use crate::{Generator, Voice};

pub struct DpcmChannel {
    sample_rate: f32,
    freq: f32,
    samples: Vec<f32>,
    position: f32,
    velocity: f32,
    active: bool,
    looping: bool,
}

impl DpcmChannel {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            freq: 8000.0,
            samples: vec![],
            position: 0.0,
            velocity: 0.0,
            active: false,
            looping: false,
        }
    }

    /// Load 8-bit unsigned PCM samples (0-255).
    pub fn load_pcm_u8(&mut self, data: &[u8]) {
        self.samples = data.iter().map(|&b| (b as f32 / 128.0) - 1.0).collect();
    }

    /// Load float samples (-1..1).
    pub fn load_samples(&mut self, data: &[f32]) {
        self.samples = data.to_vec();
    }

    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
    }

    /// Generate a simple kick drum sample.
    pub fn kick() -> Vec<u8> {
        let mut data = Vec::new();
        let n = 2000;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let freq = 150.0 * (1.0 - t * 0.8);
            let env = (1.0 - t).powi(2);
            let s = (t * freq * 2.0 * std::f32::consts::PI).sin() * env;
            data.push(((s * 0.8 + 1.0) * 128.0) as u8);
        }
        data
    }

    /// Generate a simple snare sample.
    pub fn snare() -> Vec<u8> {
        let mut data = Vec::new();
        let n = 1500;
        let mut lfsr: u16 = 0x1234;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let env = (1.0 - t).powi(1);
            let bit0 = lfsr & 1;
            let bit8 = (lfsr >> 8) & 1;
            lfsr >>= 1;
            lfsr |= (bit0 ^ bit8) << 14;
            let noise = if (lfsr & 1) == 0 { 1.0 } else { -1.0 };
            let tone = (t * 200.0 * 2.0 * std::f32::consts::PI).sin() * 0.3;
            let s = (noise * 0.7 + tone) * env;
            data.push(((s * 0.7 + 1.0) * 128.0) as u8);
        }
        data
    }
}

impl Generator for DpcmChannel {
    #[inline]
    fn tick(&mut self) -> f32 {
        if !self.active || self.samples.is_empty() {
            return 0.0;
        }

        let idx = self.position as usize;
        if idx >= self.samples.len() {
            if self.looping {
                self.position = 0.0;
            } else {
                self.active = false;
                return 0.0;
            }
        }

        let sample = self.samples[self.position as usize % self.samples.len()];
        self.position += self.freq / self.sample_rate;
        sample * self.velocity
    }

    fn reset(&mut self) {
        self.position = 0.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

impl Voice for DpcmChannel {
    fn note_on(&mut self, freq: f32, velocity: f32) {
        self.freq = freq;
        self.velocity = velocity.clamp(0.0, 1.0);
        self.position = 0.0;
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
    fn test_dpcm_empty() {
        let mut ch = DpcmChannel::new(44100.0);
        ch.note_on(8000.0, 1.0);
        assert_eq!(ch.tick(), 0.0);
    }

    #[test]
    fn test_dpcm_playback() {
        let mut ch = DpcmChannel::new(44100.0);
        ch.load_samples(&[0.5, -0.5, 0.5, -0.5]);
        ch.note_on(44100.0, 1.0); // 1 sample per tick
        assert!((ch.tick() - 0.5).abs() < 0.01);
        assert!((ch.tick() - (-0.5)).abs() < 0.01);
    }

    #[test]
    fn test_dpcm_loop() {
        let mut ch = DpcmChannel::new(44100.0);
        ch.load_samples(&[0.5, -0.5]);
        ch.set_looping(true);
        ch.note_on(44100.0, 1.0); // 1 sample per tick
                                  // tick 1: pos=0 → 0.5, pos→1
        assert!((ch.tick() - 0.5).abs() < 0.01);
        // tick 2: pos=1 → -0.5, pos→2
        assert!((ch.tick() - (-0.5)).abs() < 0.01);
        // tick 3: pos=2 ≥ len → wrap to 0 → 0.5, pos→1
        assert!((ch.tick() - 0.5).abs() < 0.01);
        assert!(ch.is_active());
        // tick 4: pos=1 → -0.5
        assert!((ch.tick() - (-0.5)).abs() < 0.01);
    }

    #[test]
    fn test_dpcm_no_loop_ends() {
        let mut ch = DpcmChannel::new(44100.0);
        ch.load_samples(&[0.5, -0.5]);
        ch.note_on(44100.0, 1.0);
        ch.tick();
        ch.tick();
        ch.tick(); // past end
        assert!(!ch.is_active());
    }

    #[test]
    fn test_kick_sample() {
        let kick = DpcmChannel::kick();
        assert!(!kick.is_empty());
        assert!(kick.len() > 500);
    }

    #[test]
    fn test_snare_sample() {
        let snare = DpcmChannel::snare();
        assert!(!snare.is_empty());
        assert!(snare.len() > 500);
    }
}
