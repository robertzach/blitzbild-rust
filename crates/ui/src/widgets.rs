//! Kleine Zeichenbausteine: Tastenkappen, Stiftkreis, Foto mit Drehung und Hilfslinien.

use crate::theme;
use blitzbild_core::geometry::{Seg, golden_lines, harmonic_lines};
use egui::emath::Rot2;
use egui::epaint::{CubicBezierShape, Mesh};
use egui::{
    Color32, Painter, Pos2, Rect, Response, Sense, Stroke, TextureHandle, Ui, Vec2, pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Guide {
    #[default]
    Off,
    Gold,
    Diag,
    Both,
}

impl Guide {
    pub fn gold(self) -> bool {
        matches!(self, Guide::Gold | Guide::Both)
    }
    pub fn diag(self) -> bool {
        matches!(self, Guide::Diag | Guide::Both)
    }
    pub fn toggle_gold(self) -> Self {
        match self {
            Guide::Diag => Guide::Both,
            Guide::Both => Guide::Diag,
            Guide::Gold => Guide::Off,
            Guide::Off => Guide::Gold,
        }
    }
    pub fn toggle_diag(self) -> Self {
        match self {
            Guide::Gold => Guide::Both,
            Guide::Both => Guide::Gold,
            Guide::Diag => Guide::Off,
            Guide::Off => Guide::Diag,
        }
    }
}

/// Tastenkappe wie in der Befehlspalette.
pub fn keycap(ui: &mut Ui, key: &str) -> Response {
    if key.is_empty() {
        return ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
    }
    let font = egui::FontId::monospace(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(key.to_string(), font, theme::MUTED);
    let size = vec2((galley.size().x + 8.0).max(17.0), 17.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        3.0,
        Color32::from_white_alpha(14),
        Stroke::new(0.7, Color32::from_white_alpha(50)),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.center() - galley.size() / 2.0, galley, theme::MUTED);
    resp
}

/// Handgezeichneter Kreis wie mit dem Fettstift auf dem Kontaktbogen.
pub fn pencil_circle(p: &Painter, r: Rect, stroke: Stroke) {
    let pt = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
    let segs = [
        [
            pt(0.82, 0.10),
            pt(0.53, -0.05),
            pt(0.08, 0.01),
            pt(0.03, 0.48),
        ],
        [
            pt(0.03, 0.48),
            pt(-0.02, 0.80),
            pt(0.18, 0.98),
            pt(0.52, 0.96),
        ],
        [
            pt(0.52, 0.96),
            pt(0.83, 0.96),
            pt(0.97, 0.77),
            pt(0.97, 0.48),
        ],
        [
            pt(0.97, 0.48),
            pt(0.99, 0.28),
            pt(0.87, 0.12),
            pt(0.75, 0.07),
        ],
    ];
    for s in segs {
        p.add(CubicBezierShape::from_points_stroke(
            s,
            false,
            Color32::TRANSPARENT,
            stroke,
        ));
    }
}

/// Zeichnet ein Foto in `view`, eingepasst, um `turns` Vierteldrehungen gedreht,
/// mit Zoom (1 = einpassen) und Verschiebung. Gibt das sichtbare Bildrechteck zurück.
pub fn paint_photo(
    painter: &Painter,
    view: Rect,
    tex: &TextureHandle,
    turns: u8,
    guide: Guide,
    zoom: f32,
    pan: Vec2,
) -> Rect {
    let [w, h] = tex.resolution();
    let (w, h) = (w as f32, h as f32);
    let sideways = turns % 2 == 1;
    let (dw, dh) = if sideways { (h, w) } else { (w, h) };
    let scale = (view.width() / dw).min(view.height() / dh) * zoom;
    let center = view.center() + pan;
    let unrot = Rect::from_center_size(center, vec2(w * scale, h * scale));
    let rot = Rot2::from_angle(turns as f32 * std::f32::consts::FRAC_PI_2);
    let mut mesh = Mesh::with_texture(tex.id());
    mesh.add_rect_with_uv(
        unrot,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    mesh.rotate(rot, center);
    let p = painter.with_clip_rect(view);
    p.add(mesh);
    let map = |x: f64, y: f64| -> Pos2 {
        let q = unrot.min + vec2(x as f32 * scale, y as f32 * scale);
        center + rot * (q - center)
    };
    let draw = |segs: Vec<Seg>, color: Color32| {
        for s in segs {
            p.line_segment(
                [map(s.a.x, s.a.y), map(s.b.x, s.b.y)],
                Stroke::new(1.3, color),
            );
        }
    };
    let (iw, ih) = (w as f64, h as f64);
    if guide.diag() {
        draw(harmonic_lines(iw, ih), theme::DIAGONAL);
    }
    if guide.gold() {
        draw(golden_lines(iw, ih), theme::GOLDEN);
    }
    Rect::from_center_size(center, vec2(dw * scale, dh * scale))
}
