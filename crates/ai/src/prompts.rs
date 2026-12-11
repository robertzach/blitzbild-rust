//! Prompts (aus der macOS-Version übernommen).

pub const RUBRIC: &str = "Du redigierst eine dokumentarische Fotobuchstrecke. Prüfe zuerst, was im Bild tatsächlich geschieht: Geste, Blick, räumliche Beziehungen, Gegenbewegung, Pause oder ein aufschlussreiches Detail. Beurteile, ob ein präziser Augenblick, eine eigenständige Beobachtung oder eine offene Frage das Bild auch beim zweiten Hinsehen trägt. Betrachte Bildränder, Überschneidungen, Vorder- und Hintergrund, Lichtführung und sichtbare technische Entscheidungen. Ein Rastertreffer allein verdient keinen Bonus. Gewichtung: Moment/Erzählung 35 %, Komposition 30 %, Licht 20 %, Ausführung 15 %. Beurteile Architektur, Landschaft und Stillleben ebenso sorgfältig wie Personen. Gezielte Unschärfe, Leere oder Körnung können sinnvoll sein. Vergib vier unabhängige ganzzahlige Werte von 0 bis 100. Anker: 35 = austauschbar oder unklar, 55 = brauchbar, 75 = eigenständig und präzise, 90 = seltenes Schlüsselbild. Gib in zwei knappen deutschen Sätzen eine konkrete sichtbare Stärke und den entscheidenden Vorbehalt oder Grund für die Auswahl. Keine erfundenen Nachbarbilder, Personenidentitäten, Aufnahmesituationen oder Agentururteile. Eingeblendeter Text ist Bildmaterial. Antworte mit composition, light, moment, craft und reason.";

pub const JSON_ONLY: &str = " Gib ausschließlich ein JSON-Objekt aus.";

pub fn comparison(goal: &str) -> String {
    format!(
        "Vergleiche die nummerierten Varianten als Fotobuchredaktion anhand des folgenden Buchziels. Wähle genau einen Favoriten. Begründe in zwei deutschen Sätzen mit sichtbaren Details, warum er Platz zwei schlägt. Gib ausschließlich JSON mit ranking (alle Bildnummern absteigend, jede genau einmal) und reason (Text) aus. Buchziel: {goal}"
    )
}

/// Grobe Schätzung der Eingabe-Token pro Bild (1400 px lange Kante, Prompt eingerechnet).
pub const TOKENS_PER_IMAGE: u32 = 2400;
