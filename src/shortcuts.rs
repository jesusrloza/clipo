//! Atajos globales para abrir y cerrar la ventana en Windows y macOS. En Linux los pone el escritorio, porque Wayland no
//! deja que una app escuche el teclado de las demás.
use crate::lang::tr;
use global_hotkey::hotkey::{HotKey, Modifiers};
use std::io;

pub const EXAMPLE: &str = if cfg!(windows) { "Ctrl+Shift+Space" } else { "Cmd+Shift+Space" };

/// Lee los atajos separados por comas.
pub fn parse(text: &str) -> io::Result<Vec<HotKey>> {
    text.split(',').map(str::trim).filter(|shortcut| !shortcut.is_empty()).map(one).collect()
}

fn one(text: &str) -> io::Result<HotKey> {
    let error = |why: &str| {
        io::Error::other(format!(
            "{} «{text}» {why}; {}: {EXAMPLE}",
            tr("shortcut", "el atajo"),
            tr("for example", "por ejemplo")
        ))
    };
    let shortcut: HotKey = text.parse().map_err(|_| error(tr("is not valid", "no se entiende")))?;
    // Una tecla suelta, o con Mayús, dejaría de escribir en todos los programas. Las de función, no.
    let function = shortcut.key.to_string().strip_prefix('F').is_some_and(|number| number.parse::<u8>().is_ok());
    if !function && !shortcut.mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META) {
        return Err(error(tr("needs Ctrl, Alt or Cmd", "necesita Ctrl, Alt o Cmd")));
    }
    Ok(shortcut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_several_and_rejects_what_would_break_typing() {
        assert_eq!(parse("").unwrap(), []);
        assert_eq!(parse(EXAMPLE).unwrap().len(), 1);
        assert_eq!(parse(" ctrl+alt+v , Cmd+Shift+1, F9,").unwrap().len(), 3);
        for bad in ["v", "Shift+V", "Ctrl+", "Ctrl+ñandú", "Ctrl+V+B"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
