//! Vorschaubilder als GPU-Texturen: Hintergrund-Threads decodieren (mit Plattencache),
//! der UI-Thread lädt fertige Bilder hoch. Die Warteschlange wird jedes Bild neu
//! priorisiert, damit sichtbare Kacheln zuerst kommen.

use blitzbild_imaging::ThumbCache;
use crossbeam_channel::{Receiver, Sender};
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

/// Kantenlänge der Rasterkacheln.
pub const GRID_PX: u32 = 640;
/// Kantenlänge der Großansicht.
pub const DETAIL_PX: u32 = 1600;
/// Kantenlänge beim Zoomen.
pub const ZOOM_PX: u32 = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub path: PathBuf,
    pub px: u32,
}

struct Job {
    key: Key,
    generation: u64,
}

enum Outcome {
    Image(image::RgbaImage),
    Failed,
}

struct Queue {
    jobs: VecDeque<Job>,
    running: HashSet<Key>,
    shutdown: bool,
}

pub struct Textures {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    results: Receiver<(Key, u64, Outcome)>,
    cache: lru::LruCache<Key, TextureHandle>,
    bytes: usize,
    budget: usize,
    failed: HashSet<Key>,
    generation: u64,
}

impl Textures {
    pub fn new(cache: ThumbCache, ctx: egui::Context) -> Self {
        let queue = Arc::new((
            Mutex::new(Queue {
                jobs: VecDeque::new(),
                running: HashSet::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let (tx, rx) = crossbeam_channel::unbounded();
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .saturating_sub(1)
            .clamp(2, 8);
        for i in 0..threads {
            let queue = queue.clone();
            let tx: Sender<_> = tx.clone();
            let cache = cache.clone();
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name(format!("vorschau-{i}"))
                .spawn(move || worker(queue, tx, cache, ctx))
                .expect("Thread");
        }
        Self {
            queue,
            results: rx,
            cache: lru::LruCache::unbounded(),
            bytes: 0,
            budget: 900 * 1024 * 1024,
            failed: HashSet::new(),
            generation: 0,
        }
    }

    /// Fertige Bilder hochladen. Einmal pro Frame aufrufen.
    pub fn pump(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0;
        while let Ok((key, _gen, outcome)) = self.results.try_recv() {
            match outcome {
                Outcome::Image(img) => {
                    let size = [img.width() as usize, img.height() as usize];
                    let color = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                    let name = format!("{}@{}", key.path.display(), key.px);
                    let handle = ctx.load_texture(name, color, TextureOptions::LINEAR);
                    self.bytes += size[0] * size[1] * 4;
                    if let Some((_, old)) = self.cache.push(key, handle) {
                        let s = old.resolution();
                        self.bytes = self.bytes.saturating_sub(s[0] * s[1] * 4);
                    }
                }
                Outcome::Failed => {
                    self.failed.insert(key);
                }
            }
            uploaded += 1;
            if uploaded > 24 {
                ctx.request_repaint();
                break;
            }
        }
        while self.bytes > self.budget && self.cache.len() > 32 {
            if let Some((_, t)) = self.cache.pop_lru() {
                let s = t.resolution();
                self.bytes = self.bytes.saturating_sub(s[0] * s[1] * 4);
            }
        }
    }

    /// Beginnt eine neue Anforderungsrunde: ältere, noch nicht begonnene Aufträge verfallen.
    pub fn begin_frame(&mut self) {
        self.generation += 1;
        let (lock, _) = &*self.queue;
        lock.lock().unwrap().jobs.clear();
    }

    /// Textur holen (falls vorhanden) und sonst anfordern.
    pub fn get(&mut self, path: &Path, px: u32) -> Option<TextureHandle> {
        let key = Key {
            path: path.to_path_buf(),
            px,
        };
        if let Some(t) = self.cache.get(&key) {
            return Some(t.clone());
        }
        self.request_key(key);
        None
    }

    /// Nur nachsehen, ohne anzufordern.
    pub fn peek(&mut self, path: &Path, px: u32) -> Option<TextureHandle> {
        self.cache
            .get(&Key {
                path: path.to_path_buf(),
                px,
            })
            .cloned()
    }

    pub fn request(&mut self, path: &Path, px: u32) {
        let key = Key {
            path: path.to_path_buf(),
            px,
        };
        if !self.cache.contains(&key) {
            self.request_key(key);
        }
    }

    fn request_key(&mut self, key: Key) {
        if self.failed.contains(&key) {
            return;
        }
        let (lock, cv) = &*self.queue;
        let mut q = lock.lock().unwrap();
        if q.running.contains(&key) || q.jobs.iter().any(|j| j.key == key) {
            return;
        }
        q.jobs.push_back(Job {
            key,
            generation: self.generation,
        });
        cv.notify_one();
    }

    pub fn failed(&self, path: &Path, px: u32) -> bool {
        self.failed.contains(&Key {
            path: path.to_path_buf(),
            px,
        })
    }

    /// Nach Änderungen an Dateien (z. B. neuer Ordner) Fehlschläge vergessen.
    pub fn forget_failures(&mut self) {
        self.failed.clear();
    }
}

impl Drop for Textures {
    fn drop(&mut self) {
        let (lock, cv) = &*self.queue;
        lock.lock().unwrap().shutdown = true;
        cv.notify_all();
    }
}

fn worker(
    queue: Arc<(Mutex<Queue>, Condvar)>,
    tx: Sender<(Key, u64, Outcome)>,
    cache: ThumbCache,
    ctx: egui::Context,
) {
    loop {
        let job = {
            let (lock, cv) = &*queue;
            let mut q = lock.lock().unwrap();
            loop {
                if q.shutdown {
                    return;
                }
                if let Some(j) = q.jobs.pop_front() {
                    q.running.insert(j.key.clone());
                    break j;
                }
                q = cv.wait(q).unwrap();
            }
        };
        let result = if job.key.px <= DETAIL_PX {
            cache.get(&job.key.path, job.key.px)
        } else {
            blitzbild_imaging::preview(&job.key.path, job.key.px)
        };
        let outcome = match result {
            Ok(img) => Outcome::Image(img),
            Err(e) => {
                log::warn!(
                    "Vorschau für {} fehlgeschlagen: {e}",
                    job.key.path.display()
                );
                Outcome::Failed
            }
        };
        let key = job.key.clone();
        let sent = tx.send((job.key, job.generation, outcome));
        queue.0.lock().unwrap().running.remove(&key);
        if sent.is_err() {
            return;
        }
        ctx.request_repaint();
    }
}
