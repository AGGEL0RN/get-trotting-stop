use eframe::egui;

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.window_fill = egui::Color32::from_rgb(25, 29, 38);
    style.visuals.panel_fill = egui::Color32::from_rgb(20, 24, 32);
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
