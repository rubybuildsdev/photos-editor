mod app;
mod clipboard;
mod model;
mod render;

use app::PhotosEditorApp;

fn main() -> eframe::Result<()> {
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
        Box::new(|cc| Ok(Box::new(PhotosEditorApp::new(cc)))),
    )
}
