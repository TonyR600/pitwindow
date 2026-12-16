//! Zahlenfelder: welcher Wert, welche Einheit, welcher Bereich.
//! Werte werden durch Ziehen, Mausrad oder die Knoepfe -/+ geaendert.

use pitwindow_core::config::{Config, Shape, wrap_degrees};
use pitwindow_core::lang::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Width,
    Height,
    Param,
    PosX,
    PosY,
    PosZ,
    Yaw,
    Pitch,
    Roll,
    KeyR,
    KeyG,
    KeyB,
    Ppm,
    MoveStep,
    RotStep,
    SizeStep,
    PlaceDist,
}

pub struct Meta {
    pub label: &'static str,
    pub unit: &'static str,
    /// Anzeige = gespeicherter Wert * factor (Meter -> cm, Anteil -> %).
    pub factor: f32,
    pub step: f32,
    pub min: f32,
    pub max: f32,
    pub decimals: usize,
    pub wraps: bool,
}

fn meta(label: &'static str, unit: &'static str, factor: f32, step: f32, min: f32, max: f32, decimals: usize) -> Meta {
    Meta { label, unit, factor, step, min, max, decimals, wraps: false }
}

impl Field {
    pub fn id(self) -> usize {
        self as usize
    }

    pub fn meta(self, cfg: &Config, game: usize, mask: usize) -> Meta {
        match self {
            Field::Width => meta(tr("Width", "Breite"), "cm", 100.0, 0.5, 2.0, 400.0, 1),
            Field::Height => meta(tr("Height", "Höhe"), "cm", 100.0, 0.5, 2.0, 400.0, 1),
            Field::Param => {
                let shape = cfg.games.get(game).and_then(|g| g.masks.get(mask)).map(|m| m.shape);
                if shape == Some(Shape::Ring) {
                    meta(tr("Ring width", "Ringbreite"), "%", 100.0, 1.0, 2.0, 100.0, 0)
                } else {
                    meta(tr("Corners", "Ecken"), "%", 100.0, 1.0, 0.0, 100.0, 0)
                }
            }
            Field::PosX => meta("X", "cm", 100.0, 0.5, -2000.0, 2000.0, 1),
            Field::PosY => meta("Y", "cm", 100.0, 0.5, -2000.0, 2000.0, 1),
            Field::PosZ => meta("Z", "cm", 100.0, 0.5, -2000.0, 2000.0, 1),
            Field::Yaw | Field::Pitch | Field::Roll => Meta {
                wraps: true,
                ..meta(
                    match self {
                        Field::Yaw => tr("Yaw", "Gieren"),
                        Field::Pitch => tr("Pitch", "Neigen"),
                        _ => tr("Roll", "Rollen"),
                    },
                    "°",
                    1.0,
                    0.5,
                    -180.0,
                    180.0,
                    1,
                )
            },
            Field::KeyR => meta("R", "", 1.0, 1.0, 0.0, 255.0, 0),
            Field::KeyG => meta("G", "", 1.0, 1.0, 0.0, 255.0, 0),
            Field::KeyB => meta("B", "", 1.0, 1.0, 0.0, 255.0, 0),
            Field::Ppm => meta(tr("Resolution", "Auflösung"), "px/m", 1.0, 10.0, 100.0, 2000.0, 0),
            Field::MoveStep => meta(tr("Move", "Verschieben"), "cm", 1.0, 0.05, 0.05, 20.0, 2),
            Field::RotStep => meta(tr("Rotate", "Drehen"), "°", 1.0, 0.05, 0.05, 45.0, 2),
            Field::SizeStep => meta(tr("Size", "Größe"), "cm", 1.0, 0.05, 0.05, 20.0, 2),
            Field::PlaceDist => meta(tr("Distance", "Abstand"), "cm", 1.0, 1.0, 10.0, 300.0, 0),
        }
    }

    /// Gespeicherter Wert (ohne Umrechnung), None wenn das Ziel fehlt.
    pub fn get(self, cfg: &Config, game: usize, mask: usize) -> Option<f32> {
        let m = cfg.games.get(game).and_then(|g| g.masks.get(mask));
        Some(match self {
            Field::Width => m?.width,
            Field::Height => m?.height,
            Field::Param => {
                let m = m?;
                if m.shape == Shape::Ring { m.ring_thickness } else { m.corner_radius }
            }
            Field::PosX => m?.position[0],
            Field::PosY => m?.position[1],
            Field::PosZ => m?.position[2],
            Field::Yaw => m?.rotation[0],
            Field::Pitch => m?.rotation[1],
            Field::Roll => m?.rotation[2],
            Field::KeyR => cfg.key_color[0] as f32,
            Field::KeyG => cfg.key_color[1] as f32,
            Field::KeyB => cfg.key_color[2] as f32,
            Field::Ppm => cfg.pixels_per_meter,
            Field::MoveStep => cfg.hotkeys.move_step_cm,
            Field::RotStep => cfg.hotkeys.rotate_step_deg,
            Field::SizeStep => cfg.hotkeys.size_step_cm,
            Field::PlaceDist => cfg.hotkeys.place_distance_cm,
        })
    }

    /// Setzt einen Anzeige-Wert (z. B. cm), begrenzt und gerundet.
    pub fn set_display(self, cfg: &mut Config, game: usize, mask: usize, display: f32) {
        let mt = self.meta(cfg, game, mask);
        let mut d = if mt.wraps { wrap_degrees(display) } else { display.clamp(mt.min, mt.max) };
        let q = 10f32.powi(mt.decimals as i32);
        d = (d * q).round() / q;
        let v = d / mt.factor;
        let m = cfg.games.get_mut(game).and_then(|g| g.masks.get_mut(mask));
        match self {
            Field::KeyR => cfg.key_color[0] = d as u8,
            Field::KeyG => cfg.key_color[1] = d as u8,
            Field::KeyB => cfg.key_color[2] = d as u8,
            Field::Ppm => cfg.pixels_per_meter = v,
            Field::MoveStep => cfg.hotkeys.move_step_cm = v,
            Field::RotStep => cfg.hotkeys.rotate_step_deg = v,
            Field::SizeStep => cfg.hotkeys.size_step_cm = v,
            Field::PlaceDist => cfg.hotkeys.place_distance_cm = v,
            _ => {
                let Some(m) = m else { return };
                match self {
                    Field::Width => m.width = v,
                    Field::Height => m.height = v,
                    Field::Param => {
                        if m.shape == Shape::Ring {
                            m.ring_thickness = v
                        } else {
                            m.corner_radius = v
                        }
                    }
                    Field::PosX => m.position[0] = v,
                    Field::PosY => m.position[1] = v,
                    Field::PosZ => m.position[2] = v,
                    Field::Yaw => m.rotation[0] = v,
                    Field::Pitch => m.rotation[1] = v,
                    Field::Roll => m.rotation[2] = v,
                    _ => {}
                }
            }
        }
    }

    pub fn display(self, cfg: &Config, game: usize, mask: usize) -> Option<f32> {
        let mt = self.meta(cfg, game, mask);
        self.get(cfg, game, mask).map(|v| v * mt.factor)
    }

    pub fn format(self, cfg: &Config, game: usize, mask: usize) -> String {
        let mt = self.meta(cfg, game, mask);
        match self.display(cfg, game, mask) {
            Some(v) => {
                let num = pitwindow_core::lang::current().num(v, mt.decimals);
                if mt.unit.is_empty() || mt.unit == "°" { format!("{num}{}", mt.unit) } else { format!("{num} {}", mt.unit) }
            }
            None => "–".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn set_converts_and_clamps() {
        let mut cfg = Config::default();
        Field::Width.set_display(&mut cfg, 0, 0, 55.04);
        assert!((cfg.games[0].masks[0].width - 0.55).abs() < 1e-6);
        Field::Width.set_display(&mut cfg, 0, 0, 9999.0);
        assert!((cfg.games[0].masks[0].width - 4.0).abs() < 1e-6);
        Field::Yaw.set_display(&mut cfg, 0, 0, 190.0);
        assert!((cfg.games[0].masks[0].rotation[0] + 170.0).abs() < 1e-4);
        Field::KeyG.set_display(&mut cfg, 0, 0, 300.0);
        assert_eq!(cfg.key_color[1], 255);
        pitwindow_core::lang::set_current(pitwindow_core::lang::Lang::De);
        assert_eq!(Field::Width.format(&cfg, 0, 0), "400,0 cm");
        assert_eq!(Field::PosX.format(&cfg, 9, 0), "–");
    }
}
