//! Export der Auswahl in einen neuen Ordner mit nummerierten Dateinamen und `Auswahl.tsv`.

use std::path::{Path, PathBuf};

/// Kopiert die Bilder in `target` (darf noch nicht existieren). Erst in einen versteckten
/// Zwischenordner, dann umbenennen, damit kein halber Export liegen bleibt.
pub fn copy_selection(
    items: &[PathBuf],
    target: &Path,
    best: Option<&Path>,
) -> std::io::Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| std::io::Error::other("Zielordner ohne übergeordneten Ordner"))?;
    let stage = parent.join(format!(".blitzbild-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir(&stage)?;
    let result = (|| {
        let mut manifest = String::from(if best.is_some() {
            "Position\tDateiname\tBest Shot\n"
        } else {
            "Position\tDateiname\n"
        });
        for (i, u) in items.iter().enumerate() {
            let file = u
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = format!("{:04} – {}", i + 1, file);
            std::fs::copy(u, stage.join(&name))?;
            manifest.push_str(&format!("{}\t{}", i + 1, file.replace(['\t', '\n'], " ")));
            if let Some(b) = best {
                manifest.push_str(if u.as_path() == b {
                    "\tBest Shot"
                } else {
                    "\t"
                });
            }
            manifest.push('\n');
        }
        std::fs::write(stage.join("Auswahl.tsv"), manifest)?;
        if target.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "Zielordner existiert bereits",
            ));
        }
        std::fs::rename(&stage, target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&stage);
    }
    result
}

/// Exportiert in `<Quelle>/Fotobuch-Auswahl`, `… (2)` usw. und gibt den Zielordner zurück.
pub fn export_selection(
    source: &Path,
    items: &[PathBuf],
    best: Option<&Path>,
) -> std::io::Result<PathBuf> {
    for n in 1..10_000 {
        let name = if n == 1 {
            "Fotobuch-Auswahl".to_string()
        } else {
            format!("Fotobuch-Auswahl ({n})")
        };
        let target = source.join(name);
        if target.exists() {
            continue;
        }
        match copy_selection(items, &target, best) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other(
        "Kein freier Name für den Exportordner",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exports_numbered_with_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.jpg");
        let b = dir.path().join("b.jpg");
        std::fs::write(&a, b"A").unwrap();
        std::fs::write(&b, b"B").unwrap();
        let t1 = export_selection(dir.path(), &[b.clone(), a.clone()], Some(&a)).unwrap();
        assert!(t1.ends_with("Fotobuch-Auswahl"));
        assert_eq!(std::fs::read(t1.join("0001 – b.jpg")).unwrap(), b"B");
        let tsv = std::fs::read_to_string(t1.join("Auswahl.tsv")).unwrap();
        assert_eq!(
            tsv,
            "Position\tDateiname\tBest Shot\n1\tb.jpg\t\n2\ta.jpg\tBest Shot\n"
        );
        let t2 = export_selection(dir.path(), &[a], None).unwrap();
        assert!(t2.ends_with("Fotobuch-Auswahl (2)"));
        assert_eq!(
            std::fs::read_to_string(t2.join("Auswahl.tsv")).unwrap(),
            "Position\tDateiname\n1\ta.jpg\n"
        );
    }
}
