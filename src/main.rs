#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cpu;
mod hardware;
mod safety;
mod settings;
mod update;
mod privileges;

fn main() -> eframe::Result<()> {
    #[cfg(target_os = "windows")]
    if !privileges::is_elevated() && privileges::request_elevation() {
        // The elevated child process has been started by the Windows UAC broker.
        return Ok(());
    }
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Get Trotting Stop",
        options,
        Box::new(|cc| Box::new(app::GtsApp::new(cc.storage))),
    )
}
