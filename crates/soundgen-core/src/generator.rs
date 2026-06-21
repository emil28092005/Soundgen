//! Core traits for sound generation.

/// A sample-by-sample generator. Produces one mono sample per `tick()`.
///
/// Output range: -1.0 ..= 1.0.
/// Implementations must not allocate in `tick()`.
pub trait Generator {
    fn tick(&mut self) -> f32;
    fn reset(&mut self);
}

/// A playable voice with note on/off semantics.
pub trait Voice: Generator {
    fn note_on(&mut self, freq: f32, velocity: f32);
    fn note_off(&mut self);
    fn set_frequency(&mut self, freq: f32);
    fn is_active(&self) -> bool;
}
