//! MCP server — JSON-RPC 2.0 over stdio.
//!
//! Implements the Model Context Protocol for tool exposure to LLMs.
//! Reads JSON-RPC requests from stdin, writes responses to stdout.

use std::io::{self, BufRead, Write};

use soundgen_fmt::PresetRegistry;

use crate::tools;

/// Run the MCP server on stdio. Blocks until stdin is closed.
pub fn run_server(presets_dir: &std::path::Path) -> io::Result<()> {
    let registry = PresetRegistry::load_dir(presets_dir).unwrap_or_else(|e| {
        eprintln!(
            "soundgen-mcp: warning: could not load presets from {}: {}",
            presets_dir.display(),
            e
        );
        PresetRegistry::new()
    });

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
            "notifications/initialized" => serde_json::Value::Null, // notification, no response
            "tools/list" => handle_tools_list(&id),
            "tools/call" => handle_tools_call(&id, &request, &registry),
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

fn handle_tools_call(
    id: &serde_json::Value,
    request: &serde_json::Value,
    registry: &PresetRegistry,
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
            tools::render_sound(&spec_json, out_path)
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
