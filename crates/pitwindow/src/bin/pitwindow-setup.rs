//! Kommandozeilen-Setup: `pitwindow-setup install | uninstall | status`

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    let code = match cmd.as_str() {
        "install" => print(pitwindow::install()),
        "uninstall" => print(pitwindow::uninstall()),
        "status" => {
            let s = pitwindow::status();
            println!("Layer eingetragen : {}", yes(s.registered));
            println!("DLL vorhanden     : {}", yes(s.dll_present));
            println!("Manifest vorhanden: {}", yes(s.manifest_present));
            println!("Einstellungen     : {}", pitwindow_core::paths::config_path().display());
            println!("Aktive Runtime    : {}", s.active_runtime.as_deref().unwrap_or("?"));
            println!("Implizite Layer:");
            for l in &s.layers {
                println!(
                    "  [{}] {} {}",
                    if l.enabled { "an " } else { "aus" },
                    if l.machine_wide { "HKLM" } else { "HKCU" },
                    l.manifest
                );
            }
            if s.ok() { 0 } else { 1 }
        }
        _ => {
            eprintln!("Aufruf: pitwindow-setup install | uninstall | status");
            2
        }
    };
    std::process::exit(code);
}

fn yes(b: bool) -> &'static str {
    if b { "ja" } else { "NEIN" }
}

fn print(r: Result<Vec<String>, String>) -> i32 {
    match r {
        Ok(lines) => {
            for l in lines {
                println!("{l}");
            }
            println!("Fertig.");
            0
        }
        Err(e) => {
            eprintln!("Fehler: {e}");
            1
        }
    }
}
