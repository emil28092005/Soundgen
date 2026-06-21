//! Soundgen GUI — egui-based 8-bit sound editor.
//!
//! Features:
//! - Virtual piano keyboard (mouse + QWERTY, octave shift, velocity)
//! - SFX editor with collapsible channels, ADSR visual, filter controls
//! - Preset browser with click-to-play, color-coded categories
//! - Sequencer with JSON editor
//! - Undo/redo, hotkeys, file dialogs
//! - Save/load projects (JSON), WAV export

mod app;
mod channel_panel;
mod keyboard;
mod preset_browser;
mod waveform;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_title("Soundgen — 8-bit Sound Synthesizer"),
        ..Default::default()
    };

    eframe::run_native(
        "Soundgen",
        options,
        Box::new(|cc| {
            setup_custom_theme(&cc.egui_ctx);
            Ok(Box::new(app::SoundgenApp::default()))
        }),
    )
}

fn setup_custom_theme(ctx: &egui::Context) {
    let mut theme = egui::Visuals::dark();
    theme.panel_fill = egui::Color32::from_rgb(24, 24, 28);
    theme.window_fill = egui::Color32::from_rgb(32, 32, 38);
    theme.extreme_bg_color = egui::Color32::from_rgb(16, 16, 20);
    theme.faint_bg_color = egui::Color32::from_rgb(40, 40, 48);
    ctx.set_visuals(theme);
}
