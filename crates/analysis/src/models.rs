//! Modellverwaltung: Liste der Modelle, Download beim ersten Start, SHA-256-Prüfung.
//!
//! Die Modelle liegen unter `<Datenordner>/models`. Ein Modell gilt erst als vorhanden,
//! wenn die Datei vollständig geladen und ihr SHA-256 mit dem hinterlegten Wert
//! übereinstimmt. Ohne Modelle arbeitet die lokale Bewertung mit Schärfe, Belichtung,
//! Serien und Kantenkomposition weiter.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ModelId {
    Faces,
    Eyes,
    Persons,
    Saliency,
    Clip,
    Aesthetic,
}

pub struct Spec {
    pub id: ModelId,
    pub label: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    /// SHA-256 der Datei. Modelle ohne hinterlegten Wert werden nicht geladen.
    pub sha256: Option<&'static str>,
    /// ungefähre Größe in Byte (nur für die Anzeige)
    pub size: u64,
    pub license: &'static str,
    pub source: &'static str,
}

pub const MODELS: &[Spec] = &[
    Spec {
        id: ModelId::Faces,
        label: "Gesichter (YuNet)",
        file: "face_detection_yunet_2023mar.onnx",
        url: "https://github.com/opencv/opencv_zoo/raw/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx",
        sha256: Some("8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"),
        size: 232_589,
        license: "MIT",
        source: "OpenCV Zoo, ShiqiYu/libfacedetection.train",
    },
    Spec {
        id: ModelId::Eyes,
        label: "Augen offen/zu (open-closed-eye-0001)",
        file: "open_closed_eye.onnx",
        url: "https://storage.openvinotoolkit.org/repositories/open_model_zoo/public/2022.1/open-closed-eye-0001/open_closed_eye.onnx",
        sha256: Some("4daa100034482525a26c9afb9297c16580a531189e66e3d2b2ac7d32becfd593"),
        size: 46_164,
        license: "Apache-2.0",
        source: "OpenVINO Open Model Zoo",
    },
    Spec {
        id: ModelId::Persons,
        label: "Personen (YOLOX-Nano)",
        file: "yolox_nano.onnx",
        url: "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_nano.onnx",
        sha256: Some("c789161ed43c8269fcd4e67c67eeeb4e80c622da2eb296a20bc6007bd18a0b7d"),
        size: 3_659_407,
        license: "Apache-2.0",
        source: "Megvii YOLOX",
    },
    Spec {
        id: ModelId::Saliency,
        label: "Hauptmotiv (U²-Netp)",
        file: "u2netp.onnx",
        url: "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx",
        sha256: Some("309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8"),
        size: 4_574_861,
        license: "Apache-2.0",
        source: "xuebinqin/U-2-Net, ONNX-Export von rembg",
    },
    Spec {
        id: ModelId::Clip,
        label: "Bildmerkmale (CLIP ViT-B/32, quantisiert)",
        file: "clip_vit_b32_vision_quantized.onnx",
        url: "https://huggingface.co/Xenova/clip-vit-base-patch32/resolve/main/onnx/vision_model_quantized.onnx",
        sha256: Some("583fd1110a514667812fee7d684952aaf82a99b959760c8d7dca7e0ab9839299"),
        size: 89_117_001,
        license: "MIT",
        source: "OpenAI CLIP, ONNX-Export von Xenova",
    },
    Spec {
        id: ModelId::Aesthetic,
        label: "Ästhetik (LAION Aesthetic Predictor)",
        file: "sa_0_4_vit_b_32_linear.pth",
        url: "https://github.com/LAION-AI/aesthetic-predictor/raw/main/sa_0_4_vit_b_32_linear.pth",
        sha256: Some("c7b14cead230694acc7b9447974d3cad78003c72da032e402a303b6c2429e85f"),
        size: 3_047,
        license: "MIT",
        source: "LAION-AI/aesthetic-predictor",
    },
];

pub fn spec(id: ModelId) -> &'static Spec {
    MODELS
        .iter()
        .find(|s| s.id == id)
        .expect("Modell fehlt in der Liste")
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Missing,
    Ready,
    /// kein Prüfwert hinterlegt
    Unavailable,
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("Kein Prüfwert für {0} hinterlegt")]
    NoChecksum(&'static str),
    #[error("Download von {0} fehlgeschlagen: {1}")]
    Http(&'static str, String),
    #[error("Prüfsumme von {0} stimmt nicht")]
    Checksum(&'static str),
    #[error("Abgebrochen")]
    Cancelled,
    #[error("Datei: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("models"),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, id: ModelId) -> PathBuf {
        self.dir.join(spec(id).file)
    }

    /// Geprüfte Dateien bekommen eine Marke `<datei>.sha256`; Größe und Prüfwert
    /// werden beim Start verglichen, ohne die Datei erneut zu hashen.
    fn marker(&self, id: ModelId) -> PathBuf {
        self.dir.join(format!("{}.sha256", spec(id).file))
    }

    pub fn state(&self, id: ModelId) -> State {
        let s = spec(id);
        // Nur für Entwicklung und CI: vorhandene Dateien ohne Prüfung verwenden
        if std::env::var_os("BLITZBILD_MODELS_UNCHECKED").is_some() && self.path(id).is_file() {
            return State::Ready;
        }
        let Some(expected) = s.sha256 else {
            return State::Unavailable;
        };
        let ok = std::fs::read_to_string(self.marker(id))
            .map(|m| {
                let mut it = m.split_whitespace();
                let (hash, len) = (it.next(), it.next().and_then(|l| l.parse::<u64>().ok()));
                hash == Some(expected)
                    && std::fs::metadata(self.path(id)).map(|m| m.len()).ok() == len
            })
            .unwrap_or(false);
        if ok { State::Ready } else { State::Missing }
    }

    pub fn ready(&self, id: ModelId) -> bool {
        self.state(id) == State::Ready
    }

    pub fn missing(&self) -> Vec<ModelId> {
        MODELS
            .iter()
            .filter(|s| self.state(s.id) == State::Missing)
            .map(|s| s.id)
            .collect()
    }

    pub fn remove_all(&self) -> std::io::Result<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        Ok(())
    }

    /// Lädt ein Modell (blockierend). `progress(geladen, gesamt)`.
    pub fn download(
        &self,
        id: ModelId,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<(), DownloadError> {
        let s = spec(id);
        let expected = s.sha256.ok_or(DownloadError::NoChecksum(s.label))?;
        std::fs::create_dir_all(&self.dir)?;
        let agent = http_agent();
        let mut resp = agent
            .get(s.url)
            .header("User-Agent", "Blitzbild")
            .call()
            .map_err(|e| DownloadError::Http(s.label, e.to_string()))?;
        let status = resp.status().as_u16();
        if status != 200 {
            return Err(DownloadError::Http(s.label, format!("HTTP {status}")));
        }
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(s.size);
        let part = self.dir.join(format!("{}.part", s.file));
        let mut out = std::fs::File::create(&part)?;
        let mut reader = resp.body_mut().with_config().limit(2_000_000_000).reader();
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(out);
                let _ = std::fs::remove_file(&part);
                return Err(DownloadError::Cancelled);
            }
            let n = reader
                .read(&mut buf)
                .map_err(|e| DownloadError::Http(s.label, e.to_string()))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            done += n as u64;
            progress(done, total.max(done));
        }
        out.sync_all()?;
        drop(out);
        let hash = hex::encode(hasher.finalize());
        if hash != expected {
            let _ = std::fs::remove_file(&part);
            log::warn!("{}: SHA-256 {hash}, erwartet {expected}", s.file);
            return Err(DownloadError::Checksum(s.label));
        }
        std::fs::rename(&part, self.path(id))?;
        std::fs::write(self.marker(id), format!("{hash} {done}\n"))?;
        Ok(())
    }
}

fn http_agent() -> ureq::Agent {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .timeout_recv_body(Some(std::time::Duration::from_secs(600)))
        .http_status_as_error(false)
        .max_redirects(8)
        .build()
        .new_agent()
}

/// SHA-256 einer Datei als Hex-Text.
pub fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

/// Übernimmt eine bereits vorhandene Datei (z. B. manuell kopiert), wenn der Prüfwert stimmt.
pub fn adopt(store: &Store, id: ModelId, file: &Path) -> Result<(), DownloadError> {
    let s = spec(id);
    let expected = s.sha256.ok_or(DownloadError::NoChecksum(s.label))?;
    let hash = file_sha256(file)?;
    if hash != expected {
        return Err(DownloadError::Checksum(s.label));
    }
    std::fs::create_dir_all(store.dir())?;
    let target = store.path(id);
    if file != target {
        std::fs::copy(file, &target)?;
    }
    let len = std::fs::metadata(&target)?.len();
    std::fs::write(store.marker(id), format!("{hash} {len}\n"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_and_adopt() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path());
        assert_eq!(store.state(ModelId::Persons), State::Missing);
        let bogus = tmp.path().join("x.onnx");
        std::fs::write(&bogus, b"nope").unwrap();
        assert!(matches!(
            adopt(&store, ModelId::Persons, &bogus),
            Err(DownloadError::Checksum(_))
        ));
        assert_eq!(store.state(ModelId::Persons), State::Missing);
    }
}
