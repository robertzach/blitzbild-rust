//! Betriebssystem-Anbindung. Unter Windows:
//! * Daten: `%APPDATA%\Blitzbild\` (Auswahl, Bücher, Einstellungen)
//! * Cache: `%LOCALAPPDATA%\Blitzbild\cache\` (Vorschaubilder, Bewertungen, Modelle)

use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Blitzbild";

fn dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", APP_NAME)
}

/// Ordner für dauerhafte Daten (Roaming unter Windows).
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("BLITZBILD_DATA_DIR") {
        return PathBuf::from(p);
    }
    dirs()
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".blitzbild"))
}

/// Ordner für Caches und Modelle (lokal, nicht Roaming).
pub fn cache_dir() -> PathBuf {
    if let Ok(p) = std::env::var("BLITZBILD_CACHE_DIR") {
        return PathBuf::from(p);
    }
    dirs()
        .map(|d| d.cache_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".blitzbild-cache"))
}

/// Öffnet einen Ordner im Explorer (bzw. Finder/Dateimanager).
pub fn open_folder(path: &Path) -> Result<(), String> {
    opener::open(path).map_err(|e| format!("Ordner konnte nicht geöffnet werden: {e}"))
}

/// Öffnet eine Webseite im Standardbrowser.
pub fn open_url(url: &str) -> Result<(), String> {
    opener::open_browser(url).map_err(|e| e.to_string())
}

/// Markiert eine Datei im Explorer.
pub fn reveal(path: &Path) -> Result<(), String> {
    opener::reveal(path).map_err(|e| e.to_string())
}

/// Ordnerauswahl (blockiert, bis der Dialog geschlossen ist).
pub fn pick_folder(start: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title("Bildordner öffnen");
    if let Some(s) = start {
        d = d.set_directory(s);
    }
    d.pick_folder()
}
