//! FM channel — 2-operator FM synthesis (carrier + modulator).
//!
//! carrier_out = sin(car_phase + mod_index * sin(mod_phase))
//! mod_freq = car_freq * mod_ratio

use crate::{Generator, Voice};

pub struct FmChannel {
    sample_rate: f32,
    freq: f32,
    car_phase: f32,
    mod_phase: f32,
    mod_ratio: f32,
    mod_index: f32,
    velocity: f32,
    active: bool,
}

impl FmChannel {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            freq: 440.0,
            car_phase: 0.0,
            mod_phase: 0.0,
            mod_ratio: 2.0, // 2:1 ratio (classic FM)
            mod_index: 1.0, // moderate modulation
            velocity: 0.0,
            active: false,
        }
    }

    pub fn set_mod_ratio(&mut self, ratio: f32) {
        self.mod_ratio = ratio;
    }

    pub fn set_mod_index(&mut self, index: f32) {
        self.mod_index = index;
    }

    #[inline]
    fn advance(&mut self) {
        let car_inc = self.freq / self.sample_rate;
        let mod_inc = self.freq * self.mod_ratio / self.sample_rate;
        self.car_phase = (self.car_phase + car_inc).fract();
        self.mod_phase = (self.mod_phase + mod_inc).fract();
    }
}

impl Generator for FmChannel {
    #[inline]
    fn tick(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        self.advance();
        let modulator = self.mod_index * (2.0 * std::f32::consts::PI * self.mod_phase).sin();
        let carrier = (2.0 * std::f32::consts::PI * self.car_phase + modulator).sin();
        carrier * self.velocity
    }

    fn reset(&mut self) {
        self.car_phase = 0.0;
        self.mod_phase = 0.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

impl Voice for FmChannel {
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
    fn test_fm_output_range() {
        let mut ch = FmChannel::new(44100.0);
        ch.set_mod_index(0.0); // no modulation → pure sine
        ch.note_on(440.0, 1.0);
        for _ in 0..1000 {
            let s = ch.tick();
            assert!(s >= -1.01 && s <= 1.01);
        }
    }

    #[test]
    fn test_fm_inactive() {
        let mut ch = FmChannel::new(44100.0);
        assert_eq!(ch.tick(), 0.0);
    }

    #[test]
    fn test_fm_with_modulation() {
        let mut ch = FmChannel::new(44100.0);
        ch.set_mod_ratio(3.0);
        ch.set_mod_index(2.0);
        ch.note_on(440.0, 1.0);

        // With modulation, output should have harmonics
        let mut max_sample = 0.0f32;
        for _ in 0..4410 {
            let s = ch.tick();
            max_sample = max_sample.max(s.abs());
        }
        assert!(max_sample > 0.5, "FM should produce audible output");
    }

    #[test]
    fn test_fm_zero_mod_is_sine() {
        let mut ch = FmChannel::new(44100.0);
        ch.set_mod_index(0.0);
        ch.note_on(440.0, 1.0);
        // With 0 mod index, it's a pure sine wave
        let s = ch.tick();
        // First sample: car_phase ≈ 0, sin(0) ≈ 0
        assert!(s.abs() < 0.1);
    }
}
