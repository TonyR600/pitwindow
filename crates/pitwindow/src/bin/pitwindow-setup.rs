//! Command line setup: `pitwindow-setup install | uninstall | status | lang`
//!
//! Output follows the PitWindow language setting (like the desktop program).

use pitwindow_core::lang::{Lang, set_current, tr};
use pitwindow_core::{Config, paths};

fn main() {
    let lang = Config::load(&paths::config_path()).map(|c| c.lang()).unwrap_or_else(|_| pitwindow_core::lang::system());
    set_current(lang);

    let cmd = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    let code = match cmd.as_str() {
        "install" => print(pitwindow::install()),
        "uninstall" => print(pitwindow::uninstall()),
        "lang" => {
            // Used by the PowerShell scripts to speak the same language.
            println!("{}", if lang == Lang::De { "de" } else { "en" });
            0
        }
        "status" => {
            let s = pitwindow::status();
            let rows = [
                (tr("Layer registered", "Layer eingetragen"), yes(s.registered).to_string()),
                (tr("DLL present", "DLL vorhanden"), yes(s.dll_present).to_string()),
                (tr("Manifest present", "Manifest vorhanden"), yes(s.manifest_present).to_string()),
                (tr("Settings", "Einstellungen"), paths::config_path().display().to_string()),
                (tr("Active runtime", "Aktive Runtime"), s.active_runtime.clone().unwrap_or_else(|| "?".into())),
            ];
            let w = rows.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
            for (k, v) in rows {
                println!("{k:<w$} : {v}");
            }
            println!("{}", tr("Implicit layers:", "Implizite Layer:"));
            for l in &s.layers {
                println!(
                    "  [{}] {} {}",
                    if l.enabled { tr("on ", "an ") } else { tr("off", "aus") },
                    if l.machine_wide { "HKLM" } else { "HKCU" },
                    l.manifest
                );
            }
            if s.ok() { 0 } else { 1 }
        }
        _ => {
            eprintln!("{} pitwindow-setup install | uninstall | status | lang", tr("Usage:", "Aufruf:"));
            2
        }
    };
    std::process::exit(code);
}

fn yes(b: bool) -> &'static str {
    if b { tr("yes", "ja") } else { tr("NO", "NEIN") }
}

fn print(r: Result<Vec<String>, String>) -> i32 {
    match r {
        Ok(lines) => {
            for l in lines {
                println!("{l}");
            }
            println!("{}", tr("Done.", "Fertig."));
            0
        }
        Err(e) => {
            eprintln!("{} {e}", tr("Error:", "Fehler:"));
            1
        }
    }
}
