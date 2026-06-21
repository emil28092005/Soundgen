//! Soundgen runtime — embeddable sound generation for games.
//!
//! Designed for use inside a Rust game engine (e.g., Vulkan-based).
//! No I/O dependencies. All sound is generated in-memory.
//!
//! Features:
//! - NES-authentic nonlinear DAC emulation
//! - Hardware-accurate channel mixing
//! - Runtime sound bank: load presets at init, play by name
//! - Pitch shifting for variations
//! - No allocations in playback path

pub mod bank;
pub mod dac;
pub mod mixer;

pub use bank::SoundBank;
pub use dac::NesDac;
pub use mixer::HardwareMixer;

/// Render a SoundSpec to mono samples with NES-authentic DAC.
pub fn render_spec_nes(spec: &soundgen_fmt::SoundSpec) -> Vec<f32> {
    let stereo = soundgen_fmt::render_spec(spec);
    let mut mono = Vec::with_capacity(stereo.len() / 2);
    let mut dac = NesDac::new();
    for chunk in stereo.chunks_exact(2) {
        let mixed = (chunk[0] + chunk[1]) * 0.5;
        mono.push(dac.process(mixed));
    }
    mono
}
