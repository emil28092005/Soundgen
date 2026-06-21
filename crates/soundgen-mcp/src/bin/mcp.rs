//! MCP server binary — runs soundgen as an MCP tool server on stdio.
//!
//! Usage: soundgen-mcp [--presets-dir <path>] [--db <path>]
//!
//! Configure in your MCP client (e.g., Claude Desktop) as:
//! ```json
//! {
//!   "mcpServers": {
//!     "soundgen": {
//!       "command": "soundgen-mcp",
//!       "args": ["--presets-dir", "/path/to/presets", "--db", "/path/to/feedback.db"]
//!     }
//!   }
//! }
//! ```

use std::path::PathBuf;

fn main() {
    let mut presets_dir = PathBuf::from("presets");
    let mut db_path: Option<PathBuf> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--presets-dir" => {
                if let Some(dir) = args.next() {
                    presets_dir = PathBuf::from(dir);
                }
            }
            "--db" => {
                if let Some(path) = args.next() {
                    db_path = Some(PathBuf::from(path));
                }
            }
            "--help" | "-h" => {
                eprintln!("soundgen-mcp: MCP server for 8-bit sound generation");
                eprintln!("Usage: soundgen-mcp [--presets-dir <path>] [--db <path>]");
                eprintln!();
                eprintln!("Tools exposed:");
                eprintln!("  list_presets         - List available sound presets");
                eprintln!("  generate_sfx         - Generate WAV from a named preset");
                eprintln!("  render_sound         - Render WAV from a SoundSpec JSON");
                eprintln!(
                    "  generate_batch       - Generate multiple sounds, store in feedback DB"
                );
                eprintln!("  get_reference_sounds - Get highly-rated reference sounds from DB");
                std::process::exit(0);
            }
            _ => {}
        }
    }

    if let Err(e) = soundgen_mcp::run_server(&presets_dir, db_path.as_deref()) {
        eprintln!("soundgen-mcp error: {}", e);
        std::process::exit(1);
    }
}
