//! Dateien verschieben, ohne vorhandene Dateien zu überschreiben.

use std::io;
use std::path::{Path, PathBuf};

/// Freier Zielname in `dir`: `name.jpg`, sonst `name (2).jpg`, `name (3).jpg` …
pub fn free_name(dir: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let first = dir.join(file_name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(file_name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|c| !c.exists())
        .expect("unendlich viele Kandidaten")
}

/// Verschiebt Dateien in `dest` (wird angelegt). Über Laufwerksgrenzen hinweg wird kopiert
/// und danach gelöscht. Liefert die neuen Pfade; bricht beim ersten Fehler ab.
pub fn move_files(paths: &[PathBuf], dest: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dest)?;
    let mut out = Vec::with_capacity(paths.len());
    for src in paths {
        let name = src
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "kein Dateiname"))?;
        let target = free_name(dest, name);
        if std::fs::rename(src, &target).is_err() {
            std::fs::copy(src, &target)?;
            std::fs::remove_file(src)?;
        }
        out.push(target);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_without_overwriting() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.jpg");
        std::fs::write(&a, b"1").unwrap();
        let dest = tmp.path().join("Beinahe-Duplikate");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("a.jpg"), b"alt").unwrap();
        let moved = move_files(std::slice::from_ref(&a), &dest).unwrap();
        assert_eq!(moved[0], dest.join("a (2).jpg"));
        assert!(!a.exists());
        assert_eq!(std::fs::read(dest.join("a.jpg")).unwrap(), b"alt");
    }
}
