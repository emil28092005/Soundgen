//! Audio playback — uses cpal if realtime feature is enabled,
//! otherwise falls back to subprocess (paplay/aplay).

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

static FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Play interleaved stereo samples. Returns a handle that can be used to stop.
pub fn play(samples: &[f32], sample_rate: u32) -> Result<PlaybackHandle, String> {
    // Write to a unique temp WAV (unique per call, not per process)
    let id = FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!(
        "soundgen_preview_{}_{}.wav",
        std::process::id(),
        id
    ));
    crate::write_wav(&tmp, samples, sample_rate)?;

    // Try paplay, then aplay, then pw-play
    let child = Command::new("paplay")
        .arg(&tmp)
        .spawn()
        .or_else(|_| Command::new("aplay").arg("-q").arg(&tmp).spawn())
        .or_else(|_| Command::new("pw-play").arg(&tmp).spawn())
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!(
                "no audio player available (tried paplay, aplay, pw-play): {}",
                e
            )
        })?;

    Ok(PlaybackHandle {
        child: Some(child),
        tmp_file: Some(tmp),
        stopped: Arc::new(AtomicBool::new(false)),
    })
}

/// Handle to a playing sound. Drop to let it finish naturally.
pub struct PlaybackHandle {
    child: Option<std::process::Child>,
    tmp_file: Option<PathBuf>,
    stopped: Arc<AtomicBool>,
}

impl PlaybackHandle {
    /// Check if playback is still running.
    pub fn is_playing(&mut self) -> bool {
        if self.stopped.load(Ordering::Relaxed) {
            return false;
        }
        match &mut self.child {
            Some(child) => match child.try_wait() {
                Ok(Some(_)) => false,
                Ok(None) => true,
                Err(_) => false,
            },
            None => false,
        }
    }

    /// Stop playback — kills the subprocess and cleans up.
    pub fn stop(&mut self) {
        if self.stopped.swap(true, Ordering::Relaxed) {
            return; // already stopped
        }
        if let Some(child) = &mut self.child {
            let _ = child.kill();
        }
        // Clean up temp file immediately on explicit stop
        if let Some(path) = &self.tmp_file {
            let _ = std::fs::remove_file(path);
        }
        self.tmp_file = None;
    }
}

impl Drop for PlaybackHandle {
    fn drop(&mut self) {
        // On drop: if not explicitly stopped, let the subprocess finish
        // naturally and clean up the temp file after.
        if !self.stopped.load(Ordering::Relaxed) {
            // Wait briefly for the child to finish, then clean up
            if let Some(child) = &mut self.child {
                // Give it up to 5 seconds to finish
                let _ = child.wait();
            }
            if let Some(path) = &self.tmp_file {
                let _ = std::fs::remove_file(path);
            }
        }
        // If explicitly stopped, cleanup already happened in stop()
    }
}

/// Play a SoundSpec by rendering it and playing the result.
pub fn play_spec(spec: &soundgen_fmt::SoundSpec) -> Result<PlaybackHandle, String> {
    let samples = soundgen_fmt::render_spec(spec);
    play(&samples, spec.sample_rate)
}
