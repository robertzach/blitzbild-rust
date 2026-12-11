//! Lädt fehlende Modelle in einen Ordner: `cargo run --example download -- <ordner>`
use blitzbild_analysis::models::Store;
use std::sync::atomic::AtomicBool;

fn main() {
    let dir = std::env::args().nth(1).expect("Ordner");
    let store = Store::new(std::path::Path::new(&dir));
    let stop = AtomicBool::new(false);
    for id in store.missing() {
        let r = store.download(id, &stop, |_, _| {});
        println!("{id:?}: {r:?}");
    }
}
