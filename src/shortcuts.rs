//! Atajos globales para abrir y cerrar la ventana en Windows y macOS. En Linux los pone el escritorio, porque Wayland no
//! deja que una app escuche el teclado de las demás.
use crate::lang::tr;
use eframe::egui::{self, Key};
use global_hotkey::hotkey::{HotKey, Modifiers};
use std::io;

pub const EXAMPLE: &str = if cfg!(windows) { "Ctrl+Shift+Space" } else { "Cmd+Shift+Space" };

/// Lee los atajos separados por comas.
pub fn parse(text: &str) -> io::Result<Vec<HotKey>> {
    text.split(',').map(str::trim).filter(|shortcut| !shortcut.is_empty()).map(one).collect()
}

/// Añade a los atajos ya escritos el que se acaba de pulsar, salvo que ya esté.
pub fn add(text: &str, pressed: &str) -> io::Result<String> {
    let shortcut = one(pressed)?;
    let text = text.trim().trim_end_matches(',').trim_end();
    Ok(match parse(text) {
        Ok(all) if all.contains(&shortcut) => text.into(),
        _ if text.is_empty() => pressed.into(),
        _ => format!("{text}, {pressed}"),
    })
}

/// Lo pulsado, escrito como en los ajustes. `None` si es solo un modificador; una tecla que no sirve la rechaza `add`.
pub fn pressed(event: &egui::Event, now: egui::Modifiers) -> Option<String> {
    let (key, modifiers) = match event {
        // Los atajos globales van por la posición de la tecla, no por la letra que escribe.
        egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers } => {
            (physical_key.unwrap_or(*key), *modifiers)
        }
        // egui convierte estas combinaciones, también con Mayús, y no dice qué teclas eran.
        egui::Event::Copy => (Key::C, now),
        egui::Event::Cut => (Key::X, now),
        egui::Event::Paste(_) | egui::Event::PasteImage(_) => (Key::V, now),
        _ => return None,
    };
    let name = match key {
        Key::ShiftLeft
        | Key::ShiftRight
        | Key::ControlLeft
        | Key::ControlRight
        | Key::AltLeft
        | Key::AltRight
        | Key::SuperLeft
        | Key::SuperRight => return None,
        Key::Backtick => "Backquote",
        Key::Equals => "Equal",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Plus => "NumpadAdd",
        key => key.name(),
    };
    let held = [(modifiers.ctrl, "Ctrl+"), (modifiers.alt, "Alt+"), (modifiers.mac_cmd, "Cmd+"), (modifiers.shift, "Shift+")];
    Some(held.into_iter().filter(|(held, _)| *held).map(|(_, name)| name).collect::<String>() + name)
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

    #[test]
    fn records_what_is_pressed() {
        let press = |key, physical_key, modifiers| {
            let event = egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers };
            pressed(&event, modifiers)
        };
        let (cmd, shift) = (egui::Modifiers::MAC_CMD, egui::Modifiers::SHIFT);
        assert_eq!(press(Key::Space, None, cmd | shift).unwrap(), "Cmd+Shift+Space");
        // En un teclado AZERTY, la Q está donde la A.
        assert_eq!(press(Key::Q, Some(Key::A), egui::Modifiers::CTRL).unwrap(), "Ctrl+A");
        assert_eq!(press(Key::ShiftLeft, Some(Key::ShiftLeft), shift), None);
        assert_eq!(pressed(&egui::Event::Paste("x".into()), cmd | shift).unwrap(), "Cmd+Shift+V");
        // Una tecla que no sirve se ve en el aviso, en lugar de no pasar nada.
        assert!(add("", &press(Key::Menu, None, egui::Modifiers::CTRL).unwrap()).is_err());
        // Todas las que se ofrecen se entienden después, y por la misma tecla.
        for key in [Key::Backtick, Key::Equals, Key::OpenBracket, Key::CloseBracket, Key::Plus, Key::ArrowUp, Key::Num1, Key::F12]
        {
            assert!(one(&press(key, None, egui::Modifiers::CTRL).unwrap()).is_ok(), "{key:?}");
        }
    }

    #[test]
    fn adds_without_repeating() {
        assert_eq!(add("", "Cmd+Shift+V").unwrap(), "Cmd+Shift+V");
        assert_eq!(add("Alt+F9, ", "Cmd+Shift+V").unwrap(), "Alt+F9, Cmd+Shift+V");
        assert_eq!(add("shift+cmd+v", "Cmd+Shift+V").unwrap(), "shift+cmd+v");
        assert!(add("Alt+F9", "V").is_err());
    }
}
