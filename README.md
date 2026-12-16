# PitWindow

**[English](#english) · [Deutsch](#deutsch)**

<a id="english"></a>

Passthrough masks for VR racing games with the Quest and Virtual Desktop.

PitWindow is an OpenXR API layer for Windows. It paints areas of your choice into the game image in a key color. Virtual Desktop's chroma key replaces this color with the Quest camera image, so you see the real world there: wheel, hands, button box.

![Desktop program with four masks for Le Mans Ultimate](docs/screenshots/en/overview.png)

- Masks as ellipse, rectangle, rounded rectangle, ring or a free shape from clicked points
- Adjust them in the headset with hotkeys while the game runs, or in the desktop program
- One profile per game, recognized by its `.exe`
- Direct3D 11 and 12, anchored to the room or to the seated position
- English and German, with the full guide built into the program

| Freeform from points | Built-in guide |
|---|---|
| ![Freeform editor](docs/screenshots/en/freeform.png) | ![Guide page](docs/screenshots/en/guide.png) |
| **Hotkeys for the headset** | **Key color and Virtual Desktop setup** |
| ![Hotkeys](docs/screenshots/en/hotkeys.png) | ![Key color](docs/screenshots/en/keycolor.png) |

### Quick start

1. Build and install PitWindow (see [Build and install](#build-and-install)), then open it from the Start menu. The top right must say "Layer active".
2. In the headset, open Virtual Desktop › *Streaming › VR Passthrough*, choose **Chroma Key** and set the color to **R 255, G 0, B 255** (magenta, the same as in PitWindow). If a thin fringe stays around the masks, raise similarity/smoothness slightly.
3. Start the game through Virtual Desktop (Wi-Fi or USB cable). Meta Quest Link has no chroma key, so PitWindow only works with Virtual Desktop.
4. In the car, press **Ctrl+Shift+E** to edit, look at your wheel and press **Ctrl+Shift+Space**. Move the mask with the arrow keys and PgUp/PgDn, tilt it with Alt+arrows, resize it with +/−. Press Ctrl+Shift+E again – everything is saved automatically.

### Hotkeys in the headset

All keys together with **Ctrl+Shift**:

| Key | Action | Key | Action |
|---|---|---|---|
| E | Edit mode on/off | Arrow keys | Move |
| P | Show/hide masks | PgUp / PgDn | Farther / closer |
| H | Help | Alt + arrows | Rotate |
| N | New mask in front of you | Alt + PgUp/PgDn | Roll |
| Space | Bring mask in front of you | + / − | Larger / smaller |
| Tab | Next mask | L / J, I / K | Wider/narrower, taller/lower |
| Del (2×) | Delete mask | F | Change shape |
| X | Mask on/off | T / G | Ring width / corners |
| D | Draw freeform start / done | Enter | Set point at the crosshair |
| Backspace | Remove last point | R | Smooth edges |

### Freeform masks

Choose "Freeform" for a mask and press *Draw shape* in the program: click to set points, click an edge to insert one, drag points, right-click to delete. In the headset: Ctrl+Shift+D starts drawing, aim the crosshair at each corner and press Ctrl+Shift+Enter, Ctrl+Shift+D finishes (at least 3 points).

### Good to know

- Overlapping masks form one larger passthrough area. The runtime allows at least 16 layers in total; the game uses one or two.
- Works with OpenXR games using Direct3D 11/12 (Le Mans Ultimate, Assetto Corsa EVO, Assetto Corsa Rally, …). Games running through SteamVR/OpenVR get no masks.
- Logs are in `%USERPROFILE%\PitWindow\logs`. Emergency off: environment variable `PITWINDOW_DISABLE=1`.

The full guide is in [GUIDE.md](GUIDE.md) (German: [ANLEITUNG.md](ANLEITUNG.md)) and on the *Guide* page inside the program.

### Project layout

| Folder | Content |
|---|---|
| `crates/pitwindow-core` | Settings, geometry, mask rasterization, languages |
| `crates/pitwindow-layer` | The OpenXR layer (`pitwindow_layer.dll`) |
| `crates/pitwindow` | Desktop program (GPUI) and `pitwindow-setup` |

The desktop program is written with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) (via [gpui-component](https://github.com/longbridge/gpui-component)), without a web view.

<a id="build-and-install"></a>

### Build and install

Requires Rust (stable, MSVC) on Windows.

```powershell
cargo build --release --workspace
.\install.ps1 -BuildDir .\target\release
```

`install.ps1` copies the files to `%USERPROFILE%\PitWindow\bin`, registers the layer for the current user and adds a Start menu shortcut.

Tests: `cargo test --workspace` (includes a test against a mock OpenXR runtime).

### License

PitWindow is released under the [MIT License](LICENSE). The icons are from [Lucide](https://lucide.dev) (ISC license, see `crates/pitwindow/assets/icons/LICENSE-LUCIDE`).

---

<a id="deutsch"></a>

## Deutsch

Passthrough-Masken für VR-Rennspiele mit der Quest und Virtual Desktop.

PitWindow ist ein OpenXR-API-Layer für Windows. Er zeichnet an frei festgelegten Stellen im Spielbild Flächen in einer Key-Farbe. Der Chroma Key von Virtual Desktop ersetzt diese Farbe durch das Kamerabild der Quest, sodass du dort die echte Umgebung siehst: Lenkrad, Hände, Button-Box.

![Desktop-Programm mit vier Masken für Le Mans Ultimate](docs/screenshots/de/overview.png)

- Masken als Ellipse, Rechteck, abgerundetes Rechteck, Ring oder freie Form aus angeklickten Punkten
- Einstellen im Headset per Tastenkürzel, während das Spiel läuft, oder im Desktop-Programm
- Profile pro Spiel, erkannt an der `.exe`
- Direct3D 11 und 12, raumfest oder an der Sitzposition verankert
- Deutsch und Englisch, mit der ganzen Anleitung direkt im Programm

| Freie Form aus Punkten | Anleitung im Programm |
|---|---|
| ![Freiform-Editor](docs/screenshots/de/freeform.png) | ![Seite Anleitung](docs/screenshots/de/guide.png) |
| **Tastenkürzel fürs Headset** | **Key-Farbe und Virtual-Desktop-Einstellung** |
| ![Tastenkürzel](docs/screenshots/de/hotkeys.png) | ![Key-Farbe](docs/screenshots/de/keycolor.png) |

### Schnellstart

1. PitWindow bauen und installieren (siehe unten) und aus dem Startmenü öffnen. Oben rechts muss „Layer aktiv“ stehen.
2. Im Headset Virtual Desktop › *Streaming › VR Passthrough* öffnen, **Chroma Key** wählen und die Farbe auf **R 255, G 0, B 255** stellen (Magenta, wie in PitWindow). Bleibt ein dünner Saum um die Masken, Ähnlichkeit/Glättung leicht erhöhen.
3. Spiel über Virtual Desktop starten (WLAN oder USB-Kabel). Meta Quest Link hat keinen Chroma Key, PitWindow geht also nur mit Virtual Desktop.
4. Im Auto **Strg+Umschalt+E** drücken, aufs Lenkrad schauen und **Strg+Umschalt+Leertaste** drücken. Mit Pfeiltasten und Bild↑/↓ verschieben, mit Alt+Pfeiltasten neigen, mit +/− die Größe ändern. Nochmal Strg+Umschalt+E – alles wird automatisch gespeichert.

### Tastenkürzel im Headset

Alle Tasten zusammen mit **Strg+Umschalt**:

| Taste | Wirkung | Taste | Wirkung |
|---|---|---|---|
| E | Bearbeiten an/aus | Pfeiltasten | Verschieben |
| P | Masken ein-/ausblenden | Bild↑ / Bild↓ | Weiter weg / näher |
| H | Hilfe | Alt + Pfeiltasten | Drehen |
| N | Neue Maske vor dir | Alt + Bild↑/↓ | Rollen |
| Leertaste | Maske vor dich holen | + / − | Größer / kleiner |
| Tab | Nächste Maske | L / J, I / K | Breiter/schmaler, höher/niedriger |
| Entf (2×) | Maske löschen | F | Form wechseln |
| X | Maske an/aus | T / G | Ringbreite / Ecken |
| D | Freiform zeichnen / fertig | Enter | Punkt am Fadenkreuz setzen |
| Rücktaste | Letzten Punkt entfernen | R | Kanten glätten |

### Freiform-Masken

Im Programm bei der Maske „Freiform“ wählen und *Form zeichnen* drücken: Klick setzt einen Punkt, Klick auf eine Kante fügt einen ein, Punkte lassen sich ziehen, Rechtsklick löscht. Im Headset: Strg+Umschalt+D startet das Zeichnen, Fadenkreuz auf jede Ecke richten und Strg+Umschalt+Enter drücken, Strg+Umschalt+D schließt ab (mindestens 3 Punkte).

### Wichtig zu wissen

- Überlappende Masken ergeben eine größere Passthrough-Fläche. Die Runtime erlaubt insgesamt mindestens 16 Ebenen, das Spiel braucht davon ein bis zwei.
- Läuft mit OpenXR-Spielen mit Direct3D 11/12 (Le Mans Ultimate, Assetto Corsa EVO, Assetto Corsa Rally, …). Spiele über SteamVR/OpenVR bekommen keine Masken.
- Protokolle liegen in `%USERPROFILE%\PitWindow\logs`. Notabschaltung: Umgebungsvariable `PITWINDOW_DISABLE=1`.

Die ausführliche Anleitung steht in [ANLEITUNG.md](ANLEITUNG.md) (englisch: [GUIDE.md](GUIDE.md)) und auf der Seite *Anleitung* im Programm.

### Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/pitwindow-core` | Einstellungen, Geometrie, Rasterung der Masken, Sprachen |
| `crates/pitwindow-layer` | der OpenXR-Layer (`pitwindow_layer.dll`) |
| `crates/pitwindow` | Desktop-Programm (GPUI) und `pitwindow-setup` |

### Bauen und installieren

Voraussetzung: Rust (stable, MSVC) unter Windows.

```powershell
cargo build --release --workspace
.\install.ps1 -BuildDir .\target\release
```

`install.ps1` kopiert die Dateien nach `%USERPROFILE%\PitWindow\bin`, trägt den Layer für den aktuellen Benutzer ein und legt eine Startmenü-Verknüpfung an.

Tests: `cargo test --workspace` (enthält einen Test gegen eine nachgebaute OpenXR-Runtime).

### Lizenz

PitWindow steht unter der [MIT-Lizenz](LICENSE). Die Icons stammen von [Lucide](https://lucide.dev) (ISC-Lizenz, siehe `crates/pitwindow/assets/icons/LICENSE-LUCIDE`).
