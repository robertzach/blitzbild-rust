//! Bildgeometrie: Linien für goldenen Schnitt und Diagonalen (harmonische Teilung),
//! Sobel-Kantenbild und der Kompositions-Score der macOS-Version.
//!
//! Koordinaten: Ursprung oben links, x nach rechts, y nach unten.

pub const PHI: f64 = 0.381966;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    pub a: Point,
    pub b: Point,
}

impl Seg {
    pub const fn new(a: Point, b: Point) -> Self {
        Self { a, b }
    }
}

/// Vier Linien des goldenen Schnitts.
pub fn golden_lines(w: f64, h: f64) -> Vec<Seg> {
    let mut v = Vec::with_capacity(4);
    for f in [PHI, 1.0 - PHI] {
        v.push(Seg::new(Point::new(w * f, 0.0), Point::new(w * f, h)));
        v.push(Seg::new(Point::new(0.0, h * f), Point::new(w, h * f)));
    }
    v
}

/// Beide Diagonalen und die vier Senkrechten darauf aus den Ecken (harmonische Teilung).
pub fn harmonic_lines(w: f64, h: f64) -> Vec<Seg> {
    let recip = |cx: f64, cy: f64| {
        let dx = if cx == 0.0 { 1.0 } else { -1.0 } * h;
        let dy = if cy == 0.0 { 1.0 } else { -1.0 } * w;
        let t = (w / dx).abs().min((h / dy).abs());
        Seg::new(Point::new(cx, cy), Point::new(cx + dx * t, cy + dy * t))
    };
    vec![
        Seg::new(Point::new(0.0, 0.0), Point::new(w, h)),
        Seg::new(Point::new(w, 0.0), Point::new(0.0, h)),
        recip(0.0, 0.0),
        recip(w, 0.0),
        recip(0.0, h),
        recip(w, h),
    ]
}

pub fn dist_to_seg(p: Point, s: Seg) -> f64 {
    let (vx, vy) = (s.b.x - s.a.x, s.b.y - s.a.y);
    let (wx, wy) = (p.x - s.a.x, p.y - s.a.y);
    let len = vx * vx + vy * vy;
    let t = if len == 0.0 {
        0.0
    } else {
        ((vx * wx + vy * wy) / len).clamp(0.0, 1.0)
    };
    (p.x - (s.a.x + t * vx)).hypot(p.y - (s.a.y + t * vy))
}

/// Graustufenbild (8 Bit, zeilenweise).
pub struct Gray<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u8],
}

/// Kantenstärke (Sobel) pro Pixel.
pub struct EdgeMap {
    pub width: usize,
    pub height: usize,
    pub e: Vec<f64>,
}

pub fn edge_map(g: &Gray) -> EdgeMap {
    let (w, h) = (g.width, g.height);
    let mut e = vec![0.0; w * h];
    if w >= 3 && h >= 3 {
        let px = |x: usize, y: usize| g.pixels[y * w + x] as f64;
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let gx = -px(x - 1, y - 1) - 2.0 * px(x - 1, y) - px(x - 1, y + 1)
                    + px(x + 1, y - 1)
                    + 2.0 * px(x + 1, y)
                    + px(x + 1, y + 1);
                let gy = -px(x - 1, y - 1) - 2.0 * px(x, y - 1) - px(x + 1, y - 1)
                    + px(x - 1, y + 1)
                    + 2.0 * px(x, y + 1)
                    + px(x + 1, y + 1);
                e[y * w + x] = gx.hypot(gy);
            }
        }
    }
    EdgeMap {
        width: w,
        height: h,
        e,
    }
}

/// Wie stark sind die Kanten entlang einer Linie im Vergleich zum Bezugswert? (±2 px Toleranz)
pub fn line_strength(m: &EdgeMap, s: Seg, reference: f64) -> f64 {
    let n = 240;
    let mut sum = 0.0;
    for i in 0..n {
        let t = i as f64 / (n - 1) as f64;
        let x = (s.a.x + (s.b.x - s.a.x) * t).round() as i64;
        let y = (s.a.y + (s.b.y - s.a.y) * t).round() as i64;
        let mut best: f64 = 0.0;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (xx, yy) = (x + dx, y + dy);
                if xx > 0 && yy > 0 && xx < m.width as i64 - 1 && yy < m.height as i64 - 1 {
                    best = best.max(m.e[yy as usize * m.width + xx as usize]);
                }
            }
        }
        sum += best;
    }
    (sum / n as f64) / reference.max(1.0)
}

/// Ein Motivpunkt (normiert 0…1, Ursprung oben links) mit Gewicht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subject {
    pub x: f64,
    pub y: f64,
    pub weight: f64,
}

/// Gewicht wie in der macOS-Version: Gesichter 1.0, Personen 0.6, Saliency 0.8.
pub const WEIGHT_FACE: f64 = 1.0;
pub const WEIGHT_PERSON: f64 = 0.6;
pub const WEIGHT_SALIENT: f64 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Composition {
    pub golden: f64,
    pub diagonal: f64,
}

/// Kompositions-Score aus Kantenbild (Kantenlänge ca. 320 px) und Motivpunkten.
pub fn composition(gray: &Gray, subjects: &[Subject]) -> Composition {
    let m = edge_map(gray);
    let (w, h) = (m.width as f64, m.height as f64);
    // Bezug: 80. Perzentil der Kantenstärke statt Mittelwert, damit dunkle Bilder mit
    // wenigen harten Kanten nicht bevorzugt werden.
    let mut sorted = m.e.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let reference = sorted
        .get(((sorted.len() as f64) * 0.8) as usize)
        .copied()
        .unwrap_or(0.0);
    let top2 = |lines: Vec<Seg>| {
        let mut v: Vec<f64> = lines
            .into_iter()
            .map(|s| line_strength(&m, s, reference))
            .collect();
        v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        (v[0] + v[1]) / 2.0
    };
    let g_edge = top2(golden_lines(w, h));
    let d_edge = top2(harmonic_lines(w, h));

    let short = w.min(h);
    let sigma = 0.06 * short;
    let near = |lines: &[Seg], extra: &[Point]| -> f64 {
        if subjects.is_empty() {
            return 0.25;
        }
        let (mut s, mut wsum) = (0.0, 0.0);
        for p in subjects {
            let q = Point::new(p.x * w, p.y * h);
            let mut d = lines
                .iter()
                .map(|l| dist_to_seg(q, *l))
                .fold(short, f64::min);
            for e in extra {
                // Schnittpunkte zählen stärker
                d = d.min((q.x - e.x).hypot(q.y - e.y) * 0.7);
            }
            s += p.weight * (-(d * d) / (2.0 * sigma * sigma)).exp();
            wsum += p.weight;
        }
        if wsum > 0.0 { s / wsum } else { 0.25 }
    };
    let power: Vec<Point> = [PHI, 1.0 - PHI]
        .iter()
        .flat_map(|&fx| [PHI, 1.0 - PHI].map(|fy| Point::new(w * fx, h * fy)))
        .collect();
    let g_mot = near(&golden_lines(w, h), &power);
    let d_mot = near(&harmonic_lines(w, h), &[]);
    Composition {
        golden: 0.5 * g_edge + 1.25 * g_mot,
        diagonal: 0.5 * d_edge + 1.25 * d_mot,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonic_lines_end_on_border() {
        let (w, h) = (300.0, 200.0);
        for s in harmonic_lines(w, h) {
            assert!(s.b.x >= -1e-9 && s.b.x <= w + 1e-9 && s.b.y >= -1e-9 && s.b.y <= h + 1e-9);
        }
    }

    #[test]
    fn subject_on_power_point_beats_center() {
        let (w, h) = (320usize, 214usize);
        let pixels = vec![128u8; w * h];
        let g = Gray {
            width: w,
            height: h,
            pixels: &pixels,
        };
        let on = composition(
            &g,
            &[Subject {
                x: PHI,
                y: PHI,
                weight: 1.0,
            }],
        );
        let off = composition(
            &g,
            &[Subject {
                x: 0.5,
                y: 0.5,
                weight: 1.0,
            }],
        );
        assert!(on.golden > off.golden);
    }

    #[test]
    fn edge_on_golden_line_counts() {
        let (w, h) = (320usize, 200usize);
        let line = (w as f64 * PHI) as usize;
        let pixels: Vec<u8> = (0..w * h)
            .map(|i| if i % w < line { 20 } else { 230 })
            .collect();
        let flat = vec![128u8; w * h];
        let a = composition(
            &Gray {
                width: w,
                height: h,
                pixels: &pixels,
            },
            &[],
        );
        let b = composition(
            &Gray {
                width: w,
                height: h,
                pixels: &flat,
            },
            &[],
        );
        assert!(a.golden > b.golden);
    }
}
