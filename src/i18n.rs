//! Lingua dell'interfaccia: italiano o inglese. Ogni testo visibile passa da `t(italiano, inglese)`,
//! così le due versioni stanno una accanto all'altra e nessuna frase resta senza traduzione.
//! Nella finestra impostazioni (Slint) la stessa scelta arriva tramite il global `L`.

use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

/// Valori di `Config::lang`.
pub const LANGS: [&str; 3] = ["auto", "it", "en"];

/// Imposta la lingua da "it", "en" o "auto" (quella dell'interfaccia di Windows).
pub fn set(lang: &str) {
    let en = match lang {
        "it" => false,
        "en" => true,
        _ => !windows_is_italian(),
    };
    EN.store(en, Ordering::Relaxed);
}

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// Il testo nella lingua attuale.
pub fn t(it: &'static str, en: &'static str) -> &'static str {
    if self::en() { en } else { it }
}

fn windows_is_italian() -> bool {
    // LANGID: i 10 bit bassi sono la lingua principale; 0x10 = italiano.
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    id & 0x3FF == 0x10
}
