//! Zustand und Logik des Hauptfensters.

use crate::dialogs::{Cleanup, Dialog, Scope};
use crate::local::{Downloads, Local};
use crate::reviews::Reviews;
use crate::settings::Settings;
use crate::textures::{DETAIL_PX, GRID_PX, Textures};
use crate::widgets::Guide;
use blitzbild_ai::cache::ReviewCache;
use blitzbild_core::{Command, Library, state::Store};
use blitzbild_imaging::ThumbCache;
use crossbeam_channel::Receiver;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Lokaler Score (Stufe 1)
    Local,
    /// KI-Bewertung eines Anbieters
    Ai,
    /// Feinbewertung: lokaler Score kombiniert mit KI für die besten Kandidaten
    Fine,
    Name,
    /// Aufnahmezeit (EXIF), ersatzweise Dateizeit
    Time,
}

pub struct BlitzbildApp {
    pub(crate) data_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
    pub(crate) settings: Settings,
    pub(crate) library: Library,
    pub(crate) textures: Textures,

    pub(crate) order: Order,
    pub(crate) selection: bool,
    pub(crate) book_order: bool,
    pub(crate) ordered: Vec<String>,
    pub(crate) local_scores: HashMap<String, i32>,
    pub(crate) ai_scores: HashMap<String, i32>,

    pub(crate) cursor: Option<String>,
    pub(crate) hovered: Option<String>,
    pub(crate) detail: Option<String>,
    pub(crate) rotations: HashMap<String, u8>,
    pub(crate) inverted: bool,
    pub(crate) guide: Guide,
    pub(crate) zoom: f32,
    pub(crate) pan: egui::Vec2,
    pub(crate) comparing: bool,
    pub(crate) variants: Vec<String>,

    pub(crate) columns: usize,
    pub(crate) scroll_to_cursor: bool,
    /// Mausposition bei der letzten Tastatur-Navigation: Hover zählt erst, wenn sich die Maus bewegt.
    pub(crate) pointer_at_key: Option<egui::Pos2>,

    pub(crate) dialog: Option<Dialog>,
    pub(crate) queued: Option<Command>,
    pub(crate) status: String,
    pub(crate) busy: bool,
    pub(crate) loading: Option<Receiver<(PathBuf, std::io::Result<Vec<PathBuf>>)>>,
    pub(crate) exporting: Option<Receiver<(String, PathBuf, std::io::Result<PathBuf>)>>,
    pub(crate) errors: Vec<String>,
    pub(crate) icon: Option<egui::TextureHandle>,
    pub(crate) reviews: Reviews,
    pub(crate) review_cache: ReviewCache,
    /// KI-Anbieter-Modus aktiv
    pub(crate) online: bool,
    pub(crate) title: String,
    pub(crate) local: Local,
    pub(crate) downloads: Downloads,
    pub(crate) model_store: blitzbild_analysis::models::Store,
    pub(crate) analysis_cache: blitzbild_analysis::Cache,
    /// Serien: Name → Nummer, Größe, bestes Bild, Beinahe-Duplikat
    pub(crate) series: HashMap<String, blitzbild_analysis::series::Membership>,
    /// letzte Meldung zum Modell-Download
    pub(crate) model_message: Option<String>,
    /// Aufnahmezeiten (Sekunden), für die Reihenfolge „Zeit“
    pub(crate) times: HashMap<String, i64>,
    /// Zeilen des Kontaktbogens als Index-Bereiche in `items()`
    pub(crate) rows: Vec<std::ops::Range<usize>>,
    /// Bild auf/ab: Richtung der nächsten Fenster-Scrollung
    pub(crate) page: Option<i8>,
    /// Schwellwert-Markierung neu anwenden
    pub(crate) auto_dirty: bool,
    /// Selbsttest der Modelle
    pub(crate) model_test: Option<Receiver<Vec<String>>>,
    pub(crate) model_report: Vec<String>,
}

impl BlitzbildApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_folder: Option<PathBuf>) -> Self {
        crate::theme::apply(&cc.egui_ctx);
        let data_dir = blitzbild_platform::data_dir();
        let cache_dir = blitzbild_platform::cache_dir();
        let settings = Settings::load(&data_dir);
        let textures = Textures::new(ThumbCache::new(&cache_dir), cc.egui_ctx.clone());
        let data_dir_for_models = data_dir.clone();
        let mut app = Self {
            library: Library::new(Store::new(&data_dir)),
            data_dir,
            cache_dir: cache_dir.clone(),
            settings,
            textures,
            order: Order::Name,
            selection: false,
            book_order: true,
            ordered: Vec::new(),
            local_scores: HashMap::new(),
            ai_scores: HashMap::new(),
            cursor: None,
            hovered: None,
            detail: None,
            rotations: HashMap::new(),
            inverted: false,
            guide: Guide::Off,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            comparing: false,
            variants: Vec::new(),
            columns: 4,
            scroll_to_cursor: false,
            pointer_at_key: None,
            dialog: None,
            queued: None,
            status: "Öffne einen Bildordner.".into(),
            busy: false,
            loading: None,
            exporting: None,
            errors: Vec::new(),
            icon: None,
            reviews: Reviews::default(),
            review_cache: ReviewCache::new(&cache_dir),
            online: false,
            title: String::new(),
            local: Local::default(),
            downloads: Downloads::default(),
            model_store: blitzbild_analysis::models::Store::new(&data_dir_for_models),
            analysis_cache: blitzbild_analysis::Cache::new(&cache_dir),
            series: HashMap::new(),
            model_message: None,
            times: HashMap::new(),
            rows: Vec::new(),
            page: None,
            auto_dirty: false,
            model_test: None,
            model_report: Vec::new(),
        };
        if app.settings.auto_models {
            let missing = app.model_store.missing();
            app.downloads
                .start(app.model_store.clone(), missing, cc.egui_ctx.clone());
        }
        let start = start_folder
            .or_else(|| app.settings.last_folder.clone())
            .filter(|p| p.is_dir());
        if let Some(folder) = start {
            app.open(folder);
        }
        app
    }

    // ------------------------------------------------------------------ Ordner

    pub(crate) fn choose_folder(&mut self) {
        let start = self
            .library
            .folder()
            .map(Path::to_path_buf)
            .or_else(|| self.settings.last_folder.clone());
        if let Some(folder) = blitzbild_platform::pick_folder(start.as_deref()) {
            self.open(folder);
        }
    }

    pub(crate) fn open(&mut self, folder: PathBuf) {
        self.settings.last_folder = Some(folder.clone());
        self.settings.save(&self.data_dir);
        self.reset_view();
        self.reviews.clear();
        self.local.clear();
        self.series.clear();
        self.online = false;
        self.library.close();
        self.busy = true;
        self.status = "Lese Bildordner …".into();
        let (tx, rx) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let files = blitzbild_core::catalog(&folder);
            let _ = tx.send((folder, files));
        });
        self.loading = Some(rx);
        self.textures.forget_failures();
    }

    fn reset_view(&mut self) {
        self.variants.clear();
        self.comparing = false;
        self.ordered.clear();
        self.cursor = None;
        self.detail = None;
        self.hovered = None;
        self.selection = false;
        self.rotations.clear();
        self.times.clear();
        self.rows.clear();
        self.local_scores.clear();
        self.ai_scores.clear();
        self.order = Order::Name;
        self.book_order = true;
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
    }

    pub(crate) fn poll_background(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.loading
            && let Ok((folder, result)) = rx.try_recv()
        {
            self.loading = None;
            self.busy = false;
            match result {
                Ok(files) => {
                    let n = files.len();
                    self.library.open(&folder, files);
                    self.status = if n == 0 {
                        "Dieser Ordner enthält keine Bilddateien.".into()
                    } else {
                        "Manuelle Sichtung".into()
                    };
                    self.after_mode_change();
                    self.sort_files();
                    self.start_local(ctx);
                }
                Err(e) => {
                    self.status = "Ordner konnte nicht gelesen werden.".into();
                    self.errors.push(e.to_string());
                }
            }
        }
        if let Some(rx) = &self.exporting
            && let Ok((book_id, source, result)) = rx.try_recv()
        {
            self.exporting = None;
            match result {
                Ok(dest) => {
                    if self.library.folder() == Some(source.as_path()) {
                        self.library.remember_export(&book_id, dest.clone());
                    }
                    if let Err(e) = blitzbild_platform::open_folder(&dest) {
                        self.errors.push(e);
                    }
                }
                Err(e) => self.errors.push(format!("Export fehlgeschlagen: {e}")),
            }
        }
        let local_was_running = self.local.running;
        if self.local.pump() {
            self.refresh_local(!self.local.running);
        }
        if local_was_running && !self.local.running && self.library.mode() == Some("local") {
            self.status = if self.model_store.missing().is_empty() {
                format!("Lokal · {} Bilder bewertet", self.local_scores.len())
            } else {
                format!(
                    "Lokal · {} Bilder bewertet, ohne fehlende Modelle (nur Schärfe, Belichtung, Komposition)",
                    self.local_scores.len()
                )
            };
        }
        let (reload, errors) = self.downloads.pump();
        if !errors.is_empty() {
            let mut all: Vec<String> = self
                .model_message
                .take()
                .map(|m| m.lines().map(String::from).collect())
                .unwrap_or_default();
            all.extend(errors);
            self.model_message = Some(all.join("\n"));
        }
        if let Some(rx) = &self.model_test
            && let Ok(lines) = rx.try_recv()
        {
            self.model_test = None;
            self.model_report = lines;
        }
        if reload {
            self.local.reload_models();
            self.start_local(ctx);
        }
        if let Some(e) = self.library.last_error.take() {
            self.errors.push(e);
        }
        let was_running = self.reviews.running;
        if self.reviews.pump() {
            self.ai_scores = self.reviews.scores();
            self.auto_dirty = true;
            if matches!(self.order, Order::Ai | Order::Fine) {
                self.sort_files();
            }
        }
        if let Some(m) = self.reviews.message.take() {
            self.errors.push(m);
        }
        if was_running && !self.reviews.running {
            let name = self
                .reviews
                .profile
                .as_ref()
                .map(|p| p.name.clone())
                .unwrap_or_default();
            self.status = format!("{name} · {} Bilder bewertet", self.ai_scores.len());
        }
    }

    /// Lokale Bewertung für alle sichtbaren Bilder starten (gespeicherte Werte zuerst).
    pub(crate) fn start_local(&mut self, ctx: &egui::Context) {
        let items: Vec<(String, PathBuf)> = self
            .library
            .visible()
            .into_iter()
            .filter_map(|n| self.path(&n).map(|p| (n, p)))
            .collect();
        self.local.start(
            self.model_store.clone(),
            self.analysis_cache.clone(),
            items,
            ctx.clone(),
        );
    }

    pub(crate) fn set_local(&mut self) {
        self.reviews.clear();
        self.online = false;
        self.ai_scores.clear();
        self.library.set_mode("local");
        self.book_order = false;
        self.select_order(Order::Local);
        self.status = if self.local.running {
            "Lokale Bewertung läuft …".into()
        } else {
            format!("Lokal · {} Bilder bewertet", self.local_scores.len())
        };
    }

    /// Lokales Ranking und Serien neu berechnen; Beinahe-Duplikate bekommen den Abzug.
    pub(crate) fn refresh_local(&mut self, resort: bool) {
        let mut scores = self.local.scores(&self.settings.weights);
        let cfg = &self.settings.series;
        self.series = self
            .local
            .memberships(&self.library.visible(), cfg, &scores);
        if cfg.duplicate_penalty > 0 {
            for (name, m) in &self.series {
                if m.duplicate
                    && let Some(s) = scores.get_mut(name)
                {
                    *s = (*s - cfg.duplicate_penalty).max(0);
                }
            }
        }
        self.local_scores = scores;
        self.auto_dirty = true;
        if resort && (self.settings.series_rows || matches!(self.order, Order::Local | Order::Fine))
        {
            self.sort_files();
        }
    }

    /// Gewichte oder Serien-Einstellungen geändert.
    pub(crate) fn weights_changed(&mut self) {
        self.refresh_local(true);
    }

    /// Beinahe-Duplikate im Ordner (ohne ausgewählte Bilder und Best Shot).
    pub(crate) fn duplicates(&self) -> Vec<String> {
        let best = self.library.best();
        self.library
            .visible()
            .into_iter()
            .filter(|n| self.series.get(n).is_some_and(|m| m.duplicate))
            .filter(|n| !self.library.is_picked(n) && best != Some(n.as_str()))
            .collect()
    }

    pub(crate) fn cleanup_names(&self, kind: Cleanup) -> Vec<String> {
        match kind {
            Cleanup::Duplicates => self.duplicates(),
            Cleanup::Unpicked => self.unpicked_until_last(),
        }
    }

    /// Beinahe-Duplikate bzw. nicht markierte Bilder in einen Ordner verschieben
    /// (`None` = Papierkorb).
    pub(crate) fn remove_files(&mut self, kind: Cleanup, target: Option<PathBuf>) {
        let Some(folder) = self.library.folder().map(Path::to_path_buf) else {
            return;
        };
        let what = match kind {
            Cleanup::Duplicates => "Beinahe-Duplikate",
            Cleanup::Unpicked => "nicht markierte Bilder",
        };
        let paths: Vec<PathBuf> = self
            .cleanup_names(kind)
            .iter()
            .filter_map(|n| self.path(n))
            .collect();
        if paths.is_empty() {
            return;
        }
        let n = paths.len();
        let result = match &target {
            Some(dest) => blitzbild_core::files::move_files(&paths, dest)
                .map(|_| format!("{n} {what} nach „{}“ verschoben", dest.display()))
                .map_err(|e| format!("Verschieben fehlgeschlagen: {e}")),
            None => blitzbild_platform::move_to_trash(&paths)
                .map(|_| format!("{n} {what} in den Papierkorb gelegt")),
        };
        match result {
            Ok(msg) => {
                self.open(folder);
                self.status = msg;
            }
            Err(e) => {
                self.errors.push(e);
                self.open(folder);
            }
        }
    }

    /// Nach Ordner- oder Buchwechsel: gespeicherten Bewertungsmodus wiederherstellen.
    pub(crate) fn after_mode_change(&mut self) {
        self.order = Order::Name;
        self.online = false;
        self.reviews.clear();
        self.ai_scores.clear();
        let mode = self.library.mode().unwrap_or("manual").to_string();
        if let Some(id) = mode.strip_prefix("fine:")
            && let Some(profile) = self.settings.providers.iter().find(|p| p.id == id).cloned()
        {
            let items = self.allowed_items(&self.library.visible());
            self.reviews
                .load_cached(&self.review_cache, &profile, &items);
            self.ai_scores = self.reviews.scores();
            self.auto_dirty = true;
            self.online = true;
            self.order = Order::Fine;
            self.book_order = false;
            self.status = format!("Feinbewertung mit {}", profile.name);
        }
        if mode == "local" {
            self.order = Order::Local;
            self.book_order = false;
            self.status = "Lokale Bewertung".into();
        }
        if let Some(profile) = self
            .settings
            .providers
            .iter()
            .find(|p| p.id == mode)
            .cloned()
        {
            let items = self.allowed_items(&self.library.visible());
            self.reviews
                .load_cached(&self.review_cache, &profile, &items);
            self.ai_scores = self.reviews.scores();
            self.auto_dirty = true;
            self.online = true;
            if !self.ai_scores.is_empty() {
                self.order = Order::Ai;
                self.book_order = false;
            }
            self.status = format!(
                "{} · {} Bilder bewertet",
                profile.name,
                self.ai_scores.len()
            );
        }
    }

    /// Namen mit Pfad, nur für die KI freigegebene Bilder.
    pub(crate) fn allowed_items(&self, names: &[String]) -> Vec<(String, PathBuf)> {
        self.library
            .allowed(names)
            .into_iter()
            .filter_map(|n| self.path(&n).map(|p| (n, p)))
            .collect()
    }

    pub(crate) fn scoped(&self, scope: Scope) -> Vec<String> {
        let names = match scope {
            Scope::Folder => self.library.visible(),
            Scope::Single => self.target().into_iter().collect(),
            Scope::Selection => self.library.picks(),
        };
        self.library.allowed(&names)
    }

    pub(crate) fn begin_review(&mut self, index: usize) {
        if index >= self.settings.providers.len() {
            return;
        }
        let scope = if self.detail.is_some() {
            Scope::Single
        } else if self.library.picks().is_empty() {
            Scope::Folder
        } else {
            Scope::Selection
        };
        self.dialog = Some(Dialog::BeginReview { index, scope });
    }

    pub(crate) fn start_review(&mut self, ctx: &egui::Context, index: usize, scope: Scope) {
        let Some(profile) = self.settings.providers.get(index).cloned() else {
            return;
        };
        let key = match blitzbild_platform::secrets::get(&profile.id) {
            Ok(k) => k,
            // Ohne Schlüsselpflicht (lokale Server) ist ein fehlender Speicher kein Hindernis.
            Err(_) if !profile.key_required => None,
            Err(e) => {
                self.errors.push(e);
                return;
            }
        };
        let names = self.scoped(scope);
        let items = self.allowed_items(&names);
        self.library.set_mode(&profile.id);
        self.online = true;
        self.book_order = false;
        self.order = Order::Ai;
        self.reviews.start(
            self.review_cache.clone(),
            profile.clone(),
            key,
            items,
            ctx.clone(),
        );
        self.ai_scores = self.reviews.scores();
        self.auto_dirty = true;
        self.status = format!("{} bewertet …", profile.name);
        self.sort_files();
    }

    /// Beste Kandidaten nach lokalem Score: 10 % des Ordners, mindestens 10, höchstens 50.
    pub(crate) fn fine_candidates(&self) -> Vec<String> {
        let mut names = self.library.allowed(&self.library.visible());
        names.retain(|n| self.local_scores.contains_key(n));
        names.sort_by_key(|n| std::cmp::Reverse(self.local_scores.get(n).copied().unwrap_or(0)));
        let n = names.len().div_ceil(10).clamp(10, 50).min(names.len());
        names.truncate(n);
        names
    }

    pub(crate) fn begin_fine(&mut self) {
        let mode = self.library.mode().unwrap_or("manual");
        let id = mode.strip_prefix("fine:").unwrap_or(mode);
        let index = self
            .settings
            .providers
            .iter()
            .position(|p| p.id == id)
            .unwrap_or(0);
        self.dialog = Some(Dialog::FineReview { index });
    }

    pub(crate) fn start_fine(&mut self, ctx: &egui::Context, index: usize) {
        let Some(profile) = self.settings.providers.get(index).cloned() else {
            return;
        };
        let key = match blitzbild_platform::secrets::get(&profile.id) {
            Ok(k) => k,
            Err(_) if !profile.key_required => None,
            Err(e) => {
                self.errors.push(e);
                return;
            }
        };
        let items = self.allowed_items(&self.fine_candidates());
        self.library.set_mode(&format!("fine:{}", profile.id));
        self.online = true;
        self.book_order = false;
        self.order = Order::Fine;
        self.reviews.start(
            self.review_cache.clone(),
            profile.clone(),
            key,
            items,
            ctx.clone(),
        );
        self.ai_scores = self.reviews.scores();
        self.auto_dirty = true;
        self.status = format!("Feinbewertung mit {} …", profile.name);
        self.sort_files();
    }

    pub(crate) fn set_manual(&mut self) {
        self.reviews.clear();
        self.online = false;
        self.ai_scores.clear();
        self.library.set_mode("manual");
        self.select_order(Order::Name);
        self.status = "Manuelle Sichtung".into();
    }

    // ------------------------------------------------------------------ Reihenfolge

    pub(crate) fn sort_files(&mut self) {
        self.auto_dirty = true;
        self.sort_plain();
        if self.settings.series_rows {
            self.group_series();
        }
    }

    /// Serien zusammenhalten: alle Bilder einer Serie stehen dort, wo ihr erstes Bild steht.
    fn group_series(&mut self) {
        let mut members: HashMap<usize, Vec<String>> = HashMap::new();
        for n in &self.ordered {
            if let Some(m) = self.series.get(n) {
                members.entry(m.series).or_default().push(n.clone());
            }
        }
        let mut out = Vec::with_capacity(self.ordered.len());
        for n in &self.ordered {
            match self.series.get(n) {
                Some(m) => {
                    if let Some(group) = members.remove(&m.series) {
                        out.extend(group);
                    }
                }
                None => out.push(n.clone()),
            }
        }
        self.ordered = out;
    }

    fn sort_plain(&mut self) {
        let files = self.library.visible();
        if self.order == Order::Name {
            self.ordered = files;
            return;
        }
        if self.order == Order::Time {
            self.ensure_times(&files);
            let mut indexed: Vec<(usize, String)> = files.into_iter().enumerate().collect();
            indexed.sort_by_key(|(i, n)| (self.times.get(n).copied().unwrap_or(i64::MAX), *i));
            self.ordered = indexed.into_iter().map(|(_, n)| n).collect();
            return;
        }
        let mut indexed: Vec<(usize, String)> = files.into_iter().enumerate().collect();
        indexed.sort_by(|(ia, a), (ib, b)| {
            let sa = self.score(a).unwrap_or(-1);
            let sb = self.score(b).unwrap_or(-1);
            sb.cmp(&sa).then(ia.cmp(ib))
        });
        self.ordered = indexed.into_iter().map(|(_, n)| n).collect();
    }

    pub(crate) fn score(&self, name: &str) -> Option<i32> {
        match self.order {
            Order::Ai => self.ai_scores.get(name).copied(),
            Order::Local => self.local_scores.get(name).copied(),
            Order::Fine => blitzbild_core::ranking::combine(
                self.local_scores.get(name).copied(),
                self.ai_scores.get(name).copied(),
                self.settings.fine_share,
            ),
            Order::Name | Order::Time => None,
        }
    }

    /// Gesamtbewertung eines Bilds: lokal und KI gemischt (Anteil wie bei der
    /// Feinbewertung), sonst das, was vorhanden ist. Unabhängig von der Reihenfolge.
    pub(crate) fn rating(&self, name: &str) -> Option<i32> {
        blitzbild_core::ranking::combine(
            self.local_scores.get(name).copied(),
            self.ai_scores.get(name).copied(),
            self.settings.fine_share,
        )
    }

    /// Schwellwert-Regler: automatische X setzen oder entfernen.
    pub(crate) fn apply_auto(&mut self) {
        self.auto_dirty = false;
        if self.library.folder().is_none() {
            return;
        }
        let ratings: HashMap<String, i32> = self
            .library
            .visible()
            .into_iter()
            .filter_map(|n| self.rating(&n).map(|r| (n, r)))
            .collect();
        let threshold = self
            .settings
            .auto_pick
            .then_some(self.settings.auto_threshold);
        // Ohne Bewertungen (z. B. während des Ladens) nichts entfernen.
        if threshold.is_some() && ratings.is_empty() {
            return;
        }
        self.library.apply_threshold(&ratings, threshold);
    }

    fn ensure_times(&mut self, files: &[String]) {
        use rayon::prelude::*;
        let missing: Vec<(String, PathBuf)> = files
            .iter()
            .filter(|n| !self.times.contains_key(*n))
            .filter_map(|n| self.path(n).map(|p| (n.clone(), p)))
            .collect();
        let found: Vec<(String, i64)> = missing
            .par_iter()
            .filter_map(|(n, p)| blitzbild_imaging::taken::taken(p).map(|t| (n.clone(), t)))
            .collect();
        self.times.extend(found);
    }

    /// Nicht markierte Bilder von oben bis zum letzten X (in der angezeigten Reihenfolge).
    pub(crate) fn unpicked_until_last(&self) -> Vec<String> {
        if self.selection {
            return Vec::new();
        }
        let items = self.items();
        let Some(last) = items.iter().rposition(|n| self.library.is_picked(n)) else {
            return Vec::new();
        };
        let best = self.library.best();
        items[..last]
            .iter()
            .filter(|n| !self.library.is_picked(n) && best != Some(n.as_str()))
            .cloned()
            .collect()
    }

    pub(crate) fn manual_sequence(&self) -> bool {
        self.selection && self.book_order
    }

    /// Angezeigte Bilder.
    pub(crate) fn items(&self) -> Vec<String> {
        if self.manual_sequence() {
            return self.library.picks();
        }
        if self.selection {
            return self
                .ordered
                .iter()
                .filter(|n| self.library.is_picked(n))
                .cloned()
                .collect();
        }
        self.ordered.clone()
    }

    /// Bild, auf das sich Befehle beziehen.
    pub(crate) fn target(&self) -> Option<String> {
        if let Some(d) = &self.detail {
            return Some(d.clone());
        }
        if let Some(h) = &self.hovered {
            return Some(h.clone());
        }
        let items = self.items();
        if let Some(c) = &self.cursor
            && items.contains(c)
        {
            return Some(c.clone());
        }
        items.first().cloned()
    }

    pub(crate) fn path(&self, name: &str) -> Option<PathBuf> {
        self.library.path_of(name).cloned()
    }

    pub(crate) fn turns(&self, name: &str) -> u8 {
        (self.rotations.get(name).copied().unwrap_or(0) + if self.inverted { 2 } else { 0 }) % 4
    }

    // ------------------------------------------------------------------ Cursor

    pub(crate) fn pin_cursor(&mut self, ctx: &egui::Context, name: Option<String>) {
        self.hovered = None;
        self.pointer_at_key = ctx.input(|i| i.pointer.latest_pos());
        self.cursor = name;
        self.scroll_to_cursor = true;
    }

    pub(crate) fn inspect(&mut self, ctx: &egui::Context, name: Option<String>) {
        let keep = name.clone().or_else(|| self.detail.clone());
        self.pin_cursor(ctx, keep);
        if name.is_none() {
            self.comparing = false;
        }
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
        self.detail = name;
    }

    fn navigate(&mut self, ctx: &egui::Context, cmd: Command, name: &str) {
        let all = self.items();
        let Some(i) = all.iter().position(|n| n == name) else {
            return;
        };
        let rows = self.row_ranges(all.len());
        let r = rows.iter().position(|r| r.contains(&i)).unwrap_or(0);
        let next = match cmd {
            Command::Down | Command::Up => {
                let target = if cmd == Command::Down {
                    r + 1
                } else if r == 0 {
                    return;
                } else {
                    r - 1
                };
                let Some(t) = rows.get(target) else { return };
                let col = i - rows[r].start;
                (t.start + col).min(t.end - 1)
            }
            Command::Left => {
                if i == 0 {
                    return;
                }
                i - 1
            }
            _ => i + 1,
        };
        let Some(n) = all.get(next).cloned() else {
            return;
        };
        if self.detail.is_some() {
            self.inspect(ctx, Some(n));
        } else {
            self.pin_cursor(ctx, Some(n));
        }
    }

    /// Zeilen des Kontaktbogens; vor dem ersten Zeichnen gleichmäßig nach Spaltenzahl.
    pub(crate) fn row_ranges(&self, len: usize) -> Vec<std::ops::Range<usize>> {
        if self.rows.last().map(|r| r.end) == Some(len) {
            return self.rows.clone();
        }
        let cols = self.columns.max(1);
        (0..len.div_ceil(cols))
            .map(|r| r * cols..((r + 1) * cols).min(len))
            .collect()
    }

    pub(crate) fn step(&mut self, ctx: &egui::Context, delta: isize) {
        let all = self.items();
        let Some(u) = &self.detail else { return };
        let Some(i) = all.iter().position(|n| n == u) else {
            return;
        };
        let j = i as isize + delta;
        if j >= 0 && (j as usize) < all.len() {
            self.inspect(ctx, Some(all[j as usize].clone()));
        }
    }

    // ------------------------------------------------------------------ Aktionen

    pub(crate) fn toggle_pick(&mut self, ctx: &egui::Context, name: &str) {
        let all = self.items();
        self.library.toggle(name);
        if self.selection && !self.library.is_picked(name) {
            if self.detail.as_deref() == Some(name) {
                let picks = self.library.picks();
                let i = all.iter().position(|n| n == name).unwrap_or(0);
                let next = if picks.is_empty() {
                    None
                } else {
                    Some(picks[i.min(picks.len() - 1)].clone())
                };
                self.inspect(ctx, next);
            }
            if self.hovered.as_deref() == Some(name) {
                self.hovered = None;
            }
        }
    }

    pub(crate) fn discard(&mut self, ctx: &egui::Context, name: &str) {
        let all = self.items();
        let Some(i) = all.iter().position(|n| n == name) else {
            return;
        };
        if self.reviews.running {
            self.reviews.stop();
        }
        self.library.reject(name);
        self.variants.retain(|v| v != name);
        self.sort_files();
        let items = self.items();
        let next = if items.is_empty() {
            None
        } else {
            Some(items[i.min(items.len() - 1)].clone())
        };
        if self.detail.is_some() {
            self.inspect(ctx, next.clone());
        }
        self.pin_cursor(ctx, next);
    }

    pub(crate) fn restore(&mut self, ctx: &egui::Context) {
        if let Some(u) = self.library.restore_last() {
            self.sort_files();
            if !self.selection {
                self.pin_cursor(ctx, Some(u));
            }
        }
    }

    pub(crate) fn rotate(&mut self, name: &str) {
        let r = self.rotations.entry(name.to_string()).or_insert(0);
        *r = (*r + 1) % 4;
    }

    pub(crate) fn adjust(&mut self, d: f32) {
        if self.detail.is_some() {
            self.zoom = (self.zoom + d * 0.5).clamp(1.0, 4.0);
            if self.zoom == 1.0 {
                self.pan = egui::Vec2::ZERO;
            }
        } else {
            self.settings.tile_width = (self.settings.tile_width + d * 25.0).clamp(100.0, 380.0);
            self.settings.save(&self.data_dir);
        }
    }

    pub(crate) fn toggle_private(&mut self, name: &str) {
        self.reviews.stop();
        self.library.toggle_private(name);
        if self.library.is_private(name) {
            self.reviews.values.remove(name);
            self.ai_scores.remove(name);
        }
        let lib = &self.library;
        self.variants.retain(|v| !lib.is_private(v));
    }

    pub(crate) fn toggle_variant(&mut self, name: &str) {
        if let Some(i) = self.variants.iter().position(|v| v == name) {
            self.variants.remove(i);
        } else if !self.library.is_private(name) {
            self.variants.push(name.to_string());
        }
    }

    pub(crate) fn show_selection(&mut self, ctx: &egui::Context, picks_only: bool) {
        let previous = self.target();
        if self.detail.is_some() {
            self.inspect(ctx, None);
        }
        self.selection = picks_only;
        self.book_order = true;
        let items = self.items();
        let next = previous
            .filter(|p| items.contains(p))
            .or_else(|| items.first().cloned());
        self.pin_cursor(ctx, next);
    }

    pub(crate) fn select_order(&mut self, order: Order) {
        self.book_order = false;
        self.order = order;
        self.sort_files();
    }

    pub(crate) fn export(&mut self) {
        if self.exporting.is_some() {
            return;
        }
        let Some(source) = self.library.folder().map(Path::to_path_buf) else {
            return;
        };
        let picks: Vec<PathBuf> = self
            .library
            .picks()
            .iter()
            .filter_map(|n| self.path(n))
            .collect();
        if picks.is_empty() {
            return;
        }
        let best = self.library.best().and_then(|b| self.path(b));
        let book_id = self.library.book_id().to_string();
        let (tx, rx) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let result = blitzbild_core::export::export_selection(&source, &picks, best.as_deref());
            let _ = tx.send((book_id, source, result));
        });
        self.exporting = Some(rx);
    }

    pub(crate) fn book_changed(&mut self, ctx: &egui::Context) {
        self.variants.clear();
        self.detail = None;
        self.pin_cursor(ctx, None);
        self.selection = false;
        self.after_mode_change();
        self.sort_files();
    }

    // ------------------------------------------------------------------ Befehle

    pub(crate) fn enabled(&self, cmd: Command) -> bool {
        let target = self.target();
        let has_folder = self.library.folder().is_some();
        match cmd {
            Command::Book => has_folder,
            Command::MarkVariant => target
                .map(|t| !self.library.is_private(&t))
                .unwrap_or(false),
            Command::CompareVariants => self.library.allowed(&self.variants).len() >= 2,
            Command::Pick
            | Command::PickNext
            | Command::Best
            | Command::Discard
            | Command::Protect
            | Command::Preview
            | Command::Rotate
            | Command::Left
            | Command::Right
            | Command::Up
            | Command::Down => target.is_some(),
            Command::Compare => {
                target.is_some()
                    && self.library.best().is_some()
                    && target.as_deref() != self.library.best()
            }
            Command::Restore => !self.library.rejected().is_empty(),
            Command::Duplicates => !self.local.running && !self.duplicates().is_empty(),
            Command::MoveUnpicked => !self.unpicked_until_last().is_empty(),
            Command::PageUp | Command::PageDown => has_folder && self.detail.is_none(),
            Command::Time | Command::SeriesRows => has_folder,
            Command::Export => !self.library.picks().is_empty() && self.exporting.is_none(),
            Command::OpenExport => self.library.export_folder().is_some(),
            Command::Manual => has_folder,
            Command::Provider(i) => {
                has_folder && (i as usize) < self.settings.providers.len() && !self.reviews.running
            }
            Command::Local => has_folder,
            Command::FineReview => {
                has_folder
                    && !self.local_scores.is_empty()
                    && !self.local.running
                    && !self.reviews.running
                    && !self.settings.providers.is_empty()
            }
            Command::Rank => {
                has_folder && (!self.ai_scores.is_empty() || !self.local_scores.is_empty())
            }
            Command::Name | Command::Selection | Command::AllPhotos | Command::PickedPhotos => {
                has_folder
            }
            _ => true,
        }
    }

    pub(crate) fn run(&mut self, ctx: &egui::Context, cmd: Command) {
        if !self.enabled(cmd) {
            return;
        }
        let target = self.target();
        match cmd {
            Command::Book => self.dialog = Some(Dialog::book_editor(&self.library)),
            Command::CompareVariants => {
                let goal = self
                    .library
                    .book()
                    .map(|b| b.goal.clone())
                    .unwrap_or_default();
                self.dialog = Some(Dialog::variants(goal, &self.settings.providers));
            }
            Command::MarkVariant => {
                if let Some(u) = target {
                    self.toggle_variant(&u);
                }
            }
            Command::Preview => {
                if self.detail.is_none() {
                    self.inspect(ctx, target);
                } else {
                    self.inspect(ctx, None);
                }
            }
            Command::Left | Command::Right | Command::Up | Command::Down => {
                if let Some(u) = target {
                    self.navigate(ctx, cmd, &u);
                }
            }
            Command::Folder => self.choose_folder(),
            Command::Manual => self.set_manual(),
            Command::Provider(i) => self.begin_review(i as usize),
            Command::Local => self.set_local(),
            Command::FineReview => self.begin_fine(),
            Command::Name => self.select_order(Order::Name),
            Command::Time => self.select_order(Order::Time),
            Command::SeriesRows => {
                self.settings.series_rows = !self.settings.series_rows;
                self.settings.save(&self.data_dir);
                self.sort_files();
                self.scroll_to_cursor = true;
            }
            Command::PageUp => self.page = Some(-1),
            Command::PageDown => self.page = Some(1),
            Command::MoveUnpicked => {
                self.dialog = Some(Dialog::Cleanup {
                    kind: Cleanup::Unpicked,
                    to_trash: false,
                    folder: None,
                })
            }
            Command::Rank => {
                let fine = self.library.mode().is_some_and(|m| m.starts_with("fine:"));
                let o = if fine && !self.local_scores.is_empty() {
                    Order::Fine
                } else if self.online && !self.ai_scores.is_empty() {
                    Order::Ai
                } else if !self.local_scores.is_empty() {
                    Order::Local
                } else {
                    self.order
                };
                self.select_order(o);
            }
            Command::Golden => self.guide = self.guide.toggle_gold(),
            Command::Diagonal => self.guide = self.guide.toggle_diag(),
            Command::Invert => self.inverted = !self.inverted,
            Command::Discard => {
                if let Some(u) = target {
                    self.discard(ctx, &u);
                }
            }
            Command::Restore => self.restore(ctx),
            Command::Duplicates => {
                self.dialog = Some(Dialog::Cleanup {
                    kind: Cleanup::Duplicates,
                    to_trash: false,
                    folder: None,
                })
            }
            Command::Export => self.export(),
            Command::OpenExport => {
                if let Some(u) = self.library.export_folder()
                    && let Err(e) = blitzbild_platform::open_folder(&u)
                {
                    self.errors.push(e);
                }
            }
            Command::Selection => {
                let s = !self.selection;
                self.show_selection(ctx, s);
            }
            Command::AllPhotos => self.show_selection(ctx, false),
            Command::PickedPhotos => self.show_selection(ctx, true),
            Command::Compare => {
                if let Some(u) = target {
                    self.inspect(ctx, Some(u));
                    self.comparing = !self.comparing;
                }
            }
            Command::Protect => {
                if let Some(u) = target {
                    self.toggle_private(&u);
                }
            }
            Command::Best => {
                if let Some(u) = target {
                    self.library.best_shot(&u);
                }
            }
            Command::Pick => {
                if let Some(u) = target {
                    self.toggle_pick(ctx, &u);
                }
            }
            Command::PickNext => {
                if let Some(u) = target {
                    self.library.pick(&u);
                    self.navigate(ctx, Command::Right, &u);
                }
            }
            Command::Rotate => {
                if let Some(u) = target {
                    self.rotate(&u);
                }
            }
            Command::Enlarge => self.adjust(1.0),
            Command::Reduce => self.adjust(-1.0),
            Command::Settings => {
                self.dialog = Some(Dialog::Settings(Box::new(
                    crate::dialogs::SettingsState::new(&self.settings.providers, 0),
                )))
            }
            Command::Palette => self.open_palette(ctx),
        }
    }

    pub(crate) fn open_palette(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            return;
        }
        let t = self.target();
        self.pin_cursor(ctx, t);
        self.dialog = Some(Dialog::palette());
    }

    /// Alle Befehle für die Palette.
    pub(crate) fn all_commands(&self) -> Vec<Command> {
        let mut v = Command::FIXED.to_vec();
        let at = v
            .iter()
            .position(|c| *c == Command::Local)
            .map(|i| i + 1)
            .unwrap_or(v.len());
        for i in (0..self.settings.providers.len().min(8)).rev() {
            v.insert(at, Command::Provider(i as u8));
        }
        v
    }

    // ------------------------------------------------------------------ Tastatur

    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() || ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    let cmd = if modifiers.command {
                        match key {
                            egui::Key::K => Some(Command::Palette),
                            egui::Key::O => Some(Command::Folder),
                            egui::Key::Comma => Some(Command::Settings),
                            egui::Key::F => Some(Command::FineReview),
                            egui::Key::Num0 => Some(Command::Manual),
                            egui::Key::Num1 => Some(Command::Local),
                            k => digit(k)
                                .filter(|d| *d >= 2)
                                .map(|d| Command::Provider(d - 2)),
                        }
                    } else if modifiers.alt {
                        None
                    } else {
                        match key {
                            egui::Key::Space => Some(Command::Preview),
                            egui::Key::ArrowLeft => Some(Command::Left),
                            egui::Key::ArrowRight => Some(Command::Right),
                            egui::Key::ArrowUp => Some(Command::Up),
                            egui::Key::ArrowDown => Some(Command::Down),
                            egui::Key::PageUp => Some(Command::PageUp),
                            egui::Key::PageDown => Some(Command::PageDown),
                            egui::Key::Escape => {
                                if self.detail.is_some() {
                                    self.inspect(ctx, None);
                                }
                                None
                            }
                            _ => None,
                        }
                    };
                    if let Some(cmd) = cmd {
                        if cmd == Command::Palette
                            || cmd == Command::Folder
                            || cmd == Command::Settings
                        {
                            self.run_always(ctx, cmd);
                        } else {
                            self.run(ctx, cmd);
                        }
                    }
                }
                egui::Event::Text(t) => {
                    let mut chars = t.chars();
                    if let (Some(c), None) = (chars.next(), chars.next())
                        && c != ' '
                        && let Some(cmd) = Command::from_char(c)
                    {
                        if cmd == Command::Palette {
                            self.open_palette(ctx);
                        } else {
                            self.run(ctx, cmd);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn run_always(&mut self, ctx: &egui::Context, cmd: Command) {
        match cmd {
            Command::Palette => self.open_palette(ctx),
            other => self.run(ctx, other),
        }
    }

    // ------------------------------------------------------------------ Vorschaubilder

    /// Großansicht und Nachbarn vorladen.
    pub(crate) fn prefetch_detail(&mut self) {
        let Some(d) = self.detail.clone() else { return };
        let items = self.items();
        if let Some(i) = items.iter().position(|n| *n == d) {
            for j in [i + 1, i.wrapping_sub(1), i + 2] {
                if let Some(p) = items.get(j).and_then(|n| self.path(n)) {
                    self.textures.request(&p, DETAIL_PX);
                }
            }
        }
        let _ = GRID_PX;
    }
}

impl BlitzbildApp {
    pub(crate) fn icon_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        self.icon
            .get_or_insert_with(|| {
                let img = image::load_from_memory(crate::ICON_PNG)
                    .map(|i| i.to_rgba8())
                    .unwrap_or_default();
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                ctx.load_texture("icon", color, egui::TextureOptions::LINEAR)
            })
            .clone()
    }
}

fn digit(k: egui::Key) -> Option<u8> {
    use egui::Key::*;
    Some(match k {
        Num0 => 0,
        Num1 => 1,
        Num2 => 2,
        Num3 => 3,
        Num4 => 4,
        Num5 => 5,
        Num6 => 6,
        Num7 => 7,
        Num8 => 8,
        Num9 => 9,
        _ => return None,
    })
}

impl eframe::App for BlitzbildApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_background(&ctx);
        if self.auto_dirty {
            self.apply_auto();
        }
        self.textures.pump(&ctx);
        self.textures.begin_frame();
        if let Some(cmd) = self.queued.take() {
            self.run(&ctx, cmd);
        }
        self.handle_keys(&ctx);

        let title = match self.library.folder() {
            Some(f) => format!(
                "{} · Blitzbild",
                f.file_name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_default()
            ),
            None => "Blitzbild".into(),
        };
        if title != self.title {
            self.title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }

        self.chrome(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(crate::theme::SHEET))
            .show(ui, |ui| {
                if self.detail.is_some() {
                    self.detail_view(ui);
                } else {
                    self.grid(ui);
                }
            });
        self.prefetch_detail();
        self.dialogs(&ctx);
        if self.loading.is_some()
            || self.exporting.is_some()
            || self.local.running
            || self.downloads.running
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
