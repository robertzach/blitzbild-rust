//! Lokale Bewertung (Stufe 1): alles läuft auf dem Rechner, ohne Netzwerk.
//!
//! * Schärfe (Laplace-Varianz der schärfsten Bildregion), Belichtung (Histogramm)
//! * Serien und Beinahe-Duplikate über pHash
//! * Komposition wie in der macOS-Version (Kanten auf Linien + Motive auf Linien)
//! * mit Modellen: Gesichter (YuNet), Augen offen/zu, Personen (YOLOX-Nano),
//!   Hauptmotiv (U²-Netp), Ästhetik (CLIP ViT-B/32 + LAION Aesthetic Predictor)
//!
//! Fehlende Modelle werden übersprungen; die Signale bleiben dann leer und das Ranking
//! gewichtet nur die vorhandenen.

pub mod classic;
pub mod models;
pub mod nets;
pub mod series;

use blitzbild_core::geometry::{self, Gray, Subject};
use blitzbild_core::ranking::Signals;
use image::RgbaImage;
use models::{ModelId, Store};
use nets::{Aesthetic, Face, FaceDetector, PersonDetector, Rect, Saliency};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Version der Messung; bei Änderungen an Messverfahren erhöhen, damit der Cache neu rechnet.
pub const VERSION: u32 = 1;

/// Kantenlänge, auf die Bilder für die Analyse verkleinert werden.
pub const ANALYSIS_PX: u32 = 1280;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub version: u32,
    /// genutzte Modelle (für den Cache: neue Modelle → neu messen)
    pub models: Vec<String>,
    pub golden: f64,
    pub diagonal: f64,
    pub sharpness: f64,
    pub blur: f64,
    pub exposure: f64,
    pub highlights: f64,
    pub shadows: f64,
    pub phash: u64,
    #[serde(default)]
    pub faces: Vec<Face>,
    #[serde(default)]
    pub persons: Vec<Rect>,
    #[serde(default)]
    pub salient: Vec<Rect>,
    #[serde(default)]
    pub aesthetic: Option<f64>,
    /// Hinweise zu fehlgeschlagenen Modellen
    #[serde(default)]
    pub notes: Vec<String>,
}

impl Measurement {
    /// Anteil geschlossener Augen über alle geprüften Gesichter (0…1), `None` ohne Prüfung.
    pub fn closed_eyes(&self) -> Option<f64> {
        let checked: Vec<f64> = self
            .faces
            .iter()
            .filter_map(|f| f.closed)
            .map(|c| {
                if c[0] > 0.5 && c[1] > 0.5 {
                    1.0
                } else if c[0] > 0.5 || c[1] > 0.5 {
                    0.5
                } else {
                    0.0
                }
            })
            .collect();
        if checked.is_empty() {
            None
        } else {
            Some(checked.iter().sum::<f64>() / checked.len() as f64)
        }
    }

    pub fn signals(&self) -> Signals {
        let closed = self.closed_eyes();
        Signals {
            golden: self.golden,
            diagonal: self.diagonal,
            aesthetic: self.aesthetic,
            sharpness: Some((1.0 + self.sharpness).ln()),
            exposure: Some(self.exposure),
            eyes: closed.map(|c| 1.0 - c),
            penalty: (self.blur * 0.8).max(closed.unwrap_or(0.0)),
        }
    }

    /// Kurze Begründung für die Detailansicht.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(a) = self.aesthetic {
            parts.push(format!("Ästhetik {a:.1}"));
        }
        parts.push(format!(
            "Schärfe {}",
            match self.blur {
                b if b >= 0.99 => "unscharf",
                b if b > 0.3 => "weich",
                _ => "gut",
            }
        ));
        let mut expo = String::from("Belichtung ");
        expo += if self.highlights > 0.08 {
            "Lichter ausgefressen"
        } else if self.shadows > 0.15 {
            "Schatten abgesoffen"
        } else if self.exposure > 0.75 {
            "gut"
        } else {
            "mittel"
        };
        parts.push(expo);
        if !self.faces.is_empty() {
            let n = self.faces.len();
            let mut f = format!("{n} {}", if n == 1 { "Gesicht" } else { "Gesichter" });
            if let Some(c) = self.closed_eyes() {
                if c > 0.0 {
                    f += ", Augen zu";
                } else {
                    f += ", Augen offen";
                }
            }
            parts.push(f);
        } else if !self.persons.is_empty() {
            let n = self.persons.len();
            parts.push(format!(
                "{n} {}",
                if n == 1 { "Person" } else { "Personen" }
            ));
        }
        parts.join(" · ")
    }
}

/// Geladene Netze; jedes ist optional.
#[derive(Default)]
pub struct Analyzer {
    faces: Option<FaceDetector>,
    persons: Option<PersonDetector>,
    saliency: Option<Saliency>,
    aesthetic: Option<Aesthetic>,
    /// Fehler beim Laden (für die Einstellungen)
    pub load_errors: Vec<String>,
}

impl Analyzer {
    /// Lädt alle Modelle, die geprüft vorliegen.
    pub fn load(store: &Store) -> Self {
        let mut a = Analyzer::default();
        let err = |id: ModelId, e: nets::NetError| {
            let msg = format!("{}: {e}", models::spec(id).label);
            log::warn!("{msg}");
            msg
        };
        let mut errors = Vec::new();
        if store.ready(ModelId::Faces) {
            match FaceDetector::load(&store.path(ModelId::Faces)) {
                Ok(n) => a.faces = Some(n),
                Err(e) => errors.push(err(ModelId::Faces, e)),
            }
        }
        if store.ready(ModelId::Persons) {
            match PersonDetector::load(&store.path(ModelId::Persons)) {
                Ok(n) => a.persons = Some(n),
                Err(e) => errors.push(err(ModelId::Persons, e)),
            }
        }
        if store.ready(ModelId::Saliency) {
            match Saliency::load(&store.path(ModelId::Saliency)) {
                Ok(n) => a.saliency = Some(n),
                Err(e) => errors.push(err(ModelId::Saliency, e)),
            }
        }
        if store.ready(ModelId::Clip) && store.ready(ModelId::Aesthetic) {
            match Aesthetic::load(&store.path(ModelId::Clip), &store.path(ModelId::Aesthetic)) {
                Ok(n) => a.aesthetic = Some(n),
                Err(e) => errors.push(err(ModelId::Clip, e)),
            }
        }
        a.load_errors = errors;
        a
    }

    /// Kennung der geladenen Modelle.
    /// Selbsttest für die Einstellungen: lädt die Modelle, rechnet ein Testbild und
    /// meldet je Modell eine Zeile („✔ …“ oder den Fehler).
    pub fn self_test(store: &Store) -> Vec<String> {
        let started = std::time::Instant::now();
        let a = Analyzer::load(store);
        let img = RgbaImage::from_fn(640, 480, |x, y| {
            image::Rgba([(x / 3) as u8, (y / 2) as u8, ((x + y) / 5) as u8, 255])
        });
        let m = a.measure(&img);
        let secs = started.elapsed().as_secs_f32();
        let mut out = Vec::new();
        let groups: [(&[ModelId], &str, bool); 4] = [
            (&[ModelId::Faces], "Gesichter", a.faces.is_some()),
            (&[ModelId::Persons], "Personen", a.persons.is_some()),
            (&[ModelId::Saliency], "Hauptmotiv", a.saliency.is_some()),
            (
                &[ModelId::Clip, ModelId::Aesthetic],
                "Ästhetik",
                a.aesthetic.is_some(),
            ),
        ];
        for (ids, what, loaded) in groups {
            let missing: Vec<&str> = ids
                .iter()
                .filter(|id| !store.ready(**id))
                .map(|id| models::spec(*id).label)
                .collect();
            let line = if !missing.is_empty() {
                format!("✘ {what}: fehlt ({})", missing.join(", "))
            } else if !loaded {
                let e = a
                    .load_errors
                    .iter()
                    .find(|e| ids.iter().any(|id| e.starts_with(models::spec(*id).label)))
                    .cloned()
                    .unwrap_or_else(|| "lässt sich nicht laden".into());
                format!("✘ {what}: {e}")
            } else if let Some(n) = m.notes.iter().find(|n| n.starts_with(what)) {
                format!("✘ {n}")
            } else {
                format!("✔ {what}: läuft")
            };
            out.push(line);
        }
        if let Some(score) = m.aesthetic {
            out.push(format!("Ästhetik-Wert des Testbilds: {score:.1}"));
        }
        out.push(format!("Testbild in {secs:.1} s gerechnet"));
        out
    }

    pub fn signature(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.faces.is_some() {
            v.push("faces".into());
        }
        if self.persons.is_some() {
            v.push("persons".into());
        }
        if self.saliency.is_some() {
            v.push("saliency".into());
        }
        if self.aesthetic.is_some() {
            v.push("aesthetic".into());
        }
        v
    }

    /// Misst ein Bild (RGBA, bereits auf `ANALYSIS_PX` verkleinert).
    pub fn measure(&self, img: &RgbaImage) -> Measurement {
        let mut m = Measurement {
            version: VERSION,
            models: self.signature(),
            ..Default::default()
        };
        let note = |what: &str, e: nets::NetError| {
            log::warn!("{what}: {e}");
            format!("{what}: {e}")
        };
        let mut notes = Vec::new();

        // Modelle
        if let Some(n) = &self.faces {
            match n.detect(img) {
                Ok(faces) => m.faces = faces,
                Err(e) => notes.push(note("Gesichter", e)),
            }
        }
        if let Some(n) = &self.persons {
            match n.detect(img) {
                Ok(p) => m.persons = p.into_iter().map(|(r, _)| r).collect(),
                Err(e) => notes.push(note("Personen", e)),
            }
        }
        if let Some(n) = &self.saliency {
            match n.objects(img) {
                Ok(s) => m.salient = s,
                Err(e) => notes.push(note("Hauptmotiv", e)),
            }
        }
        if let Some(n) = &self.aesthetic {
            match n.score(img) {
                Ok(s) => m.aesthetic = Some(s as f64),
                Err(e) => notes.push(note("Ästhetik", e)),
            }
        }
        m.notes = notes;

        // klassische Messwerte
        let sharp_img = blitzbild_imaging::fit(&image::DynamicImage::ImageRgba8(img.clone()), 1024);
        let g = classic::luma(&sharp_img);
        m.sharpness = classic::sharpness(&g);
        m.blur = classic::blur_penalty(m.sharpness);
        let e = classic::exposure(&g);
        m.exposure = e.score;
        m.highlights = e.highlights;
        m.shadows = e.shadows;
        m.phash = classic::phash(&g);

        // Komposition (Kantenbild ≈ 320 px wie in der macOS-Version mit 768-px-Vorschau)
        let small = image::imageops::resize(
            &g,
            (g.width() * 320 / g.width().max(g.height())).max(1),
            (g.height() * 320 / g.width().max(g.height())).max(1),
            image::imageops::FilterType::Triangle,
        );
        let mut subjects = Vec::new();
        let center = |r: &Rect, weight: f64| {
            let (x, y) = r.center();
            Subject {
                x: x as f64,
                y: y as f64,
                weight,
            }
        };
        subjects.extend(
            m.faces
                .iter()
                .map(|f| center(&f.rect, geometry::WEIGHT_FACE)),
        );
        subjects.extend(m.persons.iter().map(|r| center(r, geometry::WEIGHT_PERSON)));
        subjects.extend(
            m.salient
                .iter()
                .map(|r| center(r, geometry::WEIGHT_SALIENT)),
        );
        let c = geometry::composition(
            &Gray {
                width: small.width() as usize,
                height: small.height() as usize,
                pixels: small.as_raw(),
            },
            &subjects,
        );
        m.golden = c.golden;
        m.diagonal = c.diagonal;
        m
    }
}

/// Cache der Messungen je Datei (Pfad, Änderungszeit, Größe).
#[derive(Clone)]
pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(cache_dir: &Path) -> Self {
        Self {
            dir: cache_dir.join("analysis"),
        }
    }

    fn file(&self, path: &Path) -> Option<PathBuf> {
        let (t, s) = blitzbild_imaging::file_stamp(path)?;
        let key = blitzbild_core::sha256_hex(format!("{}|{t}|{s}", path.display()));
        Some(self.dir.join(&key[..2]).join(format!("{key}.json")))
    }

    /// Gespeicherte Messung, wenn sie zur aktuellen Version und zu den Modellen passt.
    pub fn get(&self, path: &Path, models: &[String]) -> Option<Measurement> {
        let m: Measurement = serde_json::from_slice(&std::fs::read(self.file(path)?).ok()?).ok()?;
        (m.version == VERSION && m.models == models).then_some(m)
    }

    /// Gespeicherte Messung unabhängig von den Modellen (für die sofortige Anzeige).
    pub fn peek(&self, path: &Path) -> Option<Measurement> {
        let m: Measurement = serde_json::from_slice(&std::fs::read(self.file(path)?).ok()?).ok()?;
        (m.version == VERSION).then_some(m)
    }

    pub fn put(&self, path: &Path, m: &Measurement) {
        let Some(f) = self.file(path) else { return };
        if let Some(parent) = f.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_vec(m) {
            let tmp = f.with_extension("tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(tmp, f);
            }
        }
    }

    pub fn clear(&self) -> std::io::Result<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        Ok(())
    }
}

/// Bild für die Analyse laden.
pub fn load(path: &Path) -> Result<RgbaImage, blitzbild_imaging::ImageError> {
    blitzbild_imaging::preview(path, ANALYSIS_PX)
}
