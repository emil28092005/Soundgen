//! Voice implementations: pulse, triangle, noise, dpcm, wavetable, fm.

pub mod dpcm;
pub mod fm;
pub mod noise;
pub mod pulse;
pub mod triangle;
pub mod wavetable;

pub use dpcm::DpcmChannel;
pub use fm::FmChannel;
pub use noise::{NoiseChannel, NoiseMode};
pub use pulse::{DutyCycle, PulseChannel};
pub use triangle::TriangleChannel;
pub use wavetable::WavetableChannel;

/// Discriminated union of all voice types.
/// Avoids dynamic dispatch — dispatch is a `match` in `tick()`.
pub enum VoiceKind {
    Pulse(PulseChannel),
    Triangle(TriangleChannel),
    Noise(NoiseChannel),
    Dpcm(DpcmChannel),
    Wavetable(WavetableChannel),
    Fm(FmChannel),
}

impl crate::Generator for VoiceKind {
    #[inline]
    fn tick(&mut self) -> f32 {
        match self {
            VoiceKind::Pulse(v) => v.tick(),
            VoiceKind::Triangle(v) => v.tick(),
            VoiceKind::Noise(v) => v.tick(),
            VoiceKind::Dpcm(v) => v.tick(),
            VoiceKind::Wavetable(v) => v.tick(),
            VoiceKind::Fm(v) => v.tick(),
        }
    }

    fn reset(&mut self) {
        match self {
            VoiceKind::Pulse(v) => v.reset(),
            VoiceKind::Triangle(v) => v.reset(),
            VoiceKind::Noise(v) => v.reset(),
            VoiceKind::Dpcm(v) => v.reset(),
            VoiceKind::Wavetable(v) => v.reset(),
            VoiceKind::Fm(v) => v.reset(),
        }
    }
}

impl crate::Voice for VoiceKind {
    #[inline]
    fn note_on(&mut self, freq: f32, velocity: f32) {
        match self {
            VoiceKind::Pulse(v) => v.note_on(freq, velocity),
            VoiceKind::Triangle(v) => v.note_on(freq, velocity),
            VoiceKind::Noise(v) => v.note_on(freq, velocity),
            VoiceKind::Dpcm(v) => v.note_on(freq, velocity),
            VoiceKind::Wavetable(v) => v.note_on(freq, velocity),
            VoiceKind::Fm(v) => v.note_on(freq, velocity),
        }
    }

    fn note_off(&mut self) {
        match self {
            VoiceKind::Pulse(v) => v.note_off(),
            VoiceKind::Triangle(v) => v.note_off(),
            VoiceKind::Noise(v) => v.note_off(),
            VoiceKind::Dpcm(v) => v.note_off(),
            VoiceKind::Wavetable(v) => v.note_off(),
            VoiceKind::Fm(v) => v.note_off(),
        }
    }

    #[inline]
    fn set_frequency(&mut self, freq: f32) {
        match self {
            VoiceKind::Pulse(v) => v.set_frequency(freq),
            VoiceKind::Triangle(v) => v.set_frequency(freq),
            VoiceKind::Noise(v) => v.set_frequency(freq),
            VoiceKind::Dpcm(v) => v.set_frequency(freq),
            VoiceKind::Wavetable(v) => v.set_frequency(freq),
            VoiceKind::Fm(v) => v.set_frequency(freq),
        }
    }

    fn is_active(&self) -> bool {
        match self {
            VoiceKind::Pulse(v) => v.is_active(),
            VoiceKind::Triangle(v) => v.is_active(),
            VoiceKind::Noise(v) => v.is_active(),
            VoiceKind::Dpcm(v) => v.is_active(),
            VoiceKind::Wavetable(v) => v.is_active(),
            VoiceKind::Fm(v) => v.is_active(),
        }
    }
}
