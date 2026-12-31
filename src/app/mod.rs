use eframe::egui;

#[derive(Default)]
pub struct GtsApp {
    status: String,
}

impl eframe::App for GtsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Get Trotting Stop");
            ui.label("CPU monitoring and control framework");
            ui.separator();
            ui.label("Hardware control is not connected yet.");
            if self.status.is_empty() {
                self.status = "HAL scaffold initialized".to_string();
            }
            ui.label(&self.status);
        });
    }
}
