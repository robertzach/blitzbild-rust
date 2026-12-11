//! Gespeicherter Zustand pro Bildordner als JSON-Datei.
//!
//! Format (dokumentiert für eine spätere Synchronisation mit der Mac-Version):
//! `<Datenordner>/folders/<sha256(Ordnerpfad)>.json`
//! ```json
//! { "version": 1, "path": "D:/Fotos/Reise", "books": [{"id":"original","name":"Reise","goal":""}],
//!   "book_id": "original", "private": ["IMG_1.jpg"],
//!   "selections": { "original": { "picks": [...], "best": "IMG_3.jpg", "rejected": [...],
//!                   "undo": {"IMG_9.jpg": {"position": 2, "best": false}},
//!                   "export": "D:/Fotos/Reise/Fotobuch-Auswahl", "mode": "manual" } } }
//! ```

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const ORIGINAL_BOOK: &str = "original";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Undo {
    pub position: Option<usize>,
    pub best: bool,
}

/// Auswahl eines Buchs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SelectionState {
    pub picks: Vec<String>,
    pub best: Option<String>,
    pub rejected: Vec<String>,
    pub undo: HashMap<String, Undo>,
    pub export: Option<PathBuf>,
    /// Bewertungsmodus: "manual", "local" oder die ID eines KI-Anbieters.
    pub mode: Option<String>,
    /// Vom Schwellwert-Regler automatisch gesetzte Picks.
    pub auto: Vec<String>,
    /// Von Hand abgewählte Bilder: der Schwellwert-Regler markiert sie nicht wieder.
    pub manual_off: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookEntry {
    pub id: String,
    pub name: String,
    pub goal: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderState {
    pub version: u32,
    pub path: PathBuf,
    pub books: Vec<BookEntry>,
    pub book_id: String,
    /// KI-Sperre (gilt für alle Bücher des Ordners).
    pub private: Vec<String>,
    pub selections: HashMap<String, SelectionState>,
}

/// Schlüssel eines Ordners: SHA-256 des normalisierten Pfads.
pub fn folder_key(folder: &Path) -> String {
    let p = normalize(folder);
    crate::sha256_hex(p.to_string_lossy().as_bytes())
}

/// Pfad normalisieren (absolut, ohne abschließenden Trenner; unter Windows ohne Groß-/Kleinunterschied).
pub fn normalize(folder: &Path) -> PathBuf {
    let p = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let s = p
        .to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .to_string();
    let s = if s.is_empty() {
        p.to_string_lossy().into_owned()
    } else {
        s
    };
    if cfg!(windows) {
        PathBuf::from(s.to_lowercase())
    } else {
        PathBuf::from(s)
    }
}

/// Ablage der Ordnerzustände.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: data_dir.into().join("folders"),
        }
    }

    fn file(&self, folder: &Path) -> PathBuf {
        self.dir.join(format!("{}.json", folder_key(folder)))
    }

    pub fn load(&self, folder: &Path) -> FolderState {
        let mut state: FolderState = std::fs::read(self.file(folder))
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        state.version = 1;
        state.path = folder.to_path_buf();
        if state.books.is_empty() {
            state.books.push(BookEntry {
                id: ORIGINAL_BOOK.into(),
                name: folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Bildordner".into()),
                goal: String::new(),
            });
        }
        if state.book_id.is_empty() || !state.books.iter().any(|b| b.id == state.book_id) {
            state.book_id = state.books[0].id.clone();
        }
        state
    }

    pub fn save(&self, folder: &Path, state: &FolderState) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let data = serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?;
        write_atomic(&self.file(folder), &data)
    }
}

/// Schreibt erst in eine temporäre Datei und benennt sie dann um.
pub fn write_atomic(target: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = target.with_extension(format!("tmp-{}", uuid::Uuid::new_v4().simple()));
    std::fs::write(&tmp, data)?;
    match std::fs::rename(&tmp, target) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}
