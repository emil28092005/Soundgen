//! Tool implementations for the MCP server.

use soundgen_fmt::{render_spec, PresetCategory, PresetRegistry, SoundSpec};
use soundgen_io::write_wav;
use std::path::Path;

/// Result of a tool call.
pub struct ToolResult {
    pub text: String,
    pub is_error: bool,
}

impl ToolResult {
    pub fn ok(text: String) -> Self {
        Self {
            text,
            is_error: false,
        }
    }
    pub fn err(text: String) -> Self {
        Self {
            text,
            is_error: true,
        }
    }
}

/// List available presets, optionally filtered by category.
pub fn list_presets(registry: &PresetRegistry, category: Option<&str>) -> ToolResult {
    let cat = category.and_then(PresetCategory::from_str);
    let presets = registry.list(cat);

    if presets.is_empty() {
        return ToolResult::ok("No presets available.".to_string());
    }

    let mut text = format!("Available presets ({}):\n\n", presets.len());
    text.push_str(&format!(
        "{:<20} {:<10} {:<10} {}\n",
        "NAME", "CATEGORY", "DURATION", "CHANNELS"
    ));
    text.push_str(&"-".repeat(60));
    text.push('\n');

    for p in &presets {
        text.push_str(&format!(
            "{:<20} {:<10} {:<10.2} {}\n",
            p.name,
            p.category.as_str(),
            p.spec.duration,
            p.spec.channels.len()
        ));
    }

    text.push_str("\nUse 'generate_sfx' with a preset name to generate a WAV file.");

    ToolResult::ok(text)
}

/// Generate a WAV file from a named preset.
pub fn generate_sfx(
    registry: &PresetRegistry,
    preset_name: &str,
    out_path: &str,
    volume_override: Option<f32>,
    duration_override: Option<f32>,
) -> ToolResult {
    let entry = match registry.get(preset_name) {
        Some(e) => e,
        None => {
            let names: Vec<String> = registry.names();
            return ToolResult::err(format!(
                "Preset '{}' not found. Available: {}",
                preset_name,
                names.join(", ")
            ));
        }
    };

    let mut spec = entry.spec.clone();

    if let Some(vol) = volume_override {
        for ch in &mut spec.channels {
            match ch {
                soundgen_fmt::ChannelSpec::Pulse { volume, .. } => *volume = vol,
                soundgen_fmt::ChannelSpec::Triangle { volume, .. } => *volume = vol,
                soundgen_fmt::ChannelSpec::Noise { volume, .. } => *volume = vol,
            }
        }
    }

    if let Some(dur) = duration_override {
        spec.duration = dur;
    }

    let samples = render_spec(&spec);
    let path = Path::new(out_path);

    if let Err(e) = write_wav(path, &samples, spec.sample_rate) {
        return ToolResult::err(format!("Failed to write WAV: {}", e));
    }

    let file_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    ToolResult::ok(format!(
        "Generated '{}' → {} ({} samples, {:.2}s, {} Hz, {} bytes)",
        preset_name,
        out_path,
        samples.len() / 2,
        spec.duration,
        spec.sample_rate,
        file_size
    ))
}

/// Render a WAV file from a SoundSpec JSON object.
pub fn render_sound(spec_json: &str, out_path: &str) -> ToolResult {
    let spec: SoundSpec = match serde_json::from_str(spec_json) {
        Ok(s) => s,
        Err(e) => return ToolResult::err(format!("Invalid SoundSpec JSON: {}", e)),
    };

    let samples = render_spec(&spec);
    let path = Path::new(out_path);

    if let Err(e) = write_wav(path, &samples, spec.sample_rate) {
        return ToolResult::err(format!("Failed to write WAV: {}", e));
    }

    let file_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    ToolResult::ok(format!(
        "Rendered '{}' → {} ({} samples, {:.2}s, {} Hz, {} bytes)",
        spec.name,
        out_path,
        samples.len() / 2,
        spec.duration,
        spec.sample_rate,
        file_size
    ))
}

/// Tool definitions for MCP protocol.
pub fn tool_definitions() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({
            "name": "list_presets",
            "description": "List available sound presets. Returns preset names, categories, durations, and channel counts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "category": {
                        "type": "string",
                        "description": "Filter by category: 'sfx', 'ui', or 'ambient'. If omitted, lists all.",
                        "enum": ["sfx", "ui", "ambient"]
                    }
                }
            }
        }),
        serde_json::json!({
            "name": "generate_sfx",
            "description": "Generate a WAV sound file from a named preset. The preset must exist in the presets directory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset": {
                        "type": "string",
                        "description": "Preset name (e.g., 'jump', 'explosion', 'coin', 'click')"
                    },
                    "out_path": {
                        "type": "string",
                        "description": "Output WAV file path"
                    },
                    "volume": {
                        "type": "number",
                        "description": "Override volume (0.0-1.0). Optional."
                    },
                    "duration": {
                        "type": "number",
                        "description": "Override duration in seconds. Optional."
                    }
                },
                "required": ["preset", "out_path"]
            }
        }),
        serde_json::json!({
            "name": "render_sound",
            "description": "Render a WAV file from a custom SoundSpec JSON object. Use this to create sounds that don't match any preset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "spec": {
                        "type": "object",
                        "description": "SoundSpec JSON object with name, duration, sample_rate, and channels array"
                    },
                    "out_path": {
                        "type": "string",
                        "description": "Output WAV file path"
                    }
                },
                "required": ["spec", "out_path"]
            }
        }),
    ]
}
