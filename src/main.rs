#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod install;
mod model;
mod telemetry;
mod theme;
mod tray;
mod updater;
mod views;
mod widgets;

fn main() -> eframe::Result {
    // Uninstall entry point (used by the settings modal and "Add or remove programs").
    if std::env::args().any(|a| a == "--uninstall") {
        if let Some(inno) = install::inno_uninstaller() {
            // Installed via SpiredmSecure-Setup: let its uninstaller remove
            // files, shortcuts, startup entry and registry entries cleanly.
            let _ = std::process::Command::new(&inno)
                .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
                .spawn();
        } else {
            let _ = install::uninstall();
        }
        return Ok(());
    }

    // Launched by the Windows startup entry: installed copy starts hidden in the tray.
    let start_hidden = install::is_installed_running() && install::started_in_background();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SpiredmSecure")
        .with_decorations(false)
        .with_inner_size([1380.0, 880.0])
        .with_min_inner_size([1080.0, 700.0])
        .with_visible(!start_hidden);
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
        Box::new(move |cc| Ok(Box::new(app::SpiredmApp::new(cc, start_hidden)))),
    )
}
