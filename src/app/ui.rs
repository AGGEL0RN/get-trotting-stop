use eframe::egui;

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.window_fill = egui::Color32::from_rgb(11, 14, 20);
    style.visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(14, 18, 27, 238);
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(11, 14, 20);
    style.visuals.faint_bg_color = egui::Color32::from_rgb(29, 34, 44);
    style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(30, 36, 47);
    style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(35, 43, 56);
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(46, 61, 82);
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(48, 105, 164);
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);
    style.visuals.widgets.active.rounding = egui::Rounding::same(8.0);
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(45, 112, 177);
    style.interaction.selectable_labels = false;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(68, 82, 105));
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.4, egui::Color32::from_rgb(105, 177, 235));
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.6, egui::Color32::from_rgb(130, 205, 255));
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 59, 77));
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(205, 216, 232));
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.1, egui::Color32::WHITE);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.1, egui::Color32::WHITE);
    style.visuals.hyperlink_color = egui::Color32::from_rgb(105, 183, 255);
    style.spacing.item_spacing = egui::vec2(9.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    ctx.set_style(style);
}

pub fn load_meter(ui: &mut egui::Ui, value: Option<f32>, animate: bool) {
    let Some(value) = value.filter(|v| v.is_finite()) else {
        ui.label(egui::RichText::new("Ожидание данных загрузки").color(egui::Color32::GRAY).size(11.0));
        return;
    };
    let value = (value / 100.0).clamp(0.0, 1.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Загрузка процессора").color(egui::Color32::from_rgb(155, 168, 187)).size(11.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(format!("{:.1}%", value * 100.0)).strong().color(egui::Color32::WHITE));
        });
    });
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 12.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(6.0), egui::Color32::from_rgb(9, 14, 23));
    painter.rect_stroke(rect, egui::Rounding::same(6.0), egui::Stroke::new(1.0, egui::Color32::from_rgb(35, 48, 65)));
    let fill_width = rect.width() * value;
    if fill_width > 0.5 {
        let filled = egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, rect.height()));
        painter.rect_filled(filled.expand(2.0), egui::Rounding::same(7.0), egui::Color32::from_rgba_unmultiplied(56, 189, 248, if animate { 34 } else { 18 }));
        let colors = [egui::Color32::from_rgb(2, 132, 199), egui::Color32::from_rgb(56, 189, 248), egui::Color32::from_rgb(125, 211, 252)];
        let segments = 36;
        for i in 0..segments {
            let a = i as f32 / segments as f32;
            let b = (i + 1) as f32 / segments as f32;
            if a >= value { break; }
            let end = b.min(value);
            let color_at = |t: f32| {
                let (left, right, local) = if t < 0.62 { (colors[0], colors[1], t / 0.62) } else { (colors[1], colors[2], (t - 0.62) / 0.38) };
                let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * local.clamp(0.0, 1.0)) as u8;
                egui::Color32::from_rgb(mix(left.r(), right.r()), mix(left.g(), right.g()), mix(left.b(), right.b()))
            };
            let x0 = rect.left() + rect.width() * a;
            let x1 = rect.left() + rect.width() * end;
            painter.rect_filled(egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1 + 0.5, rect.bottom())), egui::Rounding::same(5.0), color_at((a + end) * 0.5));
        }
    }
}

/// Paints a layered ambient background with drifting light, fine grid and floating particles.
pub fn paint_animated_background(ctx: &egui::Context, time: f64, enabled: bool, intensity: f32) {
    let screen = ctx.input(|input| input.screen_rect());
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(screen, 0.0, egui::Color32::from_rgb(11, 14, 20));
    if !enabled { return; }

    let strength = (intensity / 100.0).clamp(0.0, 1.0);
    let t = time as f32;
    let width = screen.width().max(1.0);
    let height = screen.height().max(1.0);
    let base = width.min(height);
    let phase = t * 0.11;

    // Soft, slowly drifting light fields.
    let blobs = [
        (0.13, 0.16, 0.0_f32, 0.09_f32, egui::Color32::from_rgb(35, 112, 205)),
        (0.82, 0.19, 2.0_f32, 0.08_f32, egui::Color32::from_rgb(112, 75, 205)),
        (0.56, 0.88, 4.1_f32, 0.07_f32, egui::Color32::from_rgb(20, 150, 145)),
        (0.96, 0.76, 5.2_f32, 0.06_f32, egui::Color32::from_rgb(48, 105, 175)),
        (0.34, 0.54, 1.4_f32, 0.035_f32, egui::Color32::from_rgb(35, 75, 145)),
    ];
    for (x, y, offset, radius_factor, color) in blobs {
        let drift_x = (phase + offset).sin() * width * 0.085;
        let drift_y = (phase * 0.73 + offset).cos() * height * 0.075;
        let center = egui::pos2(screen.left() + width * x + drift_x, screen.top() + height * y + drift_y);
        let pulse = 0.92 + 0.08 * (t * 0.38 + offset).sin();
        let radius = base * (0.27 + radius_factor) * pulse;
        for step in (1..=28).rev() {
            let scale = step as f32 / 28.0;
            let falloff = 1.0 - scale;
            // Polynomial falloff avoids a per-layer powf while retaining the soft glow profile.
            let alpha = ((5.0 + 31.0 * strength) * falloff * (0.65 + 0.35 * falloff)) as u8;
            painter.circle_filled(center, radius * scale,
                egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
        }
    }

    // Thin moving diagonal light bands add depth without obscuring text.
    for band in 0..3 {
        let offset = (t * (0.045 + band as f32 * 0.012) + band as f32 * 0.37).sin();
        let x = screen.left() + width * (0.18 + band as f32 * 0.31) + offset * width * 0.12;
        let alpha = (5.0 + strength * 11.0) as u8;
        painter.line_segment(
            [egui::pos2(x, screen.top()), egui::pos2(x - height * 0.34, screen.bottom())],
            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(100, 175, 245, alpha)),
        );
    }

    // A restrained field of drifting particles.
    for i in 0..22 {
        let seed = i as f32;
        let x_phase = t * (0.045 + (i % 5) as f32 * 0.009) + seed * 1.73;
        let y_phase = t * (0.035 + (i % 4) as f32 * 0.008) + seed * 2.31;
        let x = screen.left() + width * (0.04 + ((seed * 0.173).sin() * 0.5 + 0.5) * 0.92)
            + x_phase.sin() * 17.0;
        let y = screen.top() + height * (0.05 + ((seed * 0.119).cos() * 0.5 + 0.5) * 0.90)
            + y_phase.cos() * 13.0;
        let twinkle = (0.5 + 0.5 * (t * 0.9 + seed).sin()) * strength;
        let alpha = (10.0 + 95.0 * twinkle) as u8;
        let radius = 1.0 + 1.25 * twinkle;
        painter.circle_filled(egui::pos2(x, y), radius,
            egui::Color32::from_rgba_unmultiplied(130, 195, 255, alpha));
    }

    // Two faint orbital arcs around the visual center.
    let center = egui::pos2(screen.center().x, screen.center().y);
    for ring in 0..2 {
        let radius = base * (0.28 + ring as f32 * 0.12);
        let rotation = t * (0.035 + ring as f32 * 0.018) * if ring == 0 { 1.0 } else { -1.0 };
        let mut points = Vec::with_capacity(65);
        for i in 0..=64 {
            let angle = rotation + i as f32 / 64.0 * std::f32::consts::TAU;
            let wobble = 1.0 + 0.025 * (angle * 3.0 + t * 0.2).sin();
            points.push(egui::pos2(center.x + angle.cos() * radius * wobble,
                center.y + angle.sin() * radius * 0.52 * wobble));
        }
        let alpha = (5.0 + strength * 13.0) as u8;
        painter.add(egui::Shape::line(points, egui::Stroke::new(1.0,
            egui::Color32::from_rgba_unmultiplied(85, 155, 225, alpha))));
    }

    // Moving orbit sparks: each dot has a short fading tail.
    for i in 0..6 {
        let direction = if i % 2 == 0 { 1.0 } else { -1.0 };
        let radius_x = base * (0.19 + (i % 3) as f32 * 0.105);
        let radius_y = radius_x * 0.48;
        let angle = t * (0.12 + (i % 3) as f32 * 0.035) * direction
            + i as f32 * std::f32::consts::TAU / 6.0;
        let pos = egui::pos2(center.x + angle.cos() * radius_x, center.y + angle.sin() * radius_y);
        let tail_angle = angle - direction * 0.12;
        let tail = egui::pos2(
            center.x + tail_angle.cos() * radius_x,
            center.y + tail_angle.sin() * radius_y,
        );
        let alpha = (22.0 + 85.0 * strength * (0.5 + 0.5 * (t + i as f32).sin())) as u8;
        painter.line_segment(
            [tail, pos],
            egui::Stroke::new(1.4, egui::Color32::from_rgba_unmultiplied(95, 185, 255, alpha / 2)),
        );
        painter.circle_filled(
            pos,
            1.4 + strength * 1.1,
            egui::Color32::from_rgba_unmultiplied(170, 220, 255, alpha),
        );
    }

    // A very subtle scanning line moves through the background.
    let scan_y = screen.top() + (t * 13.0).rem_euclid(height.max(1.0));
    painter.line_segment(
        [egui::pos2(screen.left(), scan_y), egui::pos2(screen.right(), scan_y)],
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(95, 165, 235, (3.0 + 8.0 * strength) as u8)),
    );
}
/// Returns a visually smoothed value without changing the underlying sensor sample.
pub fn smooth_value(ctx: &egui::Context, id: egui::Id, target: f32, seconds: f32) -> f32 {
    ctx.animate_value_with_time(id, target, seconds.max(0.01))
}
