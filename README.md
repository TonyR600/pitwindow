# PitWindow

Passthrough-Masken für VR-Rennspiele mit der Quest und Virtual Desktop.

PitWindow ist ein OpenXR-API-Layer für Windows. Er zeichnet an frei festgelegten Stellen im Spielbild Flächen in einer Key-Farbe. Der Chroma Key von Virtual Desktop ersetzt diese Farbe durch das Kamerabild der Quest, sodass du dort die echte Umgebung siehst: Lenkrad, Hände, Button-Box.

- Masken als Ellipse, Rechteck, abgerundetes Rechteck, Ring oder freie Form aus angeklickten Punkten
- Einstellen im Headset per Tastenkürzel, während das Spiel läuft, oder im Desktop-Programm
- Profile pro Spiel, erkannt an der `.exe`
- Direct3D 11 und 12, raumfest oder an der Sitzposition verankert

Die ausführliche Anleitung steht in [ANLEITUNG.md](ANLEITUNG.md).

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/pitwindow-core` | Einstellungen, Geometrie, Rasterung der Masken |
| `crates/pitwindow-layer` | der OpenXR-Layer (`pitwindow_layer.dll`) |
| `crates/pitwindow` | Desktop-Programm (GPUI) und `pitwindow-setup` |

## Bauen und installieren

Voraussetzung: Rust (stable, MSVC) unter Windows.

```powershell
cargo build --release --workspace
.\install.ps1 -BuildDir .\target\release
```

`install.ps1` kopiert die Dateien nach `%USERPROFILE%\PitWindow\bin`, trägt den Layer für den aktuellen Benutzer ein und legt eine Startmenü-Verknüpfung an.

Tests: `cargo test --workspace` (enthält einen Test gegen eine nachgebaute OpenXR-Runtime).

## Lizenzen

Die Icons stammen von [Lucide](https://lucide.dev) (ISC-Lizenz, siehe `crates/pitwindow/assets/icons/LICENSE-LUCIDE`).
