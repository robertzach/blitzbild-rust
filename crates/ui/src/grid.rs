//! Kontaktbogen: virtualisiertes Raster mit Vorschaubildern.

use crate::app::BlitzbildApp;
use crate::textures::GRID_PX;
use crate::theme;
use crate::widgets::{paint_photo, pencil_circle};
use blitzbild_core::Command;
use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};

const PAD: f32 = 16.0;
const GAP: f32 = 12.0;
const ROW_GAP: f32 = 16.0;
const CAPTION: f32 = 20.0;

impl BlitzbildApp {
    pub(crate) fn grid(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.library.folder().is_none() {
            if self.loading.is_some() {
                ui.centered_and_justified(|ui| ui.spinner());
            } else {
                self.welcome(ui);
            }
            return;
        }
        let items = self.items();
        if items.is_empty() {
            self.empty_state(ui);
            return;
        }
        let avail = ui.available_width();
        let tile = self.settings.tile_width;
        let cols = (((avail - 2.0 * PAD + GAP) / (tile + GAP)).floor() as usize).max(1);
        self.columns = cols;
        let w = ((avail - 2.0 * PAD - GAP * (cols as f32 - 1.0)) / cols as f32).max(40.0);
        let img_h = w / 1.45;
        let row_h = img_h + 6.0 + CAPTION;
        let layout = self.layout_rows(&items, cols);
        self.rows = layout.clone();
        let rows = layout.len();
        let total_h = 2.0 * PAD + rows as f32 * row_h + (rows as f32 - 1.0) * ROW_GAP;
        let active = self.target();
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let pointer_moved = pointer.is_some() && pointer != self.pointer_at_key;
        let modal = self.dialog.is_some();
        let mut new_hover: Option<String> = None;
        let cursor_row = self
            .cursor
            .as_ref()
            .and_then(|c| items.iter().position(|n| n == c))
            .and_then(|i| layout.iter().position(|r| r.contains(&i)));
        let scroll_to = if self.scroll_to_cursor && self.hovered.is_none() {
            cursor_row
        } else {
            None
        };
        self.scroll_to_cursor = false;
        let page = if modal { None } else { self.page.take() };
        let mut page_cursor: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("grid")
            .auto_shrink(false)
            .show_viewport(ui, |ui, viewport| {
                ui.set_min_size(vec2(avail, total_h));
                let origin = ui.min_rect().min;
                let stride = row_h + ROW_GAP;
                if let Some(dir) = page {
                    let h = viewport.height();
                    let top = (viewport.min.y + f32::from(dir) * (h - ROW_GAP))
                        .clamp(0.0, (total_h - h).max(0.0));
                    ui.scroll_to_rect(
                        Rect::from_min_size(origin + vec2(0.0, top), vec2(avail, h)),
                        Some(egui::Align::TOP),
                    );
                    let r = (((top - PAD) / stride).ceil().max(0.0) as usize)
                        .min(rows.saturating_sub(1));
                    page_cursor = layout.get(r).and_then(|r| items.get(r.start)).cloned();
                } else if let Some(r) = scroll_to {
                    let rect = Rect::from_min_size(
                        origin + vec2(0.0, PAD + r as f32 * stride - 4.0),
                        vec2(avail, row_h + 8.0),
                    );
                    ui.scroll_to_rect(rect, None);
                }
                let first = ((viewport.min.y - PAD) / stride).floor().max(0.0) as usize;
                let last = (((viewport.max.y - PAD) / stride).ceil().max(0.0) as usize)
                    .min(rows.saturating_sub(1));
                for r in first..=last {
                    let Some(range) = layout.get(r) else { break };
                    for (c, idx) in range.clone().enumerate() {
                        let Some(name) = items.get(idx) else { break };
                        let rect = Rect::from_min_size(
                            origin + vec2(PAD + c as f32 * (w + GAP), PAD + r as f32 * stride),
                            vec2(w, row_h),
                        );
                        let is_active = active.as_deref() == Some(name.as_str());
                        if !modal && pointer_moved && ui.rect_contains_pointer(rect) {
                            new_hover = Some(name.clone());
                        }
                        self.card(ui, &ctx, rect, img_h, name, is_active);
                    }
                }
                // Vorladen: die nächsten zwei Reihen
                let from = layout.get(last + 1).map_or(items.len(), |r| r.start);
                let to = layout
                    .get(last + 2)
                    .or(layout.last())
                    .map_or(items.len(), |r| r.end)
                    .max(from);
                let ahead = from..to;
                for name in &items[ahead] {
                    if let Some(p) = self.path(name) {
                        self.textures.request(&p, GRID_PX);
                    }
                }
            });
        if let Some(name) = page_cursor {
            self.hovered = None;
            self.pointer_at_key = pointer;
            self.cursor = Some(name);
            return;
        }
        if !modal {
            if let Some(h) = new_hover {
                if self.hovered.as_ref() != Some(&h) {
                    self.cursor = Some(h.clone());
                }
                self.hovered = Some(h);
            } else if pointer_moved || pointer.is_none() {
                self.hovered = None;
            }
        }
    }

    /// Zeilen: höchstens `cols` Bilder; mit „Serien als eigene Zeilen“ beginnt jede Serie
    /// (und das erste Bild nach einer Serie) eine neue Zeile.
    pub(crate) fn layout_rows(&self, items: &[String], cols: usize) -> Vec<std::ops::Range<usize>> {
        let split = self.settings.series_rows && !self.manual_sequence();
        let key = |n: &String| self.series.get(n).map(|m| m.series);
        let mut out = Vec::new();
        let mut start = 0;
        for i in 1..=items.len() {
            if i == items.len()
                || i - start >= cols
                || (split && key(&items[i - 1]) != key(&items[i]))
            {
                out.push(start..i);
                start = i;
            }
        }
        out
    }

    fn card(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        rect: Rect,
        img_h: f32,
        name: &str,
        active: bool,
    ) {
        let img_rect = Rect::from_min_size(rect.min, vec2(rect.width(), img_h));
        let caption_rect = Rect::from_min_max(pos2(rect.min.x, img_rect.max.y + 6.0), rect.max);
        let picked = self.library.is_picked(name);
        let is_best = self.library.best() == Some(name);
        let hovered = self.hovered.as_deref() == Some(name);
        let painter = ui.painter_at(rect.expand(4.0));
        let id = Id::new(("card", name));

        // Bild
        painter.rect_filled(img_rect, 5.0, Color32::BLACK);
        let path = self.path(name);
        let turns = self.turns(name);
        if let Some(p) = &path {
            if let Some(tex) = self.textures.get(p, GRID_PX) {
                paint_photo(
                    &painter.with_clip_rect(img_rect),
                    img_rect,
                    &tex,
                    turns,
                    self.guide,
                    1.0,
                    egui::Vec2::ZERO,
                );
            } else if self.textures.failed(p, GRID_PX) {
                painter.text(
                    img_rect.center(),
                    Align2::CENTER_CENTER,
                    "⚠",
                    FontId::proportional(22.0),
                    Color32::WHITE,
                );
            }
        }
        if is_best {
            pencil_circle(
                &painter,
                img_rect.shrink(3.0),
                Stroke::new(3.0, theme::SELECTION_RED),
            );
        }
        // Bewertung als Zahl oben links
        if let Some(r) = self.rating(name) {
            let auto = self.settings.auto_pick && r >= self.settings.auto_threshold;
            let galley =
                painter.layout_no_wrap(r.to_string(), FontId::monospace(12.0), Color32::BLACK);
            let badge = Rect::from_min_size(
                img_rect.min + vec2(6.0, 6.0),
                galley.size() + vec2(10.0, 4.0),
            );
            painter.rect_filled(
                badge,
                4.0,
                if auto {
                    theme::CURSOR_YELLOW
                } else {
                    Color32::from_white_alpha(225)
                },
            );
            painter.galley(badge.min + vec2(5.0, 2.0), galley, Color32::BLACK);
            let local = self.local_scores.get(name);
            let ai = self.ai_scores.get(name);
            let detail = match (local, ai) {
                (Some(l), Some(a)) => format!("lokal {l} · KI {a}"),
                (Some(l), None) => format!("lokal {l}"),
                (None, Some(a)) => format!("KI {a}"),
                (None, None) => String::new(),
            };
            ui.interact(badge, id.with("rating"), Sense::hover())
                .on_hover_text(if self.model_store.missing().is_empty() {
                    format!("Bewertung {r} ({detail})")
                } else {
                    format!("Bewertung {r} ({detail}, ohne fehlende Modelle)")
                });
        }
        let manual = self.manual_sequence();
        let resp = ui.interact(
            img_rect,
            id,
            if manual {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        if manual {
            if resp.clicked() {
                self.inspect(ctx, Some(name.to_string()));
            }
        } else {
            // Klick markiert mit X; ein Doppelklick hebt das wieder auf und öffnet das Bild.
            if resp.clicked() {
                self.cursor = Some(name.to_string());
                self.toggle_pick(ctx, name);
            }
            if resp.double_clicked() {
                self.inspect(ctx, Some(name.to_string()));
            }
        }
        if manual {
            if resp.dragged() {
                resp.dnd_set_drag_payload(name.to_string());
            }
            if let Some(payload) = resp.dnd_hover_payload::<String>()
                && payload.as_str() != name
            {
                painter.rect_stroke(
                    img_rect.expand(3.0),
                    6.0,
                    Stroke::new(2.0, theme::CURSOR_YELLOW),
                    StrokeKind::Outside,
                );
            }
            if let Some(payload) = resp.dnd_release_payload::<String>() {
                self.library.move_pick(&payload, name);
            }
        }
        resp.context_menu(|ui| self.card_menu(ui, ctx, name));

        // Hinweisleiste beim Überfahren
        if hovered && self.settings.tile_width >= 155.0 {
            let bar = Rect::from_min_max(pos2(img_rect.min.x, img_rect.max.y - 20.0), img_rect.max);
            painter.rect_filled(
                bar,
                CornerRadius {
                    sw: 5,
                    se: 5,
                    ..Default::default()
                },
                Color32::from_black_alpha(170),
            );
            let hint = if self.settings.tile_width >= 215.0 {
                "Klick X · Doppelklick groß · P Pick & weiter"
            } else {
                "Klick X · Doppelklick groß"
            };
            painter.text(
                bar.left_center() + vec2(6.0, 0.0),
                Align2::LEFT_CENTER,
                hint,
                FontId::proportional(10.5),
                Color32::WHITE,
            );
        }

        // Auswahl-Knopf oben rechts
        let btn = Rect::from_center_size(
            pos2(img_rect.max.x - 16.0, img_rect.min.y + 16.0),
            vec2(22.0, 22.0),
        );
        let b = ui
            .interact(btn, id.with("pick"), Sense::click())
            .on_hover_text(if picked {
                "Aus Auswahl entfernen"
            } else {
                "Für Fotobuch auswählen"
            });
        let alpha = if picked || hovered { 1.0 } else { 0.18 };
        painter.circle_filled(
            btn.center(),
            11.0,
            Color32::from_black_alpha((166.0 * alpha) as u8),
        );
        let (glyph, color) = if picked {
            ("✔", theme::SELECTION_RED)
        } else {
            ("+", Color32::WHITE)
        };
        painter.text(
            btn.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(15.0),
            color.gamma_multiply(alpha),
        );
        if b.clicked() {
            self.toggle_pick(ctx, name);
        }

        // Rahmen
        if active {
            painter.rect_stroke(
                img_rect,
                5.0,
                Stroke::new(5.0, Color32::from_black_alpha(204)),
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                img_rect,
                5.0,
                Stroke::new(3.0, theme::CURSOR_YELLOW),
                StrokeKind::Inside,
            );
        } else if picked {
            painter.rect_stroke(
                img_rect,
                5.0,
                Stroke::new(1.5, theme::SELECTION_RED),
                StrokeKind::Inside,
            );
        }

        // Bildunterschrift
        let cap = ui.interact(caption_rect, id.with("caption"), Sense::click());
        if cap.clicked() {
            self.cursor = Some(name.to_string());
        }
        let position = if self.selection {
            self.library.pick_position(name)
        } else {
            None
        };
        let variant = self.variants.iter().any(|v| v == name);
        let private = self.library.is_private(name);
        let stem = std::path::Path::new(name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut name_rect = caption_rect;
        if self.library.is_auto(name) {
            name_rect.max.x -= 28.0;
            painter.text(
                caption_rect.right_top() + vec2(0.0, 7.0),
                Align2::RIGHT_CENTER,
                "auto",
                FontId::proportional(10.0),
                theme::MUTED,
            );
        }
        ui.scope_builder(UiBuilder::new().max_rect(name_rect), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if variant {
                    ui.label(RichText::new("▣").color(theme::CURSOR_YELLOW))
                        .on_hover_text("Vergleichsvariante");
                }
                if is_best {
                    ui.label(RichText::new("◎").color(theme::SELECTION_RED))
                        .on_hover_text("Best Shot");
                }
                if private {
                    ui.label("🔒").on_hover_text("KI-Sperre");
                }
                if let Some(m) = self.series.get(name) {
                    let k = m.series;
                    let (text, color, hover) = if m.best && self.settings.series.highlight_best {
                        (
                            format!("S{k} ✔"),
                            theme::CURSOR_YELLOW,
                            format!("Bestes Bild der Serie {k} ({} Bilder)", m.size),
                        )
                    } else if m.duplicate {
                        (
                            format!("S{k} ~"),
                            theme::MUTED,
                            format!("Beinahe-Duplikat in Serie {k} ({} Bilder)", m.size),
                        )
                    } else {
                        (
                            format!("S{k}"),
                            theme::MUTED,
                            format!("Serie {k} · {} ähnliche Bilder", m.size),
                        )
                    };
                    ui.label(RichText::new(text).small().monospace().color(color))
                        .on_hover_text(hover);
                }
                if let Some(p) = position {
                    ui.label(
                        RichText::new(format!("{:02}", p + 1))
                            .monospace()
                            .color(theme::SELECTION_RED),
                    );
                }
                let mut text = RichText::new(stem).small();
                if active {
                    text = text.strong().color(Color32::WHITE);
                }
                ui.add(egui::Label::new(text).truncate());
            });
        });
    }

    pub(crate) fn card_menu(&mut self, ui: &mut Ui, ctx: &egui::Context, name: &str) {
        let n = name.to_string();
        let private = self.library.is_private(name);
        let variant = self.variants.contains(&n);
        if ui
            .add_enabled(
                !private,
                egui::Button::new(if variant {
                    "Vergleichsmarke lösen · M"
                } else {
                    "Für Vergleich markieren · M"
                }),
            )
            .clicked()
        {
            self.pin_cursor(ctx, Some(n.clone()));
            self.toggle_variant(&n);
            ui.close();
        }
        let best = self.library.best() == Some(name);
        if ui
            .button(if best {
                "Best Shot aufheben"
            } else {
                "Als Best Shot markieren"
            })
            .clicked()
        {
            self.library.best_shot(name);
            ui.close();
        }
        if ui
            .button(if private {
                "KI-Sperre aufheben"
            } else {
                "Dieses Bild für KI sperren"
            })
            .clicked()
        {
            self.toggle_private(name);
            ui.close();
        }
        if ui.button("Großansicht").clicked() {
            self.inspect(ctx, Some(n.clone()));
            ui.close();
        }
        if ui.button("Aussortieren").clicked() {
            self.discard(ctx, name);
            ui.close();
        }
        let picked = self.library.is_picked(name);
        if ui
            .button(if picked { "Entfernen" } else { "Auswählen" })
            .clicked()
        {
            self.toggle_pick(ctx, name);
            ui.close();
        }
        if ui.button("Ansicht drehen").clicked() {
            self.rotate(name);
            ui.close();
        }
        if ui.button("Im Explorer zeigen").clicked() {
            if let Some(p) = self.path(name)
                && let Err(e) = blitzbild_platform::reveal(&p)
            {
                self.errors.push(e);
            }
            ui.close();
        }
        if self.manual_sequence() {
            let picks = self.library.picks();
            ui.separator();
            if ui
                .add_enabled(
                    picks.first().map(String::as_str) != Some(name),
                    egui::Button::new("Im Fotobuch nach vorn"),
                )
                .clicked()
            {
                self.library.shift_pick(name, -1);
                ui.close();
            }
            if ui
                .add_enabled(
                    picks.last().map(String::as_str) != Some(name),
                    egui::Button::new("Im Fotobuch nach hinten"),
                )
                .clicked()
            {
                self.library.shift_pick(name, 1);
                ui.close();
            }
        }
        let _ = Command::Pick;
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            if self.selection {
                ui.heading("Deine Fotobuchauswahl");
                ui.label(
                    RichText::new("Markiere Bilder im Kontaktbogen mit X.").color(theme::MUTED),
                );
                if ui.button("Alle Bilder zeigen").clicked() {
                    self.show_selection(&ctx, false);
                }
            } else {
                ui.heading("Bildordner öffnen");
                ui.label(RichText::new(&self.status).color(theme::MUTED));
                if ui.button("Ordner wählen …").clicked() {
                    self.choose_folder();
                }
            }
        });
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.5 - 150.0).max(20.0));
            let tex = self.icon_texture(ui.ctx());
            ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(112.0, 112.0)));
            ui.add_space(8.0);
            ui.heading(RichText::new("Blitzbild").strong().size(26.0));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Öffne einen Bildordner. Mit den Pfeiltasten sichtest du deine Fotos, mit P wählst du aus und gehst weiter.")
                    .color(theme::MUTED),
            );
            ui.add_space(10.0);
            if ui.add(egui::Button::new(RichText::new("Bildordner öffnen …").color(Color32::BLACK)).fill(theme::CURSOR_YELLOW)).clicked() {
                self.choose_folder();
            }
        });
    }
}
