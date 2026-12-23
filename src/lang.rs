//! Idioma de la interfaz: inglés, o español si se elige en los ajustes. Cada texto lleva los dos juntos, donde se usa.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static SPANISH: AtomicBool = AtomicBool::new(false);

pub fn set(spanish: bool) {
    SPANISH.store(spanish, Relaxed);
}

pub fn tr(english: &'static str, spanish: &'static str) -> &'static str {
    if SPANISH.load(Relaxed) { spanish } else { english }
}
