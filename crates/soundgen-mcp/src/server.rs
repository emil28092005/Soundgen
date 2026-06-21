//! MCP server — JSON-RPC 2.0 over stdio.
//!
//! Implements the Model Context Protocol for tool exposure to LLMs.
//! Reads JSON-RPC requests from stdin, writes responses to stdout.

use std::io::{self, BufRead, Write};
use std::sync::Mutex;

use soundgen_feedback::FeedbackDB;
use soundgen_fmt::PresetRegistry;

use crate::tools;

/// Run the MCP server on stdio. Blocks until stdin is closed.
pub fn run_server(
    presets_dir: &std::path::Path,
    db_path: Option<&std::path::Path>,
) -> io::Result<()> {
    let registry = PresetRegistry::load_dir(presets_dir).unwrap_or_else(|e| {
        eprintln!(
            "soundgen-mcp: warning: could not load presets from {}: {}",
            presets_dir.display(),
            e
        );
        PresetRegistry::new()
    });

    // Open feedback DB if path provided
    let db = db_path.map(|p| {
        FeedbackDB::open(p).unwrap_or_else(|e| {
            eprintln!(
                "soundgen-mcp: warning: could not open feedback DB at {}: {}",
                p.display(),
                e
            );
            // Fall back to in-memory
            FeedbackDB::in_memory().unwrap_or_else(|e| {
                eprintln!("soundgen-mcp: fatal: could not create in-memory DB: {}", e);
                std::process::exit(1);
            })
        })
    });

    let db_mutex = db.map(Mutex::new);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut stdout = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };

        if line.trim().is_empty() {
            continue;
        }

        let request: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = request
            .get("id")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        let response = match method {
            "initialize" => handle_initialize(&id),
            "notifications/initialized" => serde_json::Value::Null,
            "tools/list" => handle_tools_list(&id),
            "tools/call" => handle_tools_call(&id, &request, &registry, &db_mutex),
            _ => {
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32601,
                        "message": format!("Method not found: {}", method)
                    }
                })
            }
        };

        if response != serde_json::Value::Null {
            writeln!(stdout, "{}", response)?;
            stdout.flush()?;
        }
    }

    Ok(())
}

fn handle_initialize(id: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "soundgen",
                "version": env!("CARGO_PKG_VERSION")
            }
        }
    })
}

fn handle_tools_list(id: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "tools": tools::tool_definitions()
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn handle_tools_call(
    id: &serde_json::Value,
    request: &serde_json::Value,
    registry: &PresetRegistry,
    db_mutex: &Option<Mutex<FeedbackDB>>,
) -> serde_json::Value {
    let params = request.get("params").unwrap_or(&serde_json::Value::Null);
    let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
    let arguments = params.get("arguments").unwrap_or(&serde_json::Value::Null);

    let result = match tool_name {
        "list_presets" => {
            let category = arguments.get("category").and_then(|c| c.as_str());
            tools::list_presets(registry, category)
        }
        "generate_sfx" => {
            let preset = arguments
                .get("preset")
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let out_path = arguments
                .get("out_path")
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let volume = arguments
                .get("volume")
                .and_then(|v| v.as_f64())
                .map(|v| v as f32);
            let duration = arguments
                .get("duration")
                .and_then(|v| v.as_f64())
                .map(|v| v as f32);
            tools::generate_sfx(registry, preset, out_path, volume, duration)
        }
        "render_sound" => {
            let spec = arguments.get("spec").unwrap_or(&serde_json::Value::Null);
            let spec_json = serde_json::to_string(spec).unwrap_or_default();
            let out_path = arguments
                .get("out_path")
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let db_guard = db_mutex.as_ref().and_then(|m| m.lock().ok());
            let db_ref = db_guard.as_deref();
            tools::render_sound(&spec_json, out_path, db_ref)
        }
        "generate_batch" => {
            let names: Vec<String> = arguments
                .get("names")
                .and_then(|n| n.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let out_dir = arguments
                .get("out_dir")
                .and_then(|p| p.as_str())
                .unwrap_or("");

            // Extract DB from mutex for the call
            if let Some(mutex) = db_mutex {
                if let Ok(mut db) = mutex.lock() {
                    tools::generate_batch(&names, out_dir, Some(&mut db))
                } else {
                    tools::generate_batch(&names, out_dir, None)
                }
            } else {
                tools::generate_batch(&names, out_dir, None)
            }
        }
        "get_reference_sounds" => {
            let name = arguments.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let limit = arguments
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .unwrap_or(5);
            let min_rating = arguments
                .get("min_rating")
                .and_then(|v| v.as_u64())
                .map(|v| v as u8)
                .unwrap_or(4);

            let db_guard = db_mutex.as_ref().and_then(|m| m.lock().ok());
            let db_ref = db_guard.as_deref();
            tools::get_reference_sounds(name, limit, min_rating, db_ref)
        }
        _ => tools::ToolResult::err(format!("Unknown tool: {}", tool_name)),
    };

    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "content": [{
                "type": "text",
                "text": result.text
            }],
            "isError": result.is_error
        }
    })
}
