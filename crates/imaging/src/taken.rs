//! Aufnahmezeit: EXIF `DateTimeOriginal` (sonst `DateTime`), ersatzweise Erstell- bzw.
//! Änderungszeit der Datei. Ergebnis in Sekunden seit 1970 (EXIF-Ortszeit als UTC gelesen).

use std::path::Path;
use std::time::UNIX_EPOCH;

/// Aufnahmezeit oder Dateizeit in Sekunden; `None`, wenn beides fehlt.
pub fn taken(path: &Path) -> Option<i64> {
    exif_time(path).or_else(|| file_time(path))
}

pub fn exif_time(path: &Path) -> Option<i64> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(file);
    let data = exif::Reader::new().read_from_container(&mut reader).ok()?;
    for tag in [
        exif::Tag::DateTimeOriginal,
        exif::Tag::DateTimeDigitized,
        exif::Tag::DateTime,
    ] {
        if let Some(f) = data.get_field(tag, exif::In::PRIMARY)
            && let exif::Value::Ascii(v) = &f.value
            && let Some(bytes) = v.first()
            && let Some(t) = parse(bytes)
        {
            return Some(t);
        }
    }
    None
}

fn file_time(path: &Path) -> Option<i64> {
    let meta = std::fs::metadata(path).ok()?;
    let created = meta.created().ok();
    let modified = meta.modified().ok();
    // Kopierte Dateien haben oft ein neueres Erstelldatum als Änderungsdatum: das ältere nehmen.
    let t = match (created, modified) {
        (Some(c), Some(m)) => c.min(m),
        (c, m) => c.or(m)?,
    };
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// "YYYY:MM:DD HH:MM:SS" → Sekunden seit 1970.
fn parse(b: &[u8]) -> Option<i64> {
    let s = std::str::from_utf8(b).ok()?.trim();
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19).unwrap_or(0));
    if y < 1900 || !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exif_dates() {
        assert_eq!(parse(b"1970:01:01 00:00:00"), Some(0));
        assert_eq!(parse(b"2024:03:01 12:30:15"), Some(1_709_296_215));
        assert_eq!(parse(b"0000:00:00 00:00:00"), None);
    }

    #[test]
    fn falls_back_to_file_time() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.png");
        std::fs::write(&p, b"no exif").unwrap();
        assert!(taken(&p).is_some());
    }
}
