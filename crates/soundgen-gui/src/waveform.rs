//! Waveform display widget with time grid, channel colors, and RMS meter.

use egui::{Color32, FontId, Pos2, Rect, Ui, Vec2};

/// Channel type colors for waveform display.
#[allow(dead_code)]
pub fn channel_color(index: usize) -> Color32 {
    match index % 6 {
        0 => Color32::from_rgb(100, 200, 255),
        1 => Color32::from_rgb(255, 200, 100),
        2 => Color32::from_rgb(150, 255, 150),
        3 => Color32::from_rgb(255, 150, 150),
        4 => Color32::from_rgb(200, 150, 255),
        _ => Color32::from_rgb(255, 255, 150),
    }
}

/// Draw a waveform preview with time grid and labels.
///
/// - `samples`: mono samples (downsampled for display)
/// - `duration`: total duration in seconds
/// - `height`: widget height in pixels
pub fn waveform_display(ui: &mut Ui, samples: &[f32], duration: f32, height: f32) {
    let avail_w = ui.available_width();
    let size = Vec2::new(avail_w, height);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    // Inset: leave room for labels at bottom and RMS meter at right
    let label_h = 14.0;
    let meter_w = 8.0;
    let pad = 4.0;
    let wave_rect = Rect::from_min_max(
        Pos2::new(rect.left() + pad, rect.top() + pad),
        Pos2::new(rect.right() - meter_w - pad * 2.0, rect.bottom() - label_h),
    );

    // Background
    painter.rect_filled(rect, 4.0, Color32::from_rgb(18, 18, 24));

    if samples.len() < 2 {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No preview",
            FontId::proportional(14.0),
            Color32::from_rgb(80, 80, 100),
        );
        return;
    }

    // Time grid
    let grid_interval = if duration < 0.5 {
        0.05
    } else if duration < 2.0 {
        0.1
    } else if duration < 10.0 {
        0.5
    } else {
        1.0
    };
    let n_lines = (duration / grid_interval) as usize;
    for i in 0..=n_lines {
        let t = i as f32 * grid_interval;
        let x = wave_rect.left() + (t / duration) * wave_rect.width();
        let alpha = if i == 0 || i == n_lines { 50 } else { 25 };
        painter.line_segment(
            [
                Pos2::new(x, wave_rect.top()),
                Pos2::new(x, wave_rect.bottom()),
            ],
            (1.0, Color32::from_rgba_premultiplied(80, 80, 100, alpha)),
        );
        if i > 0 && i < n_lines {
            painter.text(
                Pos2::new(x, wave_rect.bottom() + 2.0),
                egui::Align2::CENTER_TOP,
                if grid_interval < 1.0 {
                    format!("{:.0}ms", t * 1000.0)
                } else {
                    format!("{:.1}s", t)
                },
                FontId::proportional(8.0),
                Color32::from_rgb(70, 70, 90),
            );
        }
    }

    // Center line
    let mid_y = wave_rect.center().y;
    painter.line_segment(
        [
            Pos2::new(wave_rect.left(), mid_y),
            Pos2::new(wave_rect.right(), mid_y),
        ],
        (1.0, Color32::from_rgba_premultiplied(60, 60, 80, 60)),
    );

    // Waveform line
    let amp = wave_rect.height() * 0.45;
    let color = Color32::from_rgb(100, 200, 255);
    let fill_color = Color32::from_rgba_premultiplied(100, 200, 255, 40);

    let points: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let x = wave_rect.left() + (i as f32 / samples.len() as f32) * wave_rect.width();
            let y = mid_y - s.clamp(-1.0, 1.0) * amp;
            Pos2::new(x, y)
        })
        .collect();

    // Fill under curve: draw vertical lines from each point to mid_y
    for p in &points {
        painter.line_segment([Pos2::new(p.x, mid_y), *p], (1.0, fill_color));
    }

    // Waveform line on top
    painter.add(egui::Shape::line(points, (1.5, color)));

    // RMS meter (right side, separate from waveform area)
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    let rms_db = 20.0 * rms.max(1e-6).log10();

    let meter_rect = Rect::from_min_size(
        Pos2::new(rect.right() - meter_w - pad, wave_rect.top()),
        Vec2::new(meter_w, wave_rect.height()),
    );
    painter.rect_filled(meter_rect, 2.0, Color32::from_rgb(30, 30, 40));

    let level = ((rms_db + 60.0) / 60.0).clamp(0.0, 1.0);
    let level_h = level * meter_rect.height();
    let level_color = if level > 0.85 {
        Color32::from_rgb(255, 80, 80)
    } else if level > 0.6 {
        Color32::from_rgb(255, 200, 80)
    } else {
        Color32::from_rgb(80, 200, 120)
    };
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(meter_rect.left(), meter_rect.bottom() - level_h),
            Vec2::new(meter_w, level_h),
        ),
        2.0,
        level_color,
    );

    // Info text (top-left, inside wave rect)
    painter.text(
        Pos2::new(wave_rect.left() + 4.0, wave_rect.top() + 2.0),
        egui::Align2::LEFT_TOP,
        format!("{:.2}s · RMS {:.1} dB", duration, rms_db),
        FontId::proportional(10.0),
        Color32::from_rgb(120, 140, 160),
    );
}

/// Draw a mini ADSR envelope shape.
pub fn adsr_visual(
    ui: &mut Ui,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    _total_dur: f32,
) {
    let width = 120.0;
    let height = 50.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    // Background
    painter.rect_filled(rect, 3.0, Color32::from_rgb(20, 20, 28));

    let pad = 3.0;
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + pad, rect.top() + pad),
        Pos2::new(rect.right() - pad, rect.bottom() - pad),
    );

    // Calculate segment boundaries
    let total = attack + decay + 0.3 + release;
    let total = total.max(0.01);
    let atk_x = inner.left() + (attack / total) * inner.width();
    let dec_x = atk_x + (decay / total) * inner.width();
    let sus_end = inner.right() - (release / total) * inner.width();

    let top = inner.top();
    let bottom = inner.bottom();
    let sustain_y = bottom - sustain * (bottom - top);

    // Envelope points
    let points = vec![
        Pos2::new(inner.left(), bottom),
        Pos2::new(atk_x, top),
        Pos2::new(dec_x, sustain_y),
        Pos2::new(sus_end, sustain_y),
        Pos2::new(inner.right(), bottom),
    ];

    // Fill: draw as a series of triangles fan from bottom-left
    let fill_color = Color32::from_rgba_premultiplied(120, 180, 255, 30);
    for w in points.windows(2) {
        let tri = vec![Pos2::new(inner.left(), bottom), w[0], w[1]];
        painter.add(egui::Shape::convex_polygon(
            tri,
            fill_color,
            (0.0, Color32::TRANSPARENT),
        ));
    }

    // Envelope line
    let color = Color32::from_rgb(120, 180, 255);
    painter.add(egui::Shape::line(points, (2.0, color)));

    // Segment labels
    let label_color = Color32::from_rgb(100, 120, 140);
    let font = FontId::proportional(8.0);
    painter.text(
        Pos2::new((inner.left() + atk_x) * 0.5, bottom + 1.0),
        egui::Align2::CENTER_TOP,
        "A",
        font.clone(),
        label_color,
    );
    painter.text(
        Pos2::new((atk_x + dec_x) * 0.5, bottom + 1.0),
        egui::Align2::CENTER_TOP,
        "D",
        font.clone(),
        label_color,
    );
    painter.text(
        Pos2::new((dec_x + sus_end) * 0.5, bottom + 1.0),
        egui::Align2::CENTER_TOP,
        "S",
        font.clone(),
        label_color,
    );
    painter.text(
        Pos2::new((sus_end + inner.right()) * 0.5, bottom + 1.0),
        egui::Align2::CENTER_TOP,
        "R",
        font,
        label_color,
    );
}
