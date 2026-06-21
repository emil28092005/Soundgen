//! Sound bank — pre-loaded sound presets for runtime playback.
//!
//! Designed for game integration: load all sounds at init time,
//! then play by name with no allocations.

use std::collections::HashMap;
use std::path::Path;

use soundgen_fmt::{PresetRegistry, SoundSpec};

/// Pre-rendered sound entry.
struct SoundEntry {
    samples: Vec<f32>,
    sample_rate: u32,
}

/// A sound bank that pre-renders all sounds at load time.
/// Playback is zero-allocation: just returns a reference to the buffer.
pub struct SoundBank {
    sounds: HashMap<String, SoundEntry>,
}

impl SoundBank {
    /// Create an empty bank.
    pub fn new() -> Self {
        Self {
            sounds: HashMap::new(),
        }
    }

    /// Load and pre-render all presets from a directory.
    pub fn load_dir(presets_dir: &Path) -> Result<Self, String> {
        let registry = PresetRegistry::load_dir(presets_dir)?;
        let mut bank = Self::new();
        for entry in registry.list(None) {
            let samples = soundgen_fmt::render_spec(&entry.spec);
            bank.sounds.insert(
                entry.name.to_lowercase(),
                SoundEntry {
                    samples,
                    sample_rate: entry.spec.sample_rate,
                },
            );
        }
        Ok(bank)
    }

    /// Add a single sound spec to the bank (pre-renders it).
    pub fn add(&mut self, name: &str, spec: &SoundSpec) {
        let samples = soundgen_fmt::render_spec(spec);
        self.sounds.insert(
            name.to_lowercase(),
            SoundEntry {
                samples,
                sample_rate: spec.sample_rate,
            },
        );
    }

    /// Get pre-rendered samples for a sound (case-insensitive).
    pub fn get(&self, name: &str) -> Option<(&[f32], u32)> {
        self.sounds
            .get(&name.to_lowercase())
            .map(|e| (e.samples.as_slice(), e.sample_rate))
    }

    /// Get a sound with pitch shifting (returns owned Vec).
    /// `pitch_ratio` of 1.0 = original, 2.0 = one octave up, 0.5 = one octave down.
    pub fn get_pitched(&self, name: &str, pitch_ratio: f32) -> Option<(Vec<f32>, u32)> {
        let (samples, sr) = self.get(name)?;
        if pitch_ratio == 1.0 {
            return Some((samples.to_vec(), sr));
        }

        // Simple resampling via linear interpolation
        let new_len = (samples.len() as f32 / pitch_ratio) as usize;
        let mut result = Vec::with_capacity(new_len);
        for i in 0..new_len {
            let src_pos = i as f32 * pitch_ratio;
            let idx0 = src_pos as usize;
            let idx1 = (idx0 + 1).min(samples.len() - 1);
            let frac = src_pos - idx0 as f32;
            let sample = samples[idx0] * (1.0 - frac) + samples[idx1] * frac;
            result.push(sample);
        }
        Some((result, sr))
    }

    /// Get a sound with volume scaling (returns owned Vec).
    pub fn get_with_volume(&self, name: &str, volume: f32) -> Option<(Vec<f32>, u32)> {
        let (samples, sr) = self.get(name)?;
        Some((samples.iter().map(|&s| s * volume).collect(), sr))
    }

    /// List all sound names in the bank.
    pub fn names(&self) -> Vec<String> {
        self.sounds.keys().cloned().collect()
    }

    /// Number of sounds in the bank.
    pub fn len(&self) -> usize {
        self.sounds.len()
    }

    /// Is the bank empty?
    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }
}

impl Default for SoundBank {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundgen_core::FrequencyAutomation;
    use soundgen_fmt::ChannelSpec;

    #[test]
    fn test_bank_add_and_get() {
        let mut bank = SoundBank::new();
        let spec = SoundSpec {
            name: "test".to_string(),
            duration: 0.1,
            sample_rate: 44100,
            channels: vec![ChannelSpec::Pulse {
                duty: 50,
                frequency: FrequencyAutomation::fixed(440.0),
                envelope: None,
                filter: None,
                vibrato: None,
                volume: 0.5,
                pan: 0.0,
            }],
        };
        bank.add("test", &spec);

        assert!(bank.get("test").is_some());
        assert!(bank.get("TEST").is_some()); // case-insensitive
        assert!(bank.get("nonexistent").is_none());
        assert_eq!(bank.len(), 1);
    }

    #[test]
    fn test_bank_pitch_shift() {
        let mut bank = SoundBank::new();
        let spec = SoundSpec {
            name: "test".to_string(),
            duration: 0.1,
            sample_rate: 44100,
            channels: vec![ChannelSpec::Pulse {
                duty: 50,
                frequency: FrequencyAutomation::fixed(440.0),
                envelope: None,
                filter: None,
                vibrato: None,
                volume: 0.5,
                pan: 0.0,
            }],
        };
        bank.add("test", &spec);

        let (orig, _) = bank.get("test").unwrap();
        let (pitched, _) = bank.get_pitched("test", 2.0).unwrap();

        // Pitched up 2x should be roughly half the length
        assert!(pitched.len() < orig.len());
        assert!((pitched.len() as f32 - orig.len() as f32 / 2.0).abs() < 10.0);
    }

    #[test]
    fn test_bank_volume() {
        let mut bank = SoundBank::new();
        let spec = SoundSpec {
            name: "test".to_string(),
            duration: 0.05,
            sample_rate: 44100,
            channels: vec![ChannelSpec::Pulse {
                duty: 50,
                frequency: FrequencyAutomation::fixed(440.0),
                envelope: None,
                filter: None,
                vibrato: None,
                volume: 1.0,
                pan: 0.0,
            }],
        };
        bank.add("test", &spec);

        let (orig, _) = bank.get("test").unwrap();
        let (quiet, _) = bank.get_with_volume("test", 0.5).unwrap();

        let orig_max = orig.iter().cloned().fold(0.0f32, f32::max);
        let quiet_max = quiet.iter().cloned().fold(0.0f32, f32::max);
        assert!(
            quiet_max < orig_max,
            "volume scaling should reduce amplitude"
        );
    }

    #[test]
    fn test_bank_names() {
        let mut bank = SoundBank::new();
        let make = |name: &str| SoundSpec {
            name: name.to_string(),
            duration: 0.05,
            sample_rate: 44100,
            channels: vec![],
        };
        bank.add("alpha", &make("alpha"));
        bank.add("beta", &make("beta"));
        let names = bank.names();
        assert_eq!(names.len(), 2);
    }
}
