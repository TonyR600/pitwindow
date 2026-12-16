//! Language selection (English / German).
//!
//! Texts live next to the code that shows them, as pairs: `lang.t("English", "Deutsch")`.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// The setting as stored in config.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Follow the Windows display language (German if Windows is German, otherwise English).
    #[default]
    Auto,
    En,
    De,
}

/// The language actually used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

impl Language {
    pub fn resolve(self) -> Lang {
        match self {
            Language::En => Lang::En,
            Language::De => Lang::De,
            Language::Auto => system(),
        }
    }
}

impl Lang {
    /// Picks the text for this language.
    pub fn t<T>(self, en: T, de: T) -> T {
        match self {
            Lang::En => en,
            Lang::De => de,
        }
    }

    pub fn is_de(self) -> bool {
        self == Lang::De
    }

    /// Number with the decimal separator of the language.
    pub fn num(self, v: f32, decimals: usize) -> String {
        let s = format!("{v:.decimals$}");
        if self.is_de() { s.replace('.', ",") } else { s }
    }
}

/// Windows display language, read once.
pub fn system() -> Lang {
    static SYS: OnceLock<Lang> = OnceLock::new();
    *SYS.get_or_init(detect)
}

#[cfg(windows)]
fn detect() -> Lang {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // Primary language id 0x07 = German.
    let id = unsafe { GetUserDefaultUILanguage() };
    if id & 0x3ff == 0x07 { Lang::De } else { Lang::En }
}

#[cfg(not(windows))]
fn detect() -> Lang {
    let v = std::env::var("LANG").unwrap_or_default();
    if v.starts_with("de") { Lang::De } else { Lang::En }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Sets the language for [`tr`] (used by the desktop program).
pub fn set_current(lang: Lang) {
    CURRENT.store(if lang.is_de() { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn current() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 { Lang::De } else { Lang::En }
}

/// Text in the current language.
pub fn tr<T>(en: T, de: T) -> T {
    current().t(en, de)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_and_numbers() {
        assert_eq!(Lang::En.t("Width", "Breite"), "Width");
        assert_eq!(Lang::De.t("Width", "Breite"), "Breite");
        assert_eq!(Lang::De.num(1.25, 1), "1,2");
        assert_eq!(Lang::En.num(40.0, 1), "40.0");
        assert_eq!(Language::De.resolve(), Lang::De);
        let s: Language = toml::from_str::<std::collections::BTreeMap<String, Language>>("l = \"en\"").unwrap()["l"];
        assert_eq!(s, Language::En);
    }
}
