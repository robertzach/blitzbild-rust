//! Lokale Bewertung (Stufe 1) im Hintergrund und Modell-Downloads.

use blitzbild_analysis::models::{self, ModelId, Store};
use blitzbild_analysis::series::{self, BestBy, Config as SeriesConfig, Membership};
use blitzbild_analysis::{Analyzer, Cache, Measurement};
use blitzbild_core::ranking::{self, Weights};
use crossbeam_channel::Receiver;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

enum Event {
    Loaded(Arc<Analyzer>),
    Current(String),
    Done(String, Measurement),
    /// gespeicherte Messung eines älteren Modellstands, wird neu gemessen
    Provisional(String, Measurement),
    Skipped,
}

#[derive(Default)]
pub struct Local {
    pub values: HashMap<String, Measurement>,
    pub running: bool,
    pub processed: usize,
    pub total: usize,
    pub current: String,
    pub revision: u64,
    analyzer: Option<Arc<Analyzer>>,
    rx: Option<Receiver<Event>>,
    stop: Option<Arc<AtomicBool>>,
}

impl Local {
    pub fn stop(&mut self) {
        if let Some(s) = self.stop.take() {
            s.store(true, Ordering::Relaxed);
        }
        self.rx = None;
        self.running = false;
    }

    pub fn clear(&mut self) {
        self.stop();
        self.values.clear();
        self.revision += 1;
    }

    /// Modelle neu laden (nach einem Download).
    pub fn reload_models(&mut self) {
        self.analyzer = None;
    }

    pub fn load_errors(&self) -> Vec<String> {
        self.analyzer
            .as_ref()
            .map(|a| a.load_errors.clone())
            .unwrap_or_default()
    }

    /// Misst alle Bilder, die noch keine passende Messung haben. Gespeicherte Werte
    /// kommen zuerst (auch von älteren Modellständen), damit das Ranking sofort steht.
    pub fn start(
        &mut self,
        store: Store,
        cache: Cache,
        items: Vec<(String, PathBuf)>,
        ctx: egui::Context,
    ) {
        self.stop();
        self.total = items.len();
        self.processed = 0;
        self.current.clear();
        if items.is_empty() {
            return;
        }
        self.running = true;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let (tx, rx) = crossbeam_channel::unbounded();
        self.rx = Some(rx);
        let analyzer = self.analyzer.clone();
        std::thread::spawn(move || {
            let analyzer = analyzer.unwrap_or_else(|| {
                let a = Arc::new(Analyzer::load(&store));
                let _ = tx.send(Event::Loaded(a.clone()));
                a
            });
            let signature = analyzer.signature();
            // 1. gespeicherte Messungen
            let mut pending = Vec::new();
            for (name, path) in items {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                match cache.get(&path, &signature) {
                    Some(m) => {
                        let _ = tx.send(Event::Done(name, m));
                    }
                    None => {
                        if let Some(m) = cache.peek(&path) {
                            // vorläufig anzeigen, wird gleich neu gemessen
                            let _ = tx.send(Event::Provisional(name.clone(), m));
                        }
                        pending.push((name, path));
                    }
                }
            }
            ctx.request_repaint();
            // 2. neu messen, parallel mit begrenzter Threadzahl
            let threads = std::thread::available_parallelism()
                .map(|n| (n.get() / 2).clamp(1, 4))
                .unwrap_or(2);
            let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(threads).build() else {
                return;
            };
            pool.install(|| {
                use rayon::prelude::*;
                pending.par_iter().for_each(|(name, path)| {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let _ = tx.send(Event::Current(name.clone()));
                    match blitzbild_analysis::load(path) {
                        Ok(img) => {
                            let m = analyzer.measure(&img);
                            cache.put(path, &m);
                            let _ = tx.send(Event::Done(name.clone(), m));
                        }
                        Err(e) => {
                            log::warn!("{}: {e}", path.display());
                            let _ = tx.send(Event::Skipped);
                        }
                    }
                    ctx.request_repaint();
                });
            });
        });
    }

    /// Ergebnisse übernehmen. `true`, wenn sich Werte geändert haben.
    pub fn pump(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        let mut changed = false;
        loop {
            match rx.try_recv() {
                Ok(Event::Loaded(a)) => self.analyzer = Some(a),
                Ok(Event::Current(n)) => self.current = n,
                Ok(Event::Done(n, m)) => {
                    self.values.insert(n, m);
                    self.processed += 1;
                    changed = true;
                }
                Ok(Event::Provisional(n, m)) => {
                    self.values.insert(n, m);
                    changed = true;
                }
                Ok(Event::Skipped) => self.processed += 1,
                Err(crossbeam_channel::TryRecvError::Empty) => break,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.stop = None;
                    self.running = false;
                    self.processed = self.total;
                    changed = true;
                    break;
                }
            }
        }
        if changed {
            self.revision += 1;
        }
        changed
    }

    pub fn scores(&self, weights: &Weights) -> HashMap<String, i32> {
        let signals = self
            .values
            .iter()
            .map(|(n, m)| (n.clone(), m.signals()))
            .collect();
        ranking::rank(&signals, weights)
    }

    /// Serien mit bestem Bild und Beinahe-Duplikaten, in der übergebenen Dateireihenfolge.
    pub fn memberships(
        &self,
        names: &[String],
        cfg: &SeriesConfig,
        scores: &HashMap<String, i32>,
    ) -> HashMap<String, Membership> {
        let hashes: Vec<Option<u64>> = names
            .iter()
            .map(|n| self.values.get(n).map(|m| m.phash))
            .collect();
        let rating = |i: usize| {
            let n = &names[i];
            let score = scores.get(n).map(|s| *s as f64);
            let m = self.values.get(n)?;
            match cfg.best_by {
                BestBy::Score => score,
                BestBy::Sharpness => Some(m.sharpness),
                BestBy::Aesthetic => m.aesthetic.or(score.map(|s| s / 10.0)),
            }
        };
        series::analyze(&hashes, cfg, rating)
            .into_iter()
            .enumerate()
            .filter_map(|(i, m)| m.map(|m| (names[i].clone(), m)))
            .collect()
    }
}

// ---------------------------------------------------------------- Downloads

enum DlEvent {
    Progress(ModelId, u64, u64),
    Done,
    Failed(String),
}

#[derive(Default)]
pub struct Downloads {
    pub running: bool,
    pub current: Option<(ModelId, u64, u64)>,
    pub finished: usize,
    pub total: usize,
    loaded: bool,
    rx: Option<Receiver<DlEvent>>,
    stop: Option<Arc<AtomicBool>>,
}

impl Downloads {
    pub fn start(&mut self, store: Store, ids: Vec<ModelId>, ctx: egui::Context) {
        if self.running || ids.is_empty() {
            return;
        }
        self.running = true;
        self.finished = 0;
        self.total = ids.len();
        self.current = None;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let (tx, rx) = crossbeam_channel::unbounded();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let fail = tx.clone();
            let ctx2 = ctx.clone();
            let run = std::panic::AssertUnwindSafe(move || {
                for id in ids {
                    let mut last = std::time::Instant::now();
                    let res = store.download(id, &stop, |done, total| {
                        if last.elapsed().as_millis() > 150 {
                            last = std::time::Instant::now();
                            let _ = tx.send(DlEvent::Progress(id, done, total));
                            ctx.request_repaint();
                        }
                    });
                    match res {
                        Ok(()) => {
                            let _ = tx.send(DlEvent::Done);
                        }
                        Err(models::DownloadError::Cancelled) => return,
                        Err(e) => {
                            let _ = tx.send(DlEvent::Failed(e.to_string()));
                        }
                    }
                    ctx.request_repaint();
                }
            });
            if std::panic::catch_unwind(run).is_err() {
                let _ = fail.send(DlEvent::Failed(
                    "Download abgebrochen (interner Fehler). Bitte Blitzbild neu starten.".into(),
                ));
                ctx2.request_repaint();
            }
        });
    }

    pub fn stop(&mut self) {
        if let Some(s) = self.stop.take() {
            s.store(true, Ordering::Relaxed);
        }
        self.rx = None;
        self.running = false;
        self.current = None;
    }

    /// Liefert (neu geladene Modelle?, Fehlermeldungen).
    pub fn pump(&mut self) -> (bool, Vec<String>) {
        let Some(rx) = &self.rx else {
            return (false, Vec::new());
        };
        let mut errors = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(DlEvent::Progress(id, a, b)) => self.current = Some((id, a, b)),
                Ok(DlEvent::Done) => {
                    self.finished += 1;
                    self.loaded = true;
                }
                Ok(DlEvent::Failed(e)) => {
                    self.finished += 1;
                    errors.push(e);
                }
                Err(crossbeam_channel::TryRecvError::Empty) => break,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.stop = None;
                    self.running = false;
                    self.current = None;
                    break;
                }
            }
        }
        let reload = self.loaded && !self.running;
        if reload {
            self.loaded = false;
        }
        (reload, errors)
    }
}
