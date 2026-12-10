//! Variantenvergleich: markierte Bilder als nummerierter Kontaktbogen an ein Modell,
//! das mit Blick aufs Buchziel eine Rangfolge liefert.

use crate::app::BlitzbildApp;
use crate::dialogs::Dialog;
use crate::textures::GRID_PX;
use crate::theme;
use crate::widgets::paint_photo;
use blitzbild_ai::{BookVerdict, Profile};
use crossbeam_channel::Receiver;
use egui::{Id, Modal, RichText, Sense, Stroke, StrokeKind, vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct VariantState {
    pub goal: String,
    pub provider: usize,
    pub verdict: Option<BookVerdict>,
    pub error: Option<String>,
    pub photos: Vec<String>,
    rx: Option<Receiver<Result<BookVerdict, String>>>,
    cancel: Option<Arc<AtomicBool>>,
}

impl Dialog {
    pub fn variants(goal: String, providers: &[Profile]) -> Self {
        // Vorgabe: erster lokaler Anbieter (wie LM Studio in der macOS-Version)
        let provider = providers.iter().position(Profile::is_local).unwrap_or(0);
        Dialog::Variants(Box::new(VariantState {
            goal,
            provider,
            verdict: None,
            error: None,
            photos: Vec::new(),
            rx: None,
            cancel: None,
        }))
    }
}

impl BlitzbildApp {
    pub(crate) fn variants_ui(&mut self, ctx: &egui::Context, st: &mut VariantState) -> bool {
        if st.rx.is_none() && st.verdict.is_none() {
            st.photos = self.library.allowed(&self.variants);
        }
        if let Some(rx) = &st.rx {
            if let Ok(r) = rx.try_recv() {
                st.rx = None;
                st.cancel = None;
                match r {
                    Ok(v) => st.verdict = Some(v),
                    Err(e) => st.error = Some(e),
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        let running = st.rx.is_some();
        let sequence: Vec<String> = match &st.verdict {
            Some(v) => v
                .ranking
                .iter()
                .filter_map(|i| st.photos.get(i - 1).cloned())
                .collect(),
            None => st.photos.clone(),
        };
        let mut keep = true;
        let mut accept: Option<String> = None;
        let r = Modal::new(Id::new("variants")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.heading("Variantenvergleich");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(
                            self.library
                                .book()
                                .map(|b| b.name.clone())
                                .unwrap_or_default(),
                        )
                        .color(theme::MUTED),
                    );
                });
            });
            let edit = ui.add_enabled(
                !running,
                egui::TextEdit::multiline(&mut st.goal)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Buchziel festlegen"),
            );
            if edit.changed() {
                st.verdict = None;
            }
            // Vorschauen
            egui::ScrollArea::vertical()
                .max_height(if sequence.len() <= 5 { 110.0 } else { 190.0 })
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (index, name) in sequence.iter().enumerate() {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(100.0, 96.0), Sense::hover());
                            let img = egui::Rect::from_min_size(rect.min, vec2(100.0, 76.0));
                            ui.painter().rect_filled(img, 3.0, egui::Color32::BLACK);
                            if let Some(p) = self.path(name)
                                && let Some(t) = self.textures.get(&p, GRID_PX)
                            {
                                paint_photo(
                                    ui.painter(),
                                    img,
                                    &t,
                                    self.turns(name),
                                    crate::widgets::Guide::Off,
                                    1.0,
                                    egui::Vec2::ZERO,
                                );
                            }
                            if st.verdict.is_some() && index == 0 {
                                ui.painter().rect_stroke(
                                    img,
                                    3.0,
                                    Stroke::new(3.0, theme::CURSOR_YELLOW),
                                    StrokeKind::Inside,
                                );
                            }
                            let number =
                                st.photos.iter().position(|n| n == name).unwrap_or(index) + 1;
                            let stem = std::path::Path::new(name)
                                .file_stem()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            ui.painter().text(
                                egui::pos2(rect.min.x, rect.max.y - 9.0),
                                egui::Align2::LEFT_CENTER,
                                format!("{number:02} {stem}"),
                                egui::FontId::monospace(9.5),
                                theme::MUTED,
                            );
                        }
                    });
                });
            if let (Some(v), Some(first)) = (&st.verdict, sequence.first()) {
                let stem = std::path::Path::new(first)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(RichText::new(format!("Favorit · {stem}")).strong());
                ui.add(egui::Label::new(&v.reason).wrap().selectable(true));
            }
            ui.horizontal_wrapped(|ui| {
                for (i, p) in self.settings.providers.iter().enumerate() {
                    if ui
                        .add_enabled(
                            !running,
                            egui::Button::selectable(st.provider == i, &p.name),
                        )
                        .clicked()
                    {
                        st.provider = i;
                        st.verdict = None;
                        st.error = None;
                    }
                }
            });
            if let Some(p) = self.settings.providers.get(st.provider) {
                let note = if p.is_local() {
                    "Auswertung auf diesem Rechner".to_string()
                } else {
                    format!(
                        "Buchziel und markierte Vorschauen werden an {} gesendet",
                        p.name
                    )
                };
                ui.label(
                    RichText::new(format!("{} · {note}", p.model))
                        .small()
                        .color(theme::MUTED),
                );
            }
            if running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!(
                        "Vergleicht {} Varianten fürs Buch …",
                        st.photos.len()
                    ));
                });
            }
            if let Some(e) = &st.error {
                ui.label(RichText::new(e).color(theme::SELECTION_RED).small());
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Schließen").clicked() {
                    keep = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if running {
                    } else if let (Some(_), Some(first)) = (&st.verdict, sequence.first()) {
                        if ui.button("Favorit übernehmen").clicked() {
                            accept = Some(first.clone());
                        }
                    } else {
                        let ok = !st.goal.trim().is_empty() && st.photos.len() >= 2;
                        if ui
                            .add_enabled(ok, egui::Button::new("Vergleich starten"))
                            .clicked()
                        {
                            self.start_comparison(ui.ctx(), st);
                        }
                    }
                });
            });
        });
        if let Some(name) = accept {
            self.library.pick(&name);
            self.pin_cursor(ctx, Some(name));
            keep = false;
        }
        let close = !keep || r.should_close();
        if close && let Some(c) = st.cancel.take() {
            c.store(true, Ordering::Relaxed);
        }
        !close
    }

    fn start_comparison(&mut self, ctx: &egui::Context, st: &mut VariantState) {
        let goal = st.goal.trim().to_string();
        let Some(profile) = self.settings.providers.get(st.provider).cloned() else {
            return;
        };
        if let Some(book) = self.library.book().cloned()
            && book.goal != goal
        {
            self.library.save_book(&book.id, &book.name, &goal);
        }
        let key = match blitzbild_platform::secrets::get(&profile.id) {
            Ok(k) => k,
            // Ohne Schlüsselpflicht (lokale Server) ist ein fehlender Speicher kein Hindernis.
            Err(_) if !profile.key_required => None,
            Err(e) => {
                st.error = Some(e);
                return;
            }
        };
        let paths: Vec<_> = st.photos.iter().filter_map(|n| self.path(n)).collect();
        let n = paths.len();
        let cancel = Arc::new(AtomicBool::new(false));
        st.cancel = Some(cancel.clone());
        st.error = None;
        st.verdict = None;
        let (tx, rx) = crossbeam_channel::bounded(1);
        st.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let sheet = blitzbild_imaging::sheet::contact_sheet(&paths, &|| {
                    cancel.load(Ordering::Relaxed)
                })
                .map_err(|e| e.to_string())?;
                blitzbild_ai::Client::new()
                    .compare(&profile, key.as_deref(), &sheet, &goal, n)
                    .map_err(|e| e.to_string())
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
}
