use std::time::Duration;

use eframe::egui;
use crate::hardware::{HardwareBackend, MetricSource};
use crate::update::{UpdateChecker, UpdateInfo};

#[cfg(target_os = "windows")]
use crate::hardware::windows::WindowsBackend;
#[cfg(target_os = "linux")]
use crate::hardware::linux::LinuxBackend;

pub struct GtsApp {
    backend: Box<dyn HardwareBackend>,
    cpu_name: String,
    vendor_name: String,
    logical_threads: usize,
    last_snapshot: Option<crate::hardware::CpuSnapshot>,
    last_error: Option<String>,
    update_checker: UpdateChecker,
    update_dialog_dismissed: bool,
}

impl GtsApp {
    pub fn new() -> Self {
        #[cfg(target_os = "windows")]
        let backend: Box<dyn HardwareBackend> = Box::new(WindowsBackend::new());
        #[cfg(target_os = "linux")]
        let backend: Box<dyn HardwareBackend> = Box::new(LinuxBackend::new());
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        compile_error!("GTS currently supports Windows and Linux targets only");

        let (cpu_name, vendor_name, logical_threads) = match backend.detect_cpu() {
            Ok(info) => (
                info.model,
                match info.vendor {
                    crate::hardware::CpuVendor::Intel => "Intel".to_string(),
                    crate::hardware::CpuVendor::Amd => "AMD".to_string(),
                    crate::hardware::CpuVendor::Unknown(value) => value,
                },
                info.logical_threads,
            ),
            Err(_) => ("Не удалось определить CPU".to_string(), "Unknown".to_string(), 0),
        };
        Self {
            backend, cpu_name, vendor_name, logical_threads,
            last_snapshot: None, last_error: None,
            update_checker: UpdateChecker::new(),
            update_dialog_dismissed: false,
        }
    }
}

impl Default for GtsApp { fn default() -> Self { Self::new() } }

impl eframe::App for GtsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_secs(1));
        self.update_checker.start(ctx);
        self.update_checker.poll();

        match self.backend.read_snapshot() {
            Ok(snapshot) => { self.last_snapshot = Some(snapshot); self.last_error = None; }
            Err(error) => self.last_error = Some(error.to_string()),
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Get Trotting Stop");
            ui.label("Hardware Abstraction Layer 0.2");
            ui.separator();
            ui.heading("Процессор");
            ui.label(format!("Модель: {}", self.cpu_name));
            ui.label(format!("Производитель: {}", self.vendor_name));
            ui.label(format!("Логических потоков: {}", self.logical_threads));
            ui.separator();
            ui.heading("Мониторинг");
            if let Some(snapshot) = &self.last_snapshot {
                if let Some(mhz) = snapshot.frequency_mhz {
                    ui.label(format!("Частота CPU 0: {mhz} MHz"));
                    match snapshot.frequency_source {
                        Some(MetricSource::CpuFreqHardware) => ui.small("Источник: аппаратное значение CPUFreq"),
                        Some(MetricSource::CpuFreqScaling) => ui.small("Источник: scaling governor; значение может отличаться от мгновенной частоты"),
                        _ => ui.small("Источник частоты не определён"),
                    };
                } else { ui.label("Частота CPU: недоступна через текущий backend"); }

                if let Some(load) = snapshot.load_percent {
                    ui.label(format!("Загрузка CPU: {load:.1}%"));
                } else { ui.label("Загрузка CPU: собираем первый интервал измерения..."); }

                if let Some(temp) = snapshot.temperature_c {
                    ui.label(format!("Температура CPU: {temp:.1} °C"));
                } else { ui.label("Температура CPU: датчик не обнаружен"); }

                if !snapshot.cores.is_empty() {
                    ui.separator();
                    ui.label("Логические процессоры");
                    for core in &snapshot.cores {
                        let frequency = core.frequency_mhz.map(|v| format!("{v} MHz")).unwrap_or_else(|| "н/д".into());
                        let load = core.load_percent.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "сбор...".into());
                        ui.label(format!("CPU {}: {} | загрузка {}", core.logical_id, frequency, load));
                    }
                }
            }
            if let Some(error) = &self.last_error {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Ошибка мониторинга: {error}"));
            }
            ui.separator();
            ui.small("Режим только чтения. Управление частотой, напряжением и лимитами мощности отключено.");
            if let Some(error) = self.update_checker.error() {
                ui.small(format!("Проверка обновлений: {error}"));
            }
        });

        if let Some(info) = self.update_checker.info() {
            if !self.update_dialog_dismissed {
                self.show_update_dialog(ctx, &info);
            }
        }
    }
}

impl GtsApp {
    fn show_update_dialog(&mut self, ctx: &egui::Context, info: &UpdateInfo) {
        let mut open = true;
        let mut dismiss = false;
        egui::Window::new("Доступно обновление Get Trotting Stop")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.heading(format!("Новая версия: {}", info.version));
                ui.label(format!("Установленная версия: {}", env!("CARGO_PKG_VERSION")));
                ui.separator();
                ui.heading("Что нового");
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    ui.label(&info.notes);
                });
                ui.separator();
                ui.hyperlink_to("Открыть страницу релиза", &info.release_url);
                #[cfg(target_os = "windows")]
                if let Some(url) = &info.windows_download {
                    ui.hyperlink_to("Скачать GTS для Windows x64", url);
                }
                #[cfg(target_os = "linux")]
                if let Some(url) = &info.linux_download {
                    ui.hyperlink_to("Скачать GTS для Linux x64", url);
                }
                ui.add_space(8.0);
                if ui.button("Позже").clicked() { dismiss = true; }
            });
        if !open || dismiss { self.update_dialog_dismissed = true; }
    }
}
