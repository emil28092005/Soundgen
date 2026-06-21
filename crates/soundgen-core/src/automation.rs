//! Frequency automation — pitch envelope / sweep configuration.
//!
//! Serializable config that drives a [`Sweep`] at render time.

use crate::effect::{Sweep, SweepCurve};

/// Describes how a channel's frequency changes over its duration.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FrequencyAutomation {
    pub start: f32,
    pub end: f32,
    #[serde(default = "default_curve")]
    pub curve: SweepCurve,
}

fn default_curve() -> SweepCurve {
    SweepCurve::Linear
}

impl FrequencyAutomation {
    /// Build a [`Sweep`] for this automation over `duration` seconds.
    pub fn to_sweep(&self, sample_rate: f32, duration: f32) -> Sweep {
        Sweep::new(sample_rate, self.start, self.end, self.curve, duration)
    }

    /// Static frequency (no sweep).
    pub fn fixed(freq: f32) -> Self {
        Self {
            start: freq,
            end: freq,
            curve: SweepCurve::Linear,
        }
    }

    pub fn is_static(&self) -> bool {
        (self.start - self.end).abs() < 0.01
    }
}

impl Default for FrequencyAutomation {
    fn default() -> Self {
        Self::fixed(440.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fixed_automation_is_static() {
        let a = FrequencyAutomation::fixed(440.0);
        assert!(a.is_static());
    }

    #[test]
    fn test_sweep_automation_not_static() {
        let a = FrequencyAutomation {
            start: 200.0,
            end: 800.0,
            curve: SweepCurve::Exponential,
        };
        assert!(!a.is_static());
    }

    #[test]
    fn test_to_sweep_produces_valid_sweep() {
        let a = FrequencyAutomation {
            start: 100.0,
            end: 200.0,
            curve: SweepCurve::Linear,
        };
        let mut s = a.to_sweep(100.0, 1.0);
        s.trigger();
        s.tick();
        assert!((s.current() - 100.0).abs() < 2.0);
    }

    #[test]
    fn test_serde_roundtrip() {
        let a = FrequencyAutomation {
            start: 100.0,
            end: 400.0,
            curve: SweepCurve::Exponential,
        };
        let json = serde_json::to_string(&a).unwrap();
        let a2: FrequencyAutomation = serde_json::from_str(&json).unwrap();
        assert!((a2.start - a.start).abs() < 0.01);
        assert_eq!(a2.curve, a.curve);
    }
}
