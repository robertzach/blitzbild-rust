# Blitzbild für Windows

Der schnelle Kontaktbogen, neu gebaut in Rust. Bildordner per Tastatur sichten,
die besten Bilder fürs Fotobuch auswählen, ähnliche Aufnahmen vergleichen und die
Auswahl in einen neuen Ordner kopieren.

Neuumsetzung von [Blitzbild für macOS](https://github.com/cmagnussen/blitzbild-app)
(Swift, MIT) mit eigenem Icon. Zielplattform ist zuerst Windows; der Code läuft
auch unter Linux und macOS.

## Installieren

Unter [Actions](https://github.com/robertzach/blitzbild-rust/actions) liegt bei
jedem Build ein Artefakt `Blitzbild-<Version>-windows-x64` mit

* `Blitzbild-<Version>-x64.msi` – Installer (Startmenü-Eintrag, Deinstallation über „Apps“)
* `blitzbild-<Version>-x64.exe` – dieselbe App ohne Installation
* `SHA256SUMS.txt`

Getaggte Versionen (`v0.1.0` …) erscheinen als Release-Entwurf.

Installer und EXE sind **nicht signiert**. Windows SmartScreen meldet deshalb beim
ersten Start „Der Computer wurde durch Windows geschützt“: auf **Weitere
Informationen** und dann **Trotzdem ausführen** klicken.

## Bedienung

| Taste | Befehl |
|---|---|
| Pfeiltasten | Bildcursor bewegen |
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
| K / N | Nach Ranking / Dateiname sortieren |
| L | KI-Sperre für das Bild |
| J | Buch und Buchziel |
| M / C | Variante markieren / Varianten vergleichen |
| E / F | Auswahl exportieren / Exportordner öffnen |
| Strg+O | Bildordner öffnen |
| Strg+K oder ? | Befehlspalette |
| Strg+0 / Strg+1 / Strg+2 … | Ohne KI / lokal bewerten / mit KI-Anbieter bewerten |

In der Buchreihenfolge (Auswahl, Ranking aus) lassen sich Bilder per Drag & Drop umsortieren.

Der Export legt im Bildordner `Fotobuch-Auswahl` an (bei Bedarf `… (2)` usw.),
kopiert die Originale als `0001 – Name.jpg` … und schreibt `Auswahl.tsv`.

## Formate

JPEG, PNG, TIFF, WebP, BMP, GIF sowie RAW (CR2, CR3, NEF, ARW, RAF, ORF, RW2, DNG
u. a.) über die eingebettete Vorschau. Die EXIF-Ausrichtung wird beachtet.

## Daten

| Was | Wo (Windows) |
|---|---|
| Auswahl, Bücher, KI-Sperre je Ordner | `%APPDATA%\Blitzbild\folders\<sha256(Ordnerpfad)>.json` |
| Einstellungen | `%APPDATA%\Blitzbild\settings.json` |
| Vorschau-Cache | `%LOCALAPPDATA%\Blitzbild\cache\thumbs\` |

Das JSON-Format der Ordnerdateien ist in `crates/core/src/state.rs` beschrieben.

## Aufbau

Cargo-Workspace nach dem Muster des ArtCraft Launchers, nur mit Crates von crates.io:

| Crate | Aufgabe |
|---|---|
| `crates/core` | Kernlogik ohne UI: Ordnerkatalog, Auswahl, Best Shot, Aussortieren mit Rückgängig, Bücher, KI-Sperre, Persistenz, Geometrie-Score, Ranking, Export, Befehle |
| `crates/imaging` | Bilder lesen (image, rawler), Verkleinern (fast_image_resize), Vorschau-Cache, JPEG, Kontaktbogen-Montage |
| `crates/platform` | Datenordner, Explorer, Ordnerdialog |
| `crates/ui` | Oberfläche mit egui/eframe auf wgpu (DirectX 12/Vulkan) |
| `apps/blitzbild` | Startprogramm, Icon |
| `packaging/windows` | WiX-Definition für den MSI-Installer |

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

## Stand

- [x] Phase 1–2: Gerüst, Kontaktbogen, Großansicht, Tastatur, Auswahl, Best Shot, Aussortieren, Overlays, Bücher, Export, Befehlspalette, MSI
- [ ] Phase 3: KI-Anbieter (OpenAI-kompatibel für LM Studio, Ollama, LiteLLM, OpenRouter, OpenAI; Anthropic nativ), Schlüssel im Windows-Anmeldeinformationsspeicher, Variantenvergleich
- [ ] Phase 4: Lokale Bewertung Stufe 1 (ONNX: YuNet, YOLOX, U²-Net, CLIP + LAION-Aesthetic; Schärfe, Belichtung, pHash)
- [ ] Phase 5: Stufe 2 (LLM-Feinbewertung der besten Bilder)

## Lizenz

MIT, siehe `LICENSE` und `THIRD_PARTY_NOTICES.md`.
