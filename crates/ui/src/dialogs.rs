//! Dialoge: Befehlspalette, Buch-Editor, Einstellungen, Fehlermeldungen.

use crate::app::{BlitzbildApp, Order};
use crate::theme;
use crate::variants::VariantState;
use crate::widgets::keycap;
use blitzbild_ai::{Kind, Profile};
use blitzbild_core::{Command, Library};
use crossbeam_channel::Receiver;
use egui::{Id, Key, Modal, RichText};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Single,
    Selection,
    Folder,
}

pub struct SettingsState {
    pub selected: usize,
    pub draft: Profile,
    pub key_input: String,
    pub key_stored: Option<bool>,
    pub models: Vec<String>,
    pub busy: Option<Receiver<Result<Outcome, String>>>,
    pub message: String,
}

pub enum Outcome {
    Models(Vec<String>),
    Tested(String),
}

impl SettingsState {
    pub fn new(providers: &[Profile], selected: usize) -> Self {
        let selected = selected.min(providers.len().saturating_sub(1));
        let draft = providers
            .get(selected)
            .cloned()
            .unwrap_or_else(|| Profile::defaults()[0].clone());
        let key_stored = blitzbild_platform::secrets::get(&draft.id)
            .ok()
            .map(|k| k.is_some());
        Self {
            selected,
            draft,
            key_input: String::new(),
            key_stored,
            models: Vec::new(),
            busy: None,
            message: String::new(),
        }
    }
}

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
    Settings(Box<SettingsState>),
    BeginReview {
        index: usize,
        scope: Scope,
    },
    Variants(Box<VariantState>),
    FineReview {
        index: usize,
    },
    Cleanup {
        kind: Cleanup,
        to_trash: bool,
        /// Zielordner; `None` = Standard-Unterordner
        folder: Option<std::path::PathBuf>,
    },
}

/// Was der Aufräum-Dialog verschiebt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cleanup {
    /// Beinahe-Duplikate
    Duplicates,
    /// Nicht markierte Bilder von oben bis zum letzten X
    Unpicked,
}

impl Cleanup {
    fn folder_name(self) -> &'static str {
        match self {
            Cleanup::Duplicates => "Beinahe-Duplikate",
            Cleanup::Unpicked => "Nicht ausgewählt",
        }
    }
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
            Dialog::Settings(state) => self.settings_ui(ctx, state),
            Dialog::BeginReview { index, scope } => self.begin_ui(ctx, *index, scope),
            Dialog::FineReview { index } => self.fine_ui(ctx, index),
            Dialog::Cleanup {
                kind,
                to_trash,
                folder,
            } => self.cleanup_ui(ctx, *kind, to_trash, folder),
            Dialog::Variants(state) => self.variants_ui(ctx, state),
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
        match cmd {
            Command::Provider(i) => match self.settings.providers.get(i as usize) {
                Some(p) => format!("Mit {} bewerten", p.name),
                None => cmd.title(),
            },
            _ => cmd.title(),
        }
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

    fn settings_ui(&mut self, ctx: &egui::Context, st: &mut SettingsState) -> bool {
        let mut keep = true;
        if let Some(rx) = &st.busy {
            if let Ok(result) = rx.try_recv() {
                st.busy = None;
                match result {
                    Ok(Outcome::Models(m)) => {
                        st.message = if m.is_empty() {
                            "Kein Modell gefunden.".into()
                        } else {
                            format!("{} Modelle gefunden. Wähle ein Bildmodell.", m.len())
                        };
                        st.models = m;
                    }
                    Ok(Outcome::Tested(msg)) => st.message = format!("✔ {msg}"),
                    Err(e) => st.message = format!("⚠ {e}"),
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let r = Modal::new(Id::new("settings")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.heading("Einstellungen");
            ui.add_space(4.0);
            ui.label(RichText::new("KI-Anbieter").strong());
            ui.horizontal_wrapped(|ui| {
                for (i, p) in self.settings.providers.clone().iter().enumerate() {
                    if ui.selectable_label(st.selected == i, &p.name).clicked() && st.selected != i {
                        *st = SettingsState::new(&self.settings.providers, i);
                    }
                }
                if ui.button("+ Neu").on_hover_text("Weiteren OpenAI-kompatiblen Endpunkt anlegen").clicked() {
                    let mut p = Profile::defaults()[0].clone();
                    p.id = format!("eigen-{}", &blitzbild_core::Library::new_book_id()[..8]);
                    p.name = "Eigener Endpunkt".into();
                    p.base_url = "http://127.0.0.1:8080/v1".into();
                    p.model.clear();
                    self.settings.providers.push(p);
                    self.settings.save(&self.data_dir);
                    *st = SettingsState::new(&self.settings.providers, self.settings.providers.len() - 1);
                }
            });
            ui.separator();
            let d = &mut st.draft;
            egui::Grid::new("provider").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut d.name);
                ui.end_row();
                ui.label("Typ");
                egui::ComboBox::from_id_salt("kind").selected_text(d.kind.label()).show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.kind, Kind::OpenAiCompatible, Kind::OpenAiCompatible.label());
                    ui.selectable_value(&mut d.kind, Kind::Anthropic, Kind::Anthropic.label());
                });
                ui.end_row();
                ui.label("Basis-URL");
                ui.add(egui::TextEdit::singleline(&mut d.base_url).desired_width(420.0));
                ui.end_row();
                ui.label("Modell");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.model).desired_width(300.0).hint_text("Modell-ID"));
                    if !st.models.is_empty() {
                        egui::ComboBox::from_id_salt("models").selected_text("Liste").width(90.0).show_ui(ui, |ui| {
                            for m in &st.models {
                                if ui.selectable_label(d.model == *m, m).clicked() {
                                    d.model = m.clone();
                                }
                            }
                        });
                    }
                });
                ui.end_row();
                ui.label("API-Schlüssel");
                ui.horizontal(|ui| {
                    let hint = match st.key_stored {
                        Some(true) => "hinterlegt · neuen eingeben zum Ersetzen",
                        Some(false) => if d.key_required { "erforderlich" } else { "optional" },
                        None => "Anmeldeinformationsspeicher nicht verfügbar",
                    };
                    ui.add(egui::TextEdit::singleline(&mut st.key_input).password(true).desired_width(300.0).hint_text(hint));
                    if st.key_stored == Some(true) && ui.small_button("Entfernen").clicked() {
                        match blitzbild_platform::secrets::delete(&d.id) {
                            Ok(()) => {
                                st.key_stored = Some(false);
                                st.message = "Schlüssel entfernt.".into();
                            }
                            Err(e) => st.message = format!("⚠ {e}"),
                        }
                    }
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut d.key_required, "Schlüssel erforderlich");
                ui.end_row();
            });
            ui.label(
                RichText::new(if d.is_local() {
                    "Lokaler Endpunkt: Vorschaubilder bleiben auf diesem Rechner."
                } else {
                    "Externer Endpunkt: verkleinerte Vorschauen werden an den Anbieter gesendet. Schlüssel liegen in der Windows-Anmeldeinformationsverwaltung."
                })
                .small()
                .color(theme::MUTED),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let idle = st.busy.is_none();
                // Schlüssel für Tests: neu eingegebener oder gespeicherter
                let key = if st.key_input.trim().is_empty() {
                    blitzbild_platform::secrets::get(&st.draft.id).ok().flatten()
                } else {
                    Some(st.key_input.trim().to_string())
                };
                if ui.add_enabled(idle, egui::Button::new("Modelle abrufen")).clicked() {
                    let (tx, rx) = crossbeam_channel::bounded(1);
                    let p = st.draft.clone();
                    let k = key.clone();
                    let c = ctx.clone();
                    std::thread::spawn(move || {
                        let r = blitzbild_ai::Client::new().list_models(&p, k.as_deref()).map(Outcome::Models).map_err(|e| e.to_string());
                        let _ = tx.send(r);
                        c.request_repaint();
                    });
                    st.busy = Some(rx);
                    st.message = "Frage Modelle ab …".into();
                }
                if ui.add_enabled(idle, egui::Button::new("Verbindung testen")).clicked() {
                    let (tx, rx) = crossbeam_channel::bounded(1);
                    let p = st.draft.clone();
                    let k = key.clone();
                    let c = ctx.clone();
                    std::thread::spawn(move || {
                        let r = blitzbild_ai::Client::new().test(&p, k.as_deref()).map(Outcome::Tested).map_err(|e| e.to_string());
                        let _ = tx.send(r);
                        c.request_repaint();
                    });
                    st.busy = Some(rx);
                    st.message = "Teste Verbindung …".into();
                }
                if !idle {
                    ui.spinner();
                }
            });
            if !st.message.is_empty() {
                ui.add(egui::Label::new(RichText::new(&st.message).small()).wrap());
            }
            ui.separator();
            ui.horizontal(|ui| {
                let custom = !Profile::defaults().iter().any(|p| p.id == st.draft.id);
                if custom && ui.button("Anbieter löschen").clicked() {
                    let _ = blitzbild_platform::secrets::delete(&st.draft.id);
                    self.settings.providers.retain(|p| p.id != st.draft.id);
                    self.settings.save(&self.data_dir);
                    *st = SettingsState::new(&self.settings.providers, 0);
                }
                if ui.button("Vorgaben wiederherstellen").on_hover_text("Basis-URL und Modell dieses Anbieters zurücksetzen").clicked()
                    && let Some(def) = Profile::defaults().into_iter().find(|p| p.id == st.draft.id) {
                        st.draft = def;
                    }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Schließen").clicked() {
                        keep = false;
                    }
                    if ui.button("Speichern").clicked() {
                        let key = st.key_input.trim().to_string();
                        if !key.is_empty() {
                            match blitzbild_platform::secrets::set(&st.draft.id, &key) {
                                Ok(()) => {
                                    st.key_stored = Some(true);
                                    st.key_input.clear();
                                }
                                Err(e) => st.message = format!("⚠ {e}"),
                            }
                        }
                        st.draft.base_url = st.draft.base_url.trim().trim_end_matches('/').to_string();
                        st.draft.model = st.draft.model.trim().to_string();
                        if let Some(p) = self.settings.providers.get_mut(st.selected) {
                            *p = st.draft.clone();
                        }
                        self.settings.save(&self.data_dir);
                        if !st.message.starts_with('⚠') {
                            st.message = "Gespeichert.".into();
                        }
                    }
                });
            });
            ui.add_space(6.0);
            ui.collapsing("Lokale Bewertung", |ui| {
                self.local_settings_ui(ctx, ui);
            });
            ui.collapsing("Serien und Beinahe-Duplikate", |ui| {
                self.series_settings_ui(ctx, ui);
            });
            ui.collapsing("Speicherorte und Cache", |ui| {
                ui.label(RichText::new(format!("Daten: {}", self.data_dir.display())).small().color(theme::MUTED));
                ui.label(RichText::new(format!("Cache: {}", self.cache_dir.display())).small().color(theme::MUTED));
                if ui.button("Vorschau-Cache leeren").clicked() {
                    let cache = blitzbild_imaging::ThumbCache::new(&self.cache_dir);
                    if let Err(e) = cache.clear() {
                        self.errors.push(format!("Cache konnte nicht geleert werden: {e}"));
                    }
                }
                if ui.button("Messwerte der lokalen Bewertung löschen").clicked()
                    && let Err(e) = self.analysis_cache.clear() {
                        self.errors.push(format!("Cache konnte nicht geleert werden: {e}"));
                    }
            });
        });
        keep && !r.should_close()
    }

    fn series_settings_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        use blitzbild_analysis::series::BestBy;
        ui.label(
            RichText::new(
                "Abstände in Bit von 64 (Wahrnehmungs-Hash). Kleinere Werte sind strenger.",
            )
            .small()
            .color(theme::MUTED),
        );
        let mut changed = false;
        let c = &mut self.settings.series;
        egui::Grid::new("series").num_columns(2).show(ui, |ui| {
            ui.label("Serie bis Abstand");
            changed |= ui
                .add(egui::Slider::new(&mut c.series_distance, 0..=24))
                .changed();
            ui.end_row();
            ui.label("Beinahe-Duplikat bis Abstand");
            changed |= ui
                .add(egui::Slider::new(&mut c.duplicate_distance, 0..=16))
                .changed();
            ui.end_row();
            ui.label("Höchstens Dateien dazwischen");
            let mut gap = c.max_gap.saturating_sub(1);
            if ui.add(egui::Slider::new(&mut gap, 0..=5)).changed() {
                c.max_gap = gap + 1;
                changed = true;
            }
            ui.end_row();
            ui.label("Bestes Bild nach");
            egui::ComboBox::from_id_salt("best_by")
                .selected_text(c.best_by.label())
                .show_ui(ui, |ui| {
                    for b in BestBy::ALL {
                        changed |= ui.selectable_value(&mut c.best_by, b, b.label()).changed();
                    }
                });
            ui.end_row();
            ui.label("Abzug für Beinahe-Duplikate");
            changed |= ui
                .add(egui::Slider::new(&mut c.duplicate_penalty, 0..=50).suffix(" Punkte"))
                .changed();
            ui.end_row();
        });
        changed |= ui
            .checkbox(
                &mut c.compare_first,
                "Auch mit dem ersten Bild der Serie vergleichen (Schwenks)",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut c.highlight_best,
                "Bestes Bild je Serie an der Kachel markieren (✔)",
            )
            .changed();
        ui.horizontal(|ui| {
            if ui.button("Standard").clicked() {
                self.settings.series = Default::default();
                changed = true;
            }
            let n = self.duplicates().len();
            if ui
                .add_enabled(
                    n > 0,
                    egui::Button::new(format!("Beinahe-Duplikate aufräumen ({n}) …")),
                )
                .clicked()
            {
                self.queued = Some(Command::Duplicates);
                ctx.request_repaint();
            }
        });
        if changed {
            self.settings.save(&self.data_dir);
            self.weights_changed();
        }
    }

    fn local_settings_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        use blitzbild_analysis::models::{MODELS, State};
        ui.label(
            RichText::new("Gewichte (Prozent; fehlende Signale werden ausgelassen)")
                .small()
                .color(theme::MUTED),
        );
        let mut changed = false;
        let w = &mut self.settings.weights;
        egui::Grid::new("weights").num_columns(2).show(ui, |ui| {
            for (label, v) in [
                ("Komposition", &mut w.composition),
                ("Ästhetik", &mut w.aesthetic),
                ("Schärfe", &mut w.sharpness),
                ("Augen und Gesichter", &mut w.eyes),
                ("Belichtung", &mut w.exposure),
            ] {
                ui.label(label);
                changed |= ui
                    .add(egui::Slider::new(v, 0.0..=60.0).step_by(1.0).suffix(" %"))
                    .changed();
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Standard").clicked() {
                self.settings.weights = Default::default();
                changed = true;
            }
        });
        if changed {
            self.settings.save(&self.data_dir);
            self.weights_changed();
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Modelle").strong());
        egui::Grid::new("models")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                for s in MODELS {
                    let state = self.model_store.state(s.id);
                    ui.label(s.label)
                        .on_hover_text(format!("{} · Lizenz {}", s.source, s.license));
                    ui.label(
                        RichText::new(if s.size >= 1_000_000 {
                            format!("{} MB", s.size / 1_000_000)
                        } else {
                            format!("{} KB", s.size.div_ceil(1000))
                        })
                        .small()
                        .color(theme::MUTED),
                    );
                    ui.label(match state {
                        State::Ready => RichText::new("✔ geladen").color(theme::CURSOR_YELLOW),
                        State::Missing => RichText::new("fehlt").color(theme::MUTED),
                        State::Unavailable => {
                            RichText::new("noch nicht freigegeben").color(theme::MUTED)
                        }
                    });
                    ui.end_row();
                }
            });
        for e in self.local.load_errors() {
            ui.label(
                RichText::new(format!("⚠ {e}"))
                    .small()
                    .color(theme::SELECTION_RED),
            );
        }
        if let Some(m) = &self.model_message {
            for line in m.lines() {
                ui.label(
                    RichText::new(format!("⚠ {line}"))
                        .small()
                        .color(theme::SELECTION_RED),
                );
            }
        }
        if self.downloads.running {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Modelle werden geladen …").small());
            });
        } else if !self.model_store.missing().is_empty() {
            ui.label(
                RichText::new(
                    "Ohne Modelle bewertet Blitzbild nur nach Schärfe, Belichtung, Komposition und Serien.",
                )
                .small()
                .color(theme::MUTED),
            );
        }
        for line in &self.model_report {
            let color = if line.starts_with('✘') {
                theme::SELECTION_RED
            } else {
                theme::MUTED
            };
            ui.label(RichText::new(line).small().color(color));
        }
        ui.horizontal(|ui| {
            let missing = self.model_store.missing();
            if ui
                .add_enabled(
                    !missing.is_empty() && !self.downloads.running,
                    egui::Button::new("Fehlende Modelle laden"),
                )
                .clicked()
            {
                self.model_message = None;
                self.downloads
                    .start(self.model_store.clone(), missing, ctx.clone());
            }
            let testing = self.model_test.is_some();
            if ui
                .add_enabled(
                    !self.downloads.running && !testing,
                    egui::Button::new(if testing {
                        "Teste …"
                    } else {
                        "Modelle testen"
                    }),
                )
                .on_hover_text("Lädt die Modelle und rechnet ein Testbild")
                .clicked()
            {
                let store = self.model_store.clone();
                let (tx, rx) = crossbeam_channel::bounded(1);
                let c = ctx.clone();
                std::thread::spawn(move || {
                    let lines = std::panic::catch_unwind(|| {
                        blitzbild_analysis::Analyzer::self_test(&store)
                    })
                    .unwrap_or_else(|_| vec!["✘ Selbsttest abgestürzt".into()]);
                    let _ = tx.send(lines);
                    c.request_repaint();
                });
                self.model_report.clear();
                self.model_test = Some(rx);
            }
            if ui
                .add_enabled(
                    !self.downloads.running,
                    egui::Button::new("Modelle löschen"),
                )
                .clicked()
            {
                self.local.stop();
                if let Err(e) = self.model_store.remove_all() {
                    self.errors
                        .push(format!("Modelle konnten nicht gelöscht werden: {e}"));
                }
                self.local.reload_models();
            }
            if ui
                .checkbox(
                    &mut self.settings.auto_models,
                    "beim Start automatisch laden",
                )
                .changed()
            {
                self.settings.save(&self.data_dir);
            }
        });
        ui.label(
            RichText::new(format!("Ordner: {}", self.model_store.dir().display()))
                .small()
                .color(theme::MUTED),
        );
    }

    fn cleanup_ui(
        &mut self,
        ctx: &egui::Context,
        kind: Cleanup,
        to_trash: &mut bool,
        folder: &mut Option<std::path::PathBuf>,
    ) -> bool {
        let mut keep = true;
        let names = self.cleanup_names(kind);
        let default_dir = self
            .library
            .folder()
            .map(|f| f.join(kind.folder_name()))
            .unwrap_or_default();
        let (title, text) = match kind {
            Cleanup::Duplicates => (
                "Beinahe-Duplikate aufräumen",
                "Bilder, die dem besten Bild ihrer Serie praktisch gleichen. Ausgewählte Bilder und der Best Shot bleiben immer liegen.",
            ),
            Cleanup::Unpicked => (
                "Nicht markierte Bilder verschieben",
                "Alle Bilder ohne X, von oben bis zum letzten markierten Bild in der aktuellen Reihenfolge. Bilder danach bleiben liegen, ebenso alle mit X und der Best Shot.",
            ),
        };
        let r = Modal::new(Id::new("cleanup")).show(ctx, |ui| {
            ui.set_width(470.0);
            ui.heading(title);
            ui.label(RichText::new(text).small().color(theme::MUTED));
            ui.add_space(4.0);
            let shown: Vec<String> = names.iter().take(8).cloned().collect();
            ui.label(
                RichText::new(if names.len() == 1 {
                    "1 Datei".to_string()
                } else {
                    format!("{} Dateien", names.len())
                })
                .strong(),
            );
            ui.label(
                RichText::new(if names.len() > 8 {
                    format!("{} …", shown.join(", "))
                } else {
                    shown.join(", ")
                })
                .small()
                .monospace(),
            );
            ui.add_space(6.0);
            ui.radio_value(to_trash, false, "In einen Ordner verschieben");
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                let dir = folder.clone().unwrap_or_else(|| default_dir.clone());
                ui.add(
                    egui::Label::new(RichText::new(dir.display().to_string()).small().monospace())
                        .truncate(),
                );
                if ui.small_button("Anderer Ordner …").clicked()
                    && let Some(p) = blitzbild_platform::pick_folder(self.library.folder())
                {
                    *folder = Some(p);
                    *to_trash = false;
                }
            });
            ui.radio_value(to_trash, true, "In den Papierkorb legen");
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if *to_trash {
                    format!("{} in den Papierkorb", names.len())
                } else {
                    format!("{} verschieben", names.len())
                };
                if ui
                    .add_enabled(!names.is_empty(), egui::Button::new(label))
                    .clicked()
                {
                    let target = if *to_trash {
                        None
                    } else {
                        Some(folder.clone().unwrap_or_else(|| default_dir.clone()))
                    };
                    self.remove_files(kind, target);
                    keep = false;
                }
                if ui.button("Abbrechen").clicked() {
                    keep = false;
                }
            });
        });
        keep && !r.should_close()
    }

    fn fine_ui(&mut self, ctx: &egui::Context, index: &mut usize) -> bool {
        let mut keep = true;
        let candidates = self.fine_candidates();
        let count = candidates.len();
        let cached = self
            .settings
            .providers
            .get(*index)
            .map(|p| {
                candidates
                    .iter()
                    .filter_map(|n| self.path(n))
                    .filter(|path| self.review_cache.get(path, p).is_some())
                    .count()
            })
            .unwrap_or(0);
        let r = Modal::new(Id::new("fine")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading("Feinbewertung der besten Bilder");
            ui.label(
                RichText::new(
                    "Die besten Kandidaten der lokalen Bewertung (10 % des Ordners, mindestens 10, höchstens 50) werden zusätzlich von einem KI-Modell beurteilt.",
                )
                .small()
                .color(theme::MUTED),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (i, p) in self.settings.providers.iter().enumerate() {
                    ui.selectable_value(index, i, &p.name);
                }
            });
            let Some(profile) = self.settings.providers.get(*index).cloned() else {
                return;
            };
            ui.label(
                RichText::new(if profile.model.is_empty() {
                    "kein Modell eingetragen"
                } else {
                    &profile.model
                })
                .monospace()
                .color(theme::MUTED),
            );
            ui.add_space(4.0);
            let new = count - cached.min(count);
            if profile.is_local() {
                ui.label(format!(
                    "{count} Vorschauen werden auf diesem Rechner mit {} bewertet.",
                    profile.name
                ));
            } else {
                ui.label(format!(
                    "{count} Vorschauen (1400 px) werden an {} gesendet. Es gelten die Kosten deines API-Kontos.",
                    profile.name
                ));
                let tokens = new as u32 * blitzbild_ai::prompts::TOKENS_PER_IMAGE;
                ui.label(
                    RichText::new(format!(
                        "Neu zu bewerten: {new} Bilder, grob {} Tsd. Eingabe-Token plus Antworten.",
                        tokens.div_ceil(1000)
                    ))
                    .strong(),
                );
            }
            if cached > 0 {
                ui.label(
                    RichText::new(format!("{cached} davon sind schon bewertet und kommen aus dem Cache."))
                        .small()
                        .color(theme::MUTED),
                );
            }
            let private = self.library.private_names().len();
            if private > 0 {
                ui.label(
                    RichText::new(format!("{private} Bilder sind für KI gesperrt und werden ausgelassen."))
                        .small()
                        .color(theme::MUTED),
                );
            }
            ui.add_space(6.0);
            let mut share = self.settings.fine_share * 100.0;
            ui.horizontal(|ui| {
                ui.label("Anteil der KI am Gesamtscore");
                if ui
                    .add(egui::Slider::new(&mut share, 0.0..=100.0).step_by(5.0).suffix(" %"))
                    .changed()
                {
                    self.settings.fine_share = share / 100.0;
                    self.settings.save(&self.data_dir);
                    if self.order == Order::Fine {
                        self.sort_files();
                    }
                }
            });
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(count > 0, egui::Button::new("Feinbewertung starten"))
                    .clicked()
                {
                    let c = ui.ctx().clone();
                    self.start_fine(&c, *index);
                    keep = false;
                }
                if ui.button("Abbrechen").clicked() {
                    keep = false;
                }
            });
        });
        let enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        if enter && keep && count > 0 {
            self.start_fine(ctx, *index);
            keep = false;
        }
        keep && !r.should_close()
    }

    fn begin_ui(&mut self, ctx: &egui::Context, index: usize, scope: &mut Scope) -> bool {
        let Some(profile) = self.settings.providers.get(index).cloned() else {
            return false;
        };
        let mut keep = true;
        let count = self.scoped(*scope).len();
        let r = Modal::new(Id::new("begin")).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.heading(format!("Mit {} bewerten", profile.name));
            ui.label(RichText::new(if profile.model.is_empty() { "kein Modell eingetragen" } else { &profile.model }).monospace().color(theme::MUTED));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.selectable_value(scope, Scope::Single, "Einzelbild");
                ui.selectable_value(scope, Scope::Selection, "Auswahl");
                ui.selectable_value(scope, Scope::Folder, "Ordner");
            });
            ui.add_space(4.0);
            if profile.is_local() {
                ui.label(format!("Freigegebene Vorschauen werden auf diesem Rechner mit {} bewertet.", profile.name));
            } else {
                ui.label(format!(
                    "Freigegebene Vorschauen (1400 px) werden an {} gesendet. Es gelten die Kosten deines API-Kontos.",
                    profile.name
                ));
                let tokens = count as u32 * blitzbild_ai::prompts::TOKENS_PER_IMAGE;
                ui.label(
                    RichText::new(format!("Grobe Schätzung: ca. {} Tsd. Eingabe-Token plus Antworten. Bereits bewertete Bilder kommen aus dem Cache.", tokens.div_ceil(1000)))
                        .small()
                        .color(theme::MUTED),
                );
            }
            let private = self.library.private_names().len();
            if private > 0 {
                ui.label(RichText::new(format!("{private} Bilder sind für KI gesperrt und werden ausgelassen.")).small().color(theme::MUTED));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Freigegebene Bilder: {count}")).strong());
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(count > 0, egui::Button::new("Bewertung starten")).clicked() {
                    let c = ui.ctx().clone();
                    self.start_review(&c, index, *scope);
                    keep = false;
                }
                if ui.button("Abbrechen").clicked() {
                    keep = false;
                }
                if ui.button("Einstellungen …").clicked() {
                    self.dialog = Some(Dialog::Settings(Box::new(SettingsState::new(&self.settings.providers, index))));
                    keep = false;
                }
            });
        });
        let enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        if enter && keep && count > 0 {
            self.start_review(ctx, index, *scope);
            keep = false;
        }
        keep && !r.should_close()
    }
}
