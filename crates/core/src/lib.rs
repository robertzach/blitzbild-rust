//! Kernlogik von Blitzbild ohne Oberfläche: Bildordner lesen, Auswahl, Best Shot,
//! Aussortieren mit Rückgängig, Bücher, KI-Sperre, Persistenz, Geometrie-Score,
//! Ranking und Export. Alles hier ist ohne Fenster testbar.

pub mod catalog;
pub mod commands;
pub mod export;
pub mod files;
pub mod geometry;
pub mod library;
pub mod natural;
pub mod ranking;
pub mod state;

pub use catalog::{IMAGE_EXTENSIONS, catalog, is_image_name};
pub use commands::Command;
pub use library::{Book, Library};
pub use state::{FolderState, SelectionState};

/// SHA-256 als Hex-String, für Ordner-Schlüssel und Cache-Namen.
pub fn sha256_hex(data: impl AsRef<[u8]>) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(data.as_ref()))
}
