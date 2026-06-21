//! Preset browser — list, filter, and play presets with color-coded categories.

use egui::{Color32, RichText, Ui};
use soundgen_fmt::{PresetCategory, PresetRegistry};

pub struct PresetBrowser {
    pub selected: Option<String>,
    pub filter: String,
}

impl PresetBrowser {
    pub fn new() -> Self {
        Self {
            selected: None,
            filter: String::new(),
        }
    }

    /// Draw the browser. Returns the name of a preset to play (double-click or play button).
    pub fn show(&mut self, ui: &mut Ui, registry: &PresetRegistry) -> Option<String> {
        let mut to_play = None;

        ui.heading("Presets");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.filter)
                .on_hover_text("Filter by name...");
            if !self.filter.is_empty() {
                if ui.button("✕").clicked() {
                    self.filter.clear();
                }
            }
        });

        egui::ScrollArea::vertical().show(ui, |ui| {
            let filter_lower = self.filter.to_lowercase();

            for category in [
                PresetCategory::Sfx,
                PresetCategory::Ui,
                PresetCategory::Ambient,
            ] {
                let presets: Vec<_> = registry
                    .list(Some(category))
                    .into_iter()
                    .filter(|p| p.name.to_lowercase().contains(&filter_lower))
                    .collect();

                if presets.is_empty() {
                    continue;
                }

                let cat_color = category_color(category);
                let header = format!("{} ({})", category.as_str().to_uppercase(), presets.len());

                ui.collapsing(header, |ui| {
                    for entry in &presets {
                        let is_selected = self.selected.as_deref() == Some(entry.name.as_str());

                        let bg = if is_selected {
                            Color32::from_rgb(50, 70, 110)
                        } else {
                            Color32::from_rgb(35, 35, 42)
                        };

                        let frame = egui::Frame::group(ui.style())
                            .fill(bg)
                            .stroke(egui::Stroke::new(
                                if is_selected { 2.0 } else { 0.5 },
                                if is_selected {
                                    cat_color
                                } else {
                                    Color32::from_gray(60)
                                },
                            ))
                            .inner_margin(egui::Margin::symmetric(6.0, 4.0));

                        let response = frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                // Category color dot
                                let (dot_rect, _) = ui.allocate_exact_size(
                                    egui::Vec2::new(8.0, 8.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 4.0, cat_color);

                                // Name
                                ui.label(RichText::new(&entry.name).strong());

                                // Info
                                ui.label(
                                    RichText::new(format!(
                                        "{:.2}s · {}ch",
                                        entry.spec.duration,
                                        entry.spec.channels.len()
                                    ))
                                    .small()
                                    .weak(),
                                );

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("▶").on_hover_text("Play").clicked() {
                                            to_play = Some(entry.name.clone());
                                            self.selected = Some(entry.name.clone());
                                        }
                                    },
                                );
                            });
                        });

                        let resp = response.response.interact(egui::Sense::click());
                        if resp.clicked() {
                            self.selected = Some(entry.name.clone());
                        }
                        if resp.double_clicked() {
                            to_play = Some(entry.name.clone());
                            self.selected = Some(entry.name.clone());
                        }
                    }
                });
            }
        });

        to_play
    }
}

fn category_color(cat: PresetCategory) -> Color32 {
    match cat {
        PresetCategory::Sfx => Color32::from_rgb(255, 120, 80),
        PresetCategory::Ui => Color32::from_rgb(120, 200, 255),
        PresetCategory::Ambient => Color32::from_rgb(150, 255, 150),
    }
}
