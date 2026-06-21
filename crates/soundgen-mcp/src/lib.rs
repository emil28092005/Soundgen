//! MCP server for LLM integration.
//!
//! Exposes three tools over stdio (JSON-RPC 2.0 / MCP protocol):
//! - `list_presets`: list available sound presets
//! - `generate_sfx`: generate a WAV from a named preset
//! - `render_sound`: render a WAV from a SoundSpec JSON object

pub mod server;
pub mod tools;

pub use server::run_server;
