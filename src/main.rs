#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod clipboard;
mod decode;
mod model;
mod render;

use app::PhotosEditorApp;

fn main() -> eframe::Result<()> {
    let initial_path = std::env::args().nth(1).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Photos Editor")
            .with_app_id("photos-editor")
            .with_inner_size([1160.0, 740.0])
            .with_min_inner_size([760.0, 500.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "Photos Editor",
        options,
        Box::new(move |cc| Ok(Box::new(PhotosEditorApp::new(cc, initial_path)))),
    )
}
