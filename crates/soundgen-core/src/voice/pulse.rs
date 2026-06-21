//! Pulse / square wave channel with selectable duty cycle.
//!
//! Emulates the NES 2A03 pulse channels: phase accumulator + duty comparator.

use crate::{Generator, Voice};

/// NES duty cycle presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DutyCycle {
    D12_5,
    D25,
    D50,
    D75,
}

impl DutyCycle {
    pub fn from_percent(p: u8) -> Self {
        match p {
            0..=12 => DutyCycle::D12_5,
            13..=37 => DutyCycle::D25,
            38..=62 => DutyCycle::D50,
            _ => DutyCycle::D75,
        }
    }

    pub fn as_fraction(self) -> f32 {
        match self {
            DutyCycle::D12_5 => 0.125,
            DutyCycle::D25 => 0.25,
            DutyCycle::D50 => 0.5,
            DutyCycle::D75 => 0.75,
        }
    }
}

pub struct PulseChannel {
    sample_rate: f32,
    freq: f32,
    phase: f32,
    duty: DutyCycle,
    velocity: f32,
    active: bool,
}

impl PulseChannel {
    pub fn new(sample_rate: f32, duty: DutyCycle) -> Self {
        Self {
            sample_rate,
            freq: 440.0,
            phase: 0.0,
            duty,
            velocity: 0.0,
            active: false,
        }
    }

    pub fn set_duty(&mut self, duty: DutyCycle) {
        self.duty = duty;
    }

    #[inline]
    fn advance(&mut self) {
        self.phase += self.freq / self.sample_rate;
        self.phase = self.phase.fract();
    }
}

impl Generator for PulseChannel {
    #[inline]
    fn tick(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        self.advance();
        let raw = if self.phase < self.duty.as_fraction() {
            1.0
        } else {
            -1.0
        };
        raw * self.velocity
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

impl Voice for PulseChannel {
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
    fn test_duty_cycle_from_percent() {
        assert_eq!(DutyCycle::from_percent(12), DutyCycle::D12_5);
        assert_eq!(DutyCycle::from_percent(25), DutyCycle::D25);
        assert_eq!(DutyCycle::from_percent(50), DutyCycle::D50);
        assert_eq!(DutyCycle::from_percent(75), DutyCycle::D75);
    }

    #[test]
    fn test_pulse_output_range() {
        let mut ch = PulseChannel::new(44100.0, DutyCycle::D50);
        ch.note_on(440.0, 1.0);
        for _ in 0..1000 {
            let s = ch.tick();
            assert!(s == 1.0 || s == -1.0 || s == 0.0);
        }
    }

    #[test]
    fn test_pulse_inactive() {
        let mut ch = PulseChannel::new(44100.0, DutyCycle::D50);
        assert_eq!(ch.tick(), 0.0);
    }

    #[test]
    fn test_pulse_duty12_5_is_mostly_negative() {
        let mut ch = PulseChannel::new(44100.0, DutyCycle::D12_5);
        ch.note_on(100.0, 1.0);
        let mut positive = 0;
        let mut negative = 0;
        for _ in 0..44100 {
            if ch.tick() > 0.0 {
                positive += 1;
            } else {
                negative += 1;
            }
        }
        // 12.5% duty → ~12.5% positive, ~87.5% negative
        assert!(positive < negative, "12.5% duty should be mostly negative");
    }
}
