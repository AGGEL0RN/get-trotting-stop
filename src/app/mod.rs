use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

mod ui;

use eframe::egui;
use serde::{Deserialize, Serialize};
use crate::hardware::{HardwareBackend, MetricSource};
use crate::update::{UpdateChecker, UpdateInfo};
fn animated_switch(ui: &mut egui::Ui, label: &str, value: &mut bool) {
 let (active_text, inactive_text) = match label {
     "Плавные анимации интерфейса" => ("Плавные переходы между страницами и появление элементов включены.", "Переходы отображаются без дополнительной анимации."),
     "Бегущая подсветка кнопок и карточек" => ("При наведении и активности элементов показывается мягкая голубая подсветка.", "Динамическая подсветка кнопок и карточек отключена."),
     "Анимированный многослойный фон" => ("Фоновые слои и декоративные движения анимируются.", "Фон остаётся статичным, без фоновых анимаций."),
     "Запускать GTS вместе с Windows" => ("GTS будет запускаться автоматически при входе в Windows.", "Автоматический запуск GTS при входе в Windows отключён."),
     _ => ("Параметр включён и применяется.", "Параметр выключен и не применяется."),
 };
 ui.horizontal(|ui| {
     ui.label(label);
     ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
         let (r, response) = ui.allocate_exact_size(egui::vec2(46.0, 24.0), egui::Sense::click());
         status_tooltip(&response, label, *value, active_text, inactive_text);
         if response.clicked() { *value = !*value; }
         let t = ui.ctx().animate_bool(response.id, *value);
         let off = egui::Color32::from_rgb(63, 70, 83);
         let on = egui::Color32::from_rgb(40, 175, 105);
         let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
         let color = egui::Color32::from_rgb(mix(off.r(), on.r()), mix(off.g(), on.g()), mix(off.b(), on.b()));
         ui.painter().rect_filled(r, egui::Rounding::same(12.0), color);
         let x = egui::lerp((r.left() + 12.0)..=(r.right() - 12.0), t);
         ui.painter().circle_filled(egui::pos2(x, r.center().y), 9.0, egui::Color32::WHITE);
     });
 });
}

fn status_tooltip(response: &egui::Response, title: &str, enabled: bool, active_text: &str, inactive_text: &str) {
    response.clone().on_hover_ui(|ui| {
        ui.set_max_width(280.0);
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(22, 27, 38))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(42, 52, 71)))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (label, color) = if enabled {
                            ("ВКЛ", egui::Color32::from_rgb(48, 170, 125))
                        } else {
                            ("ВЫКЛ", egui::Color32::from_rgb(190, 105, 85))
                        };
                        egui::Frame::none().fill(color.linear_multiply(0.22))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                            .show(ui, |ui| { ui.label(egui::RichText::new(label).size(9.0).strong().color(color)); });
                    });
                });
                ui.add_space(4.0);
                ui.label(if enabled { active_text } else { inactive_text });
            });
    });
}

fn draw_cpu_chip(ui: &mut egui::Ui, time: f32, animate: bool, _load: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(58.0, 58.0), egui::Sense::hover());
    let p = ui.painter();
    let snap = |v: f32| (v * 2.0).round() * 0.5;
    let center = egui::pos2(snap(rect.center().x), snap(rect.center().y));
    let point = |x: f32, y: f32| egui::pos2(snap(center.x + x), snap(center.y + y));
    let cyan = egui::Color32::from_rgb(56, 189, 248);

    // Even, time-driven orbit. Its radius and brightness never depend on CPU load.
    if animate {
        let radius = 25.0;
        p.circle_stroke(center, radius, egui::Stroke::new(1.0, egui::Color32::from_rgb(39, 86, 126)));
        p.circle_stroke(center, 28.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(27, 52, 78)));
        for dot in 0..8 {
            let angle = time * 0.65 + dot as f32 * std::f32::consts::TAU / 8.0;
            let pos = point(angle.cos() * radius, angle.sin() * radius);
            p.circle_filled(pos, 1.4, egui::Color32::from_rgb(130, 195, 255));
        }
    }

    let board = egui::Rect::from_center_size(center, egui::vec2(34.0, 34.0));
    p.rect_filled(board.expand(1.0), egui::Rounding::same(5.0), egui::Color32::from_rgb(5, 13, 24));
    p.rect_filled(board, egui::Rounding::same(4.0), egui::Color32::from_rgb(17, 35, 55));
    p.rect_stroke(board, egui::Rounding::same(4.0), egui::Stroke::new(1.0, egui::Color32::from_rgb(65, 111, 145)));

    // Identical contacts, mirrored on all four sides with a constant pitch.
    let contact = egui::Color32::from_rgb(194, 157, 91);
    for i in 0..5 {
        let offset = -8.0 + i as f32 * 4.0;
        p.line_segment([point(offset, -18.0), point(offset, -16.5)], egui::Stroke::new(1.2, contact));
        p.line_segment([point(offset, 16.5), point(offset, 18.0)], egui::Stroke::new(1.2, contact));
        p.line_segment([point(-18.0, offset), point(-16.5, offset)], egui::Stroke::new(1.2, contact));
        p.line_segment([point(16.5, offset), point(18.0, offset)], egui::Stroke::new(1.2, contact));
    }

    let lid = egui::Rect::from_center_size(center, egui::vec2(25.0, 25.0));
    p.rect_filled(lid.expand(1.0), egui::Rounding::same(3.0), egui::Color32::from_rgb(7, 14, 23));
    p.rect_filled(lid, egui::Rounding::same(3.0), egui::Color32::from_rgb(78, 96, 114));
    p.rect_filled(lid.shrink(1.5), egui::Rounding::same(2.0), egui::Color32::from_rgb(43, 58, 74));
    p.rect_stroke(lid, egui::Rounding::same(3.0), egui::Stroke::new(1.0, egui::Color32::from_rgb(161, 185, 204)));

    let die = egui::Rect::from_center_size(center, egui::vec2(11.0, 11.0));
    p.rect_filled(die, egui::Rounding::same(1.5), egui::Color32::from_rgb(8, 30, 48));
    for offset in [-3.0, 0.0, 3.0] {
        p.line_segment([point(-5.0, offset), point(-2.5, offset)], egui::Stroke::new(0.7, cyan));
        p.line_segment([point(2.5, offset), point(5.0, offset)], egui::Stroke::new(0.7, cyan));
        p.line_segment([point(offset, -5.0), point(offset, -2.5)], egui::Stroke::new(0.7, cyan));
        p.line_segment([point(offset, 2.5), point(offset, 5.0)], egui::Stroke::new(0.7, cyan));
    }
    let core = egui::Rect::from_center_size(center, egui::vec2(5.0, 5.0));
    p.rect_filled(core, egui::Rounding::same(1.0), egui::Color32::from_rgb(56, 189, 248));
    p.rect_stroke(core, egui::Rounding::same(1.0), egui::Stroke::new(0.8, egui::Color32::from_rgb(190, 235, 255)));
}

fn paint_running_border(ui: &egui::Ui, rect: egui::Rect, phase: f32, intensity: f32) {
    // Follow the same rounded geometry as the navigation button instead of
    // drawing a sharp rectangular track around its rounded corners.
    let radius = 8.5_f32.min(rect.width() * 0.25).min(rect.height() * 0.45);
    let corners = [
        (egui::pos2(rect.right() - radius, rect.top() + radius), -std::f32::consts::FRAC_PI_2),
        (egui::pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (egui::pos2(rect.left() + radius, rect.bottom() - radius), std::f32::consts::FRAC_PI_2),
        (egui::pos2(rect.left() + radius, rect.top() + radius), std::f32::consts::PI),
    ];
    let mut path = Vec::with_capacity(52);
    for (center, start_angle) in corners {
        for step in 0..=12 {
            let angle = start_angle + std::f32::consts::FRAC_PI_2 * step as f32 / 12.0;
            path.push(center + egui::vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    let mut lengths = Vec::with_capacity(path.len());
    lengths.push(0.0);
    for i in 1..path.len() {
        lengths.push(lengths[i - 1] + path[i].distance(path[i - 1]));
    }
    let perimeter = *lengths.last().unwrap_or(&1.0);
    if perimeter <= 0.0 { return; }
    let point_at = |distance: f32| {
        let d = distance.rem_euclid(perimeter);
        let index = lengths.partition_point(|value| *value < d).clamp(1, path.len() - 1);
        let segment = (lengths[index] - lengths[index - 1]).max(0.001);
        let t = (d - lengths[index - 1]) / segment;
        path[index - 1].lerp(path[index], t)
    };
    let start = phase * perimeter;
    let length = perimeter * 0.23;
    let mut trail = Vec::with_capacity(37);
    for i in 0..=36 {
        trail.push(point_at(start + length * i as f32 / 36.0));
    }
    let strength = (intensity / 100.0).clamp(0.1, 1.0);
    let alpha = (55.0 + 150.0 * strength) as u8;
    let painter = ui.painter();
    painter.add(egui::Shape::line(
        trail.clone(),
        egui::Stroke::new(5.0, egui::Color32::from_rgba_unmultiplied(45, 145, 255, (alpha as f32 * 0.16) as u8)),
    ));
    painter.add(egui::Shape::line(
        trail,
        egui::Stroke::new(1.8, egui::Color32::from_rgba_unmultiplied(105, 205, 255, alpha)),
    ));
    let head = point_at(start + length);
    painter.circle_filled(head, 5.0, egui::Color32::from_rgba_unmultiplied(55, 165, 255, (alpha as f32 * 0.18) as u8));
    painter.circle_filled(head, 2.1, egui::Color32::from_rgba_unmultiplied(185, 230, 255, alpha));
}


#[cfg(target_os = "windows")]
use crate::hardware::windows::WindowsBackend;
#[cfg(target_os = "linux")]
use crate::hardware::linux::LinuxBackend;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppProfile {
    name: String,
    refresh_interval_ms: u64,
    #[serde(default)] animations_enabled: bool,
    #[serde(default)] glow_enabled: bool,
    #[serde(default)] background_enabled: bool,
    #[serde(default = "default_animation_intensity")] animation_intensity: f32,
    #[serde(default)] cpu_min_khz: Option<u64>,
    #[serde(default)] cpu_max_khz: Option<u64>,
}
fn default_animation_intensity() -> f32 { 70.0 }

impl AppProfile {
    fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && (100..=5000).contains(&self.refresh_interval_ms) && self.refresh_interval_ms % 100 == 0
    }
}

fn sanitize_profiles(profiles: Vec<AppProfile>) -> Vec<AppProfile> {
    profiles.into_iter().filter(AppProfile::is_valid).collect()
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn profile_round_trip_preserves_settings() {
        let profile = AppProfile {
            name: "Balanced".to_string(),
            refresh_interval_ms: 1000,
            animations_enabled: true,
            glow_enabled: true,
            background_enabled: true,
            animation_intensity: 70.0,
            cpu_min_khz: None,
            cpu_max_khz: None,
        };
        let encoded = serde_json::to_string(&profile).expect("profile should serialize");
        let decoded: AppProfile = serde_json::from_str(&encoded).expect("profile should deserialize");
        assert_eq!(decoded.name, profile.name);
        assert_eq!(decoded.refresh_interval_ms, profile.refresh_interval_ms);
        assert!(decoded.is_valid());
    }

    #[test]
    fn invalid_profiles_are_filtered_out() {
        let profiles = vec![
            AppProfile { name: "Valid".to_string(), refresh_interval_ms: 500, animations_enabled: true, glow_enabled: true, background_enabled: true, animation_intensity: 70.0, cpu_min_khz: None, cpu_max_khz: None },
            AppProfile { name: "Invalid interval".to_string(), refresh_interval_ms: 0, animations_enabled: true, glow_enabled: true, background_enabled: true, animation_intensity: 70.0, cpu_min_khz: None, cpu_max_khz: None },
            AppProfile { name: "   ".to_string(), refresh_interval_ms: 1000, animations_enabled: true, glow_enabled: true, background_enabled: true, animation_intensity: 70.0, cpu_min_khz: None, cpu_max_khz: None },
        ];
        let sanitized = sanitize_profiles(profiles);
        assert_eq!(sanitized.len(), 1);
        assert_eq!(sanitized[0].name, "Valid");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Monitoring,
    CpuControl,
    Profiles,
    Settings,
}

pub struct GtsApp {
    backend: Box<dyn HardwareBackend>,
    cpu_name: String,
    vendor_name: String,
    logical_threads: usize,
    physical_cores: Option<usize>,
    last_snapshot: Option<crate::hardware::CpuSnapshot>,
    last_error: Option<String>,
    last_sample_at: Instant,
    refresh_interval_ms: u64,
    profiles: Vec<AppProfile>,
    profile_name_input: String,
    active_profile: Option<String>,
    control_min_khz: u64,
    control_max_khz: u64,
    control_min_input: String,
    control_max_input: String,
    control_status: Option<String>,
    update_checker: UpdateChecker,
    update_dialog_dismissed: bool,
    update_install_tx: mpsc::Sender<Result<(), String>>,
    update_install_rx: mpsc::Receiver<Result<(), String>>,
    update_installing: bool,
    update_install_status: Option<String>,
    page: Page,
    page_transition_at: Instant,
    animations_enabled: bool,
    glow_enabled: bool,
    background_enabled: bool,
    autostart_enabled: bool,
    animation_intensity: f32,
    load_history: VecDeque<f32>,
}

impl GtsApp {
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        #[cfg(target_os = "windows")]
        let backend: Box<dyn HardwareBackend> = Box::new(WindowsBackend::new());
        #[cfg(target_os = "linux")]
        let backend: Box<dyn HardwareBackend> = Box::new(LinuxBackend::new());
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        compile_error!("GTS currently supports Windows and Linux targets only");

        let (cpu_name, vendor_name, logical_threads, physical_cores) = match backend.detect_cpu() {
            Ok(info) => (
                info.model,
                match info.vendor {
                    crate::hardware::CpuVendor::Intel => "Intel".to_string(),
                    crate::hardware::CpuVendor::Amd => "AMD".to_string(),
                    crate::hardware::CpuVendor::Unknown(value) => value,
                },
                info.logical_threads,
                info.physical_cores,
            ),
            Err(_) => ("Не удалось определить CPU".to_string(), "Unknown".to_string(), 0, None),
        };

        let profiles = storage.and_then(|s| s.get_string("gts_profiles"))
            .and_then(|json| serde_json::from_str::<Vec<AppProfile>>(&json).ok())
            .map(sanitize_profiles)
            .unwrap_or_default();
        let active_profile = storage.and_then(|s| s.get_string("gts_active_profile"))
            .filter(|name| profiles.iter().any(|profile| &profile.name == name));
        let startup_profile = active_profile.as_ref()
            .and_then(|name| profiles.iter().find(|profile| &profile.name == name));
        let refresh_interval_ms = startup_profile.map(|profile| profile.refresh_interval_ms)
            .or_else(|| storage.and_then(|s| s.get_string("gts_refresh_interval_ms"))
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| (100..=5000).contains(v) && v % 100 == 0))
            .unwrap_or(1000);
        let animations_enabled = startup_profile.map(|profile| profile.animations_enabled)
            .or_else(|| storage.and_then(|s| s.get_string("gts_animations_enabled")).map(|v| v != "false"))
            .unwrap_or(true);
        let glow_enabled = startup_profile.map(|profile| profile.glow_enabled)
            .or_else(|| storage.and_then(|s| s.get_string("gts_glow_enabled")).map(|v| v != "false"))
            .unwrap_or(true);
        let background_enabled = startup_profile.map(|profile| profile.background_enabled)
            .or_else(|| storage.and_then(|s| s.get_string("gts_background_enabled")).map(|v| v != "false"))
            .unwrap_or(true);
        let animation_intensity = startup_profile.map(|profile| profile.animation_intensity.clamp(10.0, 100.0))
            .or_else(|| storage.and_then(|s| s.get_string("gts_animation_intensity"))
                .and_then(|v| v.parse::<f32>().ok()))
            .unwrap_or(70.0);

        let startup_control_status = active_profile.as_ref()
            .and_then(|name| profiles.iter().find(|profile| &profile.name == name))
            .and_then(|profile| match (profile.cpu_min_khz, profile.cpu_max_khz) {
                (Some(min), Some(max)) if backend.platform() == crate::hardware::Platform::Windows && min != 0 && max <= 100 =>
                    Some("Сохранённый профиль использует старые проценты CPU; они не применены как MHz.".to_string()),
                (Some(min), Some(max)) => Some(match backend.set_frequency_limits(min, max) {
                    Ok(()) => "Ограничения CPU из активного профиля восстановлены.".to_string(),
                    Err(error) => format!("Активный профиль загружен, но ограничения CPU не применены: {error}"),
                }),
                _ => None,
            });
        let initial_limits = backend.read_frequency_limits().ok().flatten();
        let (update_install_tx, update_install_rx) = mpsc::channel();

        Self {
            backend,
            cpu_name,
            vendor_name,
            logical_threads,
            physical_cores,
            last_snapshot: None,
            last_error: None,
            // Force an initial sample; subsequent reads are limited to one per second.
            last_sample_at: Instant::now() - Duration::from_secs(1),
            refresh_interval_ms,
            profiles,
            profile_name_input: String::new(),
            active_profile,
            control_min_khz: initial_limits.map(|v| v.min_khz).unwrap_or(0),
            control_max_khz: initial_limits.map(|v| v.max_khz).unwrap_or(0),
            control_min_input: initial_limits.map(|v| if v.unit == crate::hardware::ControlUnit::Kilohertz { (v.min_khz / 1000).to_string() } else { v.min_khz.to_string() }).unwrap_or_default(),
            control_max_input: initial_limits.map(|v| if v.unit == crate::hardware::ControlUnit::Kilohertz { (v.max_khz / 1000).to_string() } else { v.max_khz.to_string() }).unwrap_or_default(),
            control_status: startup_control_status,
            update_checker: UpdateChecker::new(),
            update_dialog_dismissed: false,
            update_install_tx,
            update_install_rx,
            update_installing: false,
            update_install_status: None,
            page: Page::Home,
            page_transition_at: Instant::now() - Duration::from_millis(250),
            animations_enabled,
            glow_enabled,
            background_enabled,
            autostart_enabled: storage.and_then(|s| s.get_string("gts_autostart_enabled")).map(|v| v == "true").unwrap_or(false),
            animation_intensity,
            load_history: VecDeque::with_capacity(120),
        }
    }

    fn metric_card(ui: &mut egui::Ui, title: &str, value: String, detail: &str, icon: &str, accent: egui::Color32, gauge: f32, time: f32, animate: bool) {
        let available = value != "Н/Д" && value != "Сбор данных…";
        let response = egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(22, 28, 40))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(55, 72, 94)))
            .rounding(egui::Rounding::same(13.0))
            .inner_margin(egui::Margin::same(11.0))
            .show(ui, |ui| {
                ui.set_min_width(145.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                            Self::draw_ui_icon(ui, icon_rect.center(), icon, accent);
                            ui.label(egui::RichText::new(title).size(10.0).strong().color(egui::Color32::from_rgb(155, 179, 205)));
                        });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(value).monospace().size(24.0).strong().color(egui::Color32::WHITE));
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(detail).size(10.5).color(egui::Color32::from_rgb(145, 160, 180)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(58.0, 54.0), egui::Sense::hover());
                        let p = ui.painter();
                        let center = egui::pos2(r.center().x, r.bottom() - 5.0);
                        let radius = 21.0;
                        let mut track = Vec::with_capacity(25);
                        let mut fill = Vec::with_capacity(25);
                        let fraction = gauge.clamp(0.0, 1.0);
                        for i in 0..=24 {
                            let t = i as f32 / 24.0;
                            let angle = std::f32::consts::PI - t * std::f32::consts::PI;
                            let point = center + egui::vec2(angle.cos(), -angle.sin()) * radius;
                            track.push(point);
                            if t <= fraction { fill.push(point); }
                        }
                        p.add(egui::Shape::line(track, egui::Stroke::new(4.0, egui::Color32::from_rgb(39, 49, 65))));
                        if fill.len() > 1 {
                            p.add(egui::Shape::line(fill, egui::Stroke::new(4.0, accent)));
                        }
                        p.circle_filled(center, 2.0, accent);
                        let pulse = if animate { 0.5 + 0.5 * (time * 1.6).sin() } else { 0.25 };
                        p.circle_stroke(center, radius + 5.0, egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (12.0 + 18.0 * pulse) as u8)));
                    });
                });
            });
        let rect = response.response.rect;
        ui.painter().rect_stroke(rect, egui::Rounding::same(13.0), egui::Stroke::new(1.0, egui::Color32::from_rgb(66, 86, 112)));
        ui.painter().rect_stroke(rect.shrink(1.5), egui::Rounding::same(12.0), egui::Stroke::new(0.7, egui::Color32::from_rgba_unmultiplied(110, 165, 220, 32)));
        ui.painter().line_segment([egui::pos2(rect.left() + 14.0, rect.top() + 1.0), egui::pos2(rect.right() - 14.0, rect.top() + 1.0)], egui::Stroke::new(2.0, egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 190)));
        ui.painter().line_segment([egui::pos2(rect.left() + 16.0, rect.bottom() - 1.0), egui::pos2(rect.right() - 16.0, rect.bottom() - 1.0)], egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 30)));
        if animate {
            let pulse = 0.5 + 0.5 * (time * 1.4).sin();
            ui.painter().rect_stroke(rect.expand(1.0), egui::Rounding::same(14.0), egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (10.0 + pulse * 20.0) as u8)));
        }
    }

    fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.heading(title);
        ui.add_space(3.0);
        ui.label(egui::RichText::new(subtitle).color(egui::Color32::from_rgb(150, 160, 175)));
        ui.add_space(14.0);
    }

    fn show_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("gts_sidebar")
            .resizable(false)
            .exact_width(190.0)
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(20, 23, 30))
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("GTS").size(27.0).strong().color(egui::Color32::from_rgb(105, 165, 255)));
                ui.label(egui::RichText::new("GET TROTTING STOP").size(9.0).color(egui::Color32::GRAY));
                ui.add_space(26.0);

                ui.label(egui::RichText::new("РАБОЧАЯ ОБЛАСТЬ").size(9.0).strong().color(egui::Color32::GRAY));
                ui.add_space(8.0);
                self.nav_button(ui, Page::Home, "home", "Главная");
                self.nav_button(ui, Page::Monitoring, "activity", "Мониторинг");
                ui.add_space(18.0);
                ui.label(egui::RichText::new("НАСТРОЙКА").size(9.0).strong().color(egui::Color32::GRAY));
                ui.add_space(8.0);
                self.nav_button(ui, Page::CpuControl, "sliders", "Управление CPU");
                self.nav_button(ui, Page::Profiles, "layers", "Профили");
                self.nav_button(ui, Page::Settings, "settings", "Настройки");

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(format!("GTS {} • READ ONLY", env!("CARGO_PKG_VERSION"))).size(9.0).color(egui::Color32::GRAY));
                    ui.label(egui::RichText::new("Безопасный режим").size(11.0).color(egui::Color32::from_rgb(100, 190, 145)));
                });
            });
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, page: Page, icon: &str, label: &str) {
        let selected = self.page == page;
        let color = if selected { egui::Color32::WHITE } else { egui::Color32::from_rgb(165, 180, 200) };
        let button = egui::Button::new(
            egui::RichText::new(format!("     {label}"))
                .size(13.0)
                .color(if selected { egui::Color32::WHITE } else { egui::Color32::from_rgb(180, 190, 205) }),
        )
        .fill(if selected { egui::Color32::from_rgb(43, 82, 137) } else { egui::Color32::TRANSPARENT })
        .rounding(egui::Rounding::same(8.0))
        .min_size(egui::vec2(158.0, 36.0));
        let response = ui.add(button);
        let icon_center = egui::pos2(response.rect.left() + 18.0, response.rect.center().y);
        Self::draw_ui_icon(ui, icon_center, icon, color);
        if response.clicked() {
            if self.page != page { self.page = page; self.page_transition_at = Instant::now(); }
        }
        if self.animations_enabled {
            let hover_t = ui.ctx().animate_bool(response.id.with("hover_glow"), response.hovered());
            let accent = if selected { 0.72 } else { hover_t };
            if accent > 0.01 {
                let time = ui.input(|i| i.time) as f32;
                let breathe = if selected { 0.82 + 0.18 * (time * 2.2).sin() } else { 1.0 };
                let width = response.rect.width() * accent * (0.72 + 0.08 * (time * 1.8).sin());
                let y = response.rect.bottom() - 2.0;
                let alpha = (breathe * accent * 145.0).clamp(0.0, 170.0) as u8;
                ui.painter().line_segment(
                    [egui::pos2(response.rect.left() + 10.0, y), egui::pos2(response.rect.left() + width, y)],
                    egui::Stroke::new(1.6, egui::Color32::from_rgba_unmultiplied(100, 195, 255, alpha)),
                );
            }
            if hover_t > 0.01 && self.glow_enabled {
                let glow_alpha = (hover_t * (18.0 + self.animation_intensity * 0.42)) as u8;
                ui.painter().rect_stroke(response.rect.expand(2.0 * hover_t), egui::Rounding::same(9.0),
                    egui::Stroke::new(1.0 + hover_t, egui::Color32::from_rgba_unmultiplied(75, 165, 255, glow_alpha)));
            }
            if self.glow_enabled && (selected || response.hovered()) {
                let phase = (ui.input(|i| i.time) * (0.55 + self.animation_intensity as f64 / 80.0)).fract() as f32;
                paint_running_border(ui, response.rect.expand(1.0), phase, self.animation_intensity);
            }
        }
    }

    fn draw_ui_icon(ui: &egui::Ui, center: egui::Pos2, kind: &str, color: egui::Color32) {
        let p = ui.painter();
        let stroke = egui::Stroke::new(1.7, color);
        let point = |x: f32, y: f32| center + egui::vec2(x, y);
        match kind {
            "home" => {
                p.add(egui::Shape::line(vec![point(-8.0, -1.0), point(0.0, -8.0), point(8.0, -1.0)], stroke));
                p.rect_stroke(egui::Rect::from_center_size(point(0.0, 3.0), egui::vec2(13.0, 10.0)), egui::Rounding::same(1.5), stroke);
                p.line_segment([point(-2.0, 8.0), point(-2.0, 3.0)], stroke);
                p.line_segment([point(2.0, 8.0), point(2.0, 3.0)], stroke);
            }
            "gauge" => {
                p.circle_stroke(center, 7.0, stroke);
                p.line_segment([point(0.0, 0.0), point(4.5, -4.0)], stroke);
                p.circle_filled(center, 1.6, color);
            }
            "thermometer" => {
                // Slim, clean outline; the icon itself has no glow or blur.
                let thermometer_stroke = egui::Stroke::new(1.3, color);
                let tube = egui::Rect::from_min_max(point(-1.8, -9.0), point(1.8, 5.0));
                p.rect_stroke(tube, egui::Rounding::same(1.8), thermometer_stroke);
                p.line_segment(
                    [point(0.0, 3.0), point(0.0, -5.5)],
                    egui::Stroke::new(1.3, color),
                );
                p.circle_filled(point(0.0, 7.0), 4.6, color);
            }
            "activity" => {
                p.line_segment([point(-8.0, 7.0), point(-8.0, -7.0)], stroke);
                p.line_segment([point(-8.0, 7.0), point(8.0, 7.0)], stroke);
                p.add(egui::Shape::line(vec![point(-7.0, 2.0), point(-3.0, 2.0), point(0.0, -5.0), point(3.0, 4.0), point(6.0, -1.0), point(8.0, -1.0)], stroke));
            }
            "sliders" => {
                for (y, x) in [(-6.0, -3.0), (0.0, 4.0), (6.0, -1.0)] {
                    p.line_segment([point(-8.0, y), point(8.0, y)], stroke);
                    p.circle_filled(point(x, y), 2.4, egui::Color32::from_rgb(35, 42, 55));
                    p.circle_stroke(point(x, y), 2.4, stroke);
                }
            }
            "layers" => {
                p.add(egui::Shape::line(vec![point(-8.0, -3.0), point(0.0, -8.0), point(8.0, -3.0), point(0.0, 2.0), point(-8.0, -3.0)], stroke));
                p.add(egui::Shape::line(vec![point(-8.0, 1.0), point(0.0, 6.0), point(8.0, 1.0)], stroke));
                p.add(egui::Shape::line(vec![point(-6.0, 5.0), point(0.0, 9.0), point(6.0, 5.0)], stroke));
            }
            "settings" => {
                p.circle_stroke(center, 5.0, stroke);
                p.circle_filled(center, 1.7, color);
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::TAU / 8.0;
                    let dir = egui::vec2(a.cos(), a.sin());
                    p.line_segment([center + dir * 6.0, center + dir * 8.5], stroke);
                }
            }
            _ => {}
        }
    }

    fn show_home(&self, ui: &mut egui::Ui) {
        Self::section_title(ui, "Панель процессора", "Состояние системы и основные показатели в реальном времени");

        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(30, 34, 43))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(49, 56, 69)))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(18.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    draw_cpu_chip(ui, ui.input(|input| input.time) as f32, self.animations_enabled, self.last_snapshot.as_ref().and_then(|snapshot| snapshot.load_percent).unwrap_or(0.0) / 100.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&self.cpu_name).size(18.0).strong());
                        let topology = self.physical_cores
                            .map(|cores| format!("{cores} физических ядер • {} логических потоков", self.logical_threads))
                            .unwrap_or_else(|| format!("Физические ядра: Н/Д • {} логических потоков", self.logical_threads));
                        ui.label(format!("{} • {topology}", self.vendor_name));
                    });
                });
            });

        ui.add_space(14.0);
        ui.label(egui::RichText::new("ТЕКУЩИЕ ПОКАЗАТЕЛИ").size(10.0).strong().color(egui::Color32::GRAY));
        ui.add_space(8.0);

        let snapshot = self.last_snapshot.as_ref();
        let frequency = snapshot.and_then(|s| s.frequency_mhz)
            .map(|v| ui::smooth_value(ui.ctx(), ui.make_persistent_id("gts-home-frequency"), v as f32, 0.30).round() as u64)
            .map(|v| format!("{v} MHz")).unwrap_or_else(|| "Н/Д".into());
        let load = snapshot.and_then(|s| s.load_percent)
            .map(|v| ui::smooth_value(ui.ctx(), ui.make_persistent_id("gts-home-load"), v, 0.22))
            .map(|v| format!("{v:.1}%")).unwrap_or_else(|| "Сбор данных…".into());
        let temperature = snapshot.and_then(|s| s.temperature_c)
            .map(|v| ui::smooth_value(ui.ctx(), ui.make_persistent_id("gts-home-temperature"), v, 0.30))
            .map(|v| format!("{v:.1} °C")).unwrap_or_else(|| "Н/Д".into());

        let metric_time = ui.input(|input| input.time) as f32;
        ui.columns(3, |columns| {
            Self::metric_card(&mut columns[0], "ЧАСТОТА CPU", frequency, "Эффективная оценка", "gauge", egui::Color32::from_rgb(83, 169, 245), snapshot.and_then(|s| s.frequency_mhz).map(|v| v as f32 / 5000.0).unwrap_or(0.0), metric_time, self.animations_enabled);
            Self::metric_card(&mut columns[1], "ЗАГРУЗКА CPU", load, "Общая загрузка", "activity", snapshot.and_then(|s| s.load_percent).map(|v| if v >= 90.0 { egui::Color32::from_rgb(238, 82, 82) } else if v >= 80.0 { egui::Color32::from_rgb(238, 155, 70) } else { egui::Color32::from_rgb(83, 169, 245) }).unwrap_or(egui::Color32::from_rgb(83, 169, 245)), snapshot.and_then(|s| s.load_percent).unwrap_or(0.0) / 100.0, metric_time + 1.1, self.animations_enabled);
            Self::metric_card(&mut columns[2], "ТЕМПЕРАТУРА", temperature, "Датчик CPU, если доступен", "thermometer", snapshot.and_then(|s| s.temperature_c).map(|v| if v >= 85.0 { egui::Color32::from_rgb(238, 82, 82) } else if v >= 70.0 { egui::Color32::from_rgb(238, 155, 70) } else { egui::Color32::from_rgb(83, 169, 245) }).unwrap_or(egui::Color32::from_rgb(83, 169, 245)), snapshot.and_then(|s| s.temperature_c).unwrap_or(0.0) / 100.0, metric_time + 2.2, self.animations_enabled);
        });
        ui.add_space(7.0);
        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(27, 33, 43))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(47, 59, 76)))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(15.0))
            .show(ui, |ui| {
                let load = snapshot.and_then(|s| s.load_percent)
                    .map(|v| ui::smooth_value(ui.ctx(), ui.make_persistent_id("gts-home-meter"), v, 0.22));
                ui::load_meter(ui, load, self.animations_enabled);
            });

        ui.add_space(10.0);
        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(27, 33, 43))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(47, 59, 76)))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(15.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("История загрузки");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let seconds = (self.refresh_interval_ms as usize * 120) / 1000;
                        ui.label(egui::RichText::new(format!("ПОСЛЕДНИЕ {seconds} СЕК.")).size(9.0).color(egui::Color32::GRAY));
                    });
                });
                let desired = egui::vec2(ui.available_width(), 108.0);
                let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
                let painter = ui.painter_at(rect);
                let plot = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 48.0, rect.top() + 4.0),
                    egui::pos2(rect.right() - 5.0, rect.bottom() - 4.0),
                );
                for (value, label) in [(100.0, "100%"), (50.0, "50%"), (0.0, "0%")] {
                    let y = plot.bottom() - plot.height() * value / 100.0;
                    painter.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
                        egui::Stroke::new(1.0, egui::Color32::from_gray(48)));
                    painter.text(egui::pos2(rect.left(), y), egui::Align2::LEFT_CENTER, label,
                        egui::FontId::monospace(9.0), egui::Color32::from_gray(135));
                }
                for i in 1..4 {
                    let x = plot.left() + plot.width() * i as f32 / 4.0;
                    painter.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
                        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(95, 110, 130, 28)));
                }
                if self.load_history.len() > 1 {
                    let raw: Vec<egui::Pos2> = self.load_history.iter().enumerate().map(|(i, value)| {
                        let x = plot.left() + plot.width() * i as f32 / 119.0;
                        let y = plot.bottom() - plot.height() * value.clamp(0.0, 100.0) / 100.0;
                        egui::pos2(x, y)
                    }).collect();
                    let mut smooth = Vec::with_capacity(raw.len() * 4);
                    for i in 0..raw.len() - 1 {
                        let p0 = if i == 0 { raw[i] } else { raw[i - 1] };
                        let p1 = raw[i];
                        let p2 = raw[i + 1];
                        let p3 = if i + 2 < raw.len() { raw[i + 2] } else { p2 };
                        for step in 0..4 {
                            let t = step as f32 / 4.0;
                            let t2 = t * t;
                            let t3 = t2 * t;
                            let x = 0.5 * ((2.0*p1.x) + (-p0.x+p2.x)*t + (2.0*p0.x-5.0*p1.x+4.0*p2.x-p3.x)*t2 + (-p0.x+3.0*p1.x-3.0*p2.x+p3.x)*t3);
                            let y = 0.5 * ((2.0*p1.y) + (-p0.y+p2.y)*t + (2.0*p0.y-5.0*p1.y+4.0*p2.y-p3.y)*t2 + (-p0.y+3.0*p1.y-3.0*p2.y+p3.y)*t3);
                            smooth.push(egui::pos2(x, y.clamp(plot.top(), plot.bottom())));
                        }
                    }
                    smooth.push(*raw.last().unwrap());
                    for (index, pair) in smooth.windows(2).enumerate() {
                        let alpha = (10.0 + 24.0 * (index as f32 / smooth.len().max(1) as f32)) as u8;
                        let quad = vec![
                            pair[0],
                            pair[1],
                            egui::pos2(pair[1].x, plot.bottom()),
                            egui::pos2(pair[0].x, plot.bottom()),
                        ];
                        painter.add(egui::Shape::convex_polygon(
                            quad,
                            egui::Color32::from_rgba_unmultiplied(65, 155, 235, alpha),
                            egui::Stroke::NONE,
                        ));
                    }
                    if self.animations_enabled {
                        painter.add(egui::Shape::line(smooth.clone(), egui::Stroke::new(6.0,
                            egui::Color32::from_rgba_unmultiplied(55, 155, 235, 22))));
                    }
                    painter.add(egui::Shape::line(smooth, egui::Stroke::new(2.2, egui::Color32::from_rgb(92, 184, 248))));
                    if self.animations_enabled {
                        let time = ui.input(|input| input.time) as f32;
                        let sweep = plot.left() + (time * 0.13).fract() * plot.width();
                        painter.line_segment([egui::pos2(sweep, plot.top()), egui::pos2(sweep, plot.bottom())],
                            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(100, 185, 245, 20)));
                    }
                } else {
                    painter.text(plot.center(), egui::Align2::CENTER_CENTER, "Собираем историю показаний…",
                        egui::FontId::proportional(11.0), egui::Color32::GRAY);
                }
            });

        if let Some(snapshot) = snapshot {
            ui.add_space(14.0);
            egui::Frame::group(ui.style())
                .fill(egui::Color32::from_rgb(27, 33, 43))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(47, 59, 76)))
                .rounding(egui::Rounding::same(12.0))
                .inner_margin(egui::Margin::same(15.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Нагрузка по логическим потокам");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("{} ПОТОКОВ", snapshot.cores.len())).size(9.0).color(egui::Color32::GRAY));
                        });
                    });
                    ui.add_space(8.0);
                    if snapshot.cores.is_empty() {
                        ui.label("Данные по отдельным потокам недоступны.");
                    } else {
                        ui.columns(2, |columns| {
                            for (index, core) in snapshot.cores.iter().enumerate() {
                                let column = index % 2;
                                columns[column].horizontal(|ui| {
                                    ui.set_min_width(58.0);
                                    ui.label(egui::RichText::new(format!("CPU {}", core.logical_id)).size(11.0).strong());
                                    let value = core.load_percent
                                        .map(|v| ui::smooth_value(ui.ctx(), ui.make_persistent_id(("gts-thread-load", core.logical_id)), v, 0.24));
                                    if let Some(value) = value {
                                        let tint = if value >= 90.0 { egui::Color32::from_rgb(225, 75, 78) }
                                            else if value > 80.0 { egui::Color32::from_rgb(235, 145, 65) }
                                            else { egui::Color32::from_rgb(70, 155, 225) };
                                        let fraction = (value / 100.0).clamp(0.0, 1.0);
                                        let (bar_rect, _) = ui.allocate_exact_size(egui::vec2((ui.available_width() - 52.0).max(40.0), 10.0), egui::Sense::hover());
                                        let painter = ui.painter();
                                        painter.rect_filled(bar_rect, egui::Rounding::same(5.0), egui::Color32::from_rgb(10, 15, 24));
                                        painter.rect_stroke(bar_rect, egui::Rounding::same(5.0), egui::Stroke::new(1.0, egui::Color32::from_rgb(35, 48, 65)));
                                        let fill_width = bar_rect.width() * fraction;
                                        if fill_width > 0.5 {
                                            let filled = egui::Rect::from_min_size(bar_rect.min, egui::vec2(fill_width, bar_rect.height()));
                                            painter.rect_filled(filled.expand(2.0), egui::Rounding::same(6.0), egui::Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 35));
                                            for segment in 0..24 {
                                                let start = segment as f32 / 24.0;
                                                if start >= fraction { break; }
                                                let end = ((segment + 1) as f32 / 24.0).min(fraction);
                                                let mix = (start + end) * 0.5;
                                                let base = egui::Color32::from_rgb(2, 132, 199);
                                                let tip = tint;
                                                let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * mix) as u8;
                                                let color = egui::Color32::from_rgb(lerp(base.r(), tip.r()), lerp(base.g(), tip.g()), lerp(base.b(), tip.b()));
                                                painter.rect_filled(egui::Rect::from_min_max(egui::pos2(bar_rect.left() + bar_rect.width() * start, bar_rect.top()), egui::pos2(bar_rect.left() + bar_rect.width() * end + 0.4, bar_rect.bottom())), egui::Rounding::same(4.0), color);
                                            }
                                        }
                                        ui.label(egui::RichText::new(format!("{value:5.1}%")).monospace().size(10.0));
                                    } else {
                                        ui.label("Сбор данных…");
                                    }
                                });
                            }
                        });
                    }
                });
        }

        ui.add_space(18.0);
        ui.label(egui::RichText::new("ВОЗМОЖНОСТИ").size(10.0).strong().color(egui::Color32::GRAY));
        ui.add_space(8.0);
        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(30, 34, 43))
            .rounding(egui::Rounding::same(9.0))
            .inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(egui::Color32::from_rgb(100, 190, 145), "●");
                    ui.label("Мониторинг и определение процессора");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("ДОСТУПНО").size(10.0).strong().color(egui::Color32::from_rgb(100, 190, 145)));
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.colored_label(egui::Color32::from_rgb(220, 165, 90), "●");
                    ui.label("Изменение частоты, напряжения и лимитов мощности");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("ПОКА НЕДОСТУПНО").size(10.0).strong().color(egui::Color32::from_rgb(220, 165, 90)));
                    });
                });
            });
    }

    fn show_monitoring(&self, ui: &mut egui::Ui) {
        Self::section_title(ui, "Мониторинг", "Доступные аппаратные показатели и источники измерений");
        if let Some(snapshot) = &self.last_snapshot {
            egui::Grid::new("gts_monitoring_grid").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
                ui.label("Физические ядра");
                ui.label(self.physical_cores.map(|v| v.to_string()).unwrap_or_else(|| "Не сообщает CPUID".into()));
                ui.end_row();
                ui.label("Логические потоки");
                ui.label(self.logical_threads.to_string());
                ui.end_row();
                ui.label("Частота CPU");
                ui.label(egui::RichText::new(snapshot.frequency_mhz.map(|v| format!("{v} MHz")).unwrap_or_else(|| "Недоступна".into())).monospace());
                ui.end_row();
                ui.label("Источник частоты");
                ui.label(match snapshot.frequency_source {
                    Some(MetricSource::CpuFreqHardware) => "Аппаратное значение CPUFreq",
                    Some(MetricSource::CpuFreqScaling) => "Scaling governor (может отличаться от мгновенной частоты)",
                    Some(MetricSource::WindowsPowerInformation) => "Windows Power Information (частота, сообщаемая ОС)",
                    Some(MetricSource::WindowsPerformanceCounter) => "Windows PDH (% Processor Performance), эффективная оценка",
                    _ => "Не определён",
                });
                ui.end_row();
                ui.label("Загрузка CPU");
                ui.label(egui::RichText::new(snapshot.load_percent.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "Сбор первого интервала…".into())).monospace());
                ui.end_row();
                ui.label("Температура CPU");
                ui.label(egui::RichText::new(snapshot.temperature_c.map(|v| format!("{v:.1} °C")).unwrap_or_else(|| "Датчик не обнаружен".into())).monospace());
                ui.end_row();
                ui.label("Источник температуры");
                ui.label(match snapshot.temperature_source {
                    Some(MetricSource::LibreHardwareMonitor) => "LibreHardwareMonitor CPU sensor",
                    Some(MetricSource::Hwmon) => "Linux hwmon",
                    _ => "Не обнаружен",
                });
                ui.end_row();
                ui.label("Минимальная частота");
                ui.label(self.backend.read_frequency_limits().ok().flatten()
                    .map(|limits| if limits.unit == crate::hardware::ControlUnit::Megahertz { "Отдельный минимум в MHz не предоставляется".to_string() } else { format!("{} MHz (текущий лимит)", limits.min_khz / 1000) })
                    .unwrap_or_else(|| "ОС не предоставляет".into()));
                ui.end_row();
                ui.label("Максимальная частота");
                ui.label(self.backend.read_frequency_limits().ok().flatten()
                    .map(|limits| if limits.unit == crate::hardware::ControlUnit::Megahertz { if limits.max_khz == 0 { "Без ограничения".to_string() } else { format!("{} MHz (максимум)", limits.max_khz) } } else { format!("{} MHz (текущий лимит)", limits.max_khz / 1000) })
                    .unwrap_or_else(|| "ОС не предоставляет".into()));
                ui.end_row();
            });

            if !snapshot.cores.is_empty() {
                ui.add_space(20.0);
                ui.heading("Топология и логические процессоры");
                ui.label("Физические идентификаторы отображаются, если их предоставляет операционная система.");
                egui::Grid::new("gts_core_grid").striped(true).min_col_width(75.0).show(ui, |ui| {
                    ui.strong("Поток");
                    ui.strong("Пакет");
                    ui.strong("Физическое ядро");
                    ui.strong("Частота");
                    ui.strong("Загрузка");
                    ui.end_row();
                    for core in &snapshot.cores {
                        ui.label(format!("CPU {}", core.logical_id));
                        ui.label(core.package_id.map(|v| v.to_string()).unwrap_or_else(|| "Н/Д".into()));
                        ui.label(core.physical_core_id.map(|v| v.to_string()).unwrap_or_else(|| "Н/Д".into()));
                        ui.label(core.frequency_mhz.map(|v| format!("{v} MHz")).unwrap_or_else(|| "Н/Д".into()));
                        if let Some(load) = core.load_percent {
                            let shown = ui::smooth_value(ui.ctx(), ui.make_persistent_id(("gts-monitor-core", core.logical_id)), load, 0.24);
                            ui.add(egui::ProgressBar::new((shown / 100.0).clamp(0.0, 1.0)).desired_width(110.0).desired_height(10.0).text(format!("{shown:.1}%")));
                        } else { ui.label("Сбор…"); }
                        ui.end_row();
                    }
                });
            }
        } else {
            ui.label("Ожидание данных мониторинга…");
        }
        if let Some(error) = &self.last_error {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Ошибка мониторинга: {error}"));
        }
    }

    fn show_cpu_control(&mut self, ui: &mut egui::Ui) {
        let is_windows = self.backend.platform() == crate::hardware::Platform::Windows;
        Self::section_title(
            ui,
            "Управление CPU",
            if is_windows {
                "Числовое ограничение максимальной частоты процессора в MHz через план питания Windows"
            } else {
                "Изменение доступных ограничений частоты через системный интерфейс"
            },
        );
        match self.backend.read_frequency_limits() {
            Ok(Some(limits)) if limits.unit == crate::hardware::ControlUnit::Megahertz => {
                if self.control_max_khz == 0 && self.control_max_input.is_empty() {
                    self.control_max_input = limits.max_khz.to_string();
                }
                ui.group(|ui| {
                    ui.strong("Максимальная частота процессора");
                    ui.label(format!(
                        "Поддерживаемый диапазон Windows: 100–64000 MHz. Текущее значение: {}",
                        if limits.max_khz == 0 { "без ограничения".to_string() } else { format!("{} MHz", limits.max_khz) }
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Максимум (MHz)");
                        ui.add(egui::TextEdit::singleline(&mut self.control_max_input)
                            .desired_width(130.0)
                            .hint_text("Например, 2300"));
                    });
                    ui.small("Введи 0, чтобы снять ограничение и вернуть Windows автоматический выбор частоты.");
                    let parsed = self.control_max_input.trim().parse::<u64>().ok();
                    if let Some(value) = parsed {
                        if value != 0 && !(100..=64_000).contains(&value) {
                            ui.colored_label(egui::Color32::LIGHT_RED, "Допустимо: 0 (без ограничения) или 100–64000 MHz.");
                        }
                    } else {
                        ui.colored_label(egui::Color32::LIGHT_RED, "Введи целое число в MHz.");
                    }
                    if ui.button("Применить частоту").clicked() {
                        self.control_status = Some(match parsed {
                            Some(value) if value == 0 || (100..=64_000).contains(&value) => {
                                match self.backend.set_frequency_limits(0, value) {
                                    Ok(()) => match self.backend.read_frequency_limits() {
                                        Ok(Some(applied)) => {
                                            self.control_min_khz = 0;
                                            self.control_max_khz = applied.max_khz;
                                            self.control_max_input = applied.max_khz.to_string();
                                            if applied.max_khz == value {
                                                if value == 0 {
                                                    "Ограничение снято. Windows снова самостоятельно выбирает частоту CPU.".to_string()
                                                } else {
                                                    format!("Ограничение {} MHz применено и подтверждено чтением из Windows.", value)
                                                }
                                            } else if value > 0 && applied.max_khz > value {
                                                format!("Запрошено {} MHz, но Windows/прошивка ограничила настройку до {} MHz. Более низкое значение этим системным интерфейсом не поддерживается.", value, applied.max_khz)
                                            } else {
                                                format!("Windows вернула другое значение: {} MHz.", applied.max_khz)
                                            }
                                        }
                                        Ok(None) => "Команда отправлена, но Windows не вернула подтверждение.".to_string(),
                                        Err(error) => format!("Настройка отправлена, но проверить её не удалось: {error}"),
                                    },
                                    Err(error) => format!("Windows отклонила настройку: {error}"),
                                }
                            }
                            Some(_) => "Допустимо: 0 (без ограничения) или 100–64000 MHz.".to_string(),
                            None => "Введи целое число в MHz.".to_string(),
                        });
                    }
                });
                ui.label("Это ограничение максимальной частоты в MHz, а не процент производительности. Оно задаёт верхний предел, но не заставляет процессор постоянно работать на указанной частоте. Отдельный минимальный предел в MHz стандартный интерфейс Windows здесь не предоставляет.");
            }
            Ok(Some(limits)) => {
                if self.control_min_khz == 0 || self.control_max_khz == 0 {
                    self.control_min_khz = limits.min_khz;
                    self.control_max_khz = limits.max_khz;
                    let scale = if limits.unit == crate::hardware::ControlUnit::Kilohertz { 1000 } else { 1 };
                    self.control_min_input = (limits.min_khz / scale).to_string();
                    self.control_max_input = (limits.max_khz / scale).to_string();
                }
                ui.group(|ui| {
                    ui.strong("Ограничения частоты процессора");
                    ui.label(format!("Поддерживаемый диапазон: {}–{} MHz", limits.hardware_min_khz / 1000, limits.hardware_max_khz / 1000));
                    ui.label(format!("Текущие ограничения ОС: {}–{} MHz", limits.min_khz / 1000, limits.max_khz / 1000));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Минимум (MHz)");
                        ui.add(egui::TextEdit::singleline(&mut self.control_min_input).desired_width(110.0).hint_text("Введите значение"));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Максимум (MHz)");
                        ui.add(egui::TextEdit::singleline(&mut self.control_max_input).desired_width(110.0).hint_text("Введите значение"));
                    });
                    let parsed_min = self.control_min_input.trim().parse::<u64>().ok().and_then(|v| v.checked_mul(1000));
                    let parsed_max = self.control_max_input.trim().parse::<u64>().ok().and_then(|v| v.checked_mul(1000));
                    if parsed_min.is_none() || parsed_max.is_none() {
                        ui.colored_label(egui::Color32::LIGHT_RED, "Введите целые числовые значения в оба поля.");
                    }
                    if ui.button("Применить ограничения").clicked() {
                        self.control_status = Some(match (parsed_min, parsed_max) {
                            (Some(min), Some(max)) if min <= max
                                && min >= limits.hardware_min_khz
                                && max <= limits.hardware_max_khz => {
                                match self.backend.set_frequency_limits(min, max) {
                                    Ok(()) => match self.backend.read_frequency_limits() {
                                        Ok(Some(applied)) => {
                                            self.control_min_khz = applied.min_khz;
                                            self.control_max_khz = applied.max_khz;
                                            self.control_min_input = (applied.min_khz / 1000).to_string();
                                            self.control_max_input = (applied.max_khz / 1000).to_string();
                                            "Ограничения применены и перечитаны из системы.".to_string()
                                        }
                                        Ok(None) => "Команда отправлена, но система не вернула подтверждение.".to_string(),
                                        Err(error) => format!("Не удалось проверить результат: {error}"),
                                    },
                                    Err(error) => format!("Система отклонила настройки: {error}"),
                                }
                            }
                            (Some(_), Some(_)) => "Проверь допустимый диапазон и убедись, что минимум не выше максимума.".to_string(),
                            _ => "Введите целые числовые значения в оба поля.".to_string(),
                        });
                    }
                });
                ui.label("Linux CPUFreq принимает ограничения в kHz; в интерфейсе GTS значения отображаются в MHz. Применение зависит от драйвера и прав пользователя.");
            }
            Ok(None) => {
                ui.colored_label(egui::Color32::from_rgb(230, 180, 100), "Управление частотой недоступно на этой системе");
                ui.label("ОС или драйвер не предоставляют совместимый интерфейс для чтения и изменения ограничений частоты.");
            }
            Err(error) => {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Не удалось проверить управление CPU: {error}"));
            }
        }
        if let Some(status) = &self.control_status {
            ui.add_space(8.0);
            ui.label(status);
        }
        ui.add_space(12.0);
        ui.label("Напряжение и лимиты мощности пока не изменяются. GTS не выполняет разгон и не записывает значения в MSR.");
    }

    fn show_profiles(&mut self, ui: &mut egui::Ui) {
        Self::section_title(ui, "Профили", "Сохранение и переключение доступных настроек GTS");
        ui.label("Профили сохраняют интервал мониторинга, параметры интерфейса и доступные ограничения CPU. Ограничения применяются только при поддержке системного backend и могут требовать прав администратора.");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Название:");
            ui.text_edit_singleline(&mut self.profile_name_input);
            if ui.button("Создать профиль из текущих настроек").clicked() {
                let name = self.profile_name_input.trim().to_string();
                if !name.is_empty() {
                    let profile = AppProfile {
                        name: name.clone(), refresh_interval_ms: self.refresh_interval_ms,
                        animations_enabled: self.animations_enabled, glow_enabled: self.glow_enabled,
                        background_enabled: self.background_enabled,
                        animation_intensity: self.animation_intensity,
                        cpu_min_khz: if self.backend.platform() == crate::hardware::Platform::Windows { Some(0) } else { (self.control_min_khz > 0).then_some(self.control_min_khz) },
                        cpu_max_khz: if self.backend.platform() == crate::hardware::Platform::Windows { Some(self.control_max_khz) } else { (self.control_max_khz > 0).then_some(self.control_max_khz) },
                    };
                    if let Some(existing) = self.profiles.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&name)) {
                        *existing = profile;
                    } else {
                        self.profiles.push(profile);
                    }
                    self.active_profile = Some(name);
                    self.profile_name_input.clear();
                }
            }
        });
        ui.add_space(12.0);
        if self.profiles.is_empty() {
            ui.label("Профилей пока нет. Введите название и создайте первый профиль.");
        }
        let mut apply_name: Option<String> = None;
        let mut delete_name: Option<String> = None;
        for profile in &self.profiles {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong(&profile.name);
                        ui.label(format!("Интервал мониторинга: {} мс", profile.refresh_interval_ms));
                        if self.active_profile.as_deref() == Some(profile.name.as_str()) {
                            ui.colored_label(egui::Color32::LIGHT_GREEN, "Активный профиль");
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Удалить").clicked() { delete_name = Some(profile.name.clone()); }
                        if ui.button("Применить").clicked() { apply_name = Some(profile.name.clone()); }
                    });
                });
            });
        }
        if let Some(name) = apply_name {
            if let Some(profile) = self.profiles.iter().find(|p| p.name == name) {
                self.refresh_interval_ms = profile.refresh_interval_ms;
                self.animations_enabled = profile.animations_enabled;
                self.glow_enabled = profile.glow_enabled;
                self.background_enabled = profile.background_enabled;
                self.animation_intensity = profile.animation_intensity.clamp(10.0, 100.0);
                if let (Some(min), Some(max)) = (profile.cpu_min_khz, profile.cpu_max_khz) {
                    self.control_min_khz = min;
                    self.control_max_khz = max;
                    self.control_min_input = if self.backend.platform() == crate::hardware::Platform::Windows { "0".to_string() } else { (min / 1000).to_string() };
                    self.control_max_input = if self.backend.platform() == crate::hardware::Platform::Windows { max.to_string() } else { (max / 1000).to_string() };
                    self.control_status = Some(if self.backend.platform() == crate::hardware::Platform::Windows && min != 0 && max <= 100 {
                        "Старый профиль содержит проценты CPU; они не применены как MHz. Пересохрани профиль после настройки.".to_string()
                    } else {
                        match self.backend.set_frequency_limits(min, max) {
                            Ok(()) => "Ограничения CPU из профиля применены.".to_string(),
                            Err(error) => format!("Профиль загружен, но ограничения CPU не применены: {error}"),
                        }
                    });
                }
                self.active_profile = Some(name);
                self.last_sample_at = Instant::now() - Duration::from_millis(self.refresh_interval_ms);
            }
        }
        if let Some(name) = delete_name {
            self.profiles.retain(|p| p.name != name);
            if self.active_profile.as_deref() == Some(name.as_str()) { self.active_profile = None; }
        }
    }

    fn show_settings(&mut self, ui: &mut egui::Ui) {
        Self::section_title(ui, "Настройки", "Персонализация GTS, поведение мониторинга и обновления");

        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(27, 34, 46))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(56, 76, 102)))
            .rounding(egui::Rounding::same(13.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("GET TROTTING STOP").size(10.0).strong().color(egui::Color32::from_rgb(115, 180, 245)));
                        ui.label(egui::RichText::new(format!("Версия {}", env!("CARGO_PKG_VERSION"))).size(20.0).strong());
                        ui.label(egui::RichText::new(format!("Система: {} • Архитектура: {}", std::env::consts::OS, std::env::consts::ARCH)).size(11.0).color(egui::Color32::from_rgb(155, 170, 190)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pulse = 0.5 + 0.5 * (ui.input(|i| i.time) as f32 * 2.0).sin();
                        ui.colored_label(
                            egui::Color32::from_rgb(105, (175.0 + pulse * 45.0) as u8, 150),
                            "● ONLINE",
                        );
                    });
                });
                ui.add_space(10.0);
                let update_response = ui.button("Проверить обновления сейчас");
                status_tooltip(&update_response, "Проверка обновлений", true,
                    "Нажатие проверит наличие новой версии GTS на официальной странице релизов.",
                    "Проверка обновлений сейчас недоступна.");
                if update_response.clicked() {
                    self.update_dialog_dismissed = false;
                    self.update_checker.check_now(ui.ctx());
                }
                if let Some(info) = self.update_checker.info() {
                    ui.colored_label(egui::Color32::LIGHT_GREEN, format!("Доступна версия {}", info.version));
                    ui.hyperlink_to("Открыть страницу загрузки", &info.release_url);
                } else if self.update_checker.error().is_none() {
                    ui.small("Автоматическая проверка обновлений при запуске включена.");
                }
            });

        ui.add_space(12.0);
        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(25, 31, 42))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(49, 66, 88)))
            .rounding(egui::Rounding::same(13.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Визуальные эффекты");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("LIVE UI").size(9.0).strong().color(egui::Color32::from_rgb(105, 185, 255)));
                    });
                });
                ui.label(egui::RichText::new("Настрой анимацию переходов, подсветку элементов и динамический фон.").size(11.0).color(egui::Color32::from_rgb(145, 160, 180)));
                ui.add_space(5.0);
                ui.label(egui::RichText::new("АНИМАЦИЯ").size(9.0).strong().color(egui::Color32::from_rgb(105, 185, 255)));
                animated_switch(ui, "Плавные анимации интерфейса", &mut self.animations_enabled);
                ui.separator();
                animated_switch(ui, "Бегущая подсветка кнопок и карточек", &mut self.glow_enabled);
                ui.separator();
                animated_switch(ui, "Анимированный многослойный фон", &mut self.background_enabled);
                ui.add_space(4.0);
                let intensity_response = ui.add(egui::Slider::new(&mut self.animation_intensity, 10.0..=100.0).text("Интенсивность эффектов").suffix(" %"));
                status_tooltip(&intensity_response, "Интенсивность эффектов", true,
                    "Регулирует выраженность анимации и подсветки. Текущее значение применяется сразу.",
                    "Регулировка недоступна.");
            });

        ui.add_space(12.0);
        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(25, 31, 42))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(49, 66, 88)))
            .rounding(egui::Rounding::same(13.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.heading("Мониторинг");
                ui.label(egui::RichText::new("Частота обновления датчиков и нагрузка интерфейса.").size(11.0).color(egui::Color32::from_rgb(145, 160, 180)));
                ui.add_space(8.0);
                let refresh_response = ui.add(egui::Slider::new(&mut self.refresh_interval_ms, 100..=5000).step_by(100.0).suffix(" мс").text("Интервал опроса CPU"));
                status_tooltip(&refresh_response, "Интервал опроса CPU", true,
                    "Датчики опрашиваются с выбранным интервалом. Меньшее значение обновляет данные чаще, но повышает активность опроса.",
                    "Интервал опроса недоступен.");
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Быстрый опрос").size(10.0).color(egui::Color32::GRAY));
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("100 мс").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("5 секунд").strong());
                        ui.label(egui::RichText::new("Редкий опрос").size(10.0).color(egui::Color32::GRAY));
                    });
                });
                ui.small("Более частый опрос быстрее обновляет показатели, но может немного увеличить нагрузку.");
            });

        ui.add_space(12.0);
        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(25, 31, 42))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(49, 66, 88)))
            .rounding(egui::Rounding::same(13.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.heading("Запуск и система");
                ui.add(egui::Label::new(
                    egui::RichText::new("ПРАВА И АВТОЗАПУСК")
                        .size(9.0)
                        .strong()
                        .color(egui::Color32::from_rgb(105, 185, 255)),
                ));
                if crate::privileges::is_elevated() {
                    ui.colored_label(egui::Color32::from_rgb(105, 210, 145), "● GTS запущена с правами администратора");
                    ui.small("Расширенный доступ к аппаратным датчикам и системным интерфейсам разрешён, если их предоставляет драйвер.");
                } else {
                    ui.colored_label(egui::Color32::from_rgb(235, 180, 95), "● GTS запущена без повышенных прав");
                    ui.small("Некоторые аппаратные датчики и системные операции могут быть недоступны. На Windows при следующем запуске можно подтвердить запрос UAC; на Linux для отдельных системных интерфейсов может потребоваться запуск с соответствующими правами.");
                }
                ui.add_space(8.0);
                #[cfg(target_os = "windows")]
                {
                    let mut desired = self.autostart_enabled;
                    animated_switch(ui, "Запускать GTS вместе с Windows", &mut desired);
                    if desired != self.autostart_enabled {
                        match set_windows_autostart(desired) {
                            Ok(()) => self.autostart_enabled = desired,
                            Err(error) => self.control_status = Some(format!("Не удалось изменить автозапуск: {error}")),
                        }
                    }
                }
                #[cfg(not(target_os = "windows"))]
                ui.label("Автозапуск доступен в этой сборке только для Windows.");
                ui.separator();
                ui.label("Мониторинг работает в режиме чтения. Управление ограничениями CPU выполняется отдельно и только через доступные системные интерфейсы.");
                ui.label("Температура отображается только при наличии подтверждённого источника датчика.");
            });
    }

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
                let install_url = {
                    #[cfg(target_os = "windows")]
                    { info.windows_download.clone() }
                    #[cfg(target_os = "linux")]
                    { info.linux_download.clone() }
                };
                ui.add_space(10.0);
                if let Some(url) = install_url {
                    if ui.add_enabled(!self.update_installing, egui::Button::new(
                        if self.update_installing { "Загрузка обновления…" } else { "Скачать и установить обновление" }
                    )).clicked() {
                        self.update_installing = true;
                        self.update_install_status = Some("Загружаем официальный пакет. GTS перезапустится после замены файлов.".to_string());
                        crate::update::download_and_install(url, ctx.clone(), self.update_install_tx.clone());
                    }
                }
                if let Some(status) = &self.update_install_status {
                    ui.label(status);
                }
                ui.add_space(8.0);
                if ui.button("Позже").clicked() { dismiss = true; }
            });
        if !open || dismiss { self.update_dialog_dismissed = true; }
    }
}

impl Default for GtsApp {
    fn default() -> Self { Self::new(None) }
}

impl eframe::App for GtsApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("gts_refresh_interval_ms", self.refresh_interval_ms.to_string());
        storage.set_string("gts_animations_enabled", self.animations_enabled.to_string());
        storage.set_string("gts_glow_enabled", self.glow_enabled.to_string());
        storage.set_string("gts_background_enabled", self.background_enabled.to_string());
        storage.set_string("gts_autostart_enabled", self.autostart_enabled.to_string());
        storage.set_string("gts_animation_intensity", self.animation_intensity.to_string());
        if let Ok(json) = serde_json::to_string(&self.profiles) { storage.set_string("gts_profiles", json); }
        if let Some(name) = &self.active_profile { storage.set_string("gts_active_profile", name.clone()); }
        else { storage.set_string("gts_active_profile", String::new()); }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let repaint_ms = if self.animations_enabled { 16 } else { self.refresh_interval_ms };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
        self.update_checker.start(ctx);
        self.update_checker.poll();
        while let Ok(result) = self.update_install_rx.try_recv() {
            self.update_installing = false;
            self.update_install_status = Some(match result {
                Ok(()) => "Установщик запущен. Приложение закрывается для замены файлов.".to_string(),
                Err(error) => format!("Не удалось установить обновление: {error}"),
            });
        }

        // egui may call update() many times per second (input, repaint, window events).
        // Sampling on every frame creates tiny CPU-time deltas and unstable load readings.
        if self.last_sample_at.elapsed() >= Duration::from_millis(self.refresh_interval_ms) {
            self.last_sample_at = Instant::now();
            match self.backend.read_snapshot() {
                Ok(snapshot) => {
                    if let Some(load) = snapshot.load_percent.filter(|v| v.is_finite()) {
                        if self.load_history.len() == 120 { self.load_history.pop_front(); }
                        self.load_history.push_back(load.clamp(0.0, 100.0));
                    }
                    self.last_snapshot = Some(snapshot);
                    self.last_error = None;
                }
                Err(error) => self.last_error = Some(error.to_string()),
            }
        }

        ctx.style_mut(|style| {
            style.interaction.tooltip_delay = 0.2;
            style.visuals.window_fill = egui::Color32::from_rgb(22, 27, 38);
            style.visuals.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(42, 52, 71));
            style.visuals.window_rounding = egui::Rounding::same(8.0);
        });
        ui::apply_theme(ctx);
        ui::paint_animated_background(ctx, ctx.input(|input| input.time), self.animations_enabled && self.background_enabled, self.animation_intensity);

        self.show_sidebar(ctx);

        egui::TopBottomPanel::top("gts_topbar")
            .frame(egui::Frame::none().fill(egui::Color32::from_rgb(24, 27, 34)).inner_margin(egui::Margin::symmetric(18.0, 12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(match self.page {
                        Page::Home => "Главная",
                        Page::Monitoring => "Мониторинг",
                        Page::CpuControl => "Управление CPU",
                        Page::Profiles => "Профили",
                        Page::Settings => "Настройки",
                    }).strong().size(16.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let time=ui.input(|input|input.time) as f32;
                        let pulse=if self.animations_enabled {0.5+0.5*(time*2.0).sin()} else {0.0};
                        let alpha=(150.0+105.0*pulse) as u8;
                        ui.painter().circle_filled(ui.cursor().min+egui::vec2(5.0,9.0),3.0+pulse,egui::Color32::from_rgba_unmultiplied(100,220,155,alpha));
                        ui.label(egui::RichText::new("СИСТЕМА АКТИВНА").size(10.0).color(egui::Color32::from_rgb(115,205,155)));
                    });
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let transition = if self.animations_enabled {
                    (self.page_transition_at.elapsed().as_secs_f32() / 0.42).clamp(0.0, 1.0)
                } else { 1.0 };
                // Ease-out cubic. The actual page content fades in while rising
                // into place; no full-screen black overlay or abrupt flash.
                let eased = 1.0 - (1.0 - transition).powi(3);
                let saved_opacity = 1.0_f32;
                ui.set_opacity(saved_opacity * eased);
                ui.add_space(12.0 + (1.0 - eased) * 26.0);
                match self.page {
                    Page::Home => self.show_home(ui),
                    Page::Monitoring => self.show_monitoring(ui),
                    Page::CpuControl => self.show_cpu_control(ui),
                    Page::Profiles => self.show_profiles(ui),
                    Page::Settings => self.show_settings(ui),
                }
                if let Some(error) = &self.last_error {
                    ui.add_space(12.0);
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Ошибка мониторинга: {error}"));
                }
                if let Some(error) = self.update_checker.error() {
                    ui.add_space(8.0);
                    ui.small(format!("Проверка обновлений: {error}"));
                }
                ui.set_opacity(saved_opacity);
                if self.animations_enabled && transition < 1.0 {
                    ctx.request_repaint();
                }
            });
        });

        if let Some(info) = self.update_checker.info() {
            if !self.update_dialog_dismissed {
                self.show_update_dialog(ctx, &info);
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn set_windows_autostart(enabled: bool) -> Result<(), String> {
    use std::process::Command;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let value = format!("\"{}\"", executable.display());
        let output = Command::new("reg.exe").args(["add", KEY, "/v", "GetTrottingStop", "/t", "REG_SZ", "/d", &value, "/f"]).output().map_err(|error| error.to_string())?;
        if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_string()) }
    } else {
        let output = Command::new("reg.exe").args(["delete", KEY, "/v", "GetTrottingStop", "/f"]).output().map_err(|error| error.to_string())?;
        if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_string()) }
    }
}
