//! Biquad filter — lowpass / highpass.
//!
//! Standard second-order IIR filter with coefficient calculation.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterType {
    Lowpass,
    Highpass,
}

/// Stateful biquad filter. Process one sample at a time.
pub struct Filter {
    filter_type: FilterType,
    sample_rate: f32,
    cutoff: f32,
    q: f32,
    // Coefficients
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    // State (Direct Form I)
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Filter {
    pub fn new(sample_rate: f32, filter_type: FilterType, cutoff: f32, q: f32) -> Self {
        let mut f = Self {
            filter_type,
            sample_rate,
            cutoff,
            q,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        f.recalc();
        f
    }

    pub fn set_cutoff(&mut self, cutoff: f32) {
        self.cutoff = cutoff;
        self.recalc();
    }

    pub fn set_q(&mut self, q: f32) {
        self.q = q;
        self.recalc();
    }

    fn recalc(&mut self) {
        let w0 = 2.0 * std::f32::consts::PI * self.cutoff / self.sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * self.q);

        let (b0, b1, b2, a0, a1, a2);

        match self.filter_type {
            FilterType::Lowpass => {
                b0 = (1.0 - cos_w0) / 2.0;
                b1 = 1.0 - cos_w0;
                b2 = (1.0 - cos_w0) / 2.0;
                a0 = 1.0 + alpha;
                a1 = -2.0 * cos_w0;
                a2 = 1.0 - alpha;
            }
            FilterType::Highpass => {
                b0 = (1.0 + cos_w0) / 2.0;
                b1 = -(1.0 + cos_w0);
                b2 = (1.0 + cos_w0) / 2.0;
                a0 = 1.0 + alpha;
                a1 = -2.0 * cos_w0;
                a2 = 1.0 - alpha;
            }
        }

        // Normalize by a0
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    /// Process one sample through the filter.
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lowpass_attenuates_high_freq() {
        let mut lp = Filter::new(44100.0, FilterType::Lowpass, 500.0, 0.707);
        // Feed high-frequency signal (alternating +1/-1 per sample = Nyquist freq)
        let mut amp_high = 0.0;
        for i in 0..1000 {
            let input = if i % 2 == 0 { 1.0 } else { -1.0 };
            amp_high += lp.process(input).abs();
        }

        // Feed low-frequency signal (constant = DC, passes through lowpass)
        let mut amp_low = 0.0;
        for _ in 0..1000 {
            amp_low += lp.process(1.0).abs();
        }

        // Lowpass should pass low freq better than high freq
        assert!(
            amp_low > amp_high,
            "lowpass should attenuate high freq: low={} high={}",
            amp_low,
            amp_high
        );
    }

    #[test]
    fn test_highpass_attenuates_low_freq() {
        let mut hp = Filter::new(44100.0, FilterType::Highpass, 2000.0, 0.707);

        // DC (low freq) should be attenuated
        let mut amp_dc = 0.0;
        for _ in 0..1000 {
            let s = hp.process(1.0);
            amp_dc += s.abs();
        }

        // High freq (alternating) should pass
        hp.reset();
        let mut amp_hf = 0.0;
        for _ in 0..500 {
            let s = hp.process(1.0);
            amp_hf += s.abs();
        }
        for _ in 0..500 {
            let s = hp.process(-1.0);
            amp_hf += s.abs();
        }

        assert!(amp_hf > amp_dc, "highpass should attenuate DC");
    }

    #[test]
    fn test_filter_reset() {
        let mut f = Filter::new(44100.0, FilterType::Lowpass, 1000.0, 0.707);
        for _ in 0..100 {
            f.process(0.5);
        }
        f.reset();
        // After reset, state should be zero
        assert_eq!(f.x1, 0.0);
        assert_eq!(f.y1, 0.0);
    }
}
