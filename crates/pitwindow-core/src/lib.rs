//! Gemeinsamer Kern von PitWindow: Konfiguration, Geometrie, Masken-Rasterung
//! und Text fuer die Anzeige im Headset. Wird vom OpenXR-Layer und vom
//! Desktop-Programm benutzt.

pub mod config;
pub mod lang;
pub mod math;
pub mod paths;
pub mod raster;
pub mod text;

pub use config::{Anchor, Config, GameProfile, Hotkeys, Mask, Shape};
pub use lang::{Lang, Language};
