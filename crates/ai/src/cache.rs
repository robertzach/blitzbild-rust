//! Bewertungs-Cache: eine JSON-Datei pro Bild, Anbieter und Modell.
//! Schlüssel: SHA-256 aus Anbieter, Modell, Pfad, Änderungszeit und Größe.

use crate::provider::Profile;
use crate::verdict::Verdict;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug)]
pub struct ReviewCache {
    dir: PathBuf,
}

impl ReviewCache {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: cache_dir.into().join("reviews"),
        }
    }

    fn file(&self, image: &Path, profile: &Profile) -> Option<PathBuf> {
        let m = std::fs::metadata(image).ok()?;
        let t = m
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs_f64();
        let source = format!(
            "{}-editorial2|{}|{t}|{}",
            profile.signature(),
            image.to_string_lossy(),
            m.len()
        );
        Some(
            self.dir
                .join(format!("{}.json", blitzbild_core::sha256_hex(source))),
        )
    }

    pub fn get(&self, image: &Path, profile: &Profile) -> Option<Verdict> {
        let data = std::fs::read(self.file(image, profile)?).ok()?;
        serde_json::from_slice::<Verdict>(&data)
            .ok()
            .filter(Verdict::valid)
    }

    pub fn put(&self, image: &Path, profile: &Profile, v: &Verdict) -> std::io::Result<()> {
        let Some(file) = self.file(image, profile) else {
            return Ok(());
        };
        std::fs::create_dir_all(&self.dir)?;
        blitzbild_core::state::write_atomic(
            &file,
            &serde_json::to_vec(v).map_err(std::io::Error::other)?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_and_model_change() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("a.jpg");
        std::fs::write(&img, b"x").unwrap();
        let cache = ReviewCache::new(dir.path());
        let mut p = Profile::defaults()[0].clone();
        let v = Verdict {
            composition: 1,
            light: 2,
            moment: 3,
            craft: 4,
            reason: "gut".into(),
        };
        cache.put(&img, &p, &v).unwrap();
        assert_eq!(cache.get(&img, &p), Some(v));
        p.model = "anderes".into();
        assert_eq!(cache.get(&img, &p), None);
    }
}
