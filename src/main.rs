// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bisection;
mod expr;
mod guide;
mod icons;
mod results;
mod snapshot;
mod theme;

use eframe::egui;

fn main() -> eframe::Result {
    let minimum = [1100.0, 680.0];
    let snapshot_at_minimum = std::env::var_os("BISECTION_SNAPSHOT_DIR").is_some()
        && std::env::var_os("BISECTION_SNAPSHOT_COMPACT").is_some();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Bisection Studio")
            .with_inner_size(if snapshot_at_minimum { minimum } else { [1440.0, 900.0] })
            .with_min_inner_size(minimum)
            .with_icon(theme::icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Bisection Studio",
        options,
        Box::new(|cc| Ok(Box::new(app::BisectionApp::new(cc)))),
    )
}
