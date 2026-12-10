//! Dialoge: Befehlspalette, Buch-Editor, Einstellungen, Fehlermeldungen.

use crate::app::BlitzbildApp;
use crate::theme;
use crate::widgets::keycap;
use blitzbild_core::{Command, Library};
use egui::{Id, Key, Modal, RichText};

pub enum Dialog {
    Palette {
        query: String,
        index: usize,
        focus: bool,
    },
    Book {
        id: String,
        name: String,
        goal: String,
    },
    Settings,
}

impl Dialog {
    pub fn palette() -> Self {
        Dialog::Palette {
            query: String::new(),
            index: 0,
            focus: true,
        }
    }

    pub fn book_editor(lib: &Library) -> Self {
        match lib.book() {
            Some(b) => Dialog::Book {
                id: b.id.clone(),
                name: b.name.clone(),
                goal: b.goal.clone(),
            },
            None => Dialog::Book {
                id: Library::new_book_id(),
                name: String::new(),
                goal: String::new(),
            },
        }
    }
}

fn matches(cmd: Command, title: &str, term: &str) -> bool {
    if term.is_empty() {
        return true;
    }
    let t = term.to_lowercase();
    title.to_lowercase().contains(&t)
        || cmd.key().to_lowercase() == t
        || (cmd == Command::Preview && "leertaste space".contains(&t))
}

impl BlitzbildApp {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(err) = self.errors.first().cloned() {
            let r = Modal::new(Id::new("error")).show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.heading("Blitzbild");
                ui.label(err);
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.button("OK").clicked()
                })
                .inner
            });
            if r.inner || r.should_close() {
                self.errors.remove(0);
            }
            return;
        }
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let keep = match &mut dialog {
            Dialog::Palette {
                query,
                index,
                focus,
            } => self.palette_ui(ctx, query, index, focus),
            Dialog::Book { id, name, goal } => self.book_ui(ctx, id, name, goal),
            Dialog::Settings => self.settings_ui(ctx),
        };
        if keep && self.dialog.is_none() {
            self.dialog = Some(dialog);
        }
    }

    fn palette_ui(
        &mut self,
        ctx: &egui::Context,
        query: &mut String,
        index: &mut usize,
        focus: &mut bool,
    ) -> bool {
        let all = self.all_commands();
        let term = query.trim().to_string();
        let filtered: Vec<(Command, String)> = all
            .into_iter()
            .map(|c| (c, self.command_title(c)))
            .filter(|(c, t)| matches(*c, t, &term))
            .collect();
        let (enabled, disabled): (Vec<_>, Vec<_>) =
            filtered.into_iter().partition(|(c, _)| self.enabled(*c));
        let n_enabled = enabled.len();
        let list: Vec<_> = enabled
            .into_iter()
            .map(|e| (e, true))
            .chain(disabled.into_iter().map(|e| (e, false)))
            .collect();
        let (down, up, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
            )
        });
        if down {
            *index = (*index + 1).min(n_enabled.saturating_sub(1));
        }
        if up {
            *index = index.saturating_sub(1);
        }
        let mut chosen = None;
        if enter && *index < n_enabled {
            chosen = Some(list[*index].0.0);
        }
        let r = Modal::new(Id::new("palette")).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.horizontal(|ui| {
                ui.label("🔍");
                let edit = ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Befehl oder Taste suchen")
                        .desired_width(330.0),
                );
                if *focus {
                    edit.request_focus();
                    *focus = false;
                }
                if edit.changed() {
                    *index = 0;
                }
                keycap(ui, "Esc");
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    if list.is_empty() {
                        ui.label(RichText::new("Kein passender Befehl").color(theme::MUTED));
                    }
                    for (i, ((cmd, title), en)) in list.iter().enumerate() {
                        let selected = i == *index && *en;
                        let resp = ui
                            .add_enabled_ui(*en, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_min_width(400.0);
                                    let r = ui.selectable_label(selected, title.as_str());
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| keycap(ui, &cmd.key()),
                                    );
                                    r
                                })
                                .inner
                            })
                            .inner;
                        if selected && (up || down) {
                            resp.scroll_to_me(None);
                        }
                        if resp.clicked() {
                            chosen = Some(*cmd);
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                keycap(ui, "↑↓");
                ui.label(RichText::new("Navigieren").small().color(theme::MUTED));
                keycap(ui, "Enter");
                ui.label(RichText::new("Ausführen").small().color(theme::MUTED));
            });
        });
        if let Some(cmd) = chosen {
            self.queued = Some(cmd);
            return false;
        }
        !r.should_close()
    }

    pub(crate) fn command_title(&self, cmd: Command) -> String {
        cmd.title()
    }

    fn book_ui(
        &mut self,
        ctx: &egui::Context,
        id: &mut String,
        name: &mut String,
        goal: &mut String,
    ) -> bool {
        let mut keep = true;
        let r = Modal::new(Id::new("book")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.heading("Buchziel");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("Bücher", |ui| {
                        for b in self.library.books().to_vec() {
                            if ui.button(&b.name).clicked() {
                                *id = b.id.clone();
                                *name = b.name.clone();
                                *goal = b.goal.clone();
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button("Neues Buch").clicked() {
                            *id = Library::new_book_id();
                            name.clear();
                            goal.clear();
                            ui.close();
                        }
                    });
                });
            });
            ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text("Buchtitel")
                    .desired_width(f32::INFINITY),
            );
            ui.label(RichText::new("Was soll dieses Buch erzählen?").strong());
            ui.add(
                egui::TextEdit::multiline(goal)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let exists = self.library.books().iter().any(|b| b.id == *id);
                if exists
                    && id != blitzbild_core::state::ORIGINAL_BOOK
                    && ui.button("Buch löschen").clicked()
                {
                    self.library.delete_book(id);
                    let ctx = ui.ctx().clone();
                    self.book_changed(&ctx);
                    keep = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let valid = !name.trim().is_empty() && !goal.trim().is_empty();
                    if ui
                        .add_enabled(valid, egui::Button::new("Buch speichern"))
                        .clicked()
                    {
                        let changed = self.library.save_book(id, name, goal);
                        if changed {
                            let ctx = ui.ctx().clone();
                            self.book_changed(&ctx);
                        }
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                    if exists
                        && self.library.book_id() != id
                        && ui.button("Zu diesem Buch wechseln").clicked()
                    {
                        if self.library.switch_book(id) {
                            let ctx = ui.ctx().clone();
                            self.book_changed(&ctx);
                        }
                        keep = false;
                    }
                });
            });
        });
        keep && !r.should_close()
    }

    fn settings_ui(&mut self, ctx: &egui::Context) -> bool {
        let mut keep = true;
        let r = Modal::new(Id::new("settings")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.heading("Einstellungen");
            ui.add_space(6.0);
            ui.label(RichText::new("Speicherorte").strong());
            ui.label(
                RichText::new(format!("Daten: {}", self.data_dir.display()))
                    .small()
                    .color(theme::MUTED),
            );
            ui.label(
                RichText::new(format!("Cache: {}", self.cache_dir.display()))
                    .small()
                    .color(theme::MUTED),
            );
            ui.horizontal(|ui| {
                if ui.button("Vorschau-Cache leeren").clicked() {
                    let cache = blitzbild_imaging::ThumbCache::new(&self.cache_dir);
                    if let Err(e) = cache.clear() {
                        self.errors
                            .push(format!("Cache konnte nicht geleert werden: {e}"));
                    }
                }
            });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Schließen").clicked() {
                    keep = false;
                }
            });
        });
        keep && !r.should_close()
    }
}
