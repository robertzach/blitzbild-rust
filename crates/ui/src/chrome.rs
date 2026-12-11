//! Werkzeugleisten oben und Fußzeile.

use crate::app::{BlitzbildApp, Order};
use crate::theme;
use crate::widgets::keycap;
use blitzbild_core::Command;
use egui::{Button, RichText, Ui};

impl BlitzbildApp {
    pub(crate) fn chrome(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                self.browser_controls(ui, &ctx);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.options(ui, &ctx);
                });
            });
            ui.add_space(2.0);
            self.book_tools(ui, &ctx);
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                self.editing_tools(ui, &ctx);
                ui.separator();
                self.analysis_tools(ui, &ctx);
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| self.marking_tools(ui, &ctx));
            ui.add_space(4.0);
        });
        egui::Panel::bottom("footer").show(ui, |ui| {
            ui.add_space(3.0);
            self.progress(ui);
            self.footer(ui, &ctx);
            ui.add_space(3.0);
        });
    }

    fn tool(&mut self, ui: &mut Ui, ctx: &egui::Context, title: &str, cmd: Command, on: bool) {
        let enabled = self.enabled(cmd);
        let text = if on {
            RichText::new(title).color(theme::SELECTION_RED).strong()
        } else {
            RichText::new(title)
        };
        let resp = ui
            .add_enabled_ui(enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let r = ui.add(Button::new(text).small());
                    keycap(ui, &cmd.key());
                    r
                })
                .inner
            })
            .inner;
        if resp.on_hover_text(cmd.title()).clicked() {
            self.run(ctx, cmd);
        }
    }

    fn browser_controls(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if ui
            .button("🗁 Ordner")
            .on_hover_text(format!(
                "Bildordner öffnen · {}O",
                blitzbild_core::commands::MOD
            ))
            .clicked()
        {
            self.choose_folder();
        }
        let all = format!("Alle ({})", self.library.visible_count());
        let picked = format!("Auswahl ({})", self.library.picks().len());
        if ui
            .selectable_label(!self.selection, all)
            .on_hover_text("1 Alle Bilder · S wechseln")
            .clicked()
        {
            self.show_selection(ctx, false);
        }
        if ui
            .selectable_label(self.selection, picked)
            .on_hover_text("2 Auswahl · S wechseln")
            .clicked()
        {
            self.show_selection(ctx, true);
        }
    }

    fn options(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if ui
            .button("⌘ Befehle")
            .on_hover_text(format!(
                "Befehle und Tastenkürzel suchen · {}K oder ?",
                blitzbild_core::commands::MOD
            ))
            .clicked()
        {
            self.open_palette(ctx);
        }
        if ui
            .button("⚙ Einstellungen")
            .on_hover_text(format!(
                "Einstellungen · {},",
                blitzbild_core::commands::MOD
            ))
            .clicked()
        {
            self.run(ctx, Command::Settings);
        }
        let current = if self.manual_sequence() {
            "Ranking aus · Buchreihenfolge".to_string()
        } else {
            match self.order {
                Order::Name => "Ranking aus · Dateiname".into(),
                Order::Local => "Ranking · lokal, beste zuerst".into(),
                Order::Ai => "Ranking · KI, beste zuerst".into(),
                Order::Fine => "Ranking · fein (lokal + KI)".into(),
                Order::Time => "Ranking aus · Aufnahmezeit".into(),
            }
        };
        egui::ComboBox::from_id_salt("order")
            .selected_text(current)
            .show_ui(ui, |ui| {
                if self.selection
                    && ui
                        .selectable_label(self.manual_sequence(), "Ranking aus · Buchreihenfolge")
                        .clicked()
                {
                    self.book_order = true;
                }
                if ui
                    .selectable_label(
                        !self.manual_sequence() && self.order == Order::Name,
                        "Ranking aus · Dateiname",
                    )
                    .clicked()
                {
                    self.select_order(Order::Name);
                }
                if ui
                    .selectable_label(
                        !self.manual_sequence() && self.order == Order::Time,
                        "Ranking aus · Aufnahmezeit",
                    )
                    .on_hover_text(
                        "EXIF-Aufnahmezeit, sonst Erstell- bzw. Änderungszeit der Datei · T",
                    )
                    .clicked()
                {
                    self.select_order(Order::Time);
                }
                if !self.local_scores.is_empty()
                    && ui
                        .selectable_label(
                            !self.manual_sequence() && self.order == Order::Local,
                            "Ranking · lokal, beste zuerst",
                        )
                        .clicked()
                {
                    self.select_order(Order::Local);
                }
                if self.library.mode().is_some_and(|m| m.starts_with("fine:"))
                    && !self.local_scores.is_empty()
                    && ui
                        .selectable_label(
                            !self.manual_sequence() && self.order == Order::Fine,
                            "Ranking · fein (lokal + KI)",
                        )
                        .clicked()
                {
                    self.select_order(Order::Fine);
                }
                if !self.ai_scores.is_empty()
                    && ui
                        .selectable_label(
                            !self.manual_sequence() && self.order == Order::Ai,
                            "Ranking · KI, beste zuerst",
                        )
                        .clicked()
                {
                    self.select_order(Order::Ai);
                }
            });
    }

    fn book_tools(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.add_enabled_ui(self.library.folder().is_some(), |ui| {
            ui.horizontal(|ui| {
                let name = self
                    .library
                    .book()
                    .map(|b| b.name.clone())
                    .unwrap_or_else(|| "Buchziel".into());
                if ui
                    .button(format!("Buch: {name}"))
                    .on_hover_text("Buchziel bearbeiten · J")
                    .clicked()
                {
                    self.run(ctx, Command::Book);
                }
                keycap(ui, "J");
                if let Some(goal) = self
                    .library
                    .book()
                    .map(|b| b.goal.clone())
                    .filter(|g| !g.is_empty())
                {
                    ui.add(
                        egui::Label::new(RichText::new(goal).small().color(theme::MUTED))
                            .truncate(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    keycap(ui, "C");
                    let compare = ui.add_enabled(
                        self.enabled(Command::CompareVariants),
                        Button::new(format!("Vergleichen ({})", self.variants.len())),
                    );
                    if compare.clicked() {
                        self.run(ctx, Command::CompareVariants);
                    }
                    keycap(ui, "M");
                    if ui
                        .add_enabled(self.enabled(Command::MarkVariant), Button::new("Markieren"))
                        .clicked()
                    {
                        self.run(ctx, Command::MarkVariant);
                    }
                });
            });
        });
    }

    fn editing_tools(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.tool(ui, ctx, "Drehen", Command::Rotate, false);
        let inv = self.inverted;
        self.tool(ui, ctx, "Kopfüber", Command::Invert, inv);
        let (d, g) = (self.guide.diag(), self.guide.gold());
        self.tool(ui, ctx, "Diagonalen", Command::Diagonal, d);
        self.tool(ui, ctx, "Goldener Schnitt", Command::Golden, g);
        self.tool(ui, ctx, "Aussortieren", Command::Discard, false);
        if !self.library.rejected().is_empty()
            && ui
                .small_button("Zurückholen")
                .on_hover_text("Zuletzt aussortiertes Bild zurückholen · Z")
                .clicked()
        {
            self.restore(ctx);
        }
        let dups = if self.local.running {
            0
        } else {
            self.duplicates().len()
        };
        if dups > 0 {
            self.tool(
                ui,
                ctx,
                &format!("Beinahe-Duplikate ({dups})"),
                Command::Duplicates,
                false,
            );
        }
    }

    fn marking_tools(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let has_folder = self.library.folder().is_some();
        ui.add_enabled_ui(has_folder, |ui| {
            let rows = self.settings.series_rows;
            self.tool(ui, ctx, "Serien als Zeilen", Command::SeriesRows, rows);
            ui.separator();
            let rated = !self.local_scores.is_empty() || !self.ai_scores.is_empty();
            ui.add_enabled_ui(rated, |ui| {
                let mut on = self.settings.auto_pick;
                let auto_count = self
                    .library
                    .picks()
                    .iter()
                    .filter(|n| self.library.is_auto(n))
                    .count();
                let label = if on {
                    format!("Auto-X ab ({auto_count})")
                } else {
                    "Auto-X ab".to_string()
                };
                let c = ui.checkbox(&mut on, label).on_hover_text(
                    "Alle Bilder mit einer Bewertung ab dem Schwellwert bekommen ein X. Von Hand gesetzte oder entfernte X bleiben, wie sie sind.",
                );
                let mut t = self.settings.auto_threshold;
                let s = ui.add_enabled(
                    on,
                    egui::Slider::new(&mut t, 0..=100).clamping(egui::SliderClamping::Always),
                );
                if c.changed() || s.changed() {
                    self.settings.auto_pick = on;
                    self.settings.auto_threshold = t;
                    self.auto_dirty = true;
                }
                if c.changed() || s.drag_stopped() || (s.changed() && !s.dragged()) {
                    self.settings.save(&self.data_dir);
                }
            });
            ui.separator();
            let n = self.unpicked_until_last().len();
            self.tool(
                ui,
                ctx,
                &format!("Nicht markierte verschieben ({n})"),
                Command::MoveUnpicked,
                false,
            );
        });
    }

    fn analysis_tools(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Bewerten mit").small().color(theme::MUTED));
        let mode = self.library.mode().unwrap_or("manual").to_string();
        let has_folder = self.library.folder().is_some();
        self.tool(
            ui,
            ctx,
            "Ohne KI",
            Command::Manual,
            has_folder && mode == "manual",
        );
        self.tool(
            ui,
            ctx,
            "Lokal",
            Command::Local,
            has_folder && mode == "local",
        );
        self.tool(
            ui,
            ctx,
            "Fein",
            Command::FineReview,
            has_folder && mode.starts_with("fine:"),
        );
        let providers: Vec<(String, String, bool)> = self
            .settings
            .providers
            .iter()
            .map(|p| (p.id.clone(), p.name.clone(), p.is_local()))
            .collect();
        let mut cloud_started = false;
        for (i, (id, name, local)) in providers.into_iter().enumerate().take(8) {
            if !local && !cloud_started {
                ui.separator();
                cloud_started = true;
            }
            let on = has_folder && self.online && mode == id;
            self.tool(ui, ctx, &name, Command::Provider(i as u8), on);
        }
    }

    fn progress(&mut self, ui: &mut Ui) {
        if !self.reviews.running {
            if self.local.running {
                let (done, total) = (self.local.processed, self.local.total.max(1));
                let current = self.local.current.clone();
                self.progress_row(ui, "Lokale Bewertung", &current, done, total, |app| {
                    app.local.stop();
                    app.status = "Lokale Bewertung angehalten".into();
                });
            } else if self.downloads.running {
                let (label, done, total) = match self.downloads.current {
                    Some((id, a, b)) => (
                        blitzbild_analysis::models::spec(id).label.to_string(),
                        a,
                        b.max(1),
                    ),
                    None => ("Verbinde …".to_string(), 0, 1),
                };
                let text = format!(
                    "{label} · {} von {} MB",
                    done / 1_000_000,
                    total.div_ceil(1_000_000)
                );
                let step = format!(
                    "Modell {} von {}",
                    (self.downloads.finished + 1).min(self.downloads.total),
                    self.downloads.total
                );
                self.progress_row(ui, &step, &text, done as usize, total as usize, |app| {
                    app.downloads.stop();
                });
            }
            return;
        }
        let name = self
            .reviews
            .profile
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let (done, total) = (self.reviews.processed, self.reviews.total.max(1));
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).strong().small());
            ui.label(RichText::new("bewertet …").small());
            ui.add(
                egui::Label::new(
                    RichText::new(&self.reviews.current)
                        .small()
                        .color(theme::MUTED),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Stopp").clicked() {
                    self.reviews.stop();
                    self.status = "Bewertung angehalten".into();
                }
                ui.label(
                    RichText::new(format!("{done} von {total}"))
                        .small()
                        .monospace(),
                );
            });
        });
        ui.add(
            egui::ProgressBar::new(done as f32 / total as f32)
                .desired_height(4.0)
                .fill(theme::CURSOR_YELLOW),
        );
    }

    fn progress_row(
        &mut self,
        ui: &mut Ui,
        title: &str,
        detail: &str,
        done: usize,
        total: usize,
        stop: impl FnOnce(&mut Self),
    ) {
        let mut stopped = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong().small());
            ui.add(egui::Label::new(RichText::new(detail).small().color(theme::MUTED)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Stopp").clicked() {
                    stopped = true;
                }
                if total > 1000 {
                    ui.label(
                        RichText::new(format!("{} %", done * 100 / total.max(1)))
                            .small()
                            .monospace(),
                    );
                } else {
                    ui.label(
                        RichText::new(format!("{done} von {total}"))
                            .small()
                            .monospace(),
                    );
                }
            });
        });
        ui.add(
            egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                .desired_height(4.0)
                .fill(theme::CURSOR_YELLOW),
        );
        if stopped {
            stop(self);
        }
    }

    fn footer(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            let status = if self.busy {
                format!("⏳ {}", self.status)
            } else {
                self.status.clone()
            };
            ui.label(RichText::new(status).small().color(theme::MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(u) = self.library.export_folder()
                    && ui
                        .small_button("🗁")
                        .on_hover_text("Letzten Auswahlordner öffnen · F")
                        .clicked()
                    && let Err(e) = blitzbild_platform::open_folder(&u)
                {
                    self.errors.push(e);
                }
                keycap(ui, "E");
                let label = if self.exporting.is_some() {
                    "Kopiert …"
                } else {
                    "Auswahl in neuen Ordner"
                };
                if ui
                    .add_enabled(self.enabled(Command::Export), Button::new(label).small())
                    .on_hover_text("Originale in neuen Fotobuch-Ordner kopieren und öffnen · E")
                    .clicked()
                {
                    self.export();
                }
                ui.separator();
                if ui
                    .small_button("🔍+")
                    .on_hover_text("Vergrößern · +")
                    .clicked()
                {
                    self.adjust(1.0);
                }
                if self.detail.is_some() {
                    ui.label(RichText::new(format!("{} %", (self.zoom * 100.0).round())).small());
                } else {
                    let mut w = self.settings.tile_width;
                    if ui
                        .add(egui::Slider::new(&mut w, 100.0..=380.0).show_value(false))
                        .changed()
                    {
                        self.settings.tile_width = w;
                        self.settings.save(&self.data_dir);
                    }
                }
                if ui
                    .small_button("🔍−")
                    .on_hover_text("Verkleinern · −")
                    .clicked()
                {
                    self.adjust(-1.0);
                }
                let _ = ctx;
            });
        });
    }
}
