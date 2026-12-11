//! Betriebssystem-Anbindung.
//! * Windows: Daten `%APPDATA%\Blitzbild\`, Cache `%LOCALAPPDATA%\Blitzbild\cache\`
//! * macOS: Daten `~/Library/Application Support/at.robertzach.Blitzbild/`,
//!   Cache `~/Library/Caches/at.robertzach.Blitzbild/`

use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Blitzbild";

fn dirs() -> Option<directories::ProjectDirs> {
    // macOS: eigene Kennung, damit die Swift-Version daneben laufen kann
    // (~/Library/Application Support/at.robertzach.Blitzbild)
    if cfg!(target_os = "macos") {
        directories::ProjectDirs::from("at", "robertzach", APP_NAME)
    } else {
        directories::ProjectDirs::from("", "", APP_NAME)
    }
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

/// Dateien in den Papierkorb legen (Windows: Papierkorb, macOS: Papierkorb des Finders).
pub fn move_to_trash(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|e| format!("Papierkorb: {e}"))
}

/// Ordnerauswahl (blockiert, bis der Dialog geschlossen ist).
pub fn pick_folder(start: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title("Bildordner öffnen");
    if let Some(s) = start {
        d = d.set_directory(s);
    }
    d.pick_folder()
}

#[cfg(target_os = "macos")]
pub mod imageio;
/// API-Schlüssel im Anmeldeinformationsspeicher des Systems
/// (Windows: Anmeldeinformationsverwaltung, Eintrag „Blitzbild“ / Anbieter-ID).
#[cfg(windows)]
pub mod wic;

pub mod secrets {
    const SERVICE: &str = "Blitzbild";

    fn entry(account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, account)
            .map_err(|e| format!("Anmeldeinformationsspeicher nicht verfügbar: {e}"))
    }

    /// Schlüssel lesen; `Ok(None)`, wenn keiner hinterlegt ist.
    pub fn get(account: &str) -> Result<Option<String>, String> {
        match entry(account)?.get_password() {
            Ok(k) if !k.is_empty() => Ok(Some(k)),
            Ok(_) => Ok(None),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Schlüssel konnte nicht gelesen werden: {e}")),
        }
    }

    pub fn set(account: &str, key: &str) -> Result<(), String> {
        entry(account)?
            .set_password(key)
            .map_err(|e| format!("Schlüssel konnte nicht gespeichert werden: {e}"))
    }

    pub fn delete(account: &str) -> Result<(), String> {
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("Schlüssel konnte nicht gelöscht werden: {e}")),
        }
    }
}
