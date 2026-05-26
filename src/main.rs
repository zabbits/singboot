#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod core;

use app::SingbootApp;
use eframe::egui;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icons/runtime/app-icon.png");

fn main() -> eframe::Result {
    let viewport = egui::ViewportBuilder::default()
        .with_title("singboot")
        .with_inner_size([420.0, 560.0])
        .with_min_inner_size([360.0, 480.0])
        .with_resizable(true)
        .with_decorations(false)
        .with_icon(app_icon());

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "singboot",
        options,
        Box::new(|cc| Ok(Box::new(SingbootApp::new(cc)))),
    )
}

fn app_icon() -> egui::IconData {
    let image = image::load_from_memory(APP_ICON_PNG)
        .expect("embedded app icon must be a valid PNG")
        .into_rgba8();
    let (width, height) = image.dimensions();

    egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}
