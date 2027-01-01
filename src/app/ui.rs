use eframe::egui;

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.window_fill = egui::Color32::from_rgb(25, 29, 38);
    style.visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(20, 24, 32, 226);
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(14, 17, 24);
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
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(42, 61, 83);
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(47, 105, 165);
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(53, 65, 82));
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
    let bar = egui::ProgressBar::new(value)
        .desired_height(9.0)
        .fill(egui::Color32::from_rgb(70, 165, 225))
        .animate(animate);
    ui.add(bar);
}

/// Paints a low-contrast, slowly moving ambient background behind the application.
pub fn paint_animated_background(ctx: &egui::Context, time: f64, enabled: bool, intensity: f32) {
    let screen = ctx.input(|input| input.screen_rect());
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(screen, 0.0, egui::Color32::from_rgb(15, 19, 28));
    if !enabled { return; }
    let strength = (intensity / 100.0).clamp(0.0, 1.0);
    let phase = time as f32 * 0.10;
    let width = screen.width().max(1.0);
    let height = screen.height().max(1.0);
    let blobs = [
        (0.18, 0.22, 0.0_f32, egui::Color32::from_rgba_unmultiplied(35, 91, 150, (25.0 + 34.0 * strength) as u8)),
        (0.78, 0.30, 2.1_f32, egui::Color32::from_rgba_unmultiplied(65, 54, 133, (18.0 + 28.0 * strength) as u8)),
        (0.52, 0.88, 4.2_f32, egui::Color32::from_rgba_unmultiplied(24, 112, 111, (15.0 + 24.0 * strength) as u8)),
    ];
    for (x, y, offset, color) in blobs {
        let drift_x = (phase + offset).sin() * width * 0.055;
        let drift_y = (phase * 0.8 + offset).cos() * height * 0.045;
        let center = egui::pos2(screen.left() + width * x + drift_x, screen.top() + height * y + drift_y);
        let radius = width.min(height) * 0.42;
        for step in (1..=12).rev() {
            let scale = step as f32 / 12.0;
            let alpha = (color.a() as f32 * (1.0 - scale) * 0.22) as u8;
            painter.circle_filled(center, radius * scale, egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
        }
    }
}

/// Returns a visually smoothed value without changing the underlying sensor sample.
pub fn smooth_value(ctx: &egui::Context, id: egui::Id, target: f32, seconds: f32) -> f32 {
    ctx.animate_value_with_time(id, target, seconds.max(0.01))
}
