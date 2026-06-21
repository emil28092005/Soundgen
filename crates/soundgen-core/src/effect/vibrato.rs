//! Vibrato — LFO for frequency modulation.
//!
//! Modulates the pitch by a sine wave at a given rate and depth.

pub struct Vibrato {
    sample_rate: f32,
    freq: f32,
    depth: f32,
    phase: f32,
    active: bool,
}

impl Vibrato {
    /// Create a vibrato with given LFO frequency (Hz) and depth (in cents).
    pub fn new(sample_rate: f32, freq: f32, depth_cents: f32) -> Self {
        Self {
            sample_rate,
            freq,
            depth: depth_cents,
            phase: 0.0,
            active: false,
        }
    }

    pub fn trigger(&mut self) {
        self.phase = 0.0;
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    /// Returns the frequency multiplier for the current tick.
    /// Multiply this by the base frequency to get the vibrato-modulated frequency.
    #[inline]
    pub fn tick(&mut self) -> f32 {
        if !self.active {
            return 1.0;
        }
        let lfo = (2.0 * std::f32::consts::PI * self.phase).sin();
        self.phase += self.freq / self.sample_rate;
        self.phase = self.phase.fract();

        // Convert cents to frequency ratio: 2^(cents/1200)
        let cents = lfo * self.depth;
        2.0f32.powf(cents / 1200.0)
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.active = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vibrato_inactive_returns_unity() {
        let mut v = Vibrato::new(44100.0, 5.0, 50.0);
        assert!((v.tick() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_vibrato_modulates() {
        let mut v = Vibrato::new(100.0, 10.0, 100.0); // 10 Hz, 100 cents
        v.trigger();
        let mut ratios = Vec::new();
        for _ in 0..100 {
            ratios.push(v.tick());
        }
        // Should vary from unity
        let min = ratios.iter().cloned().fold(1.0f32, f32::min);
        let max = ratios.iter().cloned().fold(1.0f32, f32::max);
        assert!(min < 0.99, "vibrato should go below unity: min={}", min);
        assert!(max > 1.01, "vibrato should go above unity: max={}", max);
    }

    #[test]
    fn test_vibrato_depth_zero_is_unity() {
        let mut v = Vibrato::new(44100.0, 5.0, 0.0);
        v.trigger();
        for _ in 0..100 {
            assert!((v.tick() - 1.0).abs() < 0.001);
        }
    }
}
