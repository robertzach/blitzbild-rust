//! Kontaktbogen-Montage für den Variantenvergleich: nummerierte Vorschauen auf einem Bogen.

use crate::{ImageError, Result, encode_jpeg, preview};
use image::{Rgba, RgbaImage};
use std::path::PathBuf;

/// 5×7-Ziffern (Zeilen von oben, 5 Bit je Zeile).
const DIGITS: [[u8; 7]; 10] = [
    [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
    [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
    [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
    [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
    [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
    [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
    [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
    [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
    [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
];

/// Zeichnet eine Zahl mit Mittelpunkt `cx` und Oberkante `top`.
pub fn draw_number(img: &mut RgbaImage, n: usize, cx: i64, top: i64, scale: i64, color: Rgba<u8>) {
    let text = n.to_string();
    let glyph_w = 5 * scale;
    let gap = scale;
    let total = text.len() as i64 * (glyph_w + gap) - gap;
    let mut x0 = cx - total / 2;
    for ch in text.chars() {
        let d = ch.to_digit(10).unwrap() as usize;
        for (row, bits) in DIGITS[d].iter().enumerate() {
            for col in 0..5 {
                if bits & (0x10 >> col) != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let x = x0 + col * scale + dx;
                            let y = top + row as i64 * scale + dy;
                            if x >= 0
                                && y >= 0
                                && (x as u32) < img.width()
                                && (y as u32) < img.height()
                            {
                                img.put_pixel(x as u32, y as u32, color);
                            }
                        }
                    }
                }
            }
        }
        x0 += glyph_w + gap;
    }
}

/// Montiert die Bilder in ein quadratnahes Raster mit Nummern 1…n und liefert ein JPEG.
pub fn contact_sheet(paths: &[PathBuf], cancel: &dyn Fn() -> bool) -> Result<Vec<u8>> {
    if paths.len() < 2 {
        return Err(ImageError::Decode(
            "Markiere mindestens zwei Varianten.".into(),
        ));
    }
    let n = paths.len();
    let columns = (n as f64).sqrt().ceil() as u32;
    let cell = (2300 / columns).min(540);
    let rows = (n as u32).div_ceil(columns);
    if cell < 140 {
        return Err(ImageError::Decode(
            "Für diesen Vergleich sind die Vorschauen zu klein. Vergleiche eine kleinere Gruppe."
                .into(),
        ));
    }
    let mut sheet = RgbaImage::from_pixel(columns * cell, rows * cell, Rgba([28, 28, 28, 255]));
    let space = cell - 36;
    for (i, p) in paths.iter().enumerate() {
        if cancel() {
            return Err(ImageError::Decode("abgebrochen".into()));
        }
        let thumb = preview(p, space)?;
        let x = (i as u32 % columns) * cell;
        let y = (i as u32 / columns) * cell;
        let ox = x + (cell - thumb.width()) / 2;
        let oy = y + 6 + (space - thumb.height()) / 2;
        image::imageops::overlay(&mut sheet, &thumb, ox as i64, oy as i64);
        draw_number(
            &mut sheet,
            i + 1,
            (x + cell / 2) as i64,
            (y + cell - 27) as i64,
            3,
            Rgba([255, 255, 255, 255]),
        );
    }
    encode_jpeg(&sheet, 88)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builds_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let mut paths = vec![];
        for i in 0..5 {
            let p = dir.path().join(format!("{i}.png"));
            RgbaImage::from_pixel(300, 200, Rgba([i * 40, 100, 100, 255]))
                .save(&p)
                .unwrap();
            paths.push(p);
        }
        let jpeg = contact_sheet(&paths, &|| false).unwrap();
        let img = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (3 * 540, 2 * 540));
        assert!(contact_sheet(&paths[..1], &|| false).is_err());
    }
}
