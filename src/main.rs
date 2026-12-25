#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fs_ops;
mod git_ops;
mod syntax;
mod terminal;
mod theme;
mod types;
mod ui;

use std::path::PathBuf;

fn load_window_icon() -> egui::IconData {
    let rgba = include_bytes!("../assets/icon_64.rgba").to_vec();
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}

fn main() -> eframe::Result<()> {
    let initial_folder = std::env::args().nth(1).map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("lightcode")
            .with_icon(load_window_icon())
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "lightcode",
        options,
        Box::new(move |cc| Ok(Box::new(app::LightCodeApp::new(cc, initial_folder)))),
    )
}
