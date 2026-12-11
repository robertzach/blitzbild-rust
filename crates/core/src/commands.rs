//! Alle Befehle mit Taste und Titel (für Tastatur und Befehlspalette).

/// Befehlstaste in Tastenkürzel-Beschriftungen: ⌘ unter macOS, sonst Strg.
pub const MOD: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Strg+"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    Preview,
    Pick,
    PickNext,
    Best,
    Discard,
    Restore,
    /// Beinahe-Duplikate löschen oder verschieben
    Duplicates,
    MoveUnpicked,
    PageUp,
    PageDown,
    Time,
    SeriesRows,
    Compare,
    Left,
    Right,
    Up,
    Down,
    Rotate,
    Invert,
    Diagonal,
    Golden,
    Enlarge,
    Reduce,
    AllPhotos,
    PickedPhotos,
    Selection,
    Protect,
    Rank,
    Name,
    Manual,
    Local,
    /// KI-Anbieter Nr. n (0-basiert) aus den Einstellungen, Strg+2 …
    Provider(u8),
    FineReview,
    Book,
    MarkVariant,
    CompareVariants,
    Export,
    OpenExport,
    Folder,
    Settings,
    Palette,
}

impl Command {
    /// Feste Befehle in der Reihenfolge der Befehlspalette (ohne Anbieter).
    pub const FIXED: &'static [Command] = &[
        Command::Preview,
        Command::Pick,
        Command::PickNext,
        Command::Best,
        Command::Discard,
        Command::Restore,
        Command::Duplicates,
        Command::MoveUnpicked,
        Command::Compare,
        Command::Left,
        Command::Right,
        Command::Up,
        Command::Down,
        Command::PageUp,
        Command::PageDown,
        Command::Rotate,
        Command::Invert,
        Command::Diagonal,
        Command::Golden,
        Command::Enlarge,
        Command::Reduce,
        Command::AllPhotos,
        Command::PickedPhotos,
        Command::Selection,
        Command::Protect,
        Command::Rank,
        Command::Name,
        Command::Time,
        Command::SeriesRows,
        Command::Manual,
        Command::Local,
        Command::FineReview,
        Command::Book,
        Command::MarkVariant,
        Command::CompareVariants,
        Command::Export,
        Command::OpenExport,
        Command::Folder,
        Command::Settings,
    ];

    /// Tastenbezeichnung für die Anzeige.
    pub fn key(self) -> String {
        match self {
            Command::Preview => "Leertaste".into(),
            Command::Pick => "X".into(),
            Command::PickNext => "P".into(),
            Command::Best => "B".into(),
            Command::Discard => "H".into(),
            Command::Restore => "Z".into(),
            Command::Duplicates | Command::MoveUnpicked => String::new(),
            Command::PageUp => "Bild ↑".into(),
            Command::PageDown => "Bild ↓".into(),
            Command::Time => "T".into(),
            Command::SeriesRows => "W".into(),
            Command::Compare => "V".into(),
            Command::Left => "←".into(),
            Command::Right => "→".into(),
            Command::Up => "↑".into(),
            Command::Down => "↓".into(),
            Command::Rotate => "R".into(),
            Command::Invert => "U".into(),
            Command::Diagonal => "D".into(),
            Command::Golden => "G".into(),
            Command::Enlarge => "+".into(),
            Command::Reduce => "-".into(),
            Command::AllPhotos => "1".into(),
            Command::PickedPhotos => "2".into(),
            Command::Selection => "S".into(),
            Command::Protect => "L".into(),
            Command::Rank => "K".into(),
            Command::Name => "N".into(),
            Command::Manual => format!("{MOD}0"),
            Command::Local => format!("{MOD}1"),
            Command::Provider(i) => {
                if i < 8 {
                    format!("{MOD}{}", i + 2)
                } else {
                    String::new()
                }
            }
            Command::FineReview => format!("{MOD}F"),
            Command::Book => "J".into(),
            Command::MarkVariant => "M".into(),
            Command::CompareVariants => "C".into(),
            Command::Export => "E".into(),
            Command::OpenExport => "F".into(),
            Command::Folder => format!("{MOD}O"),
            Command::Settings => format!("{MOD},"),
            Command::Palette => format!("{MOD}K"),
        }
    }

    pub fn title(self) -> String {
        match self {
            Command::Preview => "Vorschau öffnen / schließen",
            Command::Pick => "Bild auswählen / entfernen",
            Command::PickNext => "Auswählen und zum nächsten Bild",
            Command::Best => "Best Shot markieren / lösen",
            Command::Discard => "Bild aussortieren",
            Command::Restore => "Zuletzt aussortiertes Bild zurückholen",
            Command::Duplicates => "Beinahe-Duplikate löschen oder verschieben",
            Command::MoveUnpicked => "Nicht markierte Bilder bis zum letzten X verschieben",
            Command::PageUp => "Eine Fensterhöhe nach oben",
            Command::PageDown => "Eine Fensterhöhe nach unten",
            Command::Time => "Nach Aufnahmezeit sortieren",
            Command::SeriesRows => "Serien als eigene Zeilen ein / aus",
            Command::Compare => "Mit Best Shot vergleichen",
            Command::Left => "Voriges Bild",
            Command::Right => "Nächstes Bild",
            Command::Up => "Eine Bildreihe nach oben",
            Command::Down => "Eine Bildreihe nach unten",
            Command::Rotate => "Bild drehen",
            Command::Invert => "Kopfüber betrachten",
            Command::Diagonal => "Diagonalen einblenden / ausblenden",
            Command::Golden => "Goldener Schnitt einblenden / ausblenden",
            Command::Enlarge => "Vergrößern",
            Command::Reduce => "Verkleinern",
            Command::AllPhotos => "Alle Bilder anzeigen",
            Command::PickedPhotos => "Fotobuchauswahl anzeigen",
            Command::Selection => "Zwischen Auswahl und allen Bildern wechseln",
            Command::Protect => "KI-Sperre umschalten",
            Command::Rank => "Nach Ranking sortieren",
            Command::Name => "Nach Dateiname sortieren",
            Command::Manual => "Ohne KI sichten",
            Command::Local => "Lokal bewerten (Stufe 1)",
            Command::Provider(_) => "Mit KI-Anbieter bewerten",
            Command::FineReview => "Feinbewertung der besten Bilder (Stufe 2)",
            Command::Book => "Buchziel bearbeiten oder Buch wechseln",
            Command::MarkVariant => "Variante markieren / lösen",
            Command::CompareVariants => "Markierte Varianten fürs Buch vergleichen",
            Command::Export => "Auswahl in neuen Ordner exportieren",
            Command::OpenExport => "Auswahlordner im Explorer öffnen",
            Command::Folder => "Bildordner öffnen",
            Command::Settings => "Einstellungen",
            Command::Palette => "Befehle suchen",
        }
        .into()
    }

    /// Einzeltaste ohne Modifier → Befehl.
    pub fn from_char(c: char) -> Option<Command> {
        Some(match c.to_ascii_lowercase() {
            'x' => Command::Pick,
            'p' => Command::PickNext,
            'b' => Command::Best,
            'h' => Command::Discard,
            'z' => Command::Restore,
            'v' => Command::Compare,
            'r' => Command::Rotate,
            'u' => Command::Invert,
            'd' => Command::Diagonal,
            'g' => Command::Golden,
            '+' | '=' => Command::Enlarge,
            '-' => Command::Reduce,
            '1' => Command::AllPhotos,
            '2' => Command::PickedPhotos,
            's' => Command::Selection,
            'l' => Command::Protect,
            'k' => Command::Rank,
            'n' => Command::Name,
            't' => Command::Time,
            'w' => Command::SeriesRows,
            'j' => Command::Book,
            'm' => Command::MarkVariant,
            'c' => Command::CompareVariants,
            'e' => Command::Export,
            'f' => Command::OpenExport,
            '?' => Command::Palette,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_char_command_shows_its_key() {
        for c in "xpbhzvrudg+-12slkntwjmcef".chars() {
            let cmd = Command::from_char(c).unwrap();
            assert_eq!(cmd.key().to_lowercase(), c.to_string());
        }
    }
}
