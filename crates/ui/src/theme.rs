//! Farben und Grundstil: schwarzer Kontaktbogen, gelber Bildcursor, rote Stiftmarkierung.

use egui::{Color32, CornerRadius, Stroke, Visuals};

pub const CURSOR_YELLOW: Color32 = Color32::from_rgb(255, 207, 31);
pub const SELECTION_RED: Color32 = Color32::from_rgb(214, 79, 61);
pub const SHEET: Color32 = Color32::from_rgb(14, 14, 15);
pub const PANEL: Color32 = Color32::from_rgb(28, 28, 30);
pub const MUTED: Color32 = Color32::from_rgb(150, 150, 155);
pub const GOLDEN: Color32 = Color32::from_rgb(255, 207, 31);
pub const DIAGONAL: Color32 = Color32::from_rgba_premultiplied(209, 209, 209, 209);

pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = Color32::from_rgb(34, 34, 37);
    v.extreme_bg_color = Color32::from_rgb(20, 20, 22);
    v.selection.bg_fill = Color32::from_rgb(120, 96, 20);
    v.selection.stroke = Stroke::new(1.0, CURSOR_YELLOW);
    v.hyperlink_color = CURSOR_YELLOW;
    v.window_corner_radius = CornerRadius::same(10);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.button_padding = egui::vec2(7.0, 3.0);
        s.interaction.tooltip_delay = 0.35;
    });
}
