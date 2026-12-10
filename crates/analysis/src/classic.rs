//! Messwerte ohne Modelle: Schärfe (Laplace), Belichtung (Histogramm), Wahrnehmungs-Hash.

use image::{GrayImage, RgbaImage};

/// Graustufen (Rec. 709 Luma) aus RGBA.
pub fn luma(img: &RgbaImage) -> GrayImage {
    let mut g = GrayImage::new(img.width(), img.height());
    for (d, s) in g.pixels_mut().zip(img.pixels()) {
        let [r, gg, b, _] = s.0;
        d.0[0] = ((r as u32 * 54 + gg as u32 * 183 + b as u32 * 19) >> 8) as u8;
    }
    g
}

/// Schärfe: Varianz des Laplace-Operators, gemessen in Kacheln.
///
/// Fotos mit unscharfem Hintergrund sind gewollt, daher zählt die schärfste Bildregion:
/// Mittel der besten 10 % der Kacheln (mindestens eine). Das Bild sollte auf eine feste
/// Kantenlänge (≈1024 px) verkleinert sein, damit die Werte vergleichbar bleiben.
pub fn sharpness(g: &GrayImage) -> f64 {
    let (w, h) = (g.width() as usize, g.height() as usize);
    if w < 8 || h < 8 {
        return 0.0;
    }
    let p = g.as_raw();
    let tile = (w.min(h) / 8).max(16);
    let (tx, ty) = (w.div_ceil(tile), h.div_ceil(tile));
    let mut sum = vec![0.0f64; tx * ty];
    let mut sq = vec![0.0f64; tx * ty];
    let mut n = vec![0u32; tx * ty];
    for y in 1..h - 1 {
        let row = y * w;
        for x in 1..w - 1 {
            let c = p[row + x] as f64;
            let l = p[row + x - 1] as f64
                + p[row + x + 1] as f64
                + p[row - w + x] as f64
                + p[row + w + x] as f64
                - 4.0 * c;
            let t = (y / tile) * tx + x / tile;
            sum[t] += l;
            sq[t] += l * l;
            n[t] += 1;
        }
    }
    let mut vars: Vec<f64> = (0..tx * ty)
        .filter(|&t| n[t] > 32)
        .map(|t| {
            let m = sum[t] / n[t] as f64;
            sq[t] / n[t] as f64 - m * m
        })
        .collect();
    if vars.is_empty() {
        return 0.0;
    }
    vars.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let k = (vars.len() / 10).max(1);
    vars[..k].iter().sum::<f64>() / k as f64
}

/// Abzug für deutliche Unschärfe (0…1). Grenzwerte für Bilder mit ≈1024 px Kantenlänge.
pub fn blur_penalty(sharpness: f64) -> f64 {
    const BLURRY: f64 = 25.0;
    const OK: f64 = 90.0;
    if sharpness >= OK {
        0.0
    } else if sharpness <= BLURRY {
        1.0
    } else {
        (OK - sharpness) / (OK - BLURRY)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// 0…1, höher ist besser
    pub score: f64,
    /// Anteil fast schwarzer bzw. fast weißer Pixel
    pub shadows: f64,
    pub highlights: f64,
    /// mittlere Helligkeit 0…1
    pub mean: f64,
}

/// Belichtung aus dem Helligkeits-Histogramm: Abzüge für ausgefressene Lichter,
/// abgesoffene Schatten, eine stark verschobene Mitte und geringen Tonwertumfang.
pub fn exposure(g: &GrayImage) -> Exposure {
    let mut hist = [0u64; 256];
    for p in g.as_raw() {
        hist[*p as usize] += 1;
    }
    let total = g.as_raw().len().max(1) as f64;
    let frac = |r: std::ops::RangeInclusive<usize>| r.map(|i| hist[i]).sum::<u64>() as f64 / total;
    let shadows = frac(0..=4);
    let highlights = frac(251..=255);
    let mean = hist
        .iter()
        .enumerate()
        .map(|(i, c)| i as f64 * *c as f64)
        .sum::<f64>()
        / total
        / 255.0;
    let pct = |q: f64| {
        let target = (q * total) as u64;
        let mut acc = 0;
        for (i, c) in hist.iter().enumerate() {
            acc += c;
            if acc > target {
                return i as f64 / 255.0;
            }
        }
        1.0
    };
    let range = pct(0.99) - pct(0.01);
    let mut score = 1.0;
    score -= (highlights * 6.0).min(0.6);
    score -= (shadows * 3.0).min(0.4);
    score -= ((mean - 0.47).abs() - 0.15).max(0.0) * 1.6;
    score -= (0.55 - range).max(0.0) * 0.8;
    Exposure {
        score: score.clamp(0.0, 1.0),
        shadows,
        highlights,
        mean,
    }
}

/// Wahrnehmungs-Hash (pHash): 32×32 Graustufen, DCT, die 8×8 tiefsten Frequenzen
/// ohne Gleichanteil gegen den Median.
pub fn phash(g: &GrayImage) -> u64 {
    let small = image::imageops::resize(g, 32, 32, image::imageops::FilterType::Triangle);
    let px: Vec<f64> = small.as_raw().iter().map(|v| *v as f64).collect();
    const N: usize = 32;
    let cos: Vec<f64> = (0..8)
        .flat_map(|u| {
            (0..N).map(move |x| {
                ((2 * x + 1) as f64 * u as f64 * std::f64::consts::PI / (2.0 * N as f64)).cos()
            })
        })
        .collect();
    let mut coeff = [0.0f64; 64];
    for v in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for y in 0..N {
                let cy = cos[v * N + y];
                let row = &px[y * N..y * N + N];
                let mut r = 0.0;
                for x in 0..N {
                    r += row[x] * cos[u * N + x];
                }
                s += r * cy;
            }
            coeff[v * 8 + u] = s;
        }
    }
    let mut ac: Vec<f64> = coeff[1..].to_vec();
    ac.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = ac[ac.len() / 2];
    let mut h = 0u64;
    for (i, c) in coeff.iter().enumerate().skip(1) {
        if *c > median {
            h |= 1 << i;
        }
    }
    h
}

pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(w: u32, h: u32, f: impl Fn(u32, u32) -> u8) -> GrayImage {
        GrayImage::from_fn(w, h, |x, y| image::Luma([f(x, y)]))
    }

    #[test]
    fn sharp_beats_blurred() {
        let sharp = pattern(
            512,
            384,
            |x, y| if (x / 8 + y / 8) % 2 == 0 { 30 } else { 220 },
        );
        let blurred = image::imageops::blur(&sharp, 6.0);
        let (s, b) = (sharpness(&sharp), sharpness(&blurred));
        assert!(s > b * 10.0, "{s} vs {b}");
        assert_eq!(blur_penalty(s), 0.0);
        assert!(blur_penalty(b) > 0.5);
    }

    #[test]
    fn exposure_prefers_balanced() {
        let ok = pattern(256, 256, |x, _| (x as u8).saturating_add(0));
        let blown = pattern(256, 256, |x, _| if x < 60 { x as u8 * 4 } else { 255 });
        let dark = pattern(256, 256, |x, _| (x / 16) as u8);
        let (o, b, d) = (exposure(&ok), exposure(&blown), exposure(&dark));
        assert!(o.score > b.score && o.score > d.score, "{o:?} {b:?} {d:?}");
        assert!(b.highlights > 0.5);
    }

    #[test]
    fn phash_finds_near_duplicates() {
        let a = pattern(300, 200, |x, y| {
            ((x * 3 + y * 2) % 256) as u8 / 2 + if x > 150 { 100 } else { 0 }
        });
        let mut b = a.clone();
        for p in b.pixels_mut() {
            p.0[0] = p.0[0].saturating_add(6);
        }
        let c = pattern(
            300,
            200,
            |x, y| if (x / 40 + y / 25) % 3 == 0 { 250 } else { 10 },
        );
        let (ha, hb, hc) = (phash(&a), phash(&b), phash(&c));
        assert!(hamming(ha, hb) <= 4, "{}", hamming(ha, hb));
        assert!(hamming(ha, hc) > 16, "{}", hamming(ha, hc));
    }
}
