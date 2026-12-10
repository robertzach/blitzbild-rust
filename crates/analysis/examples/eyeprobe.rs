//! Fehlersuche: Rohwerte des Augenmodells für Ausschnitte um gegebene Augenmitten,
//! mit verschiedenen Normierungen. `eyeprobe <modell.onnx> <bild> <x> <y> [<x> <y> …]`
use rten::Model;
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = Model::load_file(&a[1]).unwrap();
    for id in m.input_ids().iter().chain(m.output_ids()) {
        let i = m.node_info(*id).unwrap();
        println!("{:?} {:?}", i.name(), i.shape());
    }
    let img = image::open(&a[2]).unwrap().to_rgba8();
    // Augenmitten (normiert) aus Argumenten
    for pair in a[3..].chunks(2) {
        let (ex, ey): (f32, f32) = (pair[0].parse().unwrap(), pair[1].parse().unwrap());
        for side in [24u32, 32, 40, 56] {
            let x = (ex * img.width() as f32) as u32 - side / 2;
            let y = (ey * img.height() as f32) as u32 - side / 2;
            let patch = image::imageops::crop_imm(&img, x, y, side, side).to_image();
            let p = image::imageops::resize(&patch, 32, 32, image::imageops::FilterType::Triangle);
            for (label, bgr, f) in [
                ("raw bgr", true, 0),
                ("raw rgb", false, 0),
                ("(v-127)/255 bgr", true, 1),
                ("v/255 bgr", true, 2),
                ("(v-127.5)/127.5 bgr", true, 3),
            ] {
                let mut d = vec![0f32; 3 * 32 * 32];
                for (i, px) in p.pixels().enumerate() {
                    for c in 0..3 {
                        let v = px.0[if bgr { 2 - c } else { c }] as f32;
                        d[c * 1024 + i] = match f {
                            0 => v,
                            1 => (v - 127.0) / 255.0,
                            2 => v / 255.0,
                            _ => (v - 127.5) / 127.5,
                        };
                    }
                }
                let t = NdTensor::from_data([1, 3, 32, 32], d);
                let out = m
                    .run_one(t.into(), None)
                    .unwrap()
                    .into_tensor::<f32>()
                    .unwrap();
                println!("eye {ex} side {side} {label}: {:?}", out.to_vec());
            }
        }
    }
}
