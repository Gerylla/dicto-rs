//! Zweisprachigkeit: Fehlermeldungen und Ausgaben auf Deutsch oder Englisch.
//!
//! `tr!("Deutsch {x}", "English {x}")` wählt zur Laufzeit die passende Sprache.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    De,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(1);

pub fn set_lang(l: Lang) {
    LANG.store(if l == Lang::De { 0 } else { 1 }, Ordering::Relaxed);
}

thread_local! {
    /// Nur für Tests: Sprache für den aktuellen Thread festlegen, ohne andere Tests zu stören.
    static OVERRIDE: std::cell::Cell<Option<Lang>> = const { std::cell::Cell::new(None) };
}

/// Sprache nur für den aktuellen Thread (Tests).
pub fn set_thread_lang(l: Lang) {
    OVERRIDE.with(|o| o.set(Some(l)));
}

/// Führt `f` in einer bestimmten Sprache aus (z.B. Meldungen an den Browser in der Sprache der App)
/// und stellt danach die vorherige wieder her.
pub fn with_lang<T>(l: Option<Lang>, f: impl FnOnce() -> T) -> T {
    let Some(l) = l else { return f() };
    let before = OVERRIDE.with(|o| o.replace(Some(l)));
    let out = f();
    OVERRIDE.with(|o| o.set(before));
    out
}

pub fn lang() -> Lang {
    if let Some(l) = OVERRIDE.with(|o| o.get()) {
        return l;
    }
    if LANG.load(Ordering::Relaxed) == 0 { Lang::De } else { Lang::En }
}

pub fn is_de() -> bool {
    lang() == Lang::De
}

/// "de", "de-AT", "de_DE.UTF-8" → Deutsch, alles andere → Englisch.
pub fn parse(code: &str) -> Lang {
    if code.trim().to_lowercase().starts_with("de") { Lang::De } else { Lang::En }
}

/// Text in der aktuellen Sprache, mit `format!`-Platzhaltern.
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::is_de() { format!($de $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}
