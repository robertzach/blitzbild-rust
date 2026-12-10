//! Bilddateien eines Ordners finden.

use std::path::{Path, PathBuf};

/// Dateiendungen, die Blitzbild als Bild behandelt (klein geschrieben).
/// RAW-Formate werden über ihre eingebettete Vorschau angezeigt.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "tif", "tiff", "webp", "bmp", "gif", "heic", "heif",
    "avif", // RAW
    "dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "pef",
    "srw", "x3f", "3fr", "iiq", "mos", "erf", "kdc", "dcr", "mrw",
];

pub fn is_image_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Alle Bilddateien direkt im Ordner, natürlich nach Dateinamen sortiert.
pub fn catalog(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if is_hidden(name) || !is_image_name(name) {
            continue;
        }
        if hidden_attribute(&entry) {
            continue;
        }
        if entry.file_type().map(|t| t.is_file()).unwrap_or(false)
            || std::fs::metadata(entry.path())
                .map(|m| m.is_file())
                .unwrap_or(false)
        {
            out.push(entry.path());
        }
    }
    out.sort_by(|a, b| crate::natural::compare(&file_name(a), &file_name(b)));
    Ok(out)
}

#[cfg(windows)]
fn hidden_attribute(entry: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    entry
        .metadata()
        .map(|m| m.file_attributes() & (HIDDEN | SYSTEM) != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn hidden_attribute(_: &std::fs::DirEntry) -> bool {
    false
}

/// Dateiname als String (verlustbehaftet bei ungültigem Unicode).
pub fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_images_sorted() {
        let dir = tempfile::tempdir().unwrap();
        for n in ["b10.JPG", "b2.jpg", ".hidden.jpg", "notes.txt", "raw.CR3"] {
            std::fs::write(dir.path().join(n), b"x").unwrap();
        }
        std::fs::create_dir(dir.path().join("sub.jpg")).unwrap();
        let names: Vec<_> = catalog(dir.path())
            .unwrap()
            .iter()
            .map(|p| file_name(p))
            .collect();
        assert_eq!(names, vec!["b2.jpg", "b10.JPG", "raw.CR3"]);
    }
}
