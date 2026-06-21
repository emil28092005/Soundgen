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
            let names = registry.names();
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
/// If a feedback DB is provided, includes reference examples in the response.
pub fn render_sound(
    spec_json: &str,
    out_path: &str,
    feedback_db: Option<&soundgen_feedback::FeedbackDB>,
) -> ToolResult {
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

    let mut response = format!(
        "Rendered '{}' → {} ({} samples, {:.2}s, {} Hz, {} bytes)",
        spec.name,
        out_path,
        samples.len() / 2,
        spec.duration,
        spec.sample_rate,
        file_size
    );

    // Include reference examples from feedback DB
    if let Some(db) = feedback_db {
        if let Ok(refs) = db.search_similar(&spec.name, 3) {
            let rated: Vec<_> = refs.iter().filter(|r| r.rating > 0).collect();
            if !rated.is_empty() {
                response.push_str("\n\nReference examples (highly-rated similar sounds):\n");
                for (i, entry) in rated.iter().enumerate() {
                    let spec_json = serde_json::to_string(&entry.spec).unwrap_or_default();
                    response.push_str(&format!(
                        "{}. \"{}\" {}★: {}\n",
                        i + 1,
                        entry.name,
                        entry.rating,
                        spec_json
                    ));
                }
            }
        }
    }

    ToolResult::ok(response)
}
/// Generate a batch of sounds by name and store them in the feedback DB.
pub fn generate_batch(
    names: &[String],
    out_dir: &str,
    mut feedback_db: Option<&mut soundgen_feedback::FeedbackDB>,
) -> ToolResult {
    if names.is_empty() {
        return ToolResult::err("No sound names provided".to_string());
    }

    let dir = Path::new(out_dir);
    if let Err(e) = std::fs::create_dir_all(dir) {
        return ToolResult::err(format!("Cannot create output dir: {}", e));
    }

    let mut results = Vec::new();
    let mut errors = Vec::new();
    let mut db_saved = false;

    for name in names {
        let spec = SoundSpec {
            name: name.clone(),
            duration: 0.3,
            sample_rate: 44100,
            channels: vec![soundgen_fmt::ChannelSpec::Pulse {
                duty: 50,
                frequency: soundgen_core::FrequencyAutomation {
                    start: 200.0,
                    end: 800.0,
                    curve: soundgen_core::SweepCurve::Exponential,
                },
                envelope: Some(soundgen_fmt::EnvelopeSpec {
                    attack: 0.01,
                    decay: 0.1,
                    sustain: 0.0,
                    release: 0.15,
                }),
                filter: None,
                volume: 0.5,
                pan: 0.0,
            }],
        };

        let samples = render_spec(&spec);
        let wav_path = dir.join(format!("{}.wav", name));

        if let Err(e) = write_wav(&wav_path, &samples, spec.sample_rate) {
            errors.push(format!("{}: {}", name, e));
            continue;
        }

        let wav_path_str = wav_path.display().to_string();

        if let Some(db) = feedback_db.as_deref_mut() {
            if let Err(e) = db.add(name, &spec, Some(&wav_path_str)) {
                errors.push(format!("{} (DB): {}", name, e));
            } else {
                db_saved = true;
            }
        }

        results.push(format!(
            "  {} → {} ({:.2}s)",
            name, wav_path_str, spec.duration
        ));
    }

    let mut response = format!("Generated {} sounds:\n", results.len());
    response.push_str(&results.join("\n"));

    if !errors.is_empty() {
        response.push_str(&format!("\n\nErrors:\n{}", errors.join("\n")));
    }

    if db_saved {
        response.push_str("\n\nSounds saved to feedback DB (rating=0, unrated). Use the GUI Training tab to rate them.");
    }

    ToolResult::ok(response)
}
/// Get reference sounds from the feedback DB for a given name.
pub fn get_reference_sounds(
    name: &str,
    limit: usize,
    min_rating: u8,
    feedback_db: Option<&soundgen_feedback::FeedbackDB>,
) -> ToolResult {
    let db = match feedback_db {
        Some(db) => db,
        None => return ToolResult::err("Feedback database not available".to_string()),
    };

    let mut entries = match db.search_similar(name, limit * 2) {
        Ok(e) => e,
        Err(e) => return ToolResult::err(format!("DB search error: {}", e)),
    };

    // Filter by min_rating
    entries.retain(|e| e.rating >= min_rating);
    entries.truncate(limit);

    if entries.is_empty() {
        return ToolResult::ok(format!(
            "No rated sounds matching '{}' (min_rating={}) found in feedback DB.",
            name, min_rating
        ));
    }

    let mut response = format!(
        "Reference sounds for '{}' (min_rating={}, {} found):\n\n",
        name,
        min_rating,
        entries.len()
    );

    for (i, entry) in entries.iter().enumerate() {
        let spec_json = serde_json::to_string(&entry.spec).unwrap_or_default();
        response.push_str(&format!("{}. \"{}\" {}★", i + 1, entry.name, entry.rating));
        if let Some(fb) = &entry.feedback {
            response.push_str(&format!(" — \"{}\"", fb));
        }
        response.push_str(&format!(":\n{}\n\n", spec_json));
    }

    response.push_str("Use these as reference examples when generating similar sounds.");

    ToolResult::ok(response)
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
            "description": "Render a WAV file from a custom SoundSpec JSON object. Use this to create sounds that don't match any preset. If feedback DB is available, returns reference examples of highly-rated similar sounds.",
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
        serde_json::json!({
            "name": "generate_batch",
            "description": "Generate multiple sounds by name and save them to a directory. Sounds are stored in the feedback DB (unrated) for later evaluation in the GUI Training tab.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "names": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Sound names to generate (e.g., [\"missile_launch\", \"sword_swing\"])"
                    },
                    "out_dir": {
                        "type": "string",
                        "description": "Output directory for WAV files"
                    }
                },
                "required": ["names", "out_dir"]
            }
        }),
        serde_json::json!({
            "name": "get_reference_sounds",
            "description": "Get highly-rated reference sounds from the feedback DB for a given name. Use these as examples when generating similar sounds to improve quality.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "Sound name to search for (e.g., 'explosion', 'missile_launch')"
                    },
                    "limit": {
                        "type": "number",
                        "description": "Max number of results (default: 5)"
                    },
                    "min_rating": {
                        "type": "number",
                        "description": "Minimum rating (1-5, default: 4)"
                    }
                },
                "required": ["name"]
            }
        }),
    ]
}
