//! Core synthesis engine: generators, effects, mixer.
//!
//! No I/O. Renders to `Vec<f32>`.

pub mod automation;
pub mod channel;
pub mod effect;
pub mod generator;
pub mod mixer;
pub mod voice;

pub use automation::FrequencyAutomation;
pub use channel::{render_channels, ChannelRenderer};
pub use effect::{Envelope, EnvelopePhase, Filter, FilterType, Sweep, SweepCurve, Vibrato};
pub use generator::{Generator, Voice};
pub use mixer::Mixer;
pub use voice::{
    DpcmChannel, DutyCycle, FmChannel, NoiseMode, PulseChannel, TriangleChannel, VoiceKind,
    WavetableChannel,
};
