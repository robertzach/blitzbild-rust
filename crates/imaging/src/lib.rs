//! Bilder lesen und Vorschaubilder erzeugen.
//!
//! * JPEG, PNG, TIFF, WebP, BMP, GIF über das `image`-Crate (JPEG mit zune-jpeg)
//! * RAW (CR2, CR3, NEF, ARW, RAF, DNG, …) über die eingebettete Vorschau mit `rawler`
//! * EXIF-Ausrichtung wird angewendet
//! * Vorschaubilder werden als JPEG im Cache-Ordner abgelegt (Schlüssel: Pfad, Änderungszeit, Größe, Kantenlänge)

pub mod sheet;
pub mod taken;

use fast_image_resize as fr;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("Datei nicht lesbar: {0}")]
    Io(#[from] std::io::Error),
    #[error("Bildformat nicht unterstützt: {0}")]
    Decode(String),
}

impl From<image::ImageError> for ImageError {
    fn from(e: image::ImageError) -> Self {
        ImageError::Decode(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, ImageError>;

const RAW_EXTENSIONS: &[&str] = &[
    "dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "pef",
    "srw", "x3f", "3fr", "iiq", "mos", "erf", "kdc", "dcr", "mrw",
];

pub fn is_raw(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| RAW_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Optionaler Zusatz-Decoder (z. B. Windows Imaging Component für HEIC/AVIF),
/// wird versucht, wenn die eingebauten Decoder scheitern.
pub type FallbackDecoder = fn(&Path, u32) -> Option<RgbaImage>;

static FALLBACK: std::sync::OnceLock<FallbackDecoder> = std::sync::OnceLock::new();

pub fn set_fallback_decoder(f: FallbackDecoder) {
    let _ = FALLBACK.set(f);
}

/// Liest ein Bild vollständig (ausgerichtet).
pub fn decode(path: &Path) -> Result<DynamicImage> {
    if is_raw(path) {
        return decode_raw(path);
    }
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn decode_raw(path: &Path) -> Result<DynamicImage> {
    use rawler::decoders::RawDecodeParams;
    use rawler::rawsource::RawSource;
    let err = |e: rawler::RawlerError| ImageError::Decode(e.to_string());
    let source = RawSource::new(path)?;
    let decoder = rawler::get_decoder(&source).map_err(err)?;
    let params = RawDecodeParams::default();
    let mut img = match decoder.preview_image(&source, &params).map_err(err)? {
        Some(p) => p,
        None => match decoder.full_image(&source, &params).map_err(err)? {
            Some(p) => p,
            None => rawler::analyze::raw_to_srgb(path, &params).map_err(err)?,
        },
    };
    if let Ok(meta) = decoder.raw_metadata(&source, &params)
        && let Some(o) = meta
            .exif
            .orientation
            .and_then(|o| image::metadata::Orientation::from_exif(o as u8))
    {
        img.apply_orientation(o);
    }
    Ok(img)
}

/// Liest ein Bild und verkleinert es so, dass die längere Seite höchstens `max_side` Pixel hat.
pub fn preview(path: &Path, max_side: u32) -> Result<RgbaImage> {
    match decode(path) {
        Ok(img) => Ok(fit(&img, max_side)),
        Err(e) => {
            if let Some(f) = FALLBACK.get()
                && let Some(img) = f(path, max_side)
            {
                return Ok(fit(&DynamicImage::ImageRgba8(img), max_side));
            }
            Err(e)
        }
    }
}

/// Verkleinert (nie vergrößert) auf höchstens `max_side` Pixel Kantenlänge.
pub fn fit(img: &DynamicImage, max_side: u32) -> RgbaImage {
    let (w, h) = (img.width().max(1), img.height().max(1));
    let scale = (max_side as f64 / w.max(h) as f64).min(1.0);
    let (tw, th) = (
        ((w as f64 * scale).round() as u32).max(1),
        ((h as f64 * scale).round() as u32).max(1),
    );
    let src = img.to_rgba8();
    if (tw, th) == (w, h) {
        return src;
    }
    resize_rgba(&src, tw, th)
}

pub fn resize_rgba(src: &RgbaImage, tw: u32, th: u32) -> RgbaImage {
    let mut dst = RgbaImage::new(tw, th);
    let mut resizer = fr::Resizer::new();
    let options = fr::ResizeOptions::new()
        .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::CatmullRom))
        .use_alpha(false);
    if resizer.resize(src, &mut dst, &options).is_err() {
        return image::imageops::resize(src, tw, th, image::imageops::FilterType::Triangle);
    }
    dst
}

/// JPEG mit Qualität 0…100.
pub fn encode_jpeg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    rgb.write_with_encoder(enc)?;
    Ok(out)
}

/// Verkleinerte JPEG-Vorschau für KI-Aufträge (wie in der macOS-Version: 1400 px, Qualität 80).
pub fn upload_jpeg(path: &Path, max_side: u32) -> Result<Vec<u8>> {
    encode_jpeg(&preview(path, max_side)?, 80)
}

/// Änderungszeit (Nanosekunden) und Größe einer Datei, für Cache-Schlüssel.
pub fn file_stamp(path: &Path) -> Option<(u128, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((t, m.len()))
}

/// Vorschau-Cache auf der Platte.
#[derive(Clone, Debug)]
pub struct ThumbCache {
    dir: PathBuf,
}

impl ThumbCache {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: cache_dir.into().join("thumbs"),
        }
    }

    fn key(path: &Path, max_side: u32) -> Option<String> {
        let (t, s) = file_stamp(path)?;
        Some(blitzbild_core::sha256_hex(format!(
            "{}|{t}|{s}|{max_side}",
            path.to_string_lossy()
        )))
    }

    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(&key[..2]).join(format!("{key}.jpg"))
    }

    /// Vorschau aus dem Cache oder neu erzeugt (und abgelegt).
    pub fn get(&self, path: &Path, max_side: u32) -> Result<RgbaImage> {
        let Some(key) = Self::key(path, max_side) else {
            return preview(path, max_side);
        };
        let file = self.file(&key);
        if let Ok(img) = image::open(&file) {
            return Ok(img.to_rgba8());
        }
        let img = preview(path, max_side)?;
        if let Ok(bytes) = encode_jpeg(&img, 86) {
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = file.with_extension("tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &file);
            }
        }
        Ok(img)
    }

    /// Nur aus dem Cache, ohne Decodieren (für sofortige Platzhalter).
    pub fn peek(&self, path: &Path, max_side: u32) -> Option<RgbaImage> {
        let key = Self::key(path, max_side)?;
        image::open(self.file(&key)).ok().map(|i| i.to_rgba8())
    }

    /// Belegter Platz in Bytes.
    pub fn size(&self) -> u64 {
        fn walk(p: &Path) -> u64 {
            std::fs::read_dir(p)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| {
                            let m = e.metadata();
                            match m {
                                Ok(m) if m.is_dir() => walk(&e.path()),
                                Ok(m) => m.len(),
                                Err(_) => 0,
                            }
                        })
                        .sum()
                })
                .unwrap_or(0)
        }
        walk(&self.dir)
    }

    pub fn clear(&self) -> std::io::Result<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_and_cache() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.png");
        RgbaImage::from_pixel(400, 200, image::Rgba([200, 10, 10, 255]))
            .save(&src)
            .unwrap();
        let cache = ThumbCache::new(dir.path().join("cache"));
        let t = cache.get(&src, 100).unwrap();
        assert_eq!((t.width(), t.height()), (100, 50));
        let again = cache.peek(&src, 100).unwrap();
        assert_eq!((again.width(), again.height()), (100, 50));
        assert!(cache.size() > 0);
        let jpeg = upload_jpeg(&src, 1400).unwrap();
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn exif_orientation_is_applied() {
        // JPEG mit EXIF-Orientierung 6 (90° im Uhrzeigersinn) von Hand bauen
        let dir = tempfile::tempdir().unwrap();
        let img = RgbaImage::from_pixel(40, 20, image::Rgba([0, 0, 0, 255]));
        let jpeg = encode_jpeg(&img, 90).unwrap();
        let exif: Vec<u8> = {
            let mut e = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01".to_vec();
            e.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0, 0, 0, 1, 0, 6, 0, 0]);
            e.extend_from_slice(&[0, 0, 0, 0]);
            e
        };
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&exif);
        out.extend_from_slice(&jpeg[2..]);
        let p = dir.path().join("o.jpg");
        std::fs::write(&p, out).unwrap();
        let d = decode(&p).unwrap();
        assert_eq!((d.width(), d.height()), (20, 40));
    }
}
