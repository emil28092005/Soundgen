//! ADSR envelope generator.
//!
//! Phases: Attack → Decay → Sustain → Release → Idle.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopePhase {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Debug)]
pub struct Envelope {
    sample_rate: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    phase: EnvelopePhase,
    level: f32,
    release_start: f32,
    sample_counter: f32,
}

impl Envelope {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            attack: 0.01,
            decay: 0.1,
            sustain: 0.7,
            release: 0.1,
            phase: EnvelopePhase::Idle,
            level: 0.0,
            release_start: 0.0,
            sample_counter: 0.0,
        }
    }

    pub fn adsr(sample_rate: f32, attack: f32, decay: f32, sustain: f32, release: f32) -> Self {
        Self {
            sample_rate,
            attack,
            decay,
            sustain,
            release,
            phase: EnvelopePhase::Idle,
            level: 0.0,
            release_start: 0.0,
            sample_counter: 0.0,
        }
    }

    pub fn trigger(&mut self) {
        self.phase = EnvelopePhase::Attack;
        self.level = 0.0;
        self.sample_counter = 0.0;
    }

    pub fn release(&mut self) {
        if self.phase != EnvelopePhase::Idle {
            self.phase = EnvelopePhase::Release;
            self.release_start = self.level;
            self.sample_counter = 0.0;
        }
    }

    #[inline]
    fn samples_for(&self, seconds: f32) -> f32 {
        seconds * self.sample_rate
    }

    /// Produce next envelope amplitude [0, 1].
    #[inline]
    pub fn tick(&mut self) -> f32 {
        match self.phase {
            EnvelopePhase::Idle => {
                self.level = 0.0;
            }
            EnvelopePhase::Attack => {
                let attack_samples = self.samples_for(self.attack);
                if attack_samples > 0.0 {
                    self.level = self.sample_counter / attack_samples;
                } else {
                    self.level = 1.0;
                }
                self.sample_counter += 1.0;
                if self.level >= 1.0 || self.sample_counter >= attack_samples {
                    self.level = 1.0;
                    self.phase = EnvelopePhase::Decay;
                    self.sample_counter = 0.0;
                }
            }
            EnvelopePhase::Decay => {
                let decay_samples = self.samples_for(self.decay);
                if decay_samples > 0.0 {
                    self.level = 1.0 - (1.0 - self.sustain) * (self.sample_counter / decay_samples);
                } else {
                    self.level = self.sustain;
                }
                self.sample_counter += 1.0;
                if self.sample_counter >= decay_samples || self.level <= self.sustain {
                    self.level = self.sustain;
                    self.phase = EnvelopePhase::Sustain;
                    self.sample_counter = 0.0;
                }
            }
            EnvelopePhase::Sustain => {
                self.level = self.sustain;
            }
            EnvelopePhase::Release => {
                let release_samples = self.samples_for(self.release);
                if release_samples > 0.0 {
                    self.level = self.release_start * (1.0 - self.sample_counter / release_samples);
                } else {
                    self.level = 0.0;
                }
                self.sample_counter += 1.0;
                if self.level <= 0.0 || self.sample_counter >= release_samples {
                    self.level = 0.0;
                    self.phase = EnvelopePhase::Idle;
                    self.sample_counter = 0.0;
                }
            }
        }
        self.level.clamp(0.0, 1.0)
    }

    pub fn is_finished(&self) -> bool {
        self.phase == EnvelopePhase::Idle
    }

    pub fn phase(&self) -> EnvelopePhase {
        self.phase
    }

    pub fn reset(&mut self) {
        self.phase = EnvelopePhase::Idle;
        self.level = 0.0;
        self.release_start = 0.0;
        self.sample_counter = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_envelope_idle() {
        let mut env = Envelope::new(44100.0);
        assert_eq!(env.tick(), 0.0);
        assert!(env.is_finished());
    }

    #[test]
    fn test_envelope_attack() {
        let mut env = Envelope::adsr(44100.0, 0.1, 0.1, 0.5, 0.1);
        env.trigger();
        assert_eq!(env.phase(), EnvelopePhase::Attack);
        // First sample should be near 0
        let s0 = env.tick();
        assert!(s0 < 0.01);
        // After ~half attack, should be ~0.5
        for _ in 0..2205 {
            env.tick();
        }
        assert!(env.level > 0.4 && env.level < 0.6);
        // After full attack, should be in decay
        for _ in 0..2205 {
            env.tick();
        }
        assert_eq!(env.phase(), EnvelopePhase::Decay);
    }

    #[test]
    fn test_envelope_sustain() {
        let mut env = Envelope::adsr(44100.0, 0.0, 0.0, 0.7, 0.1);
        env.trigger();
        env.tick(); // attack (0 samples → immediate)
        env.tick(); // decay (0 samples → immediate)
        assert_eq!(env.phase(), EnvelopePhase::Sustain);
        let s = env.tick();
        assert!((s - 0.7).abs() < 0.01);
    }

    #[test]
    fn test_envelope_release() {
        let mut env = Envelope::adsr(44100.0, 0.0, 0.0, 1.0, 0.1);
        env.trigger();
        env.tick();
        env.tick();
        assert!((env.level - 1.0).abs() < 0.01);
        env.release();
        let s0 = env.tick();
        assert!(s0 <= 1.0);
        // After full release, should be idle
        for _ in 0..4500 {
            env.tick();
        }
        assert!(env.is_finished());
    }

    #[test]
    fn test_zero_attack_immediate() {
        let mut env = Envelope::adsr(44100.0, 0.0, 0.1, 0.5, 0.1);
        env.trigger();
        env.tick();
        // With 0 attack, should immediately be at 1.0 or in decay
        assert!(env.level >= 0.99 || env.phase() == EnvelopePhase::Decay);
    }
}
