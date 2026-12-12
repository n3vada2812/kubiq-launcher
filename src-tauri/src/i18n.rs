//! Language for messages Rust sends to the UI (progress stages, errors).
//!
//! The UI resolves the "language" setting ("auto" = system language) and tells Rust with
//! `set_language` on start and on every change. Messages are written with both texts side by
//! side, `tr!("Lade …", "Loading …")`, so the German and English stay next to each other and
//! nothing can get out of step with a separate dictionary.

use std::sync::atomic::{AtomicBool, Ordering};

/// true = German. Until the UI says otherwise English (the base language).
#[cfg(not(test))]
static GERMAN: AtomicBool = AtomicBool::new(false);

// Tests run in parallel threads: each test gets its own language, so a test that switches to
// German can't change what another one sees.
#[cfg(test)]
thread_local! {
    static GERMAN: AtomicBool = const { AtomicBool::new(false) };
}

pub fn german() -> bool {
    #[cfg(not(test))]
    return GERMAN.load(Ordering::Relaxed);
    #[cfg(test)]
    return GERMAN.with(|g| g.load(Ordering::Relaxed));
}

#[tauri::command]
pub fn set_language(lang: String) {
    #[cfg(not(test))]
    GERMAN.store(lang == "de", Ordering::Relaxed);
    #[cfg(test)]
    GERMAN.with(|g| g.store(lang == "de", Ordering::Relaxed));
}

/// Picks one of two fixed texts, for places that need a `&'static str` (tables, labels).
pub fn pick(de: &'static str, en: &'static str) -> &'static str {
    if german() { de } else { en }
}

/// `tr!("Deutsch {x}", "English {x}")`: a `String` in the current language. Both texts are
/// `format!` strings, so they can use the same variables.
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(,)?) => {
        if $crate::i18n::german() { format!($de) } else { format!($en) }
    };
    ($de:literal, $en:literal, $($arg:tt)+) => {
        if $crate::i18n::german() { format!($de, $($arg)+) } else { format!($en, $($arg)+) }
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn switches() {
        let n = 3;
        super::set_language("de".into());
        assert_eq!(tr!("{n} Mods fehlen", "{n} mods missing"), "3 Mods fehlen");
        super::set_language("en".into());
        assert_eq!(tr!("{} Mods fehlen", "{} mods missing", n), "3 mods missing");
    }
}
