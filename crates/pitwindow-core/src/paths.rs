//! Speicherorte. Alles liegt in `%USERPROFILE%\PitWindow` (nicht in AppData),
//! damit Spiele, Desktop-Programm und Installer garantiert denselben Ordner sehen.
//! Mit der Umgebungsvariable `PITWINDOW_HOME` laesst sich der Ordner umlenken
//! (wird von den Tests benutzt).

use std::path::PathBuf;

/// Name des OpenXR-API-Layers (muss mit `XR_APILAYER_` beginnen).
pub const LAYER_NAME: &str = "XR_APILAYER_PITWINDOW_passthrough_masks";
/// Ist diese Umgebungsvariable gesetzt, laedt der OpenXR-Loader den Layer nicht.
pub const DISABLE_ENV: &str = "PITWINDOW_DISABLE";
/// Dateiname der Layer-DLL.
pub const LAYER_DLL: &str = "pitwindow_layer.dll";
/// Registry-Schluessel fuer implizite OpenXR-Layer (unter HKCU).
pub const IMPLICIT_LAYER_KEY: &str = r"Software\Khronos\OpenXR\1\ApiLayers\Implicit";

pub fn home_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("PITWINDOW_HOME") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("PitWindow")
}

/// Einstellungsdatei. `PITWINDOW_CONFIG` lenkt nur diese Datei um, etwa um das
/// Desktop-Programm mit Beispielmasken zu oeffnen.
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("PITWINDOW_CONFIG") {
        return PathBuf::from(p);
    }
    home_dir().join("config.toml")
}

pub fn log_dir() -> PathBuf {
    home_dir().join("logs")
}

pub fn bin_dir() -> PathBuf {
    home_dir().join("bin")
}

pub fn manifest_path() -> PathBuf {
    bin_dir().join(format!("{LAYER_NAME}.json"))
}

/// Inhalt der Layer-Manifest-Datei. Die DLL liegt im selben Ordner.
pub fn manifest_json() -> String {
    format!(
        r#"{{
  "file_format_version": "1.0.0",
  "api_layer": {{
    "name": "{LAYER_NAME}",
    "library_path": ".\\{LAYER_DLL}",
    "api_version": "1.0",
    "implementation_version": "1",
    "description": "PitWindow: Passthrough-Masken (Chroma-Key) fuer Virtual Desktop",
    "functions": {{
      "xrNegotiateLoaderApiLayerInterface": "xrNegotiateLoaderApiLayerInterface"
    }},
    "disable_environment": "{DISABLE_ENV}"
  }}
}}
"#
    )
}
