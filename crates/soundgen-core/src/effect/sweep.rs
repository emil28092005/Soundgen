//! Frequency sweep — pitch automation over time.
//!
//! Linear: freq = start + (end - start) * t
//! Exponential: freq = start * (end / start) ^ t

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SweepCurve {
    Linear,
    Exponential,
}

pub struct Sweep {
    sample_rate: f32,
    start: f32,
    end: f32,
    curve: SweepCurve,
    duration: f32,
    sample_counter: f32,
    current: f32,
    active: bool,
}

impl Sweep {
    pub fn new(sample_rate: f32, start: f32, end: f32, curve: SweepCurve, duration: f32) -> Self {
        Self {
            sample_rate,
            start,
            end,
            curve,
            duration,
            sample_counter: 0.0,
            current: start,
            active: false,
        }
    }

    pub fn trigger(&mut self) {
        self.sample_counter = 0.0;
        self.current = self.start;
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        if !self.active {
            return self.current;
        }
        let total_samples = self.duration * self.sample_rate;
        if total_samples <= 0.0 {
            self.current = self.end;
            self.active = false;
            return self.current;
        }
        let t = self.sample_counter / total_samples;
        if t >= 1.0 {
            self.current = self.end;
            self.active = false;
            return self.current;
        }
        self.current = match self.curve {
            SweepCurve::Linear => self.start + (self.end - self.start) * t,
            SweepCurve::Exponential => {
                if self.start <= 0.0 {
                    self.start + (self.end - self.start) * t
                } else {
                    self.start * (self.end / self.start).powf(t)
                }
            }
        };
        self.sample_counter += 1.0;
        self.current
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn current(&self) -> f32 {
        self.current
    }

    pub fn reset(&mut self) {
        self.sample_counter = 0.0;
        self.current = self.start;
        self.active = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_sweep() {
        let mut sweep = Sweep::new(100.0, 100.0, 200.0, SweepCurve::Linear, 1.0);
        sweep.trigger();
        // t=0 → start
        let f0 = sweep.tick();
        assert!((f0 - 100.0).abs() < 2.0);
        // t=0.5 → midpoint
        for _ in 0..49 {
            sweep.tick();
        }
        assert!((sweep.current() - 150.0).abs() < 3.0);
        // t=1.0 → end (need 101 ticks: tick 101 hits t=1.0)
        for _ in 0..51 {
            sweep.tick();
        }
        assert!((sweep.current() - 200.0).abs() < 1.0);
        assert!(!sweep.is_active());
    }

    #[test]
    fn test_exponential_sweep() {
        let mut sweep = Sweep::new(100.0, 100.0, 400.0, SweepCurve::Exponential, 1.0);
        sweep.trigger();
        // t=0 → start
        sweep.tick();
        assert!((sweep.current() - 100.0).abs() < 3.0);
        // t=0.5 → 100 * 4^0.5 = 200
        for _ in 0..49 {
            sweep.tick();
        }
        assert!((sweep.current() - 200.0).abs() < 10.0);
        // t=1.0 → 400
        for _ in 0..51 {
            sweep.tick();
        }
        assert!((sweep.current() - 400.0).abs() < 2.0);
    }

    #[test]
    fn test_sweep_not_active_returns_current() {
        let mut sweep = Sweep::new(100.0, 200.0, 300.0, SweepCurve::Linear, 1.0);
        // Not triggered
        let f = sweep.tick();
        assert_eq!(f, 200.0); // current = start = 200
    }
}
