//! Konfiguration (TOML). Eine Datei fuer alles: Key-Farbe, Tastenkuerzel und
//! pro Spiel (erkannt am Namen der .exe) eine Liste von Masken.

use crate::lang::{Lang, Language};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Form einer Maske.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Ellipse,
    Rectangle,
    RoundedRectangle,
    Ring,
    /// Freie Form aus Eckpunkten (`Mask::points`).
    Polygon,
}

impl Shape {
    pub const ALL: [Shape; 5] = [
        Shape::Ellipse,
        Shape::Rectangle,
        Shape::RoundedRectangle,
        Shape::Ring,
        Shape::Polygon,
    ];

    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Shape::Ellipse => "Ellipse",
            Shape::Rectangle => l.t("Rectangle", "Rechteck"),
            Shape::RoundedRectangle => l.t("Rounded rectangle", "Abgerundetes Rechteck"),
            Shape::Ring => "Ring",
            Shape::Polygon => l.t("Freeform", "Freiform"),
        }
    }

    pub fn short_label(self, l: Lang) -> &'static str {
        match self {
            Shape::RoundedRectangle => l.t("Rounded", "Abgerundet"),
            s => s.label(l),
        }
    }

    pub fn next(self) -> Shape {
        let i = Shape::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Shape::ALL[(i + 1) % Shape::ALL.len()]
    }
}

/// Raum, in dem die Masken verankert sind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    /// Raumfest (Guardian/Spielbereich). Bleibt beim Zentrieren im Spiel stehen.
    #[default]
    Stage,
    /// Sitzposition. Wandert mit, wenn die Ansicht neu zentriert wird.
    Local,
}

impl Anchor {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Anchor::Stage => l.t("Room-fixed", "Raumfest"),
            Anchor::Local => l.t("Seated", "Sitzposition"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mask {
    pub name: String,
    pub enabled: bool,
    pub shape: Shape,
    /// Breite in Metern.
    pub width: f32,
    /// Hoehe in Metern.
    pub height: f32,
    /// Ring: Breite des Rings als Anteil des Radius (0.02 bis 1).
    pub ring_thickness: f32,
    /// Abgerundetes Rechteck: Eckenradius als Anteil der halben kuerzeren Seite (0 bis 1).
    pub corner_radius: f32,
    /// Mittelpunkt in Metern im Ankerraum (x rechts, y oben, z nach hinten).
    pub position: [f32; 3],
    /// Gieren, Neigen, Rollen in Grad.
    pub rotation: [f32; 3],
    /// Freiform: Eckpunkte als Anteil von Breite/Hoehe (-0.5 bis 0.5, x rechts, y oben).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f32; 2]>,
    /// Freiform: weiche Kurve durch die Punkte statt gerader Kanten.
    pub smooth: bool,
}

/// Hoechstzahl an Eckpunkten einer Freiform.
pub const MAX_POINTS: usize = 64;
/// Stuetzstellen pro Kante beim Glaetten.
pub const SMOOTH_STEPS: usize = 10;

impl Default for Mask {
    fn default() -> Self {
        Mask {
            name: crate::lang::system().t("Wheel", "Lenkrad").into(),
            enabled: true,
            shape: Shape::Ellipse,
            width: 0.40,
            height: 0.40,
            ring_thickness: 0.30,
            corner_radius: 0.30,
            position: [0.0, 1.0, -0.5],
            rotation: [0.0, 0.0, 0.0],
            points: Vec::new(),
            smooth: false,
        }
    }
}

/// Startform fuer eine neue Freiform: Achteck in der Ellipse.
pub fn default_polygon() -> Vec<[f32; 2]> {
    (0..8)
        .map(|i| {
            let a = (i as f32 + 0.5) / 8.0 * std::f32::consts::TAU;
            [a.cos() * 0.5, a.sin() * 0.5]
        })
        .collect()
}

/// Geschlossene Catmull-Rom-Kurve durch die Punkte (`steps` Stuetzstellen pro Kante).
pub fn smooth_closed(points: &[[f32; 2]], steps: usize) -> Vec<[f32; 2]> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(n * steps);
    for i in 0..n {
        let p0 = points[(i + n - 1) % n];
        let p1 = points[i];
        let p2 = points[(i + 1) % n];
        let p3 = points[(i + 2) % n];
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)
            };
            out.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
        }
    }
    out
}

impl Mask {
    pub fn sanitize(&mut self) {
        let fix = |v: f32, lo: f32, hi: f32, def: f32| {
            if v.is_finite() { v.clamp(lo, hi) } else { def }
        };
        self.width = fix(self.width, 0.02, 4.0, 0.4);
        self.height = fix(self.height, 0.02, 4.0, 0.4);
        self.ring_thickness = fix(self.ring_thickness, 0.02, 1.0, 0.3);
        self.corner_radius = fix(self.corner_radius, 0.0, 1.0, 0.3);
        for p in &mut self.position {
            *p = fix(*p, -20.0, 20.0, 0.0);
        }
        for r in &mut self.rotation {
            if !r.is_finite() {
                *r = 0.0;
            }
            *r = wrap_degrees(*r);
        }
        if self.name.trim().is_empty() {
            self.name = crate::lang::system().t("Mask", "Maske").into();
        }
        self.points.retain(|p| p[0].is_finite() && p[1].is_finite());
        for p in &mut self.points {
            p[0] = p[0].clamp(-0.5, 0.5);
            p[1] = p[1].clamp(-0.5, 0.5);
        }
        self.points.truncate(MAX_POINTS);
        if self.shape == Shape::Polygon && self.points.len() < 3 {
            self.points = default_polygon();
        }
    }

    /// Freiform-Punkte in Metern relativ zum Mittelpunkt.
    pub fn local_points(&self) -> Vec<[f32; 2]> {
        self.points.iter().map(|p| [p[0] * self.width, p[1] * self.height]).collect()
    }

    /// Umriss der Freiform als Anteil von Breite/Hoehe (geglaettet, falls eingestellt).
    pub fn polygon_path(&self) -> Vec<[f32; 2]> {
        if self.smooth { smooth_closed(&self.points, SMOOTH_STEPS) } else { self.points.clone() }
    }

    /// Setzt eine Freiform aus Punkten in Metern (relativ zum Mittelpunkt).
    /// Breite und Hoehe passen sich an die Punkte an. Mit `recenter` wandert
    /// zusaetzlich der Mittelpunkt in die Mitte der Form (die Form bleibt dabei
    /// im Raum, wo sie ist). Gibt false zurueck, wenn es weniger als 3 Punkte sind.
    pub fn set_polygon_local(&mut self, points_m: &[[f32; 2]], recenter: bool) -> bool {
        if points_m.len() < 3 {
            return false;
        }
        let mut pts: Vec<[f32; 2]> = points_m.iter().take(MAX_POINTS).copied().collect();
        let path = if self.smooth { smooth_closed(&pts, SMOOTH_STEPS) } else { pts.clone() };
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &path {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        let (hw, hh) = if recenter {
            let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
            for p in &mut pts {
                p[0] -= cx;
                p[1] -= cy;
            }
            let (right, up, _) = crate::math::mask_axes(self.rotation);
            let pos = crate::math::Vec3::from_array(self.position).add(right.scale(cx)).add(up.scale(cy));
            self.position = pos.to_array();
            ((x1 - x0) * 0.5, (y1 - y0) * 0.5)
        } else {
            (x0.abs().max(x1.abs()), y0.abs().max(y1.abs()))
        };
        self.width = (hw * 2.0).max(0.02);
        self.height = (hh * 2.0).max(0.02);
        self.points = pts.iter().map(|p| [p[0] / self.width, p[1] / self.height]).collect();
        self.shape = Shape::Polygon;
        self.sanitize();
        true
    }
}

/// Bringt einen Winkel in den Bereich -180 bis 180 Grad.
pub fn wrap_degrees(d: f32) -> f32 {
    let mut d = d % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d <= -180.0 {
        d += 360.0;
    }
    d
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameProfile {
    pub name: String,
    /// Dateiname der .exe, z. B. "Le Mans Ultimate.exe". Gross/klein egal.
    pub exe: String,
    pub enabled: bool,
    pub anchor: Anchor,
    pub masks: Vec<Mask>,
}

impl Default for GameProfile {
    fn default() -> Self {
        GameProfile {
            name: crate::lang::system().t("New game", "Neues Spiel").into(),
            exe: String::new(),
            enabled: true,
            anchor: Anchor::Stage,
            masks: vec![Mask::default()],
        }
    }
}

impl GameProfile {
    pub fn matches_exe(&self, exe_file_name: &str) -> bool {
        !self.exe.trim().is_empty() && self.exe.trim().eq_ignore_ascii_case(exe_file_name.trim())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    /// Tastenkuerzel im Spiel (Strg+Umschalt+...).
    pub enabled: bool,
    pub move_step_cm: f32,
    pub rotate_step_deg: f32,
    pub size_step_cm: f32,
    /// Abstand, in dem eine Maske mit Strg+Umschalt+Leertaste vor dem Kopf platziert wird.
    pub place_distance_cm: f32,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            enabled: true,
            move_step_cm: 0.5,
            rotate_step_deg: 1.0,
            size_step_cm: 0.5,
            place_distance_cm: 55.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Hauptschalter.
    pub enabled: bool,
    /// Key-Farbe als sRGB. Muss mit der Chroma-Key-Farbe in Virtual Desktop
    /// (Streaming > VR Passthrough) uebereinstimmen.
    pub key_color: [u8; 3],
    /// Aufloesung der Masken-Texturen (Pixel pro Meter).
    pub pixels_per_meter: f32,
    /// Language of the desktop program and the headset texts.
    pub language: Language,
    pub hotkeys: Hotkeys,
    pub games: Vec<GameProfile>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enabled: true,
            key_color: [255, 0, 255],
            pixels_per_meter: 800.0,
            language: Language::Auto,
            hotkeys: Hotkeys::default(),
            games: default_games(),
        }
    }
}

pub fn default_games() -> Vec<GameProfile> {
    let game = |name: &str, exe: &str| GameProfile {
        name: name.into(),
        exe: exe.into(),
        ..GameProfile::default()
    };
    vec![
        game("Le Mans Ultimate", "Le Mans Ultimate.exe"),
        game("Assetto Corsa EVO", "AssettoCorsaEVO.exe"),
        game("Assetto Corsa Rally", "acr.exe"),
    ]
}

impl Config {
    /// Language actually used (resolves "auto").
    pub fn lang(&self) -> Lang {
        self.language.resolve()
    }

    pub fn sanitize(&mut self) {
        if !self.pixels_per_meter.is_finite() {
            self.pixels_per_meter = 800.0;
        }
        self.pixels_per_meter = self.pixels_per_meter.clamp(100.0, 2000.0);
        let h = &mut self.hotkeys;
        h.move_step_cm = clamp_or(h.move_step_cm, 0.05, 20.0, 0.5);
        h.rotate_step_deg = clamp_or(h.rotate_step_deg, 0.05, 45.0, 1.0);
        h.size_step_cm = clamp_or(h.size_step_cm, 0.05, 20.0, 0.5);
        h.place_distance_cm = clamp_or(h.place_distance_cm, 10.0, 300.0, 55.0);
        for g in &mut self.games {
            for m in &mut g.masks {
                m.sanitize();
            }
        }
    }

    pub fn from_toml(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        c.sanitize();
        Ok(c)
    }

    pub fn to_toml(&self) -> String {
        let body = toml::to_string_pretty(self).unwrap_or_default();
        format!(
            "# PitWindow settings. Written by the desktop program and in game\n\
             # (Ctrl+Shift+E). Editing by hand works too.\n\
             # Lengths in meters, angles in degrees, key_color as [R, G, B],\n\
             # language = \"auto\", \"en\" or \"de\".\n\n{body}"
        )
    }

    /// Laedt die Datei. Fehlt sie, gibt es die Standardwerte.
    pub fn load(path: &Path) -> Result<Config, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Config::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Schreibt atomar (temporaere Datei, dann umbenennen).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml())?;
        std::fs::rename(&tmp, path)
    }

    pub fn profile_index(&self, exe_file_name: &str) -> Option<usize> {
        self.games.iter().position(|g| g.matches_exe(exe_file_name))
    }
}

fn clamp_or(v: f32, lo: f32, hi: f32, def: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { def }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.games[0].masks.push(Mask {
            name: "Button-Box".into(),
            shape: Shape::RoundedRectangle,
            ..Mask::default()
        });
        let text = c.to_toml();
        let back = Config::from_toml(&text).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let c = Config::from_toml("key_color = [0, 255, 0]\n").unwrap();
        assert_eq!(c.key_color, [0, 255, 0]);
        assert!(c.enabled);
        assert_eq!(c.games.len(), 3);
    }

    #[test]
    fn exe_matching_ignores_case() {
        let c = Config::default();
        assert_eq!(c.profile_index("le mans ultimate.EXE"), Some(0));
        assert_eq!(c.profile_index("ACR.exe"), Some(2));
        assert_eq!(c.profile_index("notepad.exe"), None);
    }

    #[test]
    fn polygon_roundtrip_and_seed() {
        let mut c = Config::default();
        c.games[0].masks[0].shape = Shape::Polygon;
        c.sanitize();
        assert_eq!(c.games[0].masks[0].points.len(), 8, "leere Freiform bekommt Startform");
        c.games[0].masks[0].smooth = true;
        let back = Config::from_toml(&c.to_toml()).unwrap();
        assert_eq!(c, back);
        // Andere Formen schreiben keine leere Punktliste.
        assert!(!Config::default().to_toml().contains("points"));
    }

    #[test]
    fn set_polygon_recenter_keeps_world_shape() {
        let mut m = Mask { rotation: [30.0, 10.0, 0.0], ..Mask::default() };
        let pts = [[0.10, 0.00], [0.30, 0.00], [0.30, 0.10], [0.10, 0.10]];
        let world = |m: &Mask, p: [f32; 2]| {
            let (r, u, _) = crate::math::mask_axes(m.rotation);
            crate::math::Vec3::from_array(m.position).add(r.scale(p[0])).add(u.scale(p[1]))
        };
        let before: Vec<_> = pts.iter().map(|p| world(&m, *p)).collect();
        assert!(m.set_polygon_local(&pts, true));
        assert!((m.width - 0.2).abs() < 1e-5 && (m.height - 0.1).abs() < 1e-5);
        for (p, b) in m.local_points().iter().zip(&before) {
            let a = world(&m, *p);
            assert!(a.sub(*b).length() < 1e-5, "{a:?} {b:?}");
        }
        // Ohne Zentrieren: symmetrischer Rahmen um den alten Mittelpunkt.
        let mut m2 = Mask::default();
        assert!(m2.set_polygon_local(&pts, false));
        assert!((m2.width - 0.6).abs() < 1e-5 && (m2.height - 0.2).abs() < 1e-5);
        assert!(!m2.set_polygon_local(&pts[..2], false));
    }

    #[test]
    fn sanitize_clamps() {
        let mut m = Mask {
            width: -3.0,
            height: f32::NAN,
            rotation: [370.0, -190.0, 0.0],
            ..Mask::default()
        };
        m.sanitize();
        assert_eq!(m.width, 0.02);
        assert_eq!(m.height, 0.4);
        assert!((m.rotation[0] - 10.0).abs() < 1e-4);
        assert!((m.rotation[1] - 170.0).abs() < 1e-4);
    }
}
