//! Großansicht mit Zoom, Drehen, Hilfslinien und Vergleich mit dem Best Shot.

use crate::app::BlitzbildApp;
use crate::textures::{DETAIL_PX, GRID_PX, ZOOM_PX};
use crate::theme;
use crate::widgets::{keycap, paint_photo};
use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Ui, vec2};

impl BlitzbildApp {
    pub(crate) fn detail_view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(name) = self.detail.clone() else {
            return;
        };
        let items = self.items();
        egui::Panel::top("detail-head")
            .frame(egui::Frame::NONE.fill(theme::PANEL).inner_margin(6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button("‹ Kontaktbogen")
                        .on_hover_text("Zurück · Esc oder Leertaste")
                        .clicked()
                    {
                        self.inspect(&ctx, None);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(items.last() != Some(&name), egui::Button::new("›"))
                            .clicked()
                        {
                            self.step(&ctx, 1);
                        }
                        if ui
                            .add_enabled(items.first() != Some(&name), egui::Button::new("‹"))
                            .clicked()
                        {
                            self.step(&ctx, -1);
                        }
                        if let Some(i) = items.iter().position(|n| *n == name) {
                            ui.label(
                                RichText::new(format!("{} / {}", i + 1, items.len()))
                                    .small()
                                    .color(theme::MUTED),
                            );
                        }
                    });
                });
            });
        egui::Panel::bottom("detail-foot")
            .frame(egui::Frame::NONE.fill(theme::PANEL).inner_margin(8.0))
            .show(ui, |ui| {
                self.detail_footer(ui, &name);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::BLACK))
            .show(ui, |ui| {
                let area = ui.available_rect_before_wrap();
                let best = self.library.best().map(str::to_string);
                let split =
                    self.comparing && best.is_some() && best.as_deref() != Some(name.as_str());
                if split {
                    let best = best.unwrap();
                    let (a, b) = if area.width() > 680.0 {
                        let mid = area.center().x;
                        (
                            Rect::from_min_max(area.min, egui::pos2(mid - 1.0, area.max.y)),
                            Rect::from_min_max(egui::pos2(mid + 1.0, area.min.y), area.max),
                        )
                    } else {
                        let mid = area.center().y;
                        (
                            Rect::from_min_max(area.min, egui::pos2(area.max.x, mid - 1.0)),
                            Rect::from_min_max(egui::pos2(area.min.x, mid + 1.0), area.max),
                        )
                    };
                    self.photo(ui, a, &best, 1.0, egui::Vec2::ZERO);
                    let tag = Rect::from_min_size(a.min + vec2(8.0, 8.0), vec2(74.0, 22.0));
                    ui.painter()
                        .rect_filled(tag, 11.0, Color32::from_black_alpha(180));
                    ui.painter().text(
                        tag.center(),
                        Align2::CENTER_CENTER,
                        "Best Shot",
                        FontId::proportional(12.0),
                        Color32::WHITE,
                    );
                    self.photo(ui, b, &name, self.zoom, self.pan);
                    self.pan_zoom(ui, b);
                } else {
                    self.photo(ui, area, &name, self.zoom, self.pan);
                    self.pan_zoom(ui, area);
                }
            });
    }

    fn photo(&mut self, ui: &mut Ui, rect: Rect, name: &str, zoom: f32, pan: egui::Vec2) {
        let Some(path) = self.path(name) else { return };
        let want = if zoom > 1.0 { ZOOM_PX } else { DETAIL_PX };
        let tex = self
            .textures
            .get(&path, want)
            .or_else(|| {
                (want == ZOOM_PX)
                    .then(|| self.textures.peek(&path, DETAIL_PX))
                    .flatten()
            })
            .or_else(|| self.textures.peek(&path, GRID_PX));
        let painter = ui.painter_at(rect);
        match tex {
            Some(t) => {
                paint_photo(&painter, rect, &t, self.turns(name), self.guide, zoom, pan);
            }
            None if self.textures.failed(&path, want) => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Bild kann nicht gelesen werden",
                    FontId::proportional(16.0),
                    Color32::WHITE,
                );
            }
            None => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "…",
                    FontId::proportional(28.0),
                    theme::MUTED,
                );
            }
        }
    }

    fn pan_zoom(&mut self, ui: &mut Ui, rect: Rect) {
        let resp = ui.interact(rect, ui.scope_id().with("pan"), Sense::click_and_drag());
        if self.zoom > 1.0 && resp.dragged() {
            self.pan += resp.drag_delta();
            let limit = rect.size() * (self.zoom - 1.0) * 0.5 + vec2(40.0, 40.0);
            self.pan = self.pan.clamp(-limit, limit);
        }
        if resp.double_clicked() {
            if self.zoom > 1.0 {
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
            } else {
                self.zoom = 2.0;
            }
        }
        // Strg + Mausrad zoomt
        let scroll = ui.input(|i| {
            if i.modifiers.command {
                i.smooth_scroll_delta.y
            } else {
                0.0
            }
        });
        if resp.hovered() && scroll != 0.0 {
            self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(1.0, 4.0);
            if self.zoom == 1.0 {
                self.pan = egui::Vec2::ZERO;
            }
        }
    }

    fn detail_footer(&mut self, ui: &mut Ui, name: &str) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                if let Some(line) = self.local_line(name) {
                    ui.add(
                        egui::Label::new(RichText::new(line).small().color(theme::MUTED)).wrap(),
                    );
                }
                if let Some(line) = self.verdict_line(name) {
                    ui.add(
                        egui::Label::new(RichText::new(line).small().color(theme::MUTED)).wrap(),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let private = self.library.is_private(name);
                if ui
                    .button(if private { "🔒" } else { "🔓" })
                    .on_hover_text(if private {
                        "KI-Sperre aufheben · L"
                    } else {
                        "Dieses Bild für KI sperren · L"
                    })
                    .clicked()
                {
                    self.toggle_private(name);
                }
                let best = self.library.best() == Some(name);
                keycap(ui, "B");
                let label = if best {
                    RichText::new("◉ Best Shot").color(theme::SELECTION_RED)
                } else {
                    RichText::new("○ Best Shot")
                };
                if ui
                    .button(label)
                    .on_hover_text("Ein Best Shot pro Buch · B")
                    .clicked()
                {
                    self.library.best_shot(name);
                }
                if let Some(b) = self.library.best()
                    && b != name
                {
                    let t = if self.comparing {
                        "Einzelbild"
                    } else {
                        "Mit Best Shot vergleichen"
                    };
                    if ui
                        .button(t)
                        .on_hover_text("Mit Best Shot vergleichen · V")
                        .clicked()
                    {
                        self.comparing = !self.comparing;
                        self.zoom = 1.0;
                        self.pan = egui::Vec2::ZERO;
                    }
                }
                let picked = self.library.is_picked(name);
                keycap(ui, "X");
                let label = if picked {
                    RichText::new("✔ Ausgewählt").color(theme::SELECTION_RED)
                } else {
                    RichText::new("+ Auswählen")
                };
                if ui.button(label).clicked() {
                    self.toggle_pick(&ctx, name);
                }
            });
        });
    }

    /// Zeile mit KI-Urteil in der Großansicht (ab Phase 2).
    pub(crate) fn local_line(&self, name: &str) -> Option<String> {
        let m = self.local.values.get(name)?;
        let mut line = match self.local_scores.get(name) {
            Some(s) => format!("Lokal · {s}/100 · {}", m.summary()),
            None => format!("Lokal · {}", m.summary()),
        };
        if let Some(m) = self.series.get(name) {
            line += &format!(" · Serie {} ({} Bilder)", m.series, m.size);
            if m.best {
                line += ", bestes Bild";
            } else if m.duplicate {
                line += &format!(
                    ", Beinahe-Duplikat (−{} Punkte)",
                    self.settings.series.duplicate_penalty
                );
            }
        }
        Some(line)
    }

    pub(crate) fn verdict_line(&self, name: &str) -> Option<String> {
        if !self.online || self.library.is_private(name) {
            return None;
        }
        let v = self.reviews.values.get(name)?;
        let provider = self
            .reviews
            .profile
            .as_ref()
            .map(|p| p.name.as_str())
            .unwrap_or("KI");
        Some(format!(
            "{provider} · {}/100 (Moment {}, Komposition {}, Licht {}, Ausführung {}) · {}",
            v.score(),
            v.moment,
            v.composition,
            v.light,
            v.craft,
            v.reason
        ))
    }
}
