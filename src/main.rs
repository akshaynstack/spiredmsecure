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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SpiredmSecure")
            .with_decorations(false)
            .with_inner_size([1380.0, 880.0])
            .with_min_inner_size([1080.0, 700.0]),
        ..Default::default()
    };

    eframe::run_native(
        "SpiredmSecure",
        options,
        Box::new(|cc| Ok(Box::new(app::SpiredmApp::new(cc)))),
    )
}
