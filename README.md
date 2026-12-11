# Blitzbild für Windows und macOS

Der schnelle Kontaktbogen, neu gebaut in Rust. Bildordner per Tastatur sichten,
die besten Bilder fürs Fotobuch auswählen, ähnliche Aufnahmen vergleichen und die
Auswahl in einen neuen Ordner kopieren.

Neuumsetzung von [Blitzbild für macOS](https://github.com/cmagnussen/blitzbild-app)
(Swift, MIT) mit eigenem Icon. Gebaut wird für Windows (x64) und macOS (Apple
Silicon); der Code läuft auch unter Linux.

## Installieren

Unter [Actions](https://github.com/robertzach/blitzbild-rust/actions) liegt bei
jedem Build ein Artefakt `Blitzbild-<Version>-windows-x64` mit

* `Blitzbild-<Version>-x64.msi` – Installer (Startmenü-Eintrag, Deinstallation über „Apps“)
* `blitzbild-<Version>-x64.exe` – dieselbe App ohne Installation
* `SHA256SUMS.txt`

Getaggte Versionen (`v0.1.0` …) erscheinen als Release-Entwurf, Tags mit Bindestrich
(`v0.1.0-test`) direkt als Vorabversion unter [Releases](https://github.com/robertzach/blitzbild-rust/releases).

Installer und EXE sind **nicht signiert**. Windows SmartScreen meldet deshalb beim
ersten Start „Der Computer wurde durch Windows geschützt“: auf **Weitere
Informationen** und dann **Trotzdem ausführen** klicken.

**macOS (Apple Silicon, ab macOS 12):** Artefakt `Blitzbild-<Version>-macos-arm64`
mit `Blitzbild-<Version>-arm64.dmg`. DMG öffnen, Blitzbild in „Programme“ ziehen.
Die App ist nur ad hoc signiert und nicht notarisiert: beim ersten Start
Rechtsklick → **Öffnen**, oder unter **Systemeinstellungen → Datenschutz &
Sicherheit → Trotzdem öffnen** freigeben. Sie hat die Kennung
`at.robertzach.blitzbild` und läuft unabhängig neben der Swift-Version.

## Bedienung

| Taste | Befehl |
|---|---|
| Pfeiltasten | Bildcursor bewegen |
| Bild ↑ / Bild ↓ | Eine Fensterhöhe nach oben / unten |
| Mausklick / Doppelklick | X setzen oder entfernen / Großansicht |
| Leertaste / Esc | Großansicht öffnen / schließen |
| P | Auswählen und weiter |
| X | Auswahl umschalten |
| B | Best Shot markieren |
| V | Mit Best Shot vergleichen |
| H / Z | Aussortieren / zurückholen |
| R / U | Ansicht drehen / kopfüber |
| G / D | Goldener Schnitt / Diagonalen |
| + / − | Kacheln bzw. Zoom |
| 1 / 2 / S | Alle Bilder / Auswahl / wechseln |
| K / N / T | Nach Ranking / Dateiname / Aufnahmezeit sortieren |
| W | Serien als eigene Zeilen |
| L | KI-Sperre für das Bild |
| J | Buch und Buchziel |
| M / C | Variante markieren / Varianten vergleichen |
| E / F | Auswahl exportieren / Exportordner öffnen |
| Strg+O | Bildordner öffnen |
| Strg+K oder ? | Befehlspalette |
| Strg+0 / Strg+1 / Strg+2 … | Ohne KI / lokal bewerten / mit KI-Anbieter bewerten |
| Strg+F | Feinbewertung der besten Bilder |
| Strg+, | Einstellungen (KI-Anbieter, Gewichte, Modelle) |

## Bewertung

**Stufe 1, lokal.** Läuft beim Öffnen eines Ordners im Hintergrund, ohne Netzwerk:
Schärfe (Laplace), Belichtung (Histogramm), Serien und Beinahe-Duplikate (pHash,
`S1`, `S2` … an der Kachel), Komposition wie in der macOS-Version (Kanten und Motive
auf goldenem Schnitt bzw. Diagonalen). Mit Modellen kommen Gesichter (YuNet), Personen (YOLOX-Nano), Hauptmotiv (U²-Netp) und
Ästhetik (CLIP ViT-B/32 + LAION Aesthetic Predictor) dazu. Die Modelle werden beim
ersten Start geladen und per SHA-256 geprüft; ohne sie arbeitet Blitzbild mit den
übrigen Signalen. Gewichte (Start: Komposition 25, Ästhetik 30, Schärfe 20, Augen 15,
Belichtung 10) lassen sich in den Einstellungen ändern. Deutliche Unschärfe
zieht ab. Die Erkennung geschlossener Augen ist noch offen (siehe Stand).

**Serien.** Bilder mit ähnlichem pHash bilden eine Serie. Das beste Bild jeder Serie
bekommt `✔` an der Kachel, Beinahe-Duplikate `~` und einen Punktabzug. In den
Einstellungen unter „Serien und Beinahe-Duplikate“ lassen sich Schwellen für Serie
und Duplikat, erlaubte Lücke, Kriterium für das beste Bild (Gesamtscore, Schärfe,
Ästhetik) und der Abzug einstellen. „Beinahe-Duplikate (n)“ in der Werkzeugleiste
verschiebt sie in einen Unterordner `Beinahe-Duplikate` (oder einen anderen Ordner)
oder in den Papierkorb. Picks und Best Shot bleiben immer unangetastet.
Mit **Serien als Zeilen** (W) stehen die Bilder einer Serie zusammen in einer eigenen Zeile.

**Markieren.** Die Bewertung steht als Zahl oben links am Bild (lokal und KI gemischt,
sonst das, was vorhanden ist). **Auto-X ab** setzt ein X an alle Bilder ab dem
Schwellwert und nimmt es beim Hochschieben wieder weg; von Hand gesetzte oder
entfernte X bleiben dabei unverändert. **Nicht markierte verschieben** legt alle Bilder
ohne X, von oben bis zum letzten markierten Bild in der aktuellen Reihenfolge, in den
Unterordner `Nicht ausgewählt` (oder einen anderen Ordner bzw. den Papierkorb).
**Aufnahmezeit** sortiert nach EXIF-Datum, ersatzweise nach dem Dateidatum.

**Stufe 2, KI (optional).** `Strg+F` schickt die besten Kandidaten der lokalen
Bewertung (10 % des Ordners, mindestens 10, höchstens 50) an einen KI-Anbieter.
Vorher zeigt Blitzbild Anzahl und grobe Token-Menge. Der Gesamtscore mischt lokalen
und KI-Score (Anteil einstellbar, Start 50 %); die Begründung steht in der Großansicht.

**KI-Anbieter.** Ein generischer OpenAI-kompatibler Endpunkt (Basis-URL, optionaler
Schlüssel, Modell) deckt LM Studio, Ollama, LiteLLM, OpenRouter und OpenAI ab,
Anthropic ist nativ angebunden. „Verbindung testen“ prüft Endpunkt und Modell.
Schlüssel liegen im Windows-Anmeldeinformationsspeicher, nicht in Dateien.
Gesperrte Bilder (`L`) gehen nie an eine KI.

In der Buchreihenfolge (Auswahl, Ranking aus) lassen sich Bilder per Drag & Drop umsortieren.

Der Export legt im Bildordner `Fotobuch-Auswahl` an (bei Bedarf `… (2)` usw.),
kopiert die Originale als `0001 – Name.jpg` … und schreibt `Auswahl.tsv`.

## Formate

JPEG, PNG, TIFF, WebP, BMP, GIF sowie RAW (CR2, CR3, NEF, ARW, RAF, ORF, RW2, DNG
u. a.) über die eingebettete Vorschau. HEIC/HEIF und AVIF liest Blitzbild über die
Windows Imaging Component, wenn die „HEIF-Bilderweiterungen“ bzw.
„AV1-Videoerweiterung“ aus dem Microsoft Store installiert sind. Die
EXIF-Ausrichtung wird beachtet.

## Daten

| Was | Wo (Windows) |
|---|---|
| Auswahl, Bücher, KI-Sperre je Ordner | `%APPDATA%\Blitzbild\folders\<sha256(Ordnerpfad)>.json` |
| Einstellungen | `%APPDATA%\Blitzbild\settings.json` |
| Modelle der lokalen Bewertung | `%APPDATA%\Blitzbild\models\` |
| Vorschau-Cache | `%LOCALAPPDATA%\Blitzbild\cache\thumbs\` |
| Messwerte, KI-Bewertungen | `%LOCALAPPDATA%\Blitzbild\cache\analysis\`, `…\reviews\` |
| KI-Schlüssel | Windows-Anmeldeinformationsspeicher, Dienst `Blitzbild` |

Unter macOS liegen Daten und Modelle in
`~/Library/Application Support/at.robertzach.Blitzbild/`, Caches in
`~/Library/Caches/at.robertzach.Blitzbild/`, Schlüssel im Schlüsselbund
(Dienst `Blitzbild`). HEIC und AVIF liest dort ImageIO.

Das JSON-Format der Ordnerdateien ist in `crates/core/src/state.rs` beschrieben.

## Aufbau

Cargo-Workspace nach dem Muster des ArtCraft Launchers, nur mit Crates von crates.io:

| Crate | Aufgabe |
|---|---|
| `crates/core` | Kernlogik ohne UI: Ordnerkatalog, Auswahl, Best Shot, Aussortieren mit Rückgängig, Bücher, KI-Sperre, Persistenz, Geometrie-Score, Ranking, Export, Befehle |
| `crates/imaging` | Bilder lesen (image, rawler), Verkleinern (fast_image_resize), Vorschau-Cache, JPEG, Kontaktbogen-Montage |
| `crates/analysis` | Lokale Bewertung: Schärfe, Belichtung, pHash-Serien, ONNX-Modelle über rten (reines Rust, CPU), Modell-Download mit SHA-256 |
| `crates/ai` | KI-Anbieter (OpenAI-kompatibel, Anthropic), Bewertungs-Rubrik, Variantenvergleich, Bewertungs-Cache |
| `crates/platform` | Datenordner, Explorer, Ordnerdialog, Anmeldeinformationsspeicher, WIC-Decoder |
| `crates/ui` | Oberfläche mit egui/eframe auf wgpu (DirectX 12/Vulkan) |
| `apps/blitzbild` | Startprogramm, Icon |
| `packaging/windows` | WiX-Definition für den MSI-Installer |
| `packaging/macos` | Info.plist und Skript für App-Bundle und DMG |

## Bauen

```sh
cargo test --workspace
cargo run -p blitzbild --release -- --folder "D:\Fotos\Reise"
```

MSI lokal (Windows, .NET SDK):

```powershell
dotnet tool install --global wix --version 5.0.2
cargo build --release -p blitzbild
wix build packaging/windows/blitzbild.wxs -arch x64 -d Version=0.1.0 -d ExePath=target/release/blitzbild.exe -o dist/Blitzbild-0.1.0-x64.msi
```

DMG lokal (macOS mit Xcode-Kommandozeilenwerkzeugen):

```sh
rustup target add aarch64-apple-darwin
packaging/macos/build-dmg.sh
```

## Stand

- [x] Phase 1–2: Gerüst, Kontaktbogen, Großansicht, Tastatur, Auswahl, Best Shot, Aussortieren, Overlays, Bücher, Export, Befehlspalette, MSI
- [x] Phase 3: KI-Anbieter (OpenAI-kompatibel für LM Studio, Ollama, LiteLLM, OpenRouter, OpenAI; Anthropic nativ), Schlüssel im Windows-Anmeldeinformationsspeicher, Variantenvergleich
- [x] Phase 4: Lokale Bewertung Stufe 1 (Schärfe, Belichtung, pHash-Serien, Komposition; YOLOX-Nano und U²-Netp geprüft)
- [x] Prüfwerte aller Modelle eingetragen; Workflow „Modelle prüfen“ testet sie mit Beispielbildern
- [ ] Erkennung geschlossener Augen: das OpenVINO-Modell lieferte mit rten unbrauchbare Werte und seine Quelle war nicht erreichbar; Ersatz offen
- [x] Phase 5: Stufe 2 (KI-Feinbewertung der besten Bilder), HEIC/AVIF über WIC
- [x] macOS: App-Bundle und DMG für Apple Silicon (unsigniert), ImageIO, ⌘-Kürzel

## Lizenz

MIT, siehe `LICENSE` und `THIRD_PARTY_NOTICES.md`.
