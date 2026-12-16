//! Built-in guide page (English and German), so nobody has to open a file.

use gpui_kit::*;
use pitwindow_core::lang::Lang;

use super::style::icons as ic;
use super::style::*;

fn para(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(c(MUTED)).child(text.into())
}

fn numbered(n: usize, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .gap_3()
        .items_start()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size_6()
                .rounded_full()
                .bg(ca(ACCENT, 0.18))
                .text_color(c(0xf0abfc))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(n.to_string()),
        )
        .child(div().flex_1().min_w(px(0.0)).pt_0p5().text_sm().text_color(c(TEXT)).child(text.into()))
}

fn bullet(title: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .gap_3()
        .items_start()
        .child(div().flex_none().mt_2().size_1p5().rounded_full().bg(c(ACCENT)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_sm()
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c(TEXT)).child(title.into()))
                .child(div().text_color(c(MUTED)).child(text.into())),
        )
}

fn section(title: &'static str, icon_data: &'static [u8], rows: Vec<Div>) -> Div {
    card().child(card_header(title, icon_data)).child(div().flex().flex_col().gap_3().px_4().pb_5().children(rows))
}

fn sub(title: &'static str) -> Div {
    div().pt_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(SUBTLE)).child(title.to_uppercase())
}

/// The page content. `key` is the current key color.
pub fn content(l: Lang, key: [u8; 3]) -> Div {
    let [r, g, b] = key;
    let how = div()
        .flex()
        .items_center()
        .gap_4()
        .p_5()
        .rounded_xl()
        .bg(ca(ACCENT, 0.07))
        .border_1()
        .border_color(ca(ACCENT, 0.25))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size_12()
                .rounded_xl()
                .bg(accent_gradient())
                .child(icon(ic::SCAN, 0xffffff).size_6()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(l.t("How it works", "So funktioniert es")))
                .child(para(l.t(
                    format!(
                        "PitWindow paints the areas you choose into the game image in a key color (now R {r} G {g} B {b}). \
                         Virtual Desktop's chroma key replaces exactly this color with the Quest 3 camera image – so you see your real wheel, hands or button box there."
                    ),
                    format!(
                        "PitWindow malt die gewählten Bereiche in einer Key-Farbe ins Spielbild (gerade R {r} G {g} B {b}). \
                         Der Chroma Key von Virtual Desktop ersetzt genau diese Farbe durch das Kamerabild der Quest 3 – dort siehst du dann dein echtes Lenkrad, deine Hände oder die Button-Box."
                    ),
                ))),
        );

    let setup = section(
        l.t("Set up once", "Einmalig einrichten"),
        ic::SETTINGS,
        vec![
            numbered(1, l.t(
                format!("In the headset, open Virtual Desktop › Settings › Streaming › VR Passthrough, choose Chroma Key and set the color to R {r} G {g} B {b}."),
                format!("Im Headset Virtual Desktop › Einstellungen › Streaming › VR Passthrough öffnen, Chroma Key wählen und die Farbe auf R {r} G {g} B {b} stellen."),
            )),
            numbered(2, l.t(
                "If a thin colored fringe stays around the masks, raise similarity/smoothness slightly. Keep them low otherwise.",
                "Bleibt am Rand der Masken ein dünner farbiger Saum, Ähnlichkeit/Glättung leicht erhöhen. Sonst klein halten.",
            )),
            numbered(3, l.t(
                "Check the top right of this window: it must say \"Layer active\". If not, open System and press Install.",
                "Oben rechts in diesem Fenster muss „Layer aktiv“ stehen. Falls nicht, unter System auf Installieren drücken.",
            )),
            numbered(4, l.t(
                "Start the game through Virtual Desktop (Wi-Fi or USB cable). With LMU, ACE and AC Rally the Sim-QVFR launcher works too.",
                "Spiel über Virtual Desktop starten (WLAN oder USB-Kabel). Bei LMU, ACE und AC Rally geht auch der Sim-QVFR-Launcher.",
            )),
        ],
    );

    let headset = section(
        l.t("Place masks in the headset", "Masken im Headset einstellen"),
        ic::KEYBOARD,
        vec![
            para(l.t(
                "The easiest way is while the game is running. All keys are pressed together with Ctrl+Shift; the full list is on the Hotkeys page.",
                "Am einfachsten geht das, während das Spiel läuft. Alle Tasten werden zusammen mit Strg+Umschalt gedrückt; die ganze Liste steht auf der Seite Tastenkürzel.",
            )),
            numbered(1, l.t("Sit in the car and press Ctrl+Shift+E (edit mode).", "Ins Auto setzen und Strg+Umschalt+E drücken (Bearbeiten).")),
            numbered(2, l.t(
                "Look at the wheel and press Ctrl+Shift+Space – the mask jumps in front of you.",
                "Aufs Lenkrad schauen und Strg+Umschalt+Leertaste drücken – die Maske springt vor dich.",
            )),
            numbered(3, l.t(
                "Arrow keys move it, PgUp/PgDn move it farther or closer.",
                "Pfeiltasten verschieben sie, Bild↑/↓ schieben sie weiter weg oder näher.",
            )),
            numbered(4, l.t("Alt+arrows tilt it like your wheel, +/− change the size.", "Alt+Pfeiltasten neigen sie wie dein Lenkrad, +/− ändern die Größe.")),
            numbered(5, l.t(
                "Ctrl+Shift+N adds another mask, Tab switches between masks, F changes the shape.",
                "Strg+Umschalt+N legt eine weitere Maske an, Tab wechselt zwischen Masken, F ändert die Form.",
            )),
            numbered(6, l.t("Ctrl+Shift+E again – done. Everything is saved automatically.", "Nochmal Strg+Umschalt+E – fertig. Alles wird automatisch gespeichert.")),
        ],
    );

    let freeform = section(
        l.t("Freeform masks from points", "Freiform-Masken aus Punkten"),
        ic::PEN,
        vec![
            para(l.t(
                "Instead of an ellipse or rectangle you can click the outline yourself – e.g. wheel and button box in one piece, or a slanted shifter gate.",
                "Statt Ellipse oder Rechteck kannst du den Umriss selbst anklicken – etwa Lenkrad und Button-Box in einem Stück oder eine schräge Schaltkulisse.",
            )),
            sub(l.t("In the headset", "Im Headset")),
            numbered(1, l.t(
                "Select the mask (Tab) and press Ctrl+Shift+D. A large see-through drawing area and a crosshair appear.",
                "Maske wählen (Tab) und Strg+Umschalt+D drücken. Eine große durchsichtige Zeichenfläche und ein Fadenkreuz erscheinen.",
            )),
            numbered(2, l.t(
                "Turn your head until the crosshair sits on a corner, press Ctrl+Shift+Enter. Go round the outline; the first point is yellow.",
                "Kopf drehen, bis das Fadenkreuz auf einer Ecke liegt, Strg+Umschalt+Enter drücken. Reihum den Umriss abgehen; der erste Punkt ist gelb.",
            )),
            numbered(3, l.t(
                "Backspace removes the last point, R smooths the edges. Ctrl+Shift+D finishes (at least 3 points).",
                "Rücktaste entfernt den letzten Punkt, R glättet die Kanten. Strg+Umschalt+D schließt ab (mindestens 3 Punkte).",
            )),
            sub(l.t("In this program", "In diesem Programm")),
            numbered(1, l.t(
                "Select the mask, choose the shape Freeform and press Draw shape.",
                "Maske auswählen, Form Freiform wählen und Form zeichnen drücken.",
            )),
            numbered(2, l.t(
                "Click sets a point, a click on an edge inserts one. Drag points to move them, right-click deletes one, the wheel zooms.",
                "Klick setzt einen Punkt, ein Klick auf eine Kante fügt einen ein. Punkte ziehen verschiebt sie, Rechtsklick löscht, das Mausrad zoomt.",
            )),
            numbered(3, l.t(
                "Redraw starts empty, Center puts the mask back around the shape, Done closes the editor.",
                "Neu zeichnen fängt leer an, Zentrieren legt die Maske wieder um die Form, Fertig schließt den Editor.",
            )),
        ],
    );

    let program = section(
        l.t("Using this program", "Dieses Programm benutzen"),
        ic::MONITOR,
        vec![
            bullet(
                l.t("Games", "Spiele"),
                l.t(
                    "Each game has its own masks and is recognised by its .exe. Games that already ran in VR show up in the sidebar and can be added with one click.",
                    "Jedes Spiel hat eigene Masken und wird an seiner .exe erkannt. Spiele, die schon in VR liefen, erscheinen links und lassen sich mit einem Klick hinzufügen.",
                ),
            ),
            bullet(
                l.t("Preview", "Vorschau"),
                l.t(
                    "Shows all masks from the front. Drag a mask to move it, turn the mouse wheel over it to resize.",
                    "Zeigt alle Masken von vorne. Maske ziehen verschiebt sie, Mausrad darüber ändert die Größe.",
                ),
            ),
            bullet(
                l.t("Number fields", "Zahlenfelder"),
                l.t(
                    "Drag left/right, turn the wheel or click −/+. Hold Shift for finer steps.",
                    "Nach links/rechts ziehen, Mausrad drehen oder −/+ klicken. Mit Umschalt geht es feiner.",
                ),
            ),
            bullet(
                l.t("Anchoring", "Verankerung"),
                l.t(
                    "Room-fixed (default) keeps masks on the wheel even when you recenter in the game. Seated moves them along when recentering.",
                    "Raumfest (Standard) lässt die Masken am Lenkrad, auch wenn du im Spiel neu zentrierst. Sitzposition wandert beim Zentrieren mit.",
                ),
            ),
            bullet(
                l.t("Several masks", "Mehrere Masken"),
                l.t(
                    "Overlapping masks simply form one larger passthrough area. The VR runtime allows at least 16 layers in total, the game uses one or two of them.",
                    "Überlappende Masken ergeben einfach eine größere Passthrough-Fläche. Die VR-Runtime erlaubt insgesamt mindestens 16 Ebenen, das Spiel braucht davon ein bis zwei.",
                ),
            ),
            bullet(
                l.t("Saving", "Speichern"),
                l.t(
                    "Everything is saved automatically and applies immediately, even in a running game.",
                    "Alles wird automatisch gespeichert und gilt sofort, auch im laufenden Spiel.",
                ),
            ),
        ],
    );

    let notes = section(
        l.t("Good to know", "Wichtig zu wissen"),
        ic::INFO,
        vec![
            bullet(
                l.t("Virtual Desktop only", "Nur mit Virtual Desktop"),
                l.t(
                    "Meta Quest Link has no chroma key – the masks would just be colored areas. Hide them with Ctrl+Shift+P or switch the game off here.",
                    "Meta Quest Link hat keinen Chroma Key – die Masken wären nur farbige Flächen. Dann mit Strg+Umschalt+P ausblenden oder das Spiel hier ausschalten.",
                ),
            ),
            bullet(
                l.t("Games", "Spiele"),
                l.t(
                    "Works with OpenXR games using Direct3D 11 or 12 (LMU, ACE, AC Rally, …). Games running through SteamVR/OpenVR get no masks.",
                    "Läuft mit OpenXR-Spielen mit Direct3D 11 oder 12 (LMU, ACE, AC Rally, …). Spiele über SteamVR/OpenVR bekommen keine Masken.",
                ),
            ),
            bullet(
                l.t("Something does not work?", "Etwas geht nicht?"),
                l.t(
                    "System › Open logs. \"Sitzung bereit\" (session ready) in a game's log means PitWindow is active there. No log file means the game did not load the layer (probably no OpenXR). \
                     Emergency off: set the environment variable PITWINDOW_DISABLE=1.",
                    "System › Protokolle öffnen. Steht im Protokoll eines Spiels „Sitzung bereit“, ist PitWindow dort aktiv. Fehlt die Datei, hat das Spiel den Layer nicht geladen (vermutlich kein OpenXR). \
                     Notabschaltung: Umgebungsvariable PITWINDOW_DISABLE=1 setzen.",
                ),
            ),
            bullet(
                l.t("Remove completely", "Ganz entfernen"),
                l.t(
                    "System › press Unregister twice, then delete the folder %USERPROFILE%\\PitWindow.",
                    "System › zweimal Austragen drücken, dann den Ordner %USERPROFILE%\\PitWindow löschen.",
                ),
            ),
        ],
    );

    div().flex().flex_col().gap_4().child(how).child(setup).child(headset).child(freeform).child(program).child(notes)
}
