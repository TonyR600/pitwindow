# PitWindow – Passthrough-Masken für Virtual Desktop

PitWindow lässt dich in VR-Rennspielen an festgelegten Stellen die echte Umgebung sehen, zum Beispiel Lenkrad, Hände oder Button-Box.

**So funktioniert es:** PitWindow legt im Spielbild an den gewünschten Stellen Flächen in einer Key-Farbe (Standard: Magenta). Virtual Desktop ersetzt genau diese Farbe durch das Kamerabild der Quest 3.

Dieselbe Anleitung steckt auch im Programm (*Anleitung* in der Seitenleiste), auf Deutsch und Englisch. English version: [GUIDE.md](GUIDE.md).

![PitWindow-Programm mit Masken für Lenkrad, Button-Box, Schaltknauf und Handbremse](docs/screenshots/de/overview.png)

## Einmalig einrichten

1. **Virtual Desktop** am PC (Streamer) und auf der Quest öffnen, dann im Headset *Streaming › VR Passthrough* aufrufen:
   - Passthrough-Modus auf **Chroma Key** stellen.
   - Farbe **R 255, G 0, B 255** einstellen (Magenta), also dieselbe Farbe wie im PitWindow-Programm.
   - Falls am Rand der Masken ein dünner farbiger Saum bleibt, die Toleranz (Similarity/Smoothness) leicht erhöhen.
   - Die Farbe steht im Programm unter *Key-Farbe & Technik*:

   ![Seite Key-Farbe & Technik](docs/screenshots/de/keycolor.png)
2. **PitWindow** aus dem Startmenü öffnen. Oben rechts muss „Layer aktiv“ stehen. Falls nicht, links unten *System* öffnen und auf *Installieren* drücken.
3. Spiel wie gewohnt über Virtual Desktop starten (bei LMU, ACE und AC Rally auch über den Sim-QVFR-Launcher).

**Sprache:** PitWindow richtet sich nach der Anzeigesprache von Windows. Umschalten geht oben in der Titelleiste mit *EN | DE* oder unter *Key-Farbe & Technik › Sprache*. Die Texte im Headset wechseln mit.

## Masken einstellen

Am einfachsten geht das **im Headset**, während das Spiel läuft. Alle Tasten werden zusammen mit **Strg+Umschalt** gedrückt. Im Programm stehen sie unter *Tastenkürzel*:

![Seite Tastenkürzel](docs/screenshots/de/hotkeys.png)

**Allgemein**

| Taste | Wirkung |
|---|---|
| E | Bearbeiten an/aus (speichert automatisch) |
| P | Masken ein-/ausblenden |
| H | Hilfe anzeigen |

**Masken auswählen und anlegen**

| Taste | Wirkung |
|---|---|
| N | neue Maske direkt vor dir |
| Leertaste | gewählte Maske vor deinen Kopf holen |
| Tab | nächste Maske wählen (gelber Rand) |
| Entf (2×) | Maske löschen |

**Lage und Drehung**

| Taste | Wirkung |
|---|---|
| Pfeiltasten | verschieben |
| Bild auf / Bild ab | weiter weg / näher |
| Alt + Pfeiltasten | drehen (gieren/neigen) |
| Alt + Bild auf/ab | rollen |

**Größe und Form**

| Taste | Wirkung |
|---|---|
| + / − | größer / kleiner |
| L / J | breiter / schmaler |
| I / K | höher / niedriger |
| F | Form wechseln (Ellipse, Rechteck, abgerundet, Ring, Freiform) |
| T / G | Ringbreite bzw. Eckenrundung |
| X | Maske an/aus |

**Freiform zeichnen** (Punkt für Punkt, siehe unten)

| Taste | Wirkung |
|---|---|
| D | Zeichnen starten / fertig |
| Enter | Punkt dort setzen, wo das Fadenkreuz hinzeigt |
| Rücktaste | letzten Punkt entfernen |
| R | Kanten glätten an/aus |

**Typischer Ablauf:**

1. Ins Auto setzen und Strg+Umschalt+E drücken.
2. Auf das Lenkrad schauen und Strg+Umschalt+Leertaste drücken.
3. Mit den Pfeiltasten und Bild auf/ab die Maske genau auf das Lenkrad setzen.
4. Mit Alt+Pfeiltasten die Neigung des Lenkrads nachbilden.
5. Mit +/− die Größe anpassen.
6. Mit Strg+Umschalt+E beenden.

## Freie Form: Punkte anklicken

Statt Ellipse oder Rechteck kannst du die Umrisse selbst festlegen, zum Beispiel für Lenkrad und Button-Box in einem Stück oder für eine schräge Schaltkulisse.

**Im Headset:**

1. Mit Strg+Umschalt+E bearbeiten, mit Tab die Maske wählen (oder mit N eine neue anlegen und mit Leertaste vor den Kopf holen).
2. **Strg+Umschalt+D** drücken. Rund um die Maske erscheint eine große Zeichenfläche, durch die du die echte Umgebung siehst, dazu ein Fadenkreuz in der Blickmitte.
3. Kopf so drehen, dass das Fadenkreuz auf einer Ecke des Bereichs liegt, dann **Strg+Umschalt+Enter**. Reihum alle Ecken setzen; der erste Punkt ist gelb.
4. Mit **Strg+Umschalt+D** abschließen. Es braucht mindestens 3 Punkte; die Maske wird danach eng um die Form gelegt.
5. **Strg+Umschalt+R** rundet die Kanten weich ab.

**Im Desktop-Programm:** Bei der Maske die Form „Freiform“ wählen und *Form zeichnen* drücken.

![Freiform-Editor mit der Maske für den Schaltknauf](docs/screenshots/de/freeform.png)

- Klick ins Bild setzt einen Punkt, ein Klick auf eine Kante fügt dort einen ein.
- Punkte lassen sich ziehen, Rechtsklick löscht einen.
- *Neu zeichnen* fängt leer an, *Zentrieren* legt die Maske wieder mittig um die Form, *Fertig* schließt den Editor.
- Wählst du „Freiform“ bei einer Ellipse oder einem Rechteck, wird deren Umriss als Startpunkt übernommen.

## Mehrere Masken

Jede Maske ist eine eigene Fläche im Spielbild. Überlappen sich Masken, ergibt das einfach eine größere Passthrough-Fläche, weil beide in derselben Key-Farbe gezeichnet werden. Wie viele Masken gleichzeitig gehen, legt die VR-Runtime fest: insgesamt mindestens 16 Ebenen, von denen das Spiel selbst ein bis zwei braucht. In der Praxis reichen also gut ein Dutzend Masken pro Spiel.

## Desktop-Programm

Im **Desktop-Programm** lassen sich alle Werte auch per Zahl ändern, Spiele hinzufügen und die Key-Farbe wählen. Änderungen werden automatisch gespeichert und gelten sofort, auch im laufenden Spiel.

- **Vorschau:** zeigt alle Masken des Spiels von vorne. Eine Maske anklicken und ziehen verschiebt sie, das Mausrad über einer Maske ändert die Größe.
- **Zahlenfelder:** nach links/rechts ziehen, Mausrad drehen oder −/+ klicken. Mit gedrückter Umschalttaste geht es feiner.
- **Löschen** (Spiel oder Maske) braucht einen zweiten Klick zur Bestätigung.
- Spiele erkennt PitWindow am Namen der `.exe`.
- Ein Spiel, das schon einmal in VR lief, erscheint links unter „Schon mit VR gestartet“ und lässt sich dort mit einem Klick hinzufügen.
- Drückst du im Spiel Strg+Umschalt+N, wird automatisch ein Profil angelegt.

## Wichtig zu wissen

- **Nur mit Virtual Desktop.** Mit Meta Quest Link gibt es keinen Chroma Key, die Masken wären dort einfach magentafarbene Flächen. Bei Link also mit Strg+Umschalt+P ausblenden oder das Spiel im Programm ausschalten.
- **Kabel:** Virtual Desktop kann im Beta-Zweig auch per USB-Kabel streamen, der Passthrough funktioniert dort genauso.
- **Spiele:** Funktioniert mit allen OpenXR-Spielen mit Direct3D 11 oder 12 (LMU, ACE, AC Rally, …). Spiele, die SteamVR/OpenVR nutzen, laufen nicht über OpenXR und bekommen keine Masken.
- **Verankerung:** Standard ist „Raumfest“. Dann bleiben die Masken am Lenkrad, auch wenn du im Spiel die Ansicht neu zentrierst.
- **Sim-QVFR:** Beide Werkzeuge hängen sich in OpenXR ein und sollten zusammen laufen. Getestet ist das Zusammenspiel noch nicht. Bei Problemen PitWindow für das Spiel ausschalten.

## Wenn etwas nicht geht

- **Protokolle:** `%USERPROFILE%\PitWindow\logs\<Spiel>.log`, im Programm über *Protokolle öffnen*.
  - Steht dort „Sitzung bereit“, ist PitWindow im Spiel aktiv.
  - Fehlt die Datei, wurde der Layer nicht geladen. Das Spiel nutzt dann vermutlich kein OpenXR.
- **Notabschaltung für ein Spiel:** die Umgebungsvariable `PITWINDOW_DISABLE=1` setzen, oder das Spiel im Programm ausschalten.
- **Ganz entfernen:** im Programm unter *System* zweimal *Austragen* drücken, dann den Ordner `%USERPROFILE%\PitWindow` löschen.

## Dateien

| Was | Wo |
|---|---|
| Programm, Layer, Manifest | `%USERPROFILE%\PitWindow\bin\` |
| Einstellungen | `%USERPROFILE%\PitWindow\config.toml` |
| Registrierung | `HKCU\Software\Khronos\OpenXR\1\ApiLayers\Implicit` |
