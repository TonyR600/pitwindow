//! Protokoll nach `%USERPROFILE%\PitWindow\logs\<spiel>.log`.
//! Wird bei jedem Spielstart neu angelegt und ist auf 4 MB begrenzt.

use std::io::Write;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

struct Log {
    file: Option<std::fs::File>,
    tried: bool,
    written: usize,
}

static LOG: Mutex<Log> = Mutex::new(Log { file: None, tried: false, written: 0 });
static START: LazyLock<Instant> = LazyLock::new(Instant::now);
const LIMIT: usize = 4 * 1024 * 1024;

/// Dateiname der laufenden .exe (fuer Tests per `PITWINDOW_EXE_OVERRIDE` aenderbar).
pub fn exe_name() -> String {
    if let Ok(v) = std::env::var("PITWINDOW_EXE_OVERRIDE") {
        if !v.trim().is_empty() {
            return v;
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "unbekannt.exe".into())
}

pub fn write(msg: &str) {
    let elapsed = START.elapsed().as_secs_f64();
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if !log.tried {
        log.tried = true;
        let dir = pitwindow_core::paths::log_dir();
        let _ = std::fs::create_dir_all(&dir);
        let exe = exe_name();
        let stem = exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(&exe).to_string();
        let safe: String = stem
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
            .collect();
        log.file = std::fs::File::create(dir.join(format!("{safe}.log"))).ok();
    }
    if log.written > LIMIT {
        return;
    }
    let line = format!("[{elapsed:9.3}s] {msg}\n");
    log.written += line.len();
    if let Some(f) = log.file.as_mut() {
        let _ = f.write_all(line.as_bytes());
        let _ = f.flush();
    }
}

macro_rules! log {
    ($($t:tt)*) => { $crate::log::write(&format!($($t)*)) };
}
pub(crate) use log;
