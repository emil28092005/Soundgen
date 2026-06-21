//! MCP server binary — runs soundgen as an MCP tool server on stdio.
//!
//! Usage: soundgen-mcp [--presets-dir <path>]
//!
//! Configure in your MCP client (e.g., Claude Desktop) as:
//! ```json
//! {
//!   "mcpServers": {
//!     "soundgen": {
//!       "command": "soundgen-mcp",
//!       "args": ["--presets-dir", "/path/to/presets"]
//!     }
//!   }
//! }
//! ```

use std::path::PathBuf;

fn main() {
    let mut presets_dir = PathBuf::from("presets");

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--presets-dir" => {
                if let Some(dir) = args.next() {
                    presets_dir = PathBuf::from(dir);
                }
            }
            "--help" | "-h" => {
                eprintln!("soundgen-mcp: MCP server for 8-bit sound generation");
                eprintln!("Usage: soundgen-mcp [--presets-dir <path>]");
                eprintln!();
                eprintln!("Tools exposed:");
                eprintln!("  list_presets  - List available sound presets");
                eprintln!("  generate_sfx  - Generate WAV from a named preset");
                eprintln!("  render_sound  - Render WAV from a SoundSpec JSON");
                std::process::exit(0);
            }
            _ => {}
        }
    }

    if let Err(e) = soundgen_mcp::run_server(&presets_dir) {
        eprintln!("soundgen-mcp error: {}", e);
        std::process::exit(1);
    }
}
