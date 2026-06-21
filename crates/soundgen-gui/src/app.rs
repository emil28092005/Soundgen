//! Main Soundgen GUI application.
//!
//! Layout:
//! - Top: menu bar (File / Edit)
//! - Below: tab bar (SFX Editor / Sequencer) + transport (Play/Stop)
//! - Left: preset browser
//! - Center: editor content
//! - Bottom: status bar + virtual keyboard

use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use eframe::egui;
use egui_file_dialog::FileDialog;
use soundgen_feedback::{FeedbackDB, FeedbackEntry};
use soundgen_fmt::{render_spec, ChannelSpec, PresetRegistry, SoundSpec};
use soundgen_io::{play, write_wav};
use soundgen_seq::{render_song, Song};

use crate::channel_panel::channel_panel;
use crate::keyboard::Keyboard;
use crate::preset_browser::PresetBrowser;
use crate::waveform::waveform_display;

// ── Undo/Redo ────────────────────────────────────────────

struct UndoStack {
    undo: Vec<SoundSpec>,
    redo: Vec<SoundSpec>,
    last_save: Instant,
}

impl UndoStack {
    fn new() -> Self {
        Self {
            undo: vec![],
            redo: vec![],
            last_save: Instant::now(),
        }
    }

    fn push(&mut self, spec: &SoundSpec) {
        // Debounce: don't push more often than every 500ms
        if self.last_save.elapsed() < Duration::from_millis(500) {
            if let Some(last) = self.undo.last_mut() {
                *last = spec.clone();
                return;
            }
        }
        self.last_save = Instant::now();
        self.undo.push(spec.clone());
        self.redo.clear();
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
    }

    fn undo(&mut self, current: &SoundSpec) -> Option<SoundSpec> {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(current.clone());
            Some(prev)
        } else {
            None
        }
    }

    fn redo(&mut self, current: &SoundSpec) -> Option<SoundSpec> {
        if let Some(next) = self.redo.pop() {
            self.undo.push(current.clone());
            Some(next)
        } else {
            None
        }
    }

    fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

// ── App State ────────────────────────────────────────────

pub struct SoundgenApp {
    spec: SoundSpec,
    registry: PresetRegistry,
    browser: PresetBrowser,
    keyboard: Keyboard,
    song: Song,
    song_json: String,
    song_json_error: Option<String>,
    preview_samples: Vec<f32>,
    preview_dirty: bool,
    last_preview_update: Option<Instant>,
    status: String,
    status_time: Option<Instant>,
    playing: Option<Arc<Mutex<soundgen_io::PlaybackHandle>>>,
    tab: Tab,
    file_path: String,
    undo: UndoStack,
    file_dialog: FileDialog,
    export_dialog: FileDialog,
    open_dialog: FileDialog,
    last_keyboard_freq: f32,
    last_keyboard_vel: u8,
    // Training tab
    feedback_db: Option<FeedbackDB>,
    feedback_entries: Vec<FeedbackEntry>,
    feedback_dirty: bool,
    batch_input: String,
    batch_dir: String,
    rating_text: std::collections::HashMap<String, String>,
    feedback_dialog: Option<FileDialog>,
}

#[derive(PartialEq)]
enum Tab {
    SfxEditor,
    Sequencer,
    Training,
}

impl Default for SoundgenApp {
    fn default() -> Self {
        let registry =
            PresetRegistry::load_dir(std::path::Path::new("presets")).unwrap_or_else(|e| {
                eprintln!("Warning: could not load presets: {}", e);
                PresetRegistry::new()
            });

        let spec = registry
            .get("jump")
            .map(|e| e.spec.clone())
            .unwrap_or(SoundSpec {
                name: "new_sound".to_string(),
                duration: 0.2,
                sample_rate: 44100,
                channels: vec![ChannelSpec::Pulse {
                    duty: 50,
                    frequency: soundgen_core::FrequencyAutomation::fixed(440.0),
                    envelope: None,
                    filter: None,
                    vibrato: None,
                    volume: 0.5,
                    pan: 0.0,
                }],
            });

        let song = default_song();
        let song_json = serde_json::to_string_pretty(&song).unwrap_or_default();

        Self {
            spec,
            registry,
            browser: PresetBrowser::new(),
            keyboard: Keyboard::new(60, 2),
            song,
            song_json,
            song_json_error: None,
            preview_samples: vec![],
            preview_dirty: true,
            last_preview_update: None,
            status: "Ready".to_string(),
            status_time: None,
            playing: None,
            tab: Tab::SfxEditor,
            file_path: "sound.json".to_string(),
            undo: UndoStack::new(),
            file_dialog: FileDialog::default(),
            export_dialog: FileDialog::default(),
            open_dialog: FileDialog::default(),
            last_keyboard_freq: 440.0,
            last_keyboard_vel: 100,
            feedback_db: None,
            feedback_entries: vec![],
            feedback_dirty: false,
            batch_input: String::new(),
            batch_dir: std::env::current_dir()
                .map(|d| d.join("training_sounds").display().to_string())
                .unwrap_or_else(|_| "training_sounds".to_string()),
            rating_text: std::collections::HashMap::new(),
            feedback_dialog: None,
        }
    }
}

fn default_song() -> Song {
    use soundgen_seq::{EnvelopeConfig, Note, Pattern, Row, TrackConfig, TrackVoice};
    Song {
        bpm: 120.0,
        rows_per_beat: 4,
        sample_rate: 44100,
        tracks: vec![
            TrackConfig {
                voice: TrackVoice::Pulse { duty: 50 },
                envelope: Some(EnvelopeConfig {
                    attack: 0.005,
                    decay: 0.03,
                    sustain: 0.6,
                    release: 0.05,
                }),
                volume: 0.35,
                pan: -0.2,
            },
            TrackConfig {
                voice: TrackVoice::Triangle,
                envelope: Some(EnvelopeConfig {
                    attack: 0.01,
                    decay: 0.05,
                    sustain: 0.5,
                    release: 0.08,
                }),
                volume: 0.4,
                pan: 0.3,
            },
        ],
        patterns: vec![Pattern {
            rows: vec![
                Row {
                    notes: vec![
                        Some(Note::from_name("C4", 1.0).unwrap()),
                        Some(Note::from_name("C2", 1.0).unwrap()),
                    ],
                },
                Row {
                    notes: vec![None, None],
                },
                Row {
                    notes: vec![Some(Note::from_name("E4", 1.0).unwrap()), None],
                },
                Row {
                    notes: vec![None, None],
                },
                Row {
                    notes: vec![
                        Some(Note::from_name("G4", 1.0).unwrap()),
                        Some(Note::from_name("G2", 1.0).unwrap()),
                    ],
                },
                Row {
                    notes: vec![None, None],
                },
                Row {
                    notes: vec![Some(Note::from_name("E4", 1.0).unwrap()), None],
                },
                Row {
                    notes: vec![None, None],
                },
            ],
        }],
        pattern_order: vec![0, 0],
    }
}

impl eframe::App for SoundgenApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Handle hotkeys
        self.handle_hotkeys(ctx);

        // Debounced preview update
        if self.preview_dirty {
            if let Some(last) = self.last_preview_update {
                if last.elapsed() >= Duration::from_millis(100) {
                    self.update_preview();
                    self.preview_dirty = false;
                    self.last_preview_update = None;
                } else {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            } else {
                self.last_preview_update = Some(Instant::now());
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }

        // Menu bar
        egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open... (Ctrl+O)").clicked() {
                        self.open_dialog.select_file();
                        ui.close_menu();
                    }
                    if ui.button("Save... (Ctrl+S)").clicked() {
                        self.file_dialog.save_file();
                        ui.close_menu();
                    }
                    if ui.button("Export WAV... (Ctrl+E)").clicked() {
                        self.export_dialog.save_file();
                        ui.close_menu();
                    }
                    if ui.button("New Sound").clicked() {
                        self.new_sound();
                        ui.close_menu();
                    }
                });

                ui.menu_button("Edit", |ui| {
                    ui.add_enabled_ui(self.undo.can_undo(), |ui| {
                        if ui.button("Undo (Ctrl+Z)").clicked() {
                            self.do_undo();
                            ui.close_menu();
                        }
                    });
                    ui.add_enabled_ui(self.undo.can_redo(), |ui| {
                        if ui.button("Redo (Ctrl+Shift+Z)").clicked() {
                            self.do_redo();
                            ui.close_menu();
                        }
                    });
                });

                ui.menu_button("Add Channel", |ui| {
                    if ui.button("Pulse").clicked() {
                        self.add_channel(ChannelType::Pulse);
                        ui.close_menu();
                    }
                    if ui.button("Triangle").clicked() {
                        self.add_channel(ChannelType::Triangle);
                        ui.close_menu();
                    }
                    if ui.button("Noise").clicked() {
                        self.add_channel(ChannelType::Noise);
                        ui.close_menu();
                    }
                });

                ui.separator();

                ui.selectable_value(&mut self.tab, Tab::SfxEditor, "SFX Editor");
                ui.selectable_value(&mut self.tab, Tab::Sequencer, "Sequencer");
                ui.selectable_value(&mut self.tab, Tab::Training, "Training");

                ui.separator();

                // Transport
                let play_label = if self.playing.is_some() {
                    "⏸ Stop"
                } else {
                    "▶ Play"
                };
                if ui.button(play_label).clicked() {
                    if self.playing.is_some() {
                        self.stop_playback();
                        self.set_status("Stopped".to_string());
                    } else {
                        self.play_current();
                    }
                }
            });
        });

        // Status bar (above keyboard)
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let status_color = if self.status.starts_with("Error") {
                    egui::Color32::from_rgb(255, 100, 100)
                } else {
                    egui::Color32::from_rgb(120, 180, 120)
                };
                ui.label(egui::RichText::new(&self.status).color(status_color));
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("{} Hz", self.spec.sample_rate))
                        .small()
                        .weak(),
                );
                if self.last_keyboard_freq > 0.0 {
                    ui.label(
                        egui::RichText::new(format!("Note: {:.0} Hz", self.last_keyboard_freq))
                            .small()
                            .weak(),
                    );
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("Channels: {}", self.spec.channels.len()))
                        .small()
                        .weak(),
                );
                if self.undo.can_undo() {
                    ui.label(
                        egui::RichText::new(format!("Undo: {}", self.undo.undo.len()))
                            .small()
                            .weak(),
                    );
                }
            });
        });

        // Keyboard panel
        egui::TopBottomPanel::bottom("keyboard_panel")
            .resizable(true)
            .default_height(140.0)
            .show(ctx, |ui| {
                let (presses, _releases, vel) = self.keyboard.show(ui);

                for midi in &presses {
                    let freq = crate::keyboard::midi_to_freq(*midi);
                    self.last_keyboard_freq = freq;
                    self.last_keyboard_vel = vel;
                    // Set frequency on first channel
                    if !self.spec.channels.is_empty() {
                        self.spec.channels[0] =
                            set_channel_freq(self.spec.channels[0].clone(), freq);
                        // Set velocity as volume
                        self.spec.channels[0] =
                            set_channel_vol(self.spec.channels[0].clone(), vel as f32 / 127.0);
                    }
                }

                if !presses.is_empty() {
                    self.play_current();
                }
            });

        // Left panel: preset browser
        egui::SidePanel::left("browser")
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| {
                let to_play = self.browser.show(ui, &self.registry);
                if let Some(name) = to_play {
                    if let Some(entry) = self.registry.get(&name) {
                        self.undo.push(&self.spec);
                        self.spec = entry.spec.clone();
                        self.preview_dirty = true;
                        self.status = format!("Loaded: {}", name);
                        self.play_current();
                    }
                }

                ui.separator();

                let selected_name = self.browser.selected.clone();
                if let Some(name) = &selected_name {
                    let entry = self.registry.get(name).cloned();
                    if let Some(entry) = entry {
                        let spec = entry.spec.clone();
                        let display_name = entry.name.clone();
                        let dur = entry.spec.duration;
                        let nch = entry.spec.channels.len();
                        let sr = entry.spec.sample_rate;
                        ui.group(|ui| {
                            ui.heading(display_name);
                            ui.label(format!("Duration: {:.2}s", dur));
                            ui.label(format!("Channels: {}", nch));
                            if ui.button("Load into editor").clicked() {
                                self.undo.push(&self.spec);
                                self.spec = spec.clone();
                                self.preview_dirty = true;
                                self.status = format!("Loaded: {}", name);
                            }
                            if ui.button("▶ Play preset").clicked() {
                                let samples = render_spec(&spec);
                                self.start_playback(samples, sr);
                            }
                        });
                    }
                }
            });

        // Central panel: editor
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::SfxEditor => self.show_sfx_editor(ui),
            Tab::Sequencer => self.show_sequencer(ui),
            Tab::Training => self.show_training(ui),
        });

        // Handle file dialogs
        self.handle_file_dialogs(ctx);

        // Handle feedback DB dialog
        if let Some(mut dialog) = self.feedback_dialog.take() {
            dialog.update(ctx);
            if let Some(path) = dialog.take_selected() {
                match FeedbackDB::open(&path) {
                    Ok(db) => {
                        self.feedback_db = Some(db);
                        self.refresh_feedback();
                        self.set_status(format!("Opened feedback DB: {}", path.display()));
                    }
                    Err(e) => {
                        // Try creating new DB at this path
                        match FeedbackDB::open(&path) {
                            Ok(db) => {
                                self.feedback_db = Some(db);
                                self.refresh_feedback();
                                self.set_status(format!("Created feedback DB: {}", path.display()));
                            }
                            Err(e2) => {
                                self.set_status(format!("DB error: {} / {}", e, e2));
                            }
                        }
                    }
                }
            } else {
                // Still open, put it back
                self.feedback_dialog = Some(dialog);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum ChannelType {
    Pulse,
    Triangle,
    Noise,
}

impl SoundgenApp {
    fn handle_hotkeys(&mut self, ctx: &egui::Context) {
        let modifiers = ctx.input(|i| i.modifiers);
        let ctrl = modifiers.ctrl || modifiers.command;

        // Space: play/stop
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if self.playing.is_some() {
                self.stop_playback();
                self.set_status("Stopped".to_string());
            } else {
                self.play_current();
            }
        }

        // Ctrl+S: save
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::S)) {
            self.file_dialog.save_file();
        }

        // Ctrl+O: open
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::O)) {
            self.open_dialog.select_file();
        }

        // Ctrl+E: export WAV
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::E)) {
            self.export_dialog.save_file();
        }

        // Ctrl+Z: undo, Ctrl+Shift+Z: redo
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::Z)) {
            if modifiers.shift {
                self.do_redo();
            } else {
                self.do_undo();
            }
        }
    }

    fn handle_file_dialogs(&mut self, ctx: &egui::Context) {
        // Save dialog
        self.file_dialog.update(ctx);
        if let Some(path) = self.file_dialog.take_selected() {
            let json = serde_json::to_string_pretty(&self.spec).unwrap_or_default();
            match std::fs::write(&path, json) {
                Ok(()) => {
                    self.file_path = path.display().to_string();
                    self.set_status(format!("Saved to {}", path.display()));
                }
                Err(e) => self.set_status(format!("Save error: {}", e)),
            }
        }

        // Open dialog
        self.open_dialog.update(ctx);
        if let Some(path) = self.open_dialog.take_selected() {
            match std::fs::read_to_string(&path) {
                Ok(content) => match serde_json::from_str::<SoundSpec>(&content) {
                    Ok(spec) => {
                        self.undo.push(&self.spec);
                        self.spec = spec;
                        self.file_path = path.display().to_string();
                        self.preview_dirty = true;
                        self.set_status(format!("Loaded from {}", path.display()));
                    }
                    Err(e) => self.set_status(format!("Parse error: {}", e)),
                },
                Err(e) => self.set_status(format!("Load error: {}", e)),
            }
        }

        // Export dialog
        self.export_dialog.update(ctx);
        if let Some(path) = self.export_dialog.take_selected() {
            let samples = render_spec(&self.spec);
            match write_wav(&path, &samples, self.spec.sample_rate) {
                Ok(()) => self.set_status(format!("Exported to {}", path.display())),
                Err(e) => self.set_status(format!("Export error: {}", e)),
            }
        }
    }

    fn show_sfx_editor(&mut self, ui: &mut egui::Ui) {
        // Sound properties
        ui.horizontal(|ui| {
            ui.label("Name:");
            ui.text_edit_singleline(&mut self.spec.name);
            ui.separator();
            ui.label("Duration:");
            if ui
                .add(
                    egui::Slider::new(&mut self.spec.duration, 0.01..=10.0)
                        .suffix("s")
                        .fixed_decimals(2),
                )
                .changed()
            {
                self.mark_dirty();
            }
        });

        ui.separator();

        // Channel controls
        let total = self.spec.channels.len();
        let mut to_remove: Option<usize> = None;
        let mut to_dup: Option<usize> = None;
        let mut to_move_up: Option<usize> = None;
        let mut to_move_down: Option<usize> = None;
        let mut any_changed = false;

        for (i, channel) in self.spec.channels.iter_mut().enumerate() {
            let edit = channel_panel(ui, channel, i, total, "ch");
            if edit.changed {
                any_changed = true;
            }
            if edit.deleted {
                to_remove = Some(i);
            }
            if edit.duplicated {
                to_dup = Some(i);
            }
            if edit.moved_up {
                to_move_up = Some(i);
            }
            if edit.moved_down {
                to_move_down = Some(i);
            }
        }

        if any_changed {
            self.mark_dirty();
        }

        // Process channel edits
        if let Some(idx) = to_remove {
            self.undo.push(&self.spec);
            self.spec.channels.remove(idx);
            self.mark_dirty();
        }
        if let Some(idx) = to_dup {
            self.undo.push(&self.spec);
            let dup = self.spec.channels[idx].clone();
            // Adjust name if possible
            self.spec.channels.insert(idx + 1, dup);
            self.mark_dirty();
        }
        if let Some(idx) = to_move_up {
            if idx > 0 {
                self.undo.push(&self.spec);
                self.spec.channels.swap(idx, idx - 1);
                self.mark_dirty();
            }
        }
        if let Some(idx) = to_move_down {
            if idx < total - 1 {
                self.undo.push(&self.spec);
                self.spec.channels.swap(idx, idx + 1);
                self.mark_dirty();
            }
        }

        ui.separator();

        // Waveform preview
        ui.heading("Preview");
        let preview_dur = self.spec.duration;
        waveform_display(ui, &self.preview_samples, preview_dur, 80.0);

        ui.horizontal(|ui| {
            if ui.button("▶ Play").on_hover_text("Space").clicked() {
                self.play_current();
            }
            if ui
                .button("⟳ Refresh")
                .on_hover_text("Force re-render")
                .clicked()
            {
                self.update_preview();
            }
            if ui.button("Export WAV").on_hover_text("Ctrl+E").clicked() {
                self.export_dialog.save_file();
            }
        });
    }

    fn show_sequencer(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sequencer (Song)");

        ui.horizontal(|ui| {
            ui.label("BPM:");
            ui.add(egui::Slider::new(&mut self.song.bpm, 60.0..=240.0));
            ui.separator();
            ui.label("Rows/beat:");
            ui.add(egui::Slider::new(&mut self.song.rows_per_beat, 1..=16));
        });

        ui.separator();

        ui.horizontal(|ui| {
            ui.label(format!(
                "Tracks: {} · Patterns: {} · Duration: {:.1}s",
                self.song.tracks.len(),
                self.song.patterns.len(),
                self.song.duration()
            ));
        });

        ui.separator();

        // Action buttons
        ui.horizontal(|ui| {
            if ui.button("Format JSON").clicked() {
                self.song_json = serde_json::to_string_pretty(&self.song).unwrap_or_default();
                self.song_json_error = None;
            }
            if ui.button("Validate").clicked() {
                match serde_json::from_str::<Song>(&self.song_json) {
                    Ok(_) => {
                        self.song_json_error = None;
                        self.set_status("JSON valid".to_string());
                    }
                    Err(e) => {
                        self.song_json_error = Some(format!("{}", e));
                    }
                }
            }
            if ui.button("New Song").clicked() {
                self.song = default_song();
                self.song_json = serde_json::to_string_pretty(&self.song).unwrap_or_default();
                self.song_json_error = None;
            }
            if ui.button("Apply JSON").clicked() {
                match serde_json::from_str::<Song>(&self.song_json) {
                    Ok(song) => {
                        self.song = song;
                        self.song_json_error = None;
                        self.set_status("Song updated".to_string());
                    }
                    Err(e) => {
                        self.song_json_error = Some(format!("{}", e));
                    }
                }
            }
            if ui.button("▶ Play Song").clicked() {
                let samples = render_song(&self.song);
                self.start_playback(samples, self.song.sample_rate);
            }
            if ui.button("Export Song WAV").clicked() {
                let samples = render_song(&self.song);
                let path = std::path::Path::new("song_export.wav");
                match write_wav(path, &samples, self.song.sample_rate) {
                    Ok(()) => self.set_status(format!("Exported to {}", path.display())),
                    Err(e) => self.set_status(format!("Export error: {}", e)),
                }
            }
        });

        // Show error
        if let Some(err) = &self.song_json_error {
            ui.colored_label(
                egui::Color32::from_rgb(255, 100, 100),
                format!("Error: {}", err),
            );
        }

        ui.separator();

        // JSON editor
        egui::ScrollArea::vertical()
            .id_source("song_json")
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.song_json)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(20),
                );
            });
    }

    // ── Training Tab ──────────────────────────────────────

    fn show_training(&mut self, ui: &mut egui::Ui) {
        ui.heading("Training — Rate Sounds for Feedback Loop");

        // How to use (collapsible, open by default on first visit)
        ui.collapsing("How to use", |ui| {
            ui.colored_label(
                egui::Color32::from_rgb(140, 180, 220),
                "This tab lets you rate generated sounds so the AI can learn your preferences.",
            );
            ui.separator();

            ui.label(egui::RichText::new("Quick start:").strong());
            ui.label("1. Open or create a feedback database (buttons above)");
            ui.label("2. Use \"Generate Batch\" below to create sounds by name");
            ui.label("3. Click ▶ to play each sound");
            ui.label("4. Click stars (1-5) to rate how well it matches the name");
            ui.label("5. Type feedback in the text field (e.g. \"too loud\", \"perfect\")");
            ui.label("6. Press Enter or click \"Save\" to save the feedback");
            ui.label("7. The AI reads your ratings when generating new sounds");
            ui.separator();

            ui.label(egui::RichText::new("Tips:").strong());
            ui.label("• Green \"saved\" text means your feedback is stored in the database");
            ui.label("• Click a star again to unrate (set to 0)");
            ui.label("• \"Export Dataset\" creates a JSONL file for fine-tuning (rating >= 4)");
            ui.label("• The more sounds you rate, the better the AI gets at matching names");
            ui.label("• Comments are especially helpful — they tell the AI what to fix");
            ui.separator();

            ui.label(egui::RichText::new("Rating guide:").strong());
            ui.label(
                egui::RichText::new("5★")
                    .color(egui::Color32::from_rgb(255, 200, 80))
                    .strong(),
            );
            ui.label("    Perfect — sounds exactly like the name suggests");
            ui.label(
                egui::RichText::new("4★")
                    .color(egui::Color32::from_rgb(255, 200, 80))
                    .strong(),
            );
            ui.label("    Good — close, minor issues");
            ui.label(
                egui::RichText::new("3★")
                    .color(egui::Color32::from_rgb(255, 200, 80))
                    .strong(),
            );
            ui.label("    Okay — recognizable but needs improvement");
            ui.label(
                egui::RichText::new("2★")
                    .color(egui::Color32::from_rgb(255, 200, 80))
                    .strong(),
            );
            ui.label("    Poor — barely matches");
            ui.label(
                egui::RichText::new("1★")
                    .color(egui::Color32::from_rgb(255, 200, 80))
                    .strong(),
            );
            ui.label("    Bad — doesn't match at all");
            ui.separator();

            ui.label(egui::RichText::new("Workflow with AI (via MCP):").strong());
            ui.label("• AI calls generate_batch → sounds appear here (unrated)");
            ui.label("• You rate them → ratings stored in database");
            ui.label(
                "• AI calls render_sound → gets reference examples from your top-rated sounds",
            );
            ui.label("• AI adjusts its approach based on what you liked/disliked");
        });

        ui.separator();

        // DB controls
        ui.horizontal(|ui| {
            if ui.button("Open Feedback DB...").clicked() {
                self.open_feedback_db();
            }
            if ui.button("New Feedback DB...").clicked() {
                self.new_feedback_db();
            }
            if self.feedback_db.is_some() {
                if ui.button("Refresh").clicked() {
                    self.refresh_feedback();
                }
                if ui.button("Export Dataset...").clicked() {
                    self.export_dataset();
                }
                ui.separator();
                let stats = self
                    .feedback_db
                    .as_ref()
                    .unwrap()
                    .stats()
                    .unwrap_or_default();
                ui.label(
                    egui::RichText::new(format!(
                        "{} sounds · {} rated · {} unrated · avg {:.1}★",
                        stats.total, stats.rated, stats.unrated, stats.avg_rating
                    ))
                    .weak(),
                );
            }
        });

        ui.separator();

        if self.feedback_db.is_none() {
            ui.colored_label(
                egui::Color32::from_rgb(120, 120, 140),
                "No feedback database open. Click \"Open Feedback DB...\" or \"New Feedback DB...\" to start.",
            );
            return;
        }

        // Generate batch section
        ui.collapsing("Generate Batch", |ui| {
            ui.label("Enter sound names (one per line):");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.batch_input)
                        .desired_width(300.0)
                        .desired_rows(5),
                );
                ui.vertical(|ui| {
                    ui.label("Output dir:");
                    ui.text_edit_singleline(&mut self.batch_dir);
                    if ui.button("Generate").clicked() {
                        self.generate_batch();
                    }
                });
            });
        });

        ui.separator();

        // Refresh entries if needed
        if self.feedback_dirty {
            self.refresh_feedback();
            self.feedback_dirty = false;
        }

        // Sound list with ratings
        let entries = self.feedback_entries.clone();
        if entries.is_empty() {
            ui.colored_label(
                egui::Color32::from_rgb(100, 100, 120),
                "No sounds in database. Use \"Generate Batch\" to create some.",
            );
            return;
        }

        ui.label(format!("{} sounds in database:", entries.len()));

        egui::ScrollArea::vertical().show(ui, |ui| {
            for entry in &entries {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        // Name
                        ui.label(
                            egui::RichText::new(&entry.name)
                                .strong()
                                .color(egui::Color32::from_rgb(140, 180, 255)),
                        );

                        // Play button
                        if ui.button("▶").on_hover_text("Play").clicked() {
                            if let Some(wav) = &entry.wav_path {
                                if let Ok(samples) = load_wav(wav) {
                                    self.start_playback(samples, entry.spec.sample_rate);
                                }
                            } else {
                                // Render on the fly
                                let samples = render_spec(&entry.spec);
                                self.start_playback(samples, entry.spec.sample_rate);
                            }
                        }

                        // Duration
                        ui.label(
                            egui::RichText::new(format!("{:.2}s", entry.spec.duration))
                                .small()
                                .weak(),
                        );

                        ui.separator();

                        // Star rating
                        let id = entry.id.clone();
                        let mut rating = entry.rating;
                        ui.horizontal(|ui| {
                            for star in 1..=5u8 {
                                let filled = star <= rating;
                                let star_text = if filled { "★" } else { "☆" };
                                let color = if filled {
                                    egui::Color32::from_rgb(255, 200, 80)
                                } else {
                                    egui::Color32::from_rgb(80, 80, 90)
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(star_text).color(color),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(format!(
                                        "Rate {} star{}",
                                        star,
                                        if star > 1 { "s" } else { "" }
                                    ))
                                    .clicked()
                                {
                                    rating = if rating == star { 0 } else { star };
                                    // Preserve existing feedback text when changing rating
                                    let existing_fb = self.rating_text.get(&id).cloned();
                                    let fb_opt = existing_fb
                                        .as_deref()
                                        .filter(|s| !s.is_empty())
                                        .map(|s| s.to_string());
                                    if let Some(db) = &mut self.feedback_db {
                                        let _ = db.update_rating(&id, rating, fb_opt.as_deref());
                                    }
                                    self.feedback_dirty = true;
                                }
                            }
                        });

                        // Feedback text — saves on Enter or focus loss
                        let text = self
                            .rating_text
                            .entry(id.clone())
                            .or_insert_with(|| entry.feedback.clone().unwrap_or_default());
                        let resp = ui.add(
                            egui::TextEdit::singleline(text)
                                .desired_width(120.0)
                                .hint_text("feedback..."),
                        );

                        // Save on Enter or when focus is lost (after editing)
                        let should_save =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                        let save_clicked = ui
                            .button("Save")
                            .on_hover_text("Save feedback (or press Enter)")
                            .clicked();

                        if should_save || save_clicked {
                            let fb = self.rating_text.get(&id).cloned();
                            let fb_opt = if fb.as_deref().map(|s| s.is_empty()).unwrap_or(true) {
                                None
                            } else {
                                fb
                            };
                            if let Some(db) = &mut self.feedback_db {
                                let _ = db.update_rating(&id, entry.rating, fb_opt.as_deref());
                            }
                            self.set_status(format!("Feedback saved for {}", entry.name));
                        }

                        // Show saved indicator if feedback exists in DB
                        if entry.feedback.is_some()
                            || self
                                .rating_text
                                .get(&id)
                                .map(|s| !s.is_empty())
                                .unwrap_or(false)
                        {
                            ui.label(
                                egui::RichText::new("saved")
                                    .small()
                                    .color(egui::Color32::from_rgb(100, 200, 120)),
                            );
                        }

                        // Delete button
                        if ui
                            .button("Del")
                            .on_hover_text("Delete this sound from DB")
                            .clicked()
                        {
                            if let Some(db) = &mut self.feedback_db {
                                let _ = db.delete(&id);
                            }
                            self.feedback_dirty = true;
                        }
                    });
                });
            }
        });
    }

    fn open_feedback_db(&mut self) {
        let mut dialog = FileDialog::default();
        dialog.select_file();
        // Store dialog for next frame processing
        self.feedback_dialog = Some(dialog);
    }

    fn new_feedback_db(&mut self) {
        let mut dialog = FileDialog::default();
        dialog.save_file();
        self.feedback_dialog = Some(dialog);
    }

    fn refresh_feedback(&mut self) {
        if let Some(db) = &self.feedback_db {
            self.feedback_entries = db.get_all().unwrap_or_default();
        }
    }

    fn generate_batch(&mut self) {
        let names: Vec<String> = self
            .batch_input
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        if names.is_empty() {
            self.set_status("No names entered".to_string());
            return;
        }

        let dir = std::path::Path::new(&self.batch_dir);
        let _ = std::fs::create_dir_all(dir);

        let mut count = 0;
        for name in &names {
            let spec = SoundSpec {
                name: name.clone(),
                duration: 0.3,
                sample_rate: 44100,
                channels: vec![ChannelSpec::Pulse {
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
                    vibrato: None,
                    volume: 0.5,
                    pan: 0.0,
                }],
            };

            let samples = render_spec(&spec);
            let wav_path = dir.join(format!("{}.wav", name));
            if write_wav(&wav_path, &samples, 44100).is_ok() {
                if let Some(db) = &mut self.feedback_db {
                    let _ = db.add(name, &spec, Some(&wav_path.display().to_string()));
                }
                count += 1;
            }
        }

        self.feedback_dirty = true;
        self.set_status(format!("Generated {} sounds to DB", count));
    }

    fn export_dataset(&mut self) {
        if let Some(db) = &self.feedback_db {
            let path = std::path::Path::new("feedback_dataset.jsonl");
            match db.export_jsonl(path, 4) {
                Ok(count) => {
                    self.set_status(format!(
                        "Exported {} rated examples to {}",
                        count,
                        path.display()
                    ));
                }
                Err(e) => {
                    self.set_status(format!("Export error: {}", e));
                }
            }
        }
    }

    // ── Playback ──────────────────────────────────────────

    fn play_current(&mut self) {
        let samples = render_spec(&self.spec);
        self.preview_samples = downsample_for_display(&samples);
        self.start_playback(samples, self.spec.sample_rate);
    }

    fn start_playback(&mut self, samples: Vec<f32>, sample_rate: u32) {
        // Stop any previous playback first (prevents Drop from blocking)
        self.stop_playback();
        match play(&samples, sample_rate) {
            Ok(handle) => {
                self.playing = Some(Arc::new(Mutex::new(handle)));
                self.set_status(format!("Playing '{}'...", self.spec.name));
            }
            Err(e) => {
                self.set_status(format!("Playback error: {}", e));
            }
        }
    }

    fn stop_playback(&mut self) {
        if let Some(h) = self.playing.take() {
            if let Ok(mut guard) = h.lock() {
                guard.stop();
            }
        }
    }

    // ── Preview ───────────────────────────────────────────

    fn mark_dirty(&mut self) {
        self.preview_dirty = true;
    }

    fn update_preview(&mut self) {
        let samples = render_spec(&self.spec);
        self.preview_samples = downsample_for_display(&samples);
    }

    // ── File operations ───────────────────────────────────

    fn new_sound(&mut self) {
        self.undo.push(&self.spec);
        self.spec = SoundSpec {
            name: "new_sound".to_string(),
            duration: 0.2,
            sample_rate: 44100,
            channels: vec![ChannelSpec::Pulse {
                duty: 50,
                frequency: soundgen_core::FrequencyAutomation::fixed(440.0),
                envelope: None,
                filter: None,
                vibrato: None,
                volume: 0.5,
                pan: 0.0,
            }],
        };
        self.mark_dirty();
        self.set_status("New sound".to_string());
    }

    // ── Undo/Redo ─────────────────────────────────────────

    fn do_undo(&mut self) {
        if let Some(prev) = self.undo.undo(&self.spec) {
            self.spec = prev;
            self.mark_dirty();
            self.set_status("Undo".to_string());
        }
    }

    fn do_redo(&mut self) {
        if let Some(next) = self.undo.redo(&self.spec) {
            self.spec = next;
            self.mark_dirty();
            self.set_status("Redo".to_string());
        }
    }

    // ── Channels ──────────────────────────────────────────

    fn add_channel(&mut self, ch_type: ChannelType) {
        self.undo.push(&self.spec);
        match ch_type {
            ChannelType::Pulse => {
                self.spec.channels.push(ChannelSpec::Pulse {
                    duty: 50,
                    frequency: soundgen_core::FrequencyAutomation::fixed(440.0),
                    envelope: None,
                    filter: None,
                    vibrato: None,
                    volume: 0.5,
                    pan: 0.0,
                });
            }
            ChannelType::Triangle => {
                self.spec.channels.push(ChannelSpec::Triangle {
                    frequency: soundgen_core::FrequencyAutomation::fixed(220.0),
                    envelope: None,
                    filter: None,
                    vibrato: None,
                    volume: 0.4,
                    pan: 0.0,
                });
            }
            ChannelType::Noise => {
                self.spec.channels.push(ChannelSpec::Noise {
                    mode: "white".to_string(),
                    frequency: 8000.0,
                    envelope: None,
                    filter: None,
                    vibrato: None,
                    volume: 0.3,
                    pan: 0.0,
                });
            }
        }
        self.mark_dirty();
    }

    // ── Status ────────────────────────────────────────────

    fn set_status(&mut self, msg: String) {
        self.status = msg;
        self.status_time = Some(Instant::now());
    }
}

// ── Helpers ──────────────────────────────────────────────

fn set_channel_freq(mut ch: ChannelSpec, freq: f32) -> ChannelSpec {
    match &mut ch {
        ChannelSpec::Pulse { frequency, .. } => {
            frequency.start = freq;
            frequency.end = freq;
        }
        ChannelSpec::Triangle { frequency, .. } => {
            frequency.start = freq;
            frequency.end = freq;
        }
        ChannelSpec::Noise { .. } => {}
    }
    ch
}

fn set_channel_vol(mut ch: ChannelSpec, vol: f32) -> ChannelSpec {
    match &mut ch {
        ChannelSpec::Pulse { volume, .. } => *volume = vol,
        ChannelSpec::Triangle { volume, .. } => *volume = vol,
        ChannelSpec::Noise { volume, .. } => *volume = vol,
    }
    ch
}

fn downsample_for_display(samples: &[f32]) -> Vec<f32> {
    // Interleaved stereo → mono
    let mono: Vec<f32> = samples.iter().step_by(2).cloned().collect();
    let target_len = 1500usize;
    if mono.len() > target_len {
        let step = mono.len() / target_len;
        mono.iter()
            .step_by(step)
            .take(target_len)
            .cloned()
            .collect()
    } else {
        mono
    }
}

/// Load a WAV file and return interleaved stereo samples.
fn load_wav(path: &str) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("open wav: {}", e))?;
    let spec = reader.spec();
    let samples: Vec<i16> = reader.samples::<i16>().filter_map(|s| s.ok()).collect();

    let mut out = Vec::with_capacity(samples.len());
    for s in samples {
        out.push(s as f32 / 32767.0);
    }

    if spec.channels == 1 {
        let mut stereo = Vec::with_capacity(out.len() * 2);
        for s in out {
            stereo.push(s);
            stereo.push(s);
        }
        return Ok(stereo);
    }

    Ok(out)
}
