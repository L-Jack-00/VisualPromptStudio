#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod clipboard_io;
mod cutout;
mod guide_board;
mod model;
mod prompt;
mod ui;

#[cfg(test)]
mod tests;

use app::VisualPromptApp;
use eframe::egui;
use std::sync::Arc;

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/app_icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Visual Prompt Studio")
        .with_inner_size([1360.0, 840.0])
        .with_min_inner_size([1024.0, 680.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Visual Prompt Studio",
        options,
        Box::new(|cc| Ok(Box::new(VisualPromptApp::new(cc)))),
    )
}
