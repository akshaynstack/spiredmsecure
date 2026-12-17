#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod model;
mod telemetry;
mod theme;
mod updater;
mod views;
mod widgets;

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SpiredmSecure")
        .with_decorations(false)
        .with_inner_size([1380.0, 880.0])
        .with_min_inner_size([1080.0, 700.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "SpiredmSecure",
        options,
        Box::new(|cc| Ok(Box::new(app::SpiredmApp::new(cc)))),
    )
}
