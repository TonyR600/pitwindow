//! Bearbeiten im Headset: Tastenkuerzel (alle mit Strg+Umschalt) und die
//! Textanzeige. Reine Logik ohne Grafik, damit sie sich testen laesst.

use std::time::{Duration, Instant};

use pitwindow_core::config::{Config, GameProfile, MAX_POINTS, Mask, Shape, wrap_degrees};
use pitwindow_core::lang::Lang;
use pitwindow_core::math::{Quat, Vec3, gaze_on_plane, mask_axes, place_in_front};
use pitwindow_core::text::Line;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    ToggleEdit,
    ToggleVisible,
    ToggleHelp,
    Next,
    New,
    Delete,
    Snap,
    /// In Schritten: rechts, oben, zum Betrachter hin.
    Move(f32, f32, f32),
    /// In Schritten: Gieren, Neigen, Rollen.
    Rotate(f32, f32, f32),
    /// In Schritten: Breite, Hoehe.
    Size(f32, f32),
    CycleShape,
    Param(f32),
    ToggleEnabled,
    /// Freiform zeichnen an/aus.
    Draw,
    AddPoint,
    RemovePoint,
    ToggleSmooth,
}

impl Action {
    fn edit_only(self) -> bool {
        !matches!(self, Action::ToggleEdit | Action::ToggleVisible | Action::ToggleHelp)
    }
}

pub mod vk {
    pub const BACK: u8 = 0x08;
    pub const RETURN: u8 = 0x0D;
    pub const SHIFT: u8 = 0x10;
    pub const CONTROL: u8 = 0x11;
    pub const ALT: u8 = 0x12;
    pub const TAB: u8 = 0x09;
    pub const SPACE: u8 = 0x20;
    pub const PRIOR: u8 = 0x21;
    pub const NEXT: u8 = 0x22;
    pub const LEFT: u8 = 0x25;
    pub const UP: u8 = 0x26;
    pub const RIGHT: u8 = 0x27;
    pub const DOWN: u8 = 0x28;
    pub const DELETE: u8 = 0x2E;
    pub const ADD: u8 = 0x6B;
    pub const SUBTRACT: u8 = 0x6D;
    pub const OEM_PLUS: u8 = 0xBB;
    pub const OEM_MINUS: u8 = 0xBD;
}

/// (Taste, wiederholt sich beim Halten)
const BINDINGS: &[(u8, bool)] = &[
    (b'E', false),
    (b'P', false),
    (b'H', false),
    (vk::TAB, false),
    (b'N', false),
    (vk::DELETE, false),
    (vk::SPACE, false),
    (vk::LEFT, true),
    (vk::RIGHT, true),
    (vk::UP, true),
    (vk::DOWN, true),
    (vk::PRIOR, true),
    (vk::NEXT, true),
    (vk::ADD, true),
    (vk::OEM_PLUS, true),
    (vk::SUBTRACT, true),
    (vk::OEM_MINUS, true),
    (b'L', true),
    (b'J', true),
    (b'I', true),
    (b'K', true),
    (b'F', false),
    (b'T', true),
    (b'G', true),
    (b'X', false),
    (b'D', false),
    (vk::RETURN, false),
    (vk::BACK, true),
    (b'R', false),
];

fn map_key(key: u8, alt: bool) -> Option<Action> {
    use Action::*;
    Some(match key {
        b'E' => ToggleEdit,
        b'P' => ToggleVisible,
        b'H' => ToggleHelp,
        vk::TAB => Next,
        b'N' => New,
        vk::DELETE => Delete,
        vk::SPACE => Snap,
        vk::LEFT if alt => Rotate(1.0, 0.0, 0.0),
        vk::RIGHT if alt => Rotate(-1.0, 0.0, 0.0),
        vk::UP if alt => Rotate(0.0, 1.0, 0.0),
        vk::DOWN if alt => Rotate(0.0, -1.0, 0.0),
        vk::PRIOR if alt => Rotate(0.0, 0.0, 1.0),
        vk::NEXT if alt => Rotate(0.0, 0.0, -1.0),
        vk::LEFT => Move(-1.0, 0.0, 0.0),
        vk::RIGHT => Move(1.0, 0.0, 0.0),
        vk::UP => Move(0.0, 1.0, 0.0),
        vk::DOWN => Move(0.0, -1.0, 0.0),
        vk::PRIOR => Move(0.0, 0.0, -1.0),
        vk::NEXT => Move(0.0, 0.0, 1.0),
        vk::ADD | vk::OEM_PLUS => Size(1.0, 1.0),
        vk::SUBTRACT | vk::OEM_MINUS => Size(-1.0, -1.0),
        b'L' => Size(1.0, 0.0),
        b'J' => Size(-1.0, 0.0),
        b'I' => Size(0.0, 1.0),
        b'K' => Size(0.0, -1.0),
        b'F' => CycleShape,
        b'T' => Param(1.0),
        b'G' => Param(-1.0),
        b'X' => ToggleEnabled,
        b'D' => Draw,
        vk::RETURN => AddPoint,
        vk::BACK => RemovePoint,
        b'R' => ToggleSmooth,
        _ => return None,
    })
}

const REPEAT_DELAY: Duration = Duration::from_millis(300);
const REPEAT_RATE: Duration = Duration::from_millis(40);

pub struct Keyboard {
    down: [bool; 256],
    next_repeat: [Option<Instant>; 256],
}

impl Default for Keyboard {
    fn default() -> Self {
        Keyboard { down: [false; 256], next_repeat: [None; 256] }
    }
}

impl Keyboard {
    pub fn poll(&mut self, now: Instant, is_down: impl Fn(u8) -> bool) -> Vec<Action> {
        let mods = is_down(vk::CONTROL) && is_down(vk::SHIFT);
        let alt = is_down(vk::ALT);
        let mut out = Vec::new();
        for &(key, repeat) in BINDINGS {
            let k = key as usize;
            let d = mods && is_down(key);
            let fire = if d && !self.down[k] {
                self.next_repeat[k] = repeat.then(|| now + REPEAT_DELAY);
                true
            } else if d && repeat && self.next_repeat[k].is_some_and(|t| t <= now) {
                self.next_repeat[k] = Some(now + REPEAT_RATE);
                true
            } else {
                false
            };
            if !d {
                self.next_repeat[k] = None;
            }
            self.down[k] = d;
            if fire {
                if let Some(a) = map_key(key, alt) {
                    out.push(a);
                }
            }
        }
        out
    }
}

pub fn real_key_down(key: u8) -> bool {
    unsafe { (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key as i32) as u16 & 0x8000) != 0 }
}

/// Freiform-Zeichnen im Headset: eine grosse Flaeche in der Ebene der
/// gewaehlten Maske, auf die mit dem Blick Punkte gesetzt werden.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// Punkte in Metern relativ zur Mitte der Maske.
    pub points: Vec<[f32; 2]>,
    /// Groesse der Zeichenflaeche in Metern.
    pub canvas: [f32; 2],
}

pub struct EditState {
    pub editing: bool,
    pub visible: bool,
    pub help: bool,
    pub selected: usize,
    pub delete_armed: Option<Instant>,
    pub message: Option<(String, Instant)>,
    pub draw: Option<Draw>,
}

impl Default for EditState {
    fn default() -> Self {
        EditState { editing: false, visible: true, help: false, selected: 0, delete_armed: None, message: None, draw: None }
    }
}

/// Wo das Fadenkreuz die Zeichenflaeche trifft (Punkt auf der Flaeche, Entfernung).
pub fn gaze(st: &EditState, cfg: &Config, profile: Option<usize>, head: Option<&Head>) -> Option<([f32; 2], f32)> {
    st.draw.as_ref()?;
    let m = cfg.games.get(profile?)?.masks.get(st.selected)?;
    let h = head?;
    gaze_on_plane(h.pos, h.rot, m.position, m.rotation)
}

fn finish_draw(st: &mut EditState, cfg: &mut Config, profile: Option<usize>, now: Instant) -> bool {
    let l = cfg.lang();
    let Some(d) = st.draw.take() else { return false };
    let Some(m) = profile.and_then(|pi| cfg.games.get_mut(pi)).and_then(|g| g.masks.get_mut(st.selected)) else {
        return false;
    };
    if m.set_polygon_local(&d.points, true) {
        let n = d.points.len();
        st.toast(l.t(format!("Freeform applied ({n} points)"), format!("Freiform übernommen ({n} Punkte)")), now, 3);
        true
    } else {
        st.toast(l.t("Drawing cancelled – at least 3 points are needed", "Zeichnen abgebrochen – es braucht mindestens 3 Punkte"), now, 3);
        false
    }
}

impl EditState {
    pub fn toast(&mut self, text: impl Into<String>, now: Instant, secs: u64) {
        self.message = Some((text.into(), now + Duration::from_secs(secs)));
    }
}

pub struct Head {
    pub pos: Vec3,
    pub rot: Quat,
}

fn exe_stem(exe: &str) -> String {
    let lower = exe.to_ascii_lowercase();
    if lower.ends_with(".exe") { exe[..exe.len() - 4].to_string() } else { exe.to_string() }
}

/// Fuehrt eine Aktion aus. Rueckgabe: Einstellungen wurden geaendert.
pub fn apply(
    action: Action,
    st: &mut EditState,
    cfg: &mut Config,
    profile: &mut Option<usize>,
    exe: &str,
    head: Option<&Head>,
    now: Instant,
) -> bool {
    let l = cfg.lang();
    match action {
        Action::ToggleEdit => {
            let changed = if st.draw.is_some() { finish_draw(st, cfg, *profile, now) } else { false };
            st.editing = !st.editing;
            st.help = false;
            st.delete_armed = None;
            if st.editing {
                st.visible = true;
            } else if !changed {
                st.toast(l.t("Editing finished – saved", "Bearbeiten beendet – gespeichert"), now, 2);
            }
            return changed;
        }
        Action::ToggleVisible => {
            st.visible = !st.visible;
            let text = match (st.visible, l) {
                (true, Lang::En) => "Passthrough masks on",
                (false, Lang::En) => "Passthrough masks off",
                (true, Lang::De) => "Passthrough-Masken an",
                (false, Lang::De) => "Passthrough-Masken aus",
            };
            st.toast(text, now, 2);
            return false;
        }
        Action::ToggleHelp => {
            st.help = !st.help;
            return false;
        }
        _ => {}
    }
    if !st.editing || !action.edit_only() {
        return false;
    }

    // Waehrend des Zeichnens: nur Punkte, Glaetten, Platzieren und Verschieben.
    if st.draw.is_some() {
        match action {
            Action::Draw => return finish_draw(st, cfg, *profile, now),
            Action::AddPoint => {
                let hit = gaze(st, cfg, *profile, head);
                let d = st.draw.as_mut().unwrap();
                match hit {
                    None => st.toast(l.t("Crosshair does not hit the drawing area", "Fadenkreuz trifft die Zeichenfläche nicht"), now, 2),
                    Some((p, _)) if p[0].abs() > d.canvas[0] * 0.5 || p[1].abs() > d.canvas[1] * 0.5 => {
                        st.toast(l.t("Crosshair is outside the drawing area", "Fadenkreuz liegt außerhalb der Zeichenfläche"), now, 2)
                    }
                    Some(_) if d.points.len() >= MAX_POINTS => {
                        st.toast(l.t(format!("At most {MAX_POINTS} points"), format!("Höchstens {MAX_POINTS} Punkte")), now, 2)
                    }
                    Some((p, _)) => d.points.push(p),
                }
                return false;
            }
            Action::RemovePoint => {
                st.draw.as_mut().unwrap().points.pop();
                return false;
            }
            Action::Next | Action::New | Action::Delete | Action::CycleShape | Action::Param(_) | Action::Size(..) => {
                st.toast(l.t("Finish drawing first with Ctrl+Shift+D", "Erst mit Strg+Umschalt+D das Zeichnen beenden"), now, 2);
                return false;
            }
            _ => {}
        }
    } else if matches!(action, Action::AddPoint | Action::RemovePoint) {
        st.toast(l.t("Points can be set in drawing mode (Ctrl+Shift+D)", "Punkte setzen geht im Zeichenmodus (Strg+Umschalt+D)"), now, 2);
        return false;
    }

    if action == Action::New {
        let pi = match *profile {
            Some(i) => i,
            None => {
                cfg.games.push(GameProfile {
                    name: exe_stem(exe),
                    exe: exe.to_string(),
                    masks: Vec::new(),
                    ..GameProfile::default()
                });
                let i = cfg.games.len() - 1;
                *profile = Some(i);
                i
            }
        };
        let masks = &mut cfg.games[pi].masks;
        let name = format!("{} {}", l.t("Mask", "Maske"), masks.len() + 1);
        let mut m = Mask { name: name.clone(), ..Mask::default() };
        if let Some(h) = head {
            let (p, r) = place_in_front(h.pos, h.rot, cfg.hotkeys.place_distance_cm / 100.0);
            m.position = p;
            m.rotation = r;
        }
        masks.push(m);
        st.selected = masks.len() - 1;
        st.toast(l.t(format!("New mask \"{name}\""), format!("Neue Maske „{name}“")), now, 2);
        return true;
    }

    let Some(pi) = *profile else {
        st.toast(l.t("No profile yet – Ctrl+Shift+N creates a mask", "Noch kein Profil – Strg+Umschalt+N legt eine Maske an"), now, 3);
        return false;
    };
    let step_m = cfg.hotkeys.move_step_cm / 100.0;
    let step_deg = cfg.hotkeys.rotate_step_deg;
    let size_m = cfg.hotkeys.size_step_cm / 100.0;
    let place_m = cfg.hotkeys.place_distance_cm / 100.0;
    let masks = &mut cfg.games[pi].masks;
    if masks.is_empty() {
        st.toast(l.t("No mask – Ctrl+Shift+N creates one", "Keine Maske – Strg+Umschalt+N legt eine an"), now, 3);
        return false;
    }
    st.selected = st.selected.min(masks.len() - 1);
    let sel = st.selected;

    if action == Action::Next {
        st.selected = (sel + 1) % masks.len();
        st.delete_armed = None;
        return false;
    }
    if action == Action::Delete {
        if st.delete_armed.is_some_and(|t| now.duration_since(t) < Duration::from_secs(3)) {
            let name = masks.remove(sel).name;
            st.selected = sel.saturating_sub(if sel >= masks.len() { 1 } else { 0 });
            st.delete_armed = None;
            st.toast(l.t(format!("\"{name}\" deleted"), format!("„{name}“ gelöscht")), now, 2);
            return true;
        }
        st.delete_armed = Some(now);
        st.toast(l.t("Press Ctrl+Shift+Del again to delete", "Zum Löschen nochmal Strg+Umschalt+Entf drücken"), now, 3);
        return false;
    }

    let m = &mut masks[sel];
    if action == Action::Draw {
        let canvas = [(m.width * 1.4).clamp(1.0, 3.0), (m.height * 1.4).clamp(0.7, 3.0)];
        st.draw = Some(Draw { points: Vec::new(), canvas });
        st.toast(
            l.t("Drawing: aim the crosshair at a corner, Enter sets the point", "Zeichnen: Fadenkreuz auf eine Ecke richten, Enter setzt den Punkt"),
            now,
            4,
        );
        return false;
    }
    match action {
        Action::Snap => {
            let Some(h) = head else {
                st.toast(l.t("Head position not available right now", "Kopfposition gerade nicht verfügbar"), now, 2);
                return false;
            };
            let (p, r) = place_in_front(h.pos, h.rot, place_m);
            m.position = p;
            m.rotation = r;
        }
        Action::Move(dx, dy, dz) => {
            let (right, up, normal) = mask_axes(m.rotation);
            let delta = right.scale(dx * step_m).add(up.scale(dy * step_m)).add(normal.scale(dz * step_m));
            m.position = Vec3::from_array(m.position).add(delta).to_array();
        }
        Action::Rotate(y, p, r) => {
            m.rotation[0] = wrap_degrees(m.rotation[0] + y * step_deg);
            m.rotation[1] = wrap_degrees(m.rotation[1] + p * step_deg);
            m.rotation[2] = wrap_degrees(m.rotation[2] + r * step_deg);
        }
        Action::Size(dw, dh) => {
            m.width += dw * size_m;
            m.height += dh * size_m;
        }
        Action::CycleShape => m.shape = m.shape.next(),
        Action::Param(d) => match m.shape {
            Shape::Ring => m.ring_thickness += d * 0.02,
            Shape::RoundedRectangle => m.corner_radius += d * 0.05,
            _ => {
                st.toast(l.t("T/G only applies to ring and rounded rectangle", "T/G gilt nur für Ring und abgerundetes Rechteck"), now, 2);
                return false;
            }
        },
        Action::ToggleEnabled => m.enabled = !m.enabled,
        Action::ToggleSmooth => {
            m.smooth = !m.smooth;
            let text = if m.smooth { l.t("Smooth edges", "Kanten geglättet") } else { l.t("Straight edges", "Gerade Kanten") };
            st.toast(text, now, 2);
            if m.shape == Shape::Polygon && st.draw.is_none() {
                // Rahmen an die neue Kurve anpassen.
                let pts = m.local_points();
                m.set_polygon_local(&pts, false);
            }
        }
        _ => return false,
    }
    m.sanitize();
    true
}

fn cm(l: Lang, v: f32) -> String {
    l.num(v * 100.0, 1)
}

/// Inhalt der Textanzeige, oder None wenn nichts angezeigt wird.
pub fn hud_lines(st: &EditState, cfg: &Config, profile: Option<usize>, exe: &str, now: Instant) -> Option<Vec<Line>> {
    let l = cfg.lang();
    let toast = st.message.as_ref().filter(|(_, until)| *until > now).map(|(t, _)| t.clone());
    let all_keys = l.t("All keys with Ctrl+Shift:", "Alle Tasten mit Strg+Umschalt:");
    if let (true, Some(d)) = (st.editing, st.draw.as_ref()) {
        let smooth = profile
            .and_then(|i| cfg.games.get(i))
            .and_then(|g| g.masks.get(st.selected))
            .is_some_and(|m| m.smooth);
        let mut v = vec![Line::title(l.t("PitWindow – Draw freeform", "PitWindow – Freiform zeichnen"))];
        let n = d.points.len();
        v.push(Line::new(match l {
            Lang::En => format!("{n} point(s) set · edges {}", if smooth { "smooth" } else { "straight" }),
            Lang::De => format!("{n} Punkt(e) gesetzt · Kanten {}", if smooth { "geglättet" } else { "gerade" }),
        }));
        if let Some(t) = toast {
            v.push(Line::warn(t));
        }
        v.push(Line::dim(all_keys));
        v.push(Line::new(l.t(
            "Aim the crosshair at the outline, Enter sets a point",
            "Fadenkreuz auf den Umriss richten, Enter setzt einen Punkt",
        )));
        v.push(Line::new(l.t("Backspace removes the last point · R smoothing on/off", "Rücktaste letzten Punkt löschen · R glätten an/aus")));
        v.push(Line::new(l.t(
            "Space area in front of you · PgUp/PgDn area farther/closer",
            "Leertaste Fläche vor den Kopf · Bild↑/↓ Fläche weiter weg/näher",
        )));
        v.push(Line::new(l.t("D done (at least 3 points)", "D fertig (mindestens 3 Punkte)")));
        return Some(v);
    }
    if st.editing {
        let mut v = vec![Line::title(l.t("PitWindow – Edit masks", "PitWindow – Masken bearbeiten"))];
        match profile.map(|i| &cfg.games[i]) {
            None => {
                v.push(Line::new(l.t(format!("No profile for {exe}."), format!("Kein Profil für {exe}."))));
                v.push(Line::new(l.t("Ctrl+Shift+N creates a mask in front of you.", "Strg+Umschalt+N legt eine Maske vor dir an.")));
            }
            Some(g) if g.masks.is_empty() => {
                v.push(Line::dim(format!("{}: {}", l.t("Profile", "Profil"), g.name)));
                v.push(Line::new(l.t("No mask. Ctrl+Shift+N creates one in front of you.", "Keine Maske. Strg+Umschalt+N legt eine vor dir an.")));
            }
            Some(g) => {
                let sel = st.selected.min(g.masks.len() - 1);
                let m = &g.masks[sel];
                let off = if g.enabled { "" } else { l.t("  (profile is off)", "  (Profil ist aus)") };
                v.push(Line::dim(format!("{}: {}{off}", l.t("Profile", "Profil"), g.name)));
                v.push(Line::new(format!(
                    "{} {}/{}: {}   [{}]{}",
                    l.t("Mask", "Maske"),
                    sel + 1,
                    g.masks.len(),
                    m.name,
                    m.shape.label(l),
                    if m.enabled { "" } else { l.t("  – OFF", "  – AUS") }
                )));
                let extra = match m.shape {
                    Shape::Ring => format!("   {} {:.0} %", l.t("Ring width", "Ringbreite"), m.ring_thickness * 100.0),
                    Shape::RoundedRectangle => format!("   {} {:.0} %", l.t("Corners", "Ecken"), m.corner_radius * 100.0),
                    Shape::Polygon => format!(
                        "   {} {}{}",
                        m.points.len(),
                        l.t("points", "Punkte"),
                        if m.smooth { l.t(", smooth", ", geglättet") } else { "" }
                    ),
                    _ => String::new(),
                };
                v.push(Line::new(format!("{} {} × {} cm{extra}", l.t("Size", "Größe"), cm(l, m.width), cm(l, m.height))));
                v.push(Line::dim(format!(
                    "{} {} / {} / {} cm   {} {:.0}° / {:.0}° / {:.0}°",
                    l.t("Position", "Position"),
                    cm(l, m.position[0]),
                    cm(l, m.position[1]),
                    cm(l, m.position[2]),
                    l.t("Rotation", "Drehung"),
                    m.rotation[0],
                    m.rotation[1],
                    m.rotation[2]
                )));
            }
        }
        if let Some(t) = toast {
            v.push(Line::warn(t));
        }
        v.push(Line::dim(all_keys));
        for (en, de) in [
            ("Arrows move · PgUp/PgDn farther/closer", "Pfeile verschieben · Bild↑/↓ weiter weg/näher"),
            ("Alt+arrows rotate · Alt+PgUp/PgDn roll", "Alt+Pfeile drehen · Alt+Bild↑/↓ rollen"),
            ("+/− size · J/L width · I/K height", "+/− Größe · J/L Breite · I/K Höhe"),
            ("F shape · T/G ring/corners · X mask on/off", "F Form · T/G Ring/Ecken · X Maske an/aus"),
            ("D draw freeform · R smooth edges", "D Freiform zeichnen · R Kanten glätten"),
            ("Tab next · N new · Space to the front · Del delete", "Tab nächste · N neu · Leertaste vor den Kopf · Entf löschen"),
            ("E done (saves automatically)", "E fertig (speichert automatisch)"),
        ] {
            v.push(Line::new(l.t(en, de)));
        }
        return Some(v);
    }
    if st.help {
        let mut v = vec![Line::title(l.t("PitWindow – Help", "PitWindow – Hilfe"))];
        match profile.map(|i| &cfg.games[i]) {
            Some(g) => {
                let n = g.masks.len();
                let off = if g.enabled { "" } else { l.t(" · profile off", " · Profil aus") };
                v.push(Line::dim(match l {
                    Lang::En => format!("Profile: {} · {n} mask(s){off}", g.name),
                    Lang::De => format!("Profil: {} · {n} Maske(n){off}", g.name),
                }))
            }
            None => v.push(Line::dim(l.t(format!("No profile for {exe}"), format!("Kein Profil für {exe}")))),
        }
        if !cfg.enabled {
            v.push(Line::warn(l.t("PitWindow is switched off in the settings.", "PitWindow ist in den Einstellungen ausgeschaltet.")));
        }
        v.push(Line::new(l.t("Ctrl+Shift+E  edit masks", "Strg+Umschalt+E  Masken bearbeiten")));
        v.push(Line::new(l.t("Ctrl+Shift+P  masks on/off", "Strg+Umschalt+P  Masken ein/aus")));
        v.push(Line::new(l.t("Ctrl+Shift+H  close this help", "Strg+Umschalt+H  diese Hilfe schließen")));
        let [r, g, b] = cfg.key_color;
        v.push(Line::dim(match l {
            Lang::En => format!("Key color R{r} G{g} B{b} – set the same in Virtual Desktop"),
            Lang::De => format!("Key-Farbe R{r} G{g} B{b} – in Virtual Desktop gleich einstellen"),
        }));
        if let Some(t) = toast {
            v.push(Line::warn(t));
        }
        return Some(v);
    }
    toast.map(|t| vec![Line::new(t)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use pitwindow_core::lang::Language;

    fn setup() -> (EditState, Config, Option<usize>) {
        let mut st = EditState::default();
        st.editing = true;
        let cfg = Config { language: Language::De, ..Config::default() };
        (st, cfg, Some(0))
    }

    #[test]
    fn keys_need_ctrl_shift_and_repeat() {
        let mut kb = Keyboard::default();
        let t0 = Instant::now();
        // Ohne Modifikatoren passiert nichts.
        assert!(kb.poll(t0, |k| k == vk::LEFT).is_empty());
        let held = |k: u8| k == vk::LEFT || k == vk::CONTROL || k == vk::SHIFT;
        assert_eq!(kb.poll(t0, held), vec![Action::Move(-1.0, 0.0, 0.0)]);
        // Kurz danach: noch keine Wiederholung.
        assert!(kb.poll(t0 + Duration::from_millis(100), held).is_empty());
        // Nach der Verzoegerung wiederholt sich die Taste.
        assert_eq!(kb.poll(t0 + Duration::from_millis(310), held).len(), 1);
        assert!(kb.poll(t0 + Duration::from_millis(320), held).is_empty());
        assert_eq!(kb.poll(t0 + Duration::from_millis(355), held).len(), 1);
    }

    #[test]
    fn toggles_do_not_repeat_and_alt_rotates() {
        let mut kb = Keyboard::default();
        let t0 = Instant::now();
        let e = |k: u8| k == b'E' || k == vk::CONTROL || k == vk::SHIFT;
        assert_eq!(kb.poll(t0, e), vec![Action::ToggleEdit]);
        assert!(kb.poll(t0 + Duration::from_secs(2), e).is_empty());
        let alt_left = |k: u8| k == vk::LEFT || k == vk::CONTROL || k == vk::SHIFT || k == vk::ALT;
        assert_eq!(kb.poll(t0 + Duration::from_secs(3), alt_left), vec![Action::Rotate(1.0, 0.0, 0.0)]);
    }

    #[test]
    fn move_follows_mask_plane() {
        let (mut st, mut cfg, mut p) = setup();
        cfg.games[0].masks[0].rotation = [90.0, 0.0, 0.0];
        let before = cfg.games[0].masks[0].position;
        assert!(apply(Action::Move(1.0, 0.0, 0.0), &mut st, &mut cfg, &mut p, "x.exe", None, Instant::now()));
        let after = cfg.games[0].masks[0].position;
        // Um 90° gegiert zeigt "rechts" der Maske nach -z.
        assert!((after[2] - before[2] + 0.005).abs() < 1e-5, "{before:?} {after:?}");
    }

    #[test]
    fn edits_ignored_outside_edit_mode() {
        let (mut st, mut cfg, mut p) = setup();
        st.editing = false;
        assert!(!apply(Action::Size(1.0, 1.0), &mut st, &mut cfg, &mut p, "x.exe", None, Instant::now()));
        assert_eq!(cfg.games[0].masks[0].width, 0.40);
    }

    #[test]
    fn new_mask_creates_profile_for_unknown_game() {
        let mut st = EditState { editing: true, ..EditState::default() };
        let mut cfg = Config::default();
        let mut p = None;
        let head = Head { pos: Vec3::new(0.0, 1.2, 0.0), rot: Quat::IDENTITY };
        assert!(apply(Action::New, &mut st, &mut cfg, &mut p, "Rennen.exe", Some(&head), Instant::now()));
        let g = &cfg.games[p.unwrap()];
        assert_eq!(g.exe, "Rennen.exe");
        assert_eq!(g.name, "Rennen");
        assert_eq!(g.masks.len(), 1);
        assert!((g.masks[0].position[2] + 0.55).abs() < 1e-4);
    }

    #[test]
    fn delete_needs_two_presses() {
        let (mut st, mut cfg, mut p) = setup();
        let t = Instant::now();
        assert!(!apply(Action::Delete, &mut st, &mut cfg, &mut p, "x.exe", None, t));
        assert_eq!(cfg.games[0].masks.len(), 1);
        assert!(apply(Action::Delete, &mut st, &mut cfg, &mut p, "x.exe", None, t + Duration::from_millis(500)));
        assert!(cfg.games[0].masks.is_empty());
    }

    #[test]
    fn draw_polygon_with_gaze() {
        let (mut st, mut cfg, mut p) = setup();
        let t = Instant::now();
        // Maske steht bei (0, 1, -0.5) und schaut zum Kopf.
        let head_pos = Vec3::new(0.0, 1.0, 0.0);
        let look = |x: f32, y: f32| {
            let (yaw, pitch) = pitwindow_core::math::yaw_pitch_from_forward(Vec3::new(x, y, -0.5));
            Head { pos: head_pos, rot: Quat::from_euler_deg([yaw, pitch, 0.0]) }
        };
        assert!(!apply(Action::Draw, &mut st, &mut cfg, &mut p, "x.exe", None, t));
        assert!(st.draw.is_some());
        assert!(hud_lines(&st, &cfg, p, "x.exe", t).unwrap()[0].text.contains("Freiform"));
        for (x, y) in [(-0.1, -0.05), (0.2, -0.05), (0.2, 0.15), (5.0, 0.0)] {
            apply(Action::AddPoint, &mut st, &mut cfg, &mut p, "x.exe", Some(&look(x, y)), t);
        }
        // Der letzte Blick ging an der Flaeche vorbei.
        assert_eq!(st.draw.as_ref().unwrap().points.len(), 3);
        apply(Action::AddPoint, &mut st, &mut cfg, &mut p, "x.exe", Some(&look(-0.1, 0.15)), t);
        apply(Action::RemovePoint, &mut st, &mut cfg, &mut p, "x.exe", None, t);
        apply(Action::AddPoint, &mut st, &mut cfg, &mut p, "x.exe", Some(&look(-0.1, 0.15)), t);
        // Andere Masken waehlen geht beim Zeichnen nicht.
        assert!(!apply(Action::Next, &mut st, &mut cfg, &mut p, "x.exe", None, t));
        assert!(apply(Action::Draw, &mut st, &mut cfg, &mut p, "x.exe", None, t));
        assert!(st.draw.is_none());
        let m = &cfg.games[0].masks[0];
        assert_eq!(m.shape, Shape::Polygon);
        assert_eq!(m.points.len(), 4);
        assert!((m.width - 0.3).abs() < 1e-3 && (m.height - 0.2).abs() < 1e-3, "{} {}", m.width, m.height);
        // Mitte der Form: x 0.05, y 0.05 neben der alten Mitte.
        assert!((m.position[0] - 0.05).abs() < 1e-3 && (m.position[1] - 1.05).abs() < 1e-3, "{:?}", m.position);

        // Zu wenige Punkte: nichts aendert sich.
        apply(Action::Draw, &mut st, &mut cfg, &mut p, "x.exe", None, t);
        apply(Action::AddPoint, &mut st, &mut cfg, &mut p, "x.exe", Some(&look(0.0, 0.0)), t);
        let before = cfg.clone();
        assert!(!apply(Action::Draw, &mut st, &mut cfg, &mut p, "x.exe", None, t));
        assert_eq!(cfg, before);
    }

    #[test]
    fn hud_follows_language() {
        let (st, mut cfg, p) = setup();
        let now = Instant::now();
        assert!(hud_lines(&st, &cfg, p, "x.exe", now).unwrap()[0].text.contains("bearbeiten"));
        cfg.language = Language::En;
        let lines = hud_lines(&st, &cfg, p, "x.exe", now).unwrap();
        assert!(lines[0].text.contains("Edit masks"));
        assert!(lines.iter().any(|l| l.text.contains("40.0 × 40.0 cm")), "{:?}", lines.iter().map(|l| &l.text).collect::<Vec<_>>());
    }

    #[test]
    fn hud_shows_in_edit_mode_only_or_with_toast() {
        let (mut st, cfg, p) = setup();
        let now = Instant::now();
        assert!(hud_lines(&st, &cfg, p, "x.exe", now).unwrap().len() > 5);
        st.editing = false;
        assert!(hud_lines(&st, &cfg, p, "x.exe", now).is_none());
        st.toast("Hallo", now, 2);
        assert_eq!(hud_lines(&st, &cfg, p, "x.exe", now).unwrap().len(), 1);
        assert!(hud_lines(&st, &cfg, p, "x.exe", now + Duration::from_secs(3)).is_none());
    }
}
