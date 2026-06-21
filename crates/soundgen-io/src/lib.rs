//! WAV I/O using `hound`.
//! Audio playback via subprocess (paplay/aplay) or cpal (realtime feature).

pub mod player;
pub mod wav;

pub use player::{play, play_spec, PlaybackHandle};
pub use wav::{write_wav, write_wav_bits, write_wav_mono, write_wav_mono_bits};

#[cfg(feature = "realtime")]
pub mod realtime;

#[cfg(feature = "realtime")]
pub use realtime::AudioPlayer;
