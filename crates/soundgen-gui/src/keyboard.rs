//! Virtual piano keyboard widget for egui.
//!
//! Features:
//! - Responsive key sizing (fits available width)
//! - Octave shift (Z/X keys or ◀ ▶ buttons)
//! - QWERTY letter labels on keys
//! - Velocity slider
//! - Mouse + keyboard input

use egui::{Color32, Pos2, Rect, Sense, Ui, Vec2};

/// Convert MIDI note number to frequency.
pub fn midi_to_freq(midi: u8) -> f32 {
    440.0 * 2.0f32.powf((midi as f32 - 69.0) / 12.0)
}

/// Is this MIDI note a black key?
fn is_black_key(midi: u8) -> bool {
    let n = midi % 12;
    n == 1 || n == 3 || n == 6 || n == 8 || n == 10
}

/// QWERTY-to-semitone mapping (relative to start_note).
const QWERTY_MAP: &[(egui::Key, &str, u8)] = &[
    (egui::Key::A, "A", 0),
    (egui::Key::W, "W", 1),
    (egui::Key::S, "S", 2),
    (egui::Key::E, "E", 3),
    (egui::Key::D, "D", 4),
    (egui::Key::F, "F", 5),
    (egui::Key::T, "T", 6),
    (egui::Key::G, "G", 7),
    (egui::Key::Y, "Y", 8),
    (egui::Key::H, "H", 9),
    (egui::Key::U, "U", 10),
    (egui::Key::J, "J", 11),
    (egui::Key::K, "K", 12),
    (egui::Key::O, "O", 13),
    (egui::Key::L, "L", 14),
];

/// Piano keyboard widget.
pub struct Keyboard {
    /// Lowest MIDI note (changes with octave shift)
    pub start_note: u8,
    /// Number of octaves to display
    pub octaves: usize,
    /// Currently pressed notes (MIDI numbers)
    pub pressed: std::collections::HashSet<u8>,
    /// Velocity (0-127)
    pub velocity: u8,
    /// Responsive key width (computed each frame)
    key_w: f32,
    /// White key height
    key_h: f32,
    /// Black key width
    black_key_w: f32,
    /// Black key height
    black_key_h: f32,
}

impl Keyboard {
    pub fn new(start_note: u8, octaves: usize) -> Self {
        Self {
            start_note,
            octaves,
            pressed: std::collections::HashSet::new(),
            velocity: 100,
            key_w: 28.0,
            key_h: 90.0,
            black_key_w: 18.0,
            black_key_h: 56.0,
        }
    }

    /// Shift octave down.
    pub fn octave_down(&mut self) {
        if self.start_note >= 12 {
            self.start_note -= 12;
        }
    }

    /// Shift octave up.
    pub fn octave_up(&mut self) {
        if self.start_note + 12 * self.octaves as u8 <= 120 {
            self.start_note += 12;
        }
    }

    /// Get the current octave range label (e.g., "C4–C6").
    pub fn range_label(&self) -> String {
        let bottom = self.start_note;
        let top = self.start_note + 12 * self.octaves as u8;
        format!("{}–{}", note_name(bottom), note_name(top))
    }

    /// Draw the keyboard and handle input.
    /// Returns (newly_pressed, newly_released, velocity).
    pub fn show(&mut self, ui: &mut Ui) -> (Vec<u8>, Vec<u8>, u8) {
        let mut new_presses = Vec::new();
        let mut new_releases = Vec::new();

        // Octave shift controls + velocity
        ui.horizontal(|ui| {
            if ui.button("◀").on_hover_text("Octave down (Z)").clicked() {
                self.octave_down();
            }
            ui.label(
                egui::RichText::new(self.range_label())
                    .strong()
                    .color(Color32::from_rgb(140, 180, 255)),
            );
            if ui.button("▶").on_hover_text("Octave up (X)").clicked() {
                self.octave_up();
            }
            ui.separator();
            ui.label("Vel:");
            ui.add(
                egui::Slider::new(&mut self.velocity, 1..=127)
                    .clamp_to_range(true)
                    .text(""),
            )
            .on_hover_text("Velocity (loudness)");
        });

        // Compute responsive key width
        let num_white_keys = self.octaves * 7 + 1;
        let avail_w = ui.available_width().min(num_white_keys as f32 * 40.0);
        self.key_w = (avail_w / num_white_keys as f32).clamp(16.0, 40.0);
        self.black_key_w = self.key_w * 0.6;
        self.key_h = 90.0;
        self.black_key_h = 56.0;

        let total_w = num_white_keys as f32 * self.key_w;
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(total_w, self.key_h), Sense::click_and_drag());

        let painter = ui.painter_at(rect);

        // Collect all notes to draw
        let mut notes: Vec<u8> = Vec::new();
        let mut white_count = 0u32;
        let mut midi = self.start_note;
        for _ in 0..(num_white_keys * 2) {
            if midi > 127 {
                break;
            }
            notes.push(midi);
            if !is_black_key(midi) {
                white_count += 1;
            }
            if white_count >= num_white_keys as u32 {
                break;
            }
            midi += 1;
        }

        // Draw white keys
        let mut white_x = rect.left();
        let mut white_key_positions: Vec<(u8, Rect, &str)> = Vec::new();
        for &note in &notes {
            if is_black_key(note) {
                continue;
            }
            let key_rect = Rect::from_min_size(
                Pos2::new(white_x, rect.top()),
                Vec2::new(self.key_w, self.key_h),
            );
            let is_pressed = self.pressed.contains(&note);
            let color = if is_pressed {
                Color32::from_rgb(100, 160, 255)
            } else {
                Color32::from_rgb(235, 235, 240)
            };
            painter.rect_filled(key_rect, 3.0, color);
            painter.rect_stroke(key_rect, 3.0, (1.0, Color32::from_rgb(60, 60, 70)));

            // C note labels
            if note % 12 == 0 {
                painter.text(
                    Pos2::new(white_x + self.key_w * 0.5, rect.bottom() - 14.0),
                    egui::Align2::CENTER_CENTER,
                    note_name(note),
                    egui::FontId::proportional(11.0),
                    Color32::from_rgb(100, 100, 120),
                );
            }

            // QWERTY label
            if let Some(label) = qwerty_label_for_note(note, self.start_note) {
                painter.text(
                    Pos2::new(white_x + self.key_w * 0.5, rect.bottom() - 28.0),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(9.0),
                    Color32::from_rgba_premultiplied(120, 120, 140, 100),
                );
            }

            white_key_positions.push((note, key_rect, ""));
            white_x += self.key_w;
        }

        // Draw black keys (on top)
        let mut white_x = rect.left();
        let mut black_key_positions: Vec<(u8, Rect)> = Vec::new();
        for &note in &notes {
            if is_black_key(note) {
                let black_x = white_x - self.black_key_w * 0.5;
                let key_rect = Rect::from_min_size(
                    Pos2::new(black_x, rect.top()),
                    Vec2::new(self.black_key_w, self.black_key_h),
                );
                let is_pressed = self.pressed.contains(&note);
                let color = if is_pressed {
                    Color32::from_rgb(70, 100, 200)
                } else {
                    Color32::from_rgb(35, 35, 42)
                };
                painter.rect_filled(key_rect, 2.0, color);
                painter.rect_stroke(key_rect, 2.0, (1.0, Color32::from_rgb(80, 80, 90)));

                // QWERTY label on black key
                if let Some(label) = qwerty_label_for_note(note, self.start_note) {
                    painter.text(
                        Pos2::new(
                            black_x + self.black_key_w * 0.5,
                            rect.top() + self.black_key_h - 14.0,
                        ),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(8.0),
                        Color32::from_rgba_premultiplied(180, 180, 200, 120),
                    );
                }

                black_key_positions.push((note, key_rect));
            } else {
                white_x += self.key_w;
            }
        }

        // Handle mouse input
        let mouse_pos = ui.input(|i| i.pointer.hover_pos());
        let mouse_down = ui.input(|i| i.pointer.primary_down());
        let mouse_released = ui.input(|i| i.pointer.primary_released());

        if let Some(pos) = mouse_pos {
            if mouse_down || mouse_released {
                // Check black keys first (on top)
                let mut hit_note: Option<u8> = None;
                for (note, kr) in &black_key_positions {
                    if kr.contains(pos) {
                        hit_note = Some(*note);
                        break;
                    }
                }
                if hit_note.is_none() {
                    for (note, kr, _) in &white_key_positions {
                        if kr.contains(pos) {
                            hit_note = Some(*note);
                            break;
                        }
                    }
                }

                if let Some(note) = hit_note {
                    if mouse_down && !self.pressed.contains(&note) {
                        self.pressed.insert(note);
                        new_presses.push(note);
                    }
                }

                if mouse_released {
                    let released: Vec<u8> = self.pressed.iter().copied().collect();
                    for n in released {
                        self.pressed.remove(&n);
                        new_releases.push(n);
                    }
                }
            }
        }

        // Handle QWERTY keyboard input
        for (key, _label, semitone) in QWERTY_MAP {
            let midi = self.start_note + semitone;
            let pressed_now = ui.input(|i| i.key_down(*key));
            let was_pressed = self.pressed.contains(&midi);

            if pressed_now && !was_pressed {
                self.pressed.insert(midi);
                new_presses.push(midi);
            } else if !pressed_now && was_pressed {
                self.pressed.remove(&midi);
                new_releases.push(midi);
            }
        }

        // Handle octave shift keys (Z / X)
        if ui.input(|i| i.key_pressed(egui::Key::Z)) {
            self.octave_down();
        }
        if ui.input(|i| i.key_pressed(egui::Key::X)) {
            self.octave_up();
        }

        (new_presses, new_releases, self.velocity)
    }
}

/// Get the QWERTY letter label for a given MIDI note (if mapped).
fn qwerty_label_for_note(note: u8, start_note: u8) -> Option<&'static str> {
    let semitone = note - start_note;
    QWERTY_MAP
        .iter()
        .find(|(_, _, s)| *s == semitone)
        .map(|(_, label, _)| *label)
}

/// Get note name (e.g., "C4", "A#3").
fn note_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = midi / 12 - 1;
    let note = midi % 12;
    format!("{}{}", NAMES[note as usize], octave)
}
