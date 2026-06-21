//! Sequencer — renders a [`Song`] to interleaved stereo `Vec<f32>`.

use soundgen_core::generator::Voice;
use soundgen_core::{
    voice::{
        DutyCycle, FmChannel, NoiseChannel, NoiseMode, PulseChannel, TriangleChannel,
        WavetableChannel,
    },
    ChannelRenderer, Envelope, VoiceKind,
};

use crate::{Song, TrackConfig, TrackVoice};

/// Render a [`Song`] to interleaved stereo samples (L, R, L, R, ...).
pub fn render_song(song: &Song) -> Vec<f32> {
    let sr = song.sample_rate as f32;
    let seconds_per_row = 60.0 / song.bpm / song.rows_per_beat as f32;
    let samples_per_row = (seconds_per_row * sr) as usize;

    // Build channel renderers from track configs
    let mut channels: Vec<ChannelRenderer> = song
        .tracks
        .iter()
        .map(|tc| build_track_renderer(tc, sr))
        .collect();

    // Trigger and render
    let total_rows = song.total_rows();
    let total_samples = total_rows * samples_per_row;
    let mut out = Vec::with_capacity(total_samples * 2);

    for &pattern_idx in &song.pattern_order {
        let pattern = match song.patterns.get(pattern_idx) {
            Some(p) => p,
            None => continue,
        };

        for row in &pattern.rows {
            // Trigger notes for this row
            for (track_idx, note_opt) in row.notes.iter().enumerate() {
                if track_idx >= channels.len() {
                    break;
                }
                if let Some(note) = note_opt {
                    channels[track_idx].trigger();
                    channels[track_idx].set_frequency(note.frequency);
                }
            }

            // Render this row's worth of samples
            for _ in 0..samples_per_row {
                let mut left = 0.0f32;
                let mut right = 0.0f32;
                for ch in &mut channels {
                    let (l, r) = ch.tick();
                    left += l;
                    right += r;
                }
                out.push(left.tanh());
                out.push(right.tanh());
            }
        }
    }

    out
}

fn build_track_renderer(tc: &TrackConfig, sr: f32) -> ChannelRenderer {
    let voice = build_voice(&tc.voice, sr);
    let mut cr = ChannelRenderer::new(voice, sr)
        .with_volume(tc.volume)
        .with_pan(tc.pan);

    if let Some(env) = &tc.envelope {
        cr = cr.with_envelope(Envelope::adsr(
            sr,
            env.attack,
            env.decay,
            env.sustain,
            env.release,
        ));
    }

    cr
}

fn build_voice(tv: &TrackVoice, sr: f32) -> VoiceKind {
    match tv {
        TrackVoice::Pulse { duty } => {
            VoiceKind::Pulse(PulseChannel::new(sr, DutyCycle::from_percent(*duty)))
        }
        TrackVoice::Triangle => VoiceKind::Triangle(TriangleChannel::new(sr)),
        TrackVoice::Noise { mode, frequency } => {
            let nm = match mode.as_str() {
                "periodic" => NoiseMode::Periodic,
                _ => NoiseMode::White,
            };
            let mut noise = NoiseChannel::new(sr, nm);
            noise.note_on(*frequency, 1.0);
            VoiceKind::Noise(noise)
        }
        TrackVoice::Wavetable => VoiceKind::Wavetable(WavetableChannel::new(sr)),
        TrackVoice::Fm {
            mod_ratio,
            mod_index,
        } => {
            let mut fm = FmChannel::new(sr);
            fm.set_mod_ratio(*mod_ratio);
            fm.set_mod_index(*mod_index);
            VoiceKind::Fm(fm)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Note, Pattern, Row, Song, TrackConfig, TrackVoice};

    #[test]
    fn test_render_simple_song() {
        let song = Song {
            bpm: 120.0,
            rows_per_beat: 4,
            sample_rate: 44100,
            tracks: vec![TrackConfig {
                voice: TrackVoice::Pulse { duty: 50 },
                envelope: None,
                volume: 0.5,
                pan: 0.0,
            }],
            patterns: vec![Pattern {
                rows: vec![
                    Row {
                        notes: vec![Some(Note::from_name("C4", 1.0).unwrap())],
                    },
                    Row { notes: vec![None] },
                    Row {
                        notes: vec![Some(Note::from_name("E4", 1.0).unwrap())],
                    },
                    Row { notes: vec![None] },
                ],
            }],
            pattern_order: vec![0],
        };

        let out = render_song(&song);
        // 4 rows, 0.125s per row, 44100 Hz → 5512.5 samples per row → 22050 frames → 44100 interleaved
        assert!(!out.is_empty());
        // Should have some non-zero signal
        let non_zero = out.iter().filter(|&&s| s.abs() > 0.001).count();
        assert!(non_zero > 100, "expected non-zero output, got {}", non_zero);
    }

    #[test]
    fn test_render_multi_track_song() {
        let song = Song {
            bpm: 100.0,
            rows_per_beat: 4,
            sample_rate: 22050,
            tracks: vec![
                TrackConfig {
                    voice: TrackVoice::Pulse { duty: 50 },
                    envelope: None,
                    volume: 0.4,
                    pan: -0.3,
                },
                TrackConfig {
                    voice: TrackVoice::Triangle,
                    envelope: None,
                    volume: 0.5,
                    pan: 0.3,
                },
            ],
            patterns: vec![Pattern {
                rows: vec![
                    Row {
                        notes: vec![
                            Some(Note::from_name("A4", 1.0).unwrap()),
                            Some(Note::from_name("A2", 1.0).unwrap()),
                        ],
                    },
                    Row {
                        notes: vec![None, None],
                    },
                ],
            }],
            pattern_order: vec![0],
        };

        let out = render_song(&song);
        assert!(!out.is_empty());
    }
}
