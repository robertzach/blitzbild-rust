//! Prüft die echten Modelle. Läuft nur mit `--ignored` und gesetztem
//! `BLITZBILD_DATA_DIR` (Modelle unter `models/`) sowie `BLITZBILD_TEST_IMAGES`
//! (Ordner mit `astronaut.png` und `coffee.png` aus scikit-image).
use blitzbild_analysis::{Analyzer, load, models::Store};
use std::path::PathBuf;

#[test]
#[ignore]
fn real_models_on_sample_images() {
    let data = PathBuf::from(std::env::var("BLITZBILD_DATA_DIR").expect("BLITZBILD_DATA_DIR"));
    let images =
        PathBuf::from(std::env::var("BLITZBILD_TEST_IMAGES").expect("BLITZBILD_TEST_IMAGES"));
    let a = Analyzer::load(&Store::new(&data));
    assert!(a.load_errors.is_empty(), "{:?}", a.load_errors);
    assert_eq!(
        a.signature(),
        ["faces", "eyes", "persons", "saliency", "aesthetic"]
            .map(String::from)
            .to_vec()
    );

    let astronaut = a.measure(&load(&images.join("astronaut.png")).unwrap());
    println!("astronaut: {astronaut:#?}");
    assert!(astronaut.notes.is_empty(), "{:?}", astronaut.notes);
    assert_eq!(astronaut.faces.len(), 1, "ein Gesicht");
    let f = &astronaut.faces[0];
    // Gesicht liegt im oberen mittleren Bereich
    let (cx, cy) = f.rect.center();
    assert!(
        (0.3..0.7).contains(&cx) && (0.1..0.5).contains(&cy),
        "{cx} {cy}"
    );
    let closed = f.closed.expect("Augen geprüft");
    assert!(
        closed[0] < 0.5 && closed[1] < 0.5,
        "Augen offen: {closed:?}"
    );
    assert!(!astronaut.persons.is_empty());
    let aesthetic = astronaut.aesthetic.expect("Ästhetik");
    assert!((2.0..9.0).contains(&aesthetic), "{aesthetic}");

    let coffee = a.measure(&load(&images.join("coffee.png")).unwrap());
    println!("coffee: {coffee:#?}");
    assert!(coffee.faces.is_empty());
    assert!(coffee.aesthetic.is_some());
}
