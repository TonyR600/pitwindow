//! Installation und Registrierung des OpenXR-Layers (geteilt von Programm und Setup).

use std::path::{Path, PathBuf};

use pitwindow_core::Config;
use pitwindow_core::lang::tr;
use pitwindow_core::paths::{self, IMPLICIT_LAYER_KEY, LAYER_DLL};
use winreg::RegKey;
use winreg::reg_key::HKEY;
use winreg::enums::*;

pub const APP_EXE: &str = "pitwindow.exe";
pub const SETUP_EXE: &str = "pitwindow-setup.exe";

#[derive(Debug, Clone, Default)]
pub struct LayerEntry {
    pub manifest: String,
    pub enabled: bool,
    pub machine_wide: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    /// Unser Manifest ist in HKCU eingetragen (und aktiv).
    pub registered: bool,
    pub dll_present: bool,
    pub manifest_present: bool,
    pub active_runtime: Option<String>,
    pub layers: Vec<LayerEntry>,
}

impl Status {
    pub fn ok(&self) -> bool {
        self.registered && self.dll_present && self.manifest_present
    }
}

fn implicit_layers(root: HKEY, machine_wide: bool) -> Vec<LayerEntry> {
    let mut v = Vec::new();
    if let Ok(k) = RegKey::predef(root).open_subkey(IMPLICIT_LAYER_KEY) {
        for (name, val) in k.enum_values().flatten() {
            let enabled = u32::from_reg_value(&val).map(|d| d == 0).unwrap_or(false);
            v.push(LayerEntry { manifest: name, enabled, machine_wide });
        }
    }
    v
}

use winreg::types::FromRegValue;

pub fn status() -> Status {
    let manifest = paths::manifest_path();
    let mut layers = implicit_layers(HKEY_LOCAL_MACHINE, true);
    layers.extend(implicit_layers(HKEY_CURRENT_USER, false));
    let me = manifest.to_string_lossy().to_lowercase();
    let registered = layers.iter().any(|l| !l.machine_wide && l.enabled && l.manifest.to_lowercase() == me);
    let active_runtime = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Khronos\OpenXR\1")
        .and_then(|k| k.get_value::<String, _>("ActiveRuntime"))
        .ok();
    Status {
        registered,
        dll_present: paths::bin_dir().join(LAYER_DLL).is_file(),
        manifest_present: manifest.is_file(),
        active_runtime,
        layers,
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Ordner der laufenden .exe (dort liegen nach dem Bauen bzw. Installieren alle Dateien).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Kopiert die Programmdateien nach `%USERPROFILE%\PitWindow\bin`, schreibt das
/// Layer-Manifest, traegt den Layer fuer den aktuellen Benutzer ein und legt
/// Standard-Einstellungen an, falls noch keine existieren.
pub fn install() -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    let bin = paths::bin_dir();
    std::fs::create_dir_all(&bin).map_err(|e| tr(format!("Folder {}: {e}", bin.display()), format!("Ordner {}: {e}", bin.display())))?;
    let src = exe_dir();
    if !same_dir(&src, &bin) {
        for name in [LAYER_DLL, APP_EXE, SETUP_EXE] {
            let from = src.join(name);
            if !from.is_file() {
                if name == LAYER_DLL {
                    return Err(tr(format!("{name} is missing next to {}", src.display()), format!("{name} fehlt neben {}", src.display())));
                }
                continue;
            }
            let to = bin.join(name);
            match std::fs::copy(&from, &to) {
                Ok(_) => report.push(format!("{} {}", tr("copied:", "kopiert:"), to.display())),
                Err(e) if name == LAYER_DLL && to.is_file() => {
                    return Err(tr(
                        format!("{} is in use right now (is a VR game running?). Quit the game and try again. ({e})", to.display()),
                        format!("{} ist gerade in Benutzung (läuft ein VR-Spiel?). Spiel beenden und nochmal versuchen. ({e})", to.display()),
                    ));
                }
                Err(e) => report.push(format!("{} {} ({e})", tr("skipped:", "übersprungen:"), to.display())),
            }
        }
    } else if !bin.join(LAYER_DLL).is_file() {
        return Err(tr(format!("{LAYER_DLL} is missing in {}", bin.display()), format!("{LAYER_DLL} fehlt in {}", bin.display())));
    }

    let manifest = paths::manifest_path();
    std::fs::write(&manifest, paths::manifest_json()).map_err(|e| format!("Manifest: {e}"))?;
    report.push(format!("Manifest: {}", manifest.display()));

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(IMPLICIT_LAYER_KEY)
        .map_err(|e| format!("Registry: {e}"))?;
    // Alte Eintraege von uns (anderer Pfad) entfernen.
    let ours = paths::LAYER_NAME.to_lowercase();
    let stale: Vec<String> = key
        .enum_values()
        .flatten()
        .map(|(n, _)| n)
        .filter(|n| n.to_lowercase().contains(&ours) && n.to_lowercase() != manifest.to_string_lossy().to_lowercase())
        .collect();
    for n in stale {
        let _ = key.delete_value(&n);
        report.push(format!("{} {n}", tr("removed old entry:", "alten Eintrag entfernt:")));
    }
    key.set_value(manifest.as_os_str(), &0u32).map_err(|e| format!("Registry: {e}"))?;
    report.push(format!(r"{} HKCU\{IMPLICIT_LAYER_KEY}", tr("Registered:", "Registriert:")));

    let cfg = paths::config_path();
    if !cfg.is_file() {
        Config::default().save(&cfg).map_err(|e| format!("{} {e}", tr("Settings:", "Einstellungen:")))?;
        report.push(format!("{} {}", tr("Settings created:", "Einstellungen angelegt:"), cfg.display()));
    }
    let _ = std::fs::create_dir_all(paths::log_dir());
    Ok(report)
}

/// Traegt den Layer aus. Dateien und Einstellungen bleiben erhalten.
pub fn uninstall() -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(IMPLICIT_LAYER_KEY, KEY_ALL_ACCESS) {
        let ours = paths::LAYER_NAME.to_lowercase();
        let names: Vec<String> =
            key.enum_values().flatten().map(|(n, _)| n).filter(|n| n.to_lowercase().contains(&ours)).collect();
        for n in names {
            key.delete_value(&n).map_err(|e| format!("Registry: {e}"))?;
            report.push(format!("{} {n}", tr("unregistered:", "ausgetragen:")));
        }
    }
    if report.is_empty() {
        report.push(tr("was not registered", "war nicht eingetragen").into());
    }
    Ok(report)
}
