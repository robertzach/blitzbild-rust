//! Neuronale Netze über rten (reines Rust, nur CPU): Vor- und Nachverarbeitung.

use image::{RgbaImage, imageops::FilterType};
use rten::{Model, NodeId, Value};
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("Modell nicht ladbar: {0}")]
    Load(String),
    #[error("Modell lieferte unerwartete Ausgabe: {0}")]
    Output(String),
    #[error("Berechnung fehlgeschlagen: {0}")]
    Run(String),
}

pub type Result<T> = std::result::Result<T, NetError>;

struct Net {
    model: Model,
    input: NodeId,
    /// feste Eingangsgröße (Höhe, Breite), falls im Modell festgelegt
    fixed: Option<(usize, usize)>,
}

struct Output {
    shape: Vec<usize>,
    data: Vec<f32>,
}

impl Net {
    fn load(path: &Path) -> Result<Self> {
        let model = Model::load_file(path).map_err(|e| NetError::Load(e.to_string()))?;
        let input = *model
            .input_ids()
            .first()
            .ok_or_else(|| NetError::Load("kein Eingang".into()))?;
        let fixed = model.input_shape(0).and_then(|s| {
            let dims: Vec<Option<usize>> = s
                .iter()
                .map(|d| match d {
                    rten::Dimension::Fixed(n) => Some(*n),
                    _ => None,
                })
                .collect();
            match dims.as_slice() {
                [_, _, Some(h), Some(w)] => Some((*h, *w)),
                _ => None,
            }
        });
        Ok(Self {
            model,
            input,
            fixed,
        })
    }

    fn output_names(&self) -> Vec<String> {
        self.model
            .output_ids()
            .iter()
            .map(|id| {
                self.model
                    .node_info(*id)
                    .and_then(|i| i.name().map(str::to_string))
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Führt das Netz aus und liefert die gewünschten Ausgänge (Index in `output_ids`).
    fn run(&self, input: NdTensor<f32, 4>, outputs: &[usize]) -> Result<Vec<Output>> {
        let ids: Vec<NodeId> = outputs
            .iter()
            .map(|i| {
                self.model
                    .output_ids()
                    .get(*i)
                    .copied()
                    .ok_or_else(|| NetError::Output(format!("Ausgang {i} fehlt")))
            })
            .collect::<Result<_>>()?;
        let values = self
            .model
            .run(vec![(self.input, input.into())], &ids, None)
            .map_err(|e| NetError::Run(e.to_string()))?;
        values
            .into_iter()
            .map(|v: Value| {
                let t = v
                    .into_tensor::<f32>()
                    .ok_or_else(|| NetError::Output("kein f32-Tensor".into()))?;
                Ok(Output {
                    shape: t.shape().to_vec(),
                    data: t.into_data(),
                })
            })
            .collect()
    }
}

/// Bild in Tensor (1, 3, H, W) umwandeln.
fn to_tensor(img: &RgbaImage, bgr: bool, norm: impl Fn(usize, f32) -> f32) -> NdTensor<f32, 4> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut data = vec![0f32; 3 * w * h];
    for (i, p) in img.pixels().enumerate() {
        for c in 0..3 {
            let src = if bgr { 2 - c } else { c };
            data[c * w * h + i] = norm(c, p.0[src] as f32);
        }
    }
    NdTensor::from_data([1, 3, h, w], data)
}

/// Seitenverhältnis erhalten, oben links ausrichten, Rest mit `fill` auffüllen.
/// Liefert das Bild und den Skalierungsfaktor (Zielpixel je Quellpixel).
fn letterbox(img: &RgbaImage, tw: u32, th: u32, fill: u8) -> (RgbaImage, f32) {
    let r = (tw as f32 / img.width() as f32).min(th as f32 / img.height() as f32);
    let (nw, nh) = (
        ((img.width() as f32 * r).round() as u32).clamp(1, tw),
        ((img.height() as f32 * r).round() as u32).clamp(1, th),
    );
    let small = image::imageops::resize(img, nw, nh, FilterType::Triangle);
    let mut canvas = RgbaImage::from_pixel(tw, th, image::Rgba([fill, fill, fill, 255]));
    image::imageops::replace(&mut canvas, &small, 0, 0);
    (canvas, r)
}

/// Rechteck in normierten Koordinaten (0…1), Ursprung oben links.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn iou(&self, o: &Rect) -> f32 {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        let inter = (x1 - x0).max(0.0) * (y1 - y0).max(0.0);
        let union = self.w * self.h + o.w * o.h - inter;
        if union > 0.0 { inter / union } else { 0.0 }
    }
}

fn nms<T>(mut items: Vec<(Rect, f32, T)>, threshold: f32) -> Vec<(Rect, f32, T)> {
    items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<(Rect, f32, T)> = Vec::new();
    for it in items {
        if keep.iter().all(|k| k.0.iou(&it.0) <= threshold) {
            keep.push(it);
        }
    }
    keep
}

// ---------------------------------------------------------------- Gesichter (YuNet)

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Face {
    pub rect: Rect,
    pub score: f32,
    /// Augenmitten (rechtes, linkes Auge der Person), normiert
    pub eyes: [(f32, f32); 2],
    /// Wahrscheinlichkeit „geschlossen“ je Auge, wenn geprüft
    #[serde(default)]
    pub closed: Option<[f32; 2]>,
}

pub struct FaceDetector {
    net: Net,
}

impl FaceDetector {
    pub fn load(path: &Path) -> Result<Self> {
        Ok(Self {
            net: Net::load(path)?,
        })
    }

    pub fn detect(&self, img: &RgbaImage) -> Result<Vec<Face>> {
        let (th, tw) = self.net.fixed.unwrap_or((640, 640));
        let (input, r) = letterbox(img, tw as u32, th as u32, 0);
        let tensor = to_tensor(&input, true, |_, v| v);
        let names = self.net.output_names();
        let idx = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .ok_or_else(|| NetError::Output(format!("Ausgang {n} fehlt")))
        };
        let mut wanted = Vec::new();
        for kind in ["cls", "obj", "bbox", "kps"] {
            for s in [8, 16, 32] {
                wanted.push(idx(&format!("{kind}_{s}"))?);
            }
        }
        let out = self.net.run(tensor, &wanted)?;
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let mut found = Vec::new();
        for (k, stride) in [8usize, 16, 32].into_iter().enumerate() {
            let (cls, obj, bbox, kps) = (&out[k], &out[3 + k], &out[6 + k], &out[9 + k]);
            let fw = tw / stride;
            let n = cls.data.len();
            if obj.data.len() != n || bbox.data.len() != n * 4 || kps.data.len() != n * 10 {
                return Err(NetError::Output(format!(
                    "YuNet-Ausgänge passen nicht zusammen: {:?}",
                    cls.shape
                )));
            }
            for i in 0..n {
                let score = (cls.data[i].clamp(0.0, 1.0) * obj.data[i].clamp(0.0, 1.0)).sqrt();
                if score < 0.6 {
                    continue;
                }
                let (col, row) = ((i % fw) as f32, (i / fw) as f32);
                let s = stride as f32;
                let b = &bbox.data[i * 4..i * 4 + 4];
                let cx = (col + b[0]) * s;
                let cy = (row + b[1]) * s;
                let w = b[2].exp() * s;
                let h = b[3].exp() * s;
                let kp = &kps.data[i * 10..i * 10 + 10];
                let pt = |j: usize| {
                    (
                        ((kp[2 * j] + col) * s / r / iw).clamp(0.0, 1.0),
                        ((kp[2 * j + 1] + row) * s / r / ih).clamp(0.0, 1.0),
                    )
                };
                let rect = Rect {
                    x: ((cx - w / 2.0) / r / iw).max(0.0),
                    y: ((cy - h / 2.0) / r / ih).max(0.0),
                    w: w / r / iw,
                    h: h / r / ih,
                };
                found.push((rect, score, [pt(0), pt(1)]));
            }
        }
        Ok(nms(found, 0.3)
            .into_iter()
            .map(|(rect, score, eyes)| Face {
                rect,
                score,
                eyes,
                closed: None,
            })
            .collect())
    }
}

// ---------------------------------------------------------------- Augen (open-closed-eye-0001)

pub struct EyeClassifier {
    net: Net,
}

impl EyeClassifier {
    pub fn load(path: &Path) -> Result<Self> {
        Ok(Self {
            net: Net::load(path)?,
        })
    }

    /// Wahrscheinlichkeit „geschlossen“ für einen Augenausschnitt.
    fn closed(&self, patch: &RgbaImage) -> Result<f32> {
        let (h, w) = self.net.fixed.unwrap_or((32, 32));
        let input = image::imageops::resize(patch, w as u32, h as u32, FilterType::Triangle);
        let tensor = to_tensor(&input, true, |_, v| (v - 127.0) / 255.0);
        let out = self.net.run(tensor, &[0])?;
        let d = &out[0].data;
        if d.len() < 2 {
            return Err(NetError::Output(format!(
                "Augen-Ausgang {:?}",
                out[0].shape
            )));
        }
        // Index 0 = offen, 1 = geschlossen (Softmax)
        let (o, c) = (d[0], d[1]);
        let sum = o + c;
        Ok(if (sum - 1.0).abs() < 0.05 {
            c
        } else {
            // falls ohne Softmax exportiert
            let (eo, ec) = (o.exp(), c.exp());
            ec / (eo + ec)
        })
    }

    /// Prüft beide Augen eines Gesichts. Zu kleine Gesichter werden übersprungen.
    pub fn check(&self, img: &RgbaImage, face: &mut Face) -> Result<()> {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let face_px = face.rect.w * iw;
        if face_px < 48.0 {
            return Ok(());
        }
        let (ex0, ey0) = (face.eyes[0].0 * iw, face.eyes[0].1 * ih);
        let (ex1, ey1) = (face.eyes[1].0 * iw, face.eyes[1].1 * ih);
        let dist = (ex1 - ex0).hypot(ey1 - ey0).max(face_px * 0.3);
        let side = (dist * 0.55).max(8.0);
        let mut closed = [0f32; 2];
        for (k, (ex, ey)) in [(ex0, ey0), (ex1, ey1)].into_iter().enumerate() {
            let x = (ex - side / 2.0).clamp(0.0, iw - 1.0) as u32;
            let y = (ey - side / 2.0).clamp(0.0, ih - 1.0) as u32;
            let s = (side as u32)
                .min(img.width() - x)
                .min(img.height() - y)
                .max(1);
            let patch = image::imageops::crop_imm(img, x, y, s, s).to_image();
            closed[k] = self.closed(&patch)?;
        }
        face.closed = Some(closed);
        Ok(())
    }
}

// ---------------------------------------------------------------- Personen (YOLOX-Nano)

pub struct PersonDetector {
    net: Net,
}

impl PersonDetector {
    pub fn load(path: &Path) -> Result<Self> {
        Ok(Self {
            net: Net::load(path)?,
        })
    }

    pub fn detect(&self, img: &RgbaImage) -> Result<Vec<(Rect, f32)>> {
        let (th, tw) = self.net.fixed.unwrap_or((416, 416));
        let (input, r) = letterbox(img, tw as u32, th as u32, 114);
        let tensor = to_tensor(&input, true, |_, v| v);
        let out = self.net.run(tensor, &[0])?;
        let o = &out[0];
        let cols = *o.shape.last().unwrap_or(&0);
        if cols < 6 {
            return Err(NetError::Output(format!("YOLOX-Ausgang {:?}", o.shape)));
        }
        let mut grid = Vec::new();
        for s in [8usize, 16, 32] {
            let (gh, gw) = (th / s, tw / s);
            for y in 0..gh {
                for x in 0..gw {
                    grid.push((x as f32, y as f32, s as f32));
                }
            }
        }
        let rows = o.data.len() / cols;
        if rows != grid.len() {
            return Err(NetError::Output(format!(
                "YOLOX: {rows} Zeilen, erwartet {}",
                grid.len()
            )));
        }
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let mut found = Vec::new();
        for (i, (gx, gy, s)) in grid.into_iter().enumerate() {
            let row = &o.data[i * cols..(i + 1) * cols];
            let score = row[4] * row[5]; // Objekt × Klasse 0 (Person)
            if score < 0.45 {
                continue;
            }
            let cx = (row[0] + gx) * s;
            let cy = (row[1] + gy) * s;
            let w = row[2].exp() * s;
            let h = row[3].exp() * s;
            let rect = Rect {
                x: ((cx - w / 2.0) / r / iw).max(0.0),
                y: ((cy - h / 2.0) / r / ih).max(0.0),
                w: w / r / iw,
                h: h / r / ih,
            };
            found.push((rect, score, ()));
        }
        Ok(nms(found, 0.45)
            .into_iter()
            .map(|(r, s, _)| (r, s))
            .collect())
    }
}

// ---------------------------------------------------------------- Hauptmotiv (U²-Netp)

pub struct Saliency {
    net: Net,
}

impl Saliency {
    pub fn load(path: &Path) -> Result<Self> {
        Ok(Self {
            net: Net::load(path)?,
        })
    }

    /// Salienzkarte (Kantenlänge 320, Werte 0…1).
    pub fn map(&self, img: &RgbaImage) -> Result<(usize, usize, Vec<f32>)> {
        let (h, w) = self.net.fixed.unwrap_or((320, 320));
        let small = image::imageops::resize(img, w as u32, h as u32, FilterType::Triangle);
        let max = small
            .pixels()
            .flat_map(|p| p.0[..3].to_vec())
            .max()
            .unwrap_or(255)
            .max(1) as f32;
        const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
        const STD: [f32; 3] = [0.229, 0.224, 0.225];
        let tensor = to_tensor(&small, false, |c, v| (v / max - MEAN[c]) / STD[c]);
        let out = self.net.run(tensor, &[0])?;
        let mut d = out.into_iter().next().map(|o| o.data).unwrap_or_default();
        if d.len() != w * h {
            return Err(NetError::Output("Salienzkarte hat falsche Größe".into()));
        }
        let (lo, hi) = d
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        if hi > lo {
            for v in &mut d {
                *v = (*v - lo) / (hi - lo);
            }
        }
        Ok((w, h, d))
    }

    /// Auffällige Bildteile als Rechtecke (zusammenhängende Bereiche über 0,5).
    pub fn objects(&self, img: &RgbaImage) -> Result<Vec<Rect>> {
        let (w, h, d) = self.map(img)?;
        Ok(regions(w, h, &d, 0.5, 0.01, 3))
    }
}

/// Zusammenhängende Bereiche oberhalb einer Schwelle (4er-Nachbarschaft), größte zuerst.
pub fn regions(
    w: usize,
    h: usize,
    d: &[f32],
    threshold: f32,
    min_area: f32,
    max: usize,
) -> Vec<Rect> {
    let mut seen = vec![false; w * h];
    let mut out: Vec<(usize, Rect)> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if seen[start] || d[start] < threshold {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut y0, mut x1, mut y1, mut n) = (w, h, 0, 0, 0usize);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            n += 1;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            let mut push = |j: usize| {
                if !seen[j] && d[j] >= threshold {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                push(i - 1);
            }
            if x + 1 < w {
                push(i + 1);
            }
            if y > 0 {
                push(i - w);
            }
            if y + 1 < h {
                push(i + w);
            }
        }
        if n as f32 >= min_area * (w * h) as f32 {
            out.push((
                n,
                Rect {
                    x: x0 as f32 / w as f32,
                    y: y0 as f32 / h as f32,
                    w: (x1 + 1 - x0) as f32 / w as f32,
                    h: (y1 + 1 - y0) as f32 / h as f32,
                },
            ));
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.0));
    out.into_iter().take(max).map(|(_, r)| r).collect()
}

// ---------------------------------------------------------------- Ästhetik (CLIP + LAION)

pub struct Aesthetic {
    clip: Net,
    weight: Vec<f32>,
    bias: f32,
}

impl Aesthetic {
    pub fn load(clip: &Path, head: &Path) -> Result<Self> {
        let clip = Net::load(clip)?;
        let bytes = std::fs::read(head).map_err(|e| NetError::Load(e.to_string()))?;
        let (weight, bias) = linear_head(&bytes)?;
        Ok(Self { clip, weight, bias })
    }

    /// CLIP-Bildmerkmale (normiert auf Länge 1).
    pub fn embed(&self, img: &RgbaImage) -> Result<Vec<f32>> {
        let (h, w) = self.clip.fixed.unwrap_or((224, 224));
        // kürzere Seite auf 224 (bikubisch), dann mittig zuschneiden
        let r = (w as f32 / img.width() as f32).max(h as f32 / img.height() as f32);
        let (nw, nh) = (
            ((img.width() as f32 * r).round() as u32).max(w as u32),
            ((img.height() as f32 * r).round() as u32).max(h as u32),
        );
        let resized = image::imageops::resize(img, nw, nh, FilterType::CatmullRom);
        let crop = image::imageops::crop_imm(
            &resized,
            (nw - w as u32) / 2,
            (nh - h as u32) / 2,
            w as u32,
            h as u32,
        )
        .to_image();
        const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
        const STD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];
        let tensor = to_tensor(&crop, false, |c, v| (v / 255.0 - MEAN[c]) / STD[c]);
        let names = self.clip.output_names();
        let idx = names.iter().position(|n| n == "image_embeds").unwrap_or(0);
        let out = self.clip.run(tensor, &[idx])?;
        let mut e = out.into_iter().next().map(|o| o.data).unwrap_or_default();
        if e.len() != self.weight.len() {
            return Err(NetError::Output(format!(
                "CLIP liefert {} Werte, Ästhetik erwartet {}",
                e.len(),
                self.weight.len()
            )));
        }
        let norm = e.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        for v in &mut e {
            *v /= norm;
        }
        Ok(e)
    }

    /// Ästhetik-Wert, etwa 1…10.
    pub fn score(&self, img: &RgbaImage) -> Result<f32> {
        let e = self.embed(img)?;
        Ok(e.iter().zip(&self.weight).map(|(a, b)| a * b).sum::<f32>() + self.bias)
    }
}

/// Liest Gewicht und Bias einer `nn.Linear(n, 1)` aus einer PyTorch-Datei (`.pth`, ZIP
/// mit unkomprimierten Einträgen `…/data/0`, `…/data/1`).
pub fn linear_head(bytes: &[u8]) -> Result<(Vec<f32>, f32)> {
    let entries = zip_stored_entries(bytes);
    let mut tensors: Vec<&[u8]> = entries
        .iter()
        .filter(|(name, _)| {
            name.rsplit_once("/data/")
                .is_some_and(|(_, n)| n.chars().all(|c| c.is_ascii_digit()))
        })
        .map(|(_, d)| *d)
        .collect();
    tensors.sort_by_key(|d| std::cmp::Reverse(d.len()));
    match tensors.as_slice() {
        [w, b, ..] if w.len() % 4 == 0 && w.len() >= 64 && b.len() == 4 => {
            let weight = w
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            let bias = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            Ok((weight, bias))
        }
        _ => Err(NetError::Load(
            "Ästhetik-Gewichte: unerwarteter Dateiaufbau".into(),
        )),
    }
}

/// Minimaler ZIP-Leser für unkomprimierte Einträge (wie sie `torch.save` schreibt).
fn zip_stored_entries(b: &[u8]) -> Vec<(String, &[u8])> {
    let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let u32le = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let mut out = Vec::new();
    let mut i = 0;
    while i + 30 <= b.len() && b[i..i + 4] == [0x50, 0x4b, 0x03, 0x04] {
        let flags = u16le(i + 6);
        let method = u16le(i + 8);
        let mut size = u32le(i + 18);
        let name_len = u16le(i + 26);
        let extra_len = u16le(i + 28);
        let name_start = i + 30;
        let data_start = name_start + name_len + extra_len;
        if data_start > b.len() {
            break;
        }
        let name = String::from_utf8_lossy(&b[name_start..name_start + name_len]).to_string();
        if flags & 0x08 != 0 && size == 0 {
            // Größe steht im Data Descriptor: Ende über die nächste Signatur suchen
            let rest = &b[data_start..];
            size = rest
                .windows(4)
                .position(|w| {
                    w == [0x50, 0x4b, 0x07, 0x08]
                        || w == [0x50, 0x4b, 0x03, 0x04]
                        || w == [0x50, 0x4b, 0x01, 0x02]
                })
                .unwrap_or(rest.len());
        }
        if data_start + size > b.len() {
            break;
        }
        if method == 0 {
            out.push((name, &b[data_start..data_start + size]));
        }
        i = data_start + size;
        if flags & 0x08 != 0 && i + 4 <= b.len() && b[i..i + 4] == [0x50, 0x4b, 0x07, 0x08] {
            i += 16;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_find_blobs() {
        let (w, h) = (20, 10);
        let mut d = vec![0f32; w * h];
        for y in 2..6 {
            for x in 3..9 {
                d[y * w + x] = 0.9;
            }
        }
        d[9 * w + 19] = 0.9; // zu klein
        let r = regions(w, h, &d, 0.5, 0.02, 3);
        assert_eq!(r.len(), 1);
        assert!((r[0].x - 0.15).abs() < 1e-6 && (r[0].w - 0.3).abs() < 1e-6);
    }

    #[test]
    fn reads_linear_head_from_stored_zip() {
        // ZIP mit zwei unkomprimierten Einträgen nachbauen
        fn entry(name: &str, data: &[u8]) -> Vec<u8> {
            let mut v = vec![0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            v.extend_from_slice(&[0, 0, 0, 0]); // crc
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(&(name.len() as u16).to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(name.as_bytes());
            v.extend_from_slice(data);
            v
        }
        let w: Vec<u8> = (0..512)
            .flat_map(|i| (i as f32 * 0.01).to_le_bytes())
            .collect();
        let mut zip = entry("archive/data.pkl", b"pickle");
        zip.extend(entry("archive/data/0", &w));
        zip.extend(entry("archive/data/1", &2.5f32.to_le_bytes()));
        let (weight, bias) = linear_head(&zip).unwrap();
        assert_eq!(weight.len(), 512);
        assert!((weight[100] - 1.0).abs() < 1e-6);
        assert_eq!(bias, 2.5);
    }
}
