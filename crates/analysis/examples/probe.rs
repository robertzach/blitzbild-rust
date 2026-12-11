//! Misst Bilder mit den Modellen aus `BLITZBILD_DATA_DIR/models` und gibt die Werte aus.
//! `cargo run -p blitzbild-analysis --example probe -- bild1.jpg bild2.png`
use blitzbild_analysis::{Analyzer, load, models::Store};

fn main() {
    let data = std::env::var("BLITZBILD_DATA_DIR").unwrap_or_else(|_| ".".into());
    let store = Store::new(std::path::Path::new(&data));
    let a = Analyzer::load(&store);
    println!("Modelle: {:?} Fehler: {:?}", a.signature(), a.load_errors);
    for p in std::env::args().skip(1) {
        let img = load(std::path::Path::new(&p)).unwrap();
        let t = std::time::Instant::now();
        let m = a.measure(&img);
        println!(
            "{p}: {} ms\n  {}\n  faces {:?}\n  persons {:?}\n  salient {:?}\n  golden {:.3} diag {:.3} sharp {:.1} expo {:.2} aesthetic {:?} notes {:?}",
            t.elapsed().as_millis(),
            m.summary(),
            m.faces,
            m.persons,
            m.salient,
            m.golden,
            m.diagonal,
            m.sharpness,
            m.exposure,
            m.aesthetic,
            m.notes
        );
    }
}
