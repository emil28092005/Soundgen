//! WAV file writer — converts `Vec<f32>` samples to WAV files.

use hound::{SampleFormat, WavSpec, WavWriter};
use std::path::Path;

/// Write interleaved stereo samples to a 16-bit WAV file.
///
/// `samples` is interleaved: [L, R, L, R, ...].
pub fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    write_wav_bits(path, samples, sample_rate, 16)
}

/// Write interleaved stereo samples to a WAV file with specified bit depth (16 or 24).
pub fn write_wav_bits(
    path: &Path,
    samples: &[f32],
    sample_rate: u32,
    bits_per_sample: u16,
) -> Result<(), String> {
    let spec = WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample,
        sample_format: SampleFormat::Int,
    };

    let mut writer = WavWriter::create(path, spec).map_err(|e| format!("create WAV: {}", e))?;

    let max_val = (1 << (bits_per_sample - 1)) - 1;

    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let int_sample = (clamped * max_val as f32) as i32;
        if bits_per_sample == 24 {
            writer
                .write_sample::<i32>(int_sample)
                .map_err(|e| format!("write sample: {}", e))?;
        } else {
            writer
                .write_sample::<i16>(int_sample as i16)
                .map_err(|e| format!("write sample: {}", e))?;
        }
    }

    writer
        .finalize()
        .map_err(|e| format!("finalize WAV: {}", e))?;
    Ok(())
}

/// Write mono samples to a WAV file.
pub fn write_wav_mono(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    write_wav_mono_bits(path, samples, sample_rate, 16)
}

pub fn write_wav_mono_bits(
    path: &Path,
    samples: &[f32],
    sample_rate: u32,
    bits_per_sample: u16,
) -> Result<(), String> {
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample,
        sample_format: SampleFormat::Int,
    };

    let mut writer = WavWriter::create(path, spec).map_err(|e| format!("create WAV: {}", e))?;

    let max_val = (1 << (bits_per_sample - 1)) - 1;

    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let int_sample = (clamped * max_val as f32) as i32;
        if bits_per_sample == 24 {
            writer
                .write_sample::<i32>(int_sample)
                .map_err(|e| format!("write sample: {}", e))?;
        } else {
            writer
                .write_sample::<i16>(int_sample as i16)
                .map_err(|e| format!("write sample: {}", e))?;
        }
    }

    writer
        .finalize()
        .map_err(|e| format!("finalize WAV: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_wav_stereo() {
        let path = std::env::temp_dir().join("soundgen_test_stereo.wav");
        let samples: Vec<f32> = (0..88200)
            .map(|i| {
                let t = i as f32 / 44100.0;
                (t * 440.0 * 2.0 * std::f32::consts::PI).sin() * 0.5
            })
            .collect();
        // Interleave: mono → stereo by duplicating
        let stereo: Vec<f32> = samples.iter().flat_map(|&s| [s, s]).collect();
        write_wav(&path, &stereo, 44100).unwrap();
        assert!(path.exists());

        // Verify by reading back
        let reader = hound::WavReader::open(&path).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 2);
        assert_eq!(spec.sample_rate, 44100);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_write_wav_mono() {
        let path = std::env::temp_dir().join("soundgen_test_mono.wav");
        let samples: Vec<f32> = (0..44100)
            .map(|i| {
                let t = i as f32 / 44100.0;
                (t * 220.0 * 2.0 * std::f32::consts::PI).sin() * 0.5
            })
            .collect();
        write_wav_mono(&path, &samples, 44100).unwrap();
        assert!(path.exists());

        let reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.spec().channels, 1);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_write_wav_clamps() {
        let path = std::env::temp_dir().join("soundgen_test_clamp.wav");
        let samples = vec![2.0, -2.0, 1.0, -1.0, 0.0]; // out of range
        write_wav_mono(&path, &samples, 44100).unwrap();
        assert!(path.exists());
        let _ = std::fs::remove_file(&path);
    }
}
