//! Selbsttest der Modelle: `cargo run --example selftest -- <datenordner>`
fn main() {
    let dir = std::env::args().nth(1).expect("Datenordner");
    let store = blitzbild_analysis::models::Store::new(std::path::Path::new(&dir));
    for l in blitzbild_analysis::Analyzer::self_test(&store) {
        println!("{l}");
    }
}
