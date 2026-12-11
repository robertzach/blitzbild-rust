//! App-Einstellungen als JSON im Datenordner (`settings.json`).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub last_folder: Option<PathBuf>,
    pub tile_width: f32,
    pub providers: Vec<blitzbild_ai::Profile>,
    /// Gewichte der lokalen Bewertung
    pub weights: blitzbild_core::ranking::Weights,
    /// Modelle beim Start automatisch laden
    pub auto_models: bool,
    /// Anteil der KI am Gesamtscore der Feinbewertung (0…1)
    pub fine_share: f64,
    /// Serienerkennung und bestes Bild je Serie
    pub series: blitzbild_analysis::series::Config,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            last_folder: None,
            tile_width: 205.0,
            providers: blitzbild_ai::Profile::defaults(),
            weights: Default::default(),
            auto_models: true,
            fine_share: 0.5,
            series: Default::default(),
        }
    }
}

impl Settings {
    fn file(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    pub fn load(data_dir: &Path) -> Self {
        std::fs::read(Self::file(data_dir))
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) {
        let _ = std::fs::create_dir_all(data_dir);
        if let Ok(data) = serde_json::to_vec_pretty(self) {
            let _ = blitzbild_core::state::write_atomic(&Self::file(data_dir), &data);
        }
    }
}
