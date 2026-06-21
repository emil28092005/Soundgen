//! Sequencer — pattern-based song playback.
//!
//! A [`Song`] contains multiple [`Pattern`]s played in order.
//! Each pattern is a grid of rows; each row has one note per track.

pub mod sequencer;

pub use sequencer::render_song;

use serde::{Deserialize, Serialize};

/// A musical note (frequency + velocity).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub frequency: f32,
    #[serde(default = "default_velocity")]
    pub velocity: f32,
}

fn default_velocity() -> f32 {
    1.0
}

/// A row in a pattern: one optional note per track.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    /// `None` = rest, `Some(note)` = note on.
    /// Length should match the number of tracks.
    #[serde(default)]
    pub notes: Vec<Option<Note>>,
}

/// A pattern: a sequence of rows.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pattern {
    #[serde(default)]
    pub rows: Vec<Row>,
}

/// Track configuration: voice type + envelope + mix settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackConfig {
    #[serde(flatten)]
    pub voice: TrackVoice,
    #[serde(default)]
    pub envelope: Option<EnvelopeConfig>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub pan: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TrackVoice {
    Pulse {
        #[serde(default = "default_duty")]
        duty: u8,
    },
    Triangle,
    Noise {
        #[serde(default = "default_noise_mode")]
        mode: String,
        #[serde(default = "default_noise_freq")]
        frequency: f32,
    },
    Wavetable,
    Fm {
        #[serde(default = "default_mod_ratio")]
        mod_ratio: f32,
        #[serde(default = "default_mod_index")]
        mod_index: f32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnvelopeConfig {
    #[serde(default)]
    pub attack: f32,
    #[serde(default)]
    pub decay: f32,
    #[serde(default = "default_sustain")]
    pub sustain: f32,
    #[serde(default)]
    pub release: f32,
}

/// A complete song: patterns, track configs, and playback order.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Song {
    pub bpm: f32,
    #[serde(default = "default_rows_per_beat")]
    pub rows_per_beat: u32,
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    pub tracks: Vec<TrackConfig>,
    pub patterns: Vec<Pattern>,
    /// Order of patterns to play (indices into `patterns`).
    #[serde(default)]
    pub pattern_order: Vec<usize>,
}

fn default_volume() -> f32 {
    0.6
}
fn default_duty() -> u8 {
    50
}
fn default_noise_mode() -> String {
    "white".to_string()
}
fn default_noise_freq() -> f32 {
    8000.0
}
fn default_mod_ratio() -> f32 {
    2.0
}
fn default_mod_index() -> f32 {
    1.0
}
fn default_sustain() -> f32 {
    0.6
}
fn default_rows_per_beat() -> u32 {
    4
}
fn default_sample_rate() -> u32 {
    44100
}

impl Note {
    /// Create a note from a MIDI note number.
    pub fn from_midi(midi: u8, velocity: f32) -> Self {
        let freq = 440.0 * 2.0f32.powf((midi as f32 - 69.0) / 12.0);
        Self {
            frequency: freq,
            velocity,
        }
    }

    /// Create a note from a note name (e.g., "A4", "C#5").
    pub fn from_name(name: &str, velocity: f32) -> Option<Self> {
        let note_names = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let note_part = &name[..name.len() - 1];
        let octave: i32 = name[name.len() - 1..].parse().ok()?;
        let semitone = note_names.iter().position(|&n| n == note_part)? as i32;
        let midi = 12 * (octave + 1) + semitone;
        Some(Self::from_midi(midi as u8, velocity))
    }
}

impl Song {
    /// Total duration in seconds.
    pub fn duration(&self) -> f32 {
        let total_rows: usize = self
            .pattern_order
            .iter()
            .filter_map(|&i| self.patterns.get(i).map(|p| p.rows.len()))
            .sum();
        let seconds_per_row = 60.0 / self.bpm / self.rows_per_beat as f32;
        total_rows as f32 * seconds_per_row
    }

    /// Total number of rows across all patterns in order.
    pub fn total_rows(&self) -> usize {
        self.pattern_order
            .iter()
            .filter_map(|&i| self.patterns.get(i).map(|p| p.rows.len()))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_from_midi() {
        let n = Note::from_midi(69, 1.0); // A4 = 440 Hz
        assert!((n.frequency - 440.0).abs() < 0.1);
    }

    #[test]
    fn test_note_from_name() {
        let n = Note::from_name("A4", 1.0).unwrap();
        assert!((n.frequency - 440.0).abs() < 0.1);

        let n = Note::from_name("C4", 0.8).unwrap();
        assert!((n.frequency - 261.63).abs() < 0.5);

        let n = Note::from_name("C#4", 0.8).unwrap();
        assert!((n.frequency - 277.18).abs() < 0.5);
    }

    #[test]
    fn test_song_duration() {
        let song = Song {
            bpm: 120.0,
            rows_per_beat: 4,
            sample_rate: 44100,
            tracks: vec![],
            patterns: vec![Pattern {
                rows: vec![Row { notes: vec![] }; 16],
            }],
            pattern_order: vec![0],
        };
        // 16 rows, 4 rows per beat, 120 bpm → 4 beats → 2 seconds
        assert!((song.duration() - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_song_serde() {
        let json = r#"{
            "bpm": 140,
            "rows_per_beat": 4,
            "tracks": [
                { "type": "pulse", "duty": 50, "volume": 0.5 }
            ],
            "patterns": [
                {
                    "rows": [
                        { "notes": [{ "frequency": 440, "velocity": 1.0 }] },
                        { "notes": [null] }
                    ]
                }
            ],
            "pattern_order": [0]
        }"#;
        let song: Song = serde_json::from_str(json).unwrap();
        assert_eq!(song.bpm, 140.0);
        assert_eq!(song.tracks.len(), 1);
        assert_eq!(song.patterns[0].rows.len(), 2);
        assert!(song.patterns[0].rows[0].notes[0].is_some());
        assert!(song.patterns[0].rows[1].notes[0].is_none());
    }
}
