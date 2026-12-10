//! KI-Bewertung im Hintergrund: ein Bild nach dem anderen, mit Cache und Stopp.

use blitzbild_ai::cache::ReviewCache;
use blitzbild_ai::{AiError, Client, Profile, Verdict};
use crossbeam_channel::Receiver;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

enum Event {
    Current(String),
    Done(String, Verdict),
    Skipped,
    Failed(String),
}

#[derive(Default)]
pub struct Reviews {
    pub values: HashMap<String, Verdict>,
    pub profile: Option<Profile>,
    pub running: bool,
    pub processed: usize,
    pub total: usize,
    pub current: String,
    pub message: Option<String>,
    /// Ändert sich bei jedem neuen Ergebnis (für Neusortierung).
    pub revision: u64,
    rx: Option<Receiver<Event>>,
    stop: Option<Arc<AtomicBool>>,
}

impl Reviews {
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
        self.profile = None;
        self.revision += 1;
    }

    /// Gespeicherte Bewertungen laden (ohne Netz).
    pub fn load_cached(
        &mut self,
        cache: &ReviewCache,
        profile: &Profile,
        items: &[(String, PathBuf)],
    ) {
        self.stop();
        if self.profile.as_ref().map(Profile::signature) != Some(profile.signature()) {
            self.values.clear();
        }
        self.profile = Some(profile.clone());
        for (name, path) in items {
            if let Some(v) = cache.get(path, profile) {
                self.values.insert(name.clone(), v);
            }
        }
        self.revision += 1;
    }

    pub fn start(
        &mut self,
        cache: ReviewCache,
        profile: Profile,
        key: Option<String>,
        items: Vec<(String, PathBuf)>,
        ctx: egui::Context,
    ) {
        self.load_cached(&cache, &profile, &items);
        let pending: Vec<(String, PathBuf)> = items
            .iter()
            .filter(|(n, _)| !self.values.contains_key(n))
            .cloned()
            .collect();
        self.total = items.len();
        self.processed = self.total - pending.len();
        self.current.clear();
        self.message = None;
        if pending.is_empty() {
            return;
        }
        self.running = true;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let (tx, rx) = crossbeam_channel::unbounded();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let client = Client::new();
            for (name, path) in pending {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let _ = tx.send(Event::Current(name.clone()));
                ctx.request_repaint();
                let jpeg = match blitzbild_imaging::upload_jpeg(&path, 1400) {
                    Ok(j) => j,
                    Err(_) => {
                        let _ = tx.send(Event::Skipped);
                        continue;
                    }
                };
                match client.review(&profile, key.as_deref(), &jpeg) {
                    Ok(v) => {
                        let _ = cache.put(&path, &profile, &v);
                        let _ = tx.send(Event::Done(name, v));
                    }
                    Err(AiError::Incomplete) | Err(AiError::Refused) => {
                        let _ = tx.send(Event::Skipped);
                    }
                    Err(e) => {
                        let _ = tx.send(Event::Failed(e.to_string()));
                        ctx.request_repaint();
                        return;
                    }
                }
                ctx.request_repaint();
            }
        });
    }

    /// Ergebnisse übernehmen. Gibt `true` zurück, wenn sich Werte geändert haben.
    pub fn pump(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        let mut changed = false;
        let mut finished = false;
        loop {
            match rx.try_recv() {
                Ok(Event::Current(n)) => self.current = n,
                Ok(Event::Done(n, v)) => {
                    self.values.insert(n, v);
                    self.processed += 1;
                    changed = true;
                }
                Ok(Event::Skipped) => self.processed += 1,
                Ok(Event::Failed(m)) => {
                    self.message = Some(m);
                    finished = true;
                }
                Err(crossbeam_channel::TryRecvError::Empty) => break,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            self.rx = None;
            self.stop = None;
            self.running = false;
        }
        if changed {
            self.revision += 1;
        }
        changed
    }

    pub fn scores(&self) -> HashMap<String, i32> {
        self.values
            .iter()
            .map(|(n, v)| (n.clone(), v.score()))
            .collect()
    }
}
