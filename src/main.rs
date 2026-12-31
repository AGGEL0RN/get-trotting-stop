#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cpu;
mod hardware;
mod safety;
mod settings;
mod update;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Get Trotting Stop",
        options,
        Box::new(|cc| Box::new(app::GtsApp::new(cc.storage))),
    )
}
