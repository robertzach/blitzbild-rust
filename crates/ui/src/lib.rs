#![allow(deprecated)] // egui 0.38: Id::new bleibt für stabile, aus Namen abgeleitete IDs
//! Oberfläche von Blitzbild (egui/eframe).

mod app;
mod chrome;
mod detail;
mod dialogs;
mod grid;
mod local;
mod reviews;
mod settings;
mod textures;
pub mod theme;
mod variants;
mod widgets;

pub use app::BlitzbildApp;

/// Fenster-Icon (PNG, 256 px).
pub const ICON_PNG: &[u8] = include_bytes!("../../../assets/icon-256.png");

pub fn icon_data() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    Some(egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}
