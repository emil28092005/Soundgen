//! Audio effects: envelope, sweep, filter, vibrato.

pub mod envelope;
pub mod filter;
pub mod sweep;
pub mod vibrato;

pub use envelope::{Envelope, EnvelopePhase};
pub use filter::{Filter, FilterType};
pub use sweep::{Sweep, SweepCurve};
pub use vibrato::Vibrato;
