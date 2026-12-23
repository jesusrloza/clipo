//! Ofrece un texto en el portapapeles de X11 y lo entrega a quien lo pida. No lo hace arboard porque la 3.7.0 anuncia
//! `text/plain` y no lo entrega, y Chrome en Wayland pegaba vacío (1Password/arboard#260).
use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
    SelectionRequestEvent, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        UTF8_STRING,
        PLAIN: b"text/plain;charset=utf-8",
        HTML: b"text/html",
        SECRET: b"x-kde-passwordManagerHint",
    }
}

/// Con `html`, quien lo pida lo recibe con su formato. Espera hasta que se copie otra cosa. Si antes llega `end`, vacía el portapapeles. Con `secret`, ni clipo ni otros
/// gestores lo guardan en su historial.
pub fn text(text: &str, html: Option<&str>, secret: bool, end: Option<Instant>) -> Result<(), Box<dyn Error>> {
    let (x, screen) = x11rb::connect(None)?;
    let atoms = Atoms::new(&x)?.reply()?;
    let (window, root) = (x.generate_id()?, x.setup().roots[screen].root);
    let class = WindowClass::INPUT_OUTPUT;
    x.create_window(COPY_DEPTH_FROM_PARENT, window, root, 0, 0, 1, 1, 0, class, 0, &CreateWindowAux::new())?.check()?;
    x.set_selection_owner(window, atoms.CLIPBOARD, CURRENT_TIME)?.check()?;
    loop {
        let event = match end {
            None => x.wait_for_event()?,
            Some(end) => match x.poll_for_event()? {
                Some(event) => event,
                None if Instant::now() < end => {
                    thread::sleep(Duration::from_millis(20));
                    continue;
                }
                None => {
                    // Aún con la conexión abierta: al morir el dueño, GNOME conserva lo último que tuvo.
                    arboard::Clipboard::new()?.clear()?;
                    return Ok(());
                }
            },
        };
        match event {
            Event::SelectionClear(_) => return Ok(()),
            Event::SelectionRequest(request) => answer(&x, &atoms, &request, text, html, secret)?,
            _ => {}
        }
    }
}

fn answer(
    x: &impl Connection,
    atoms: &Atoms,
    request: &SelectionRequestEvent,
    text: &str,
    html: Option<&str>,
    secret: bool,
) -> Result<(), Box<dyn Error>> {
    let &SelectionRequestEvent { requestor, selection, target, time, .. } = request;
    // Los programas antiguos no dicen dónde dejarlo.
    let property = if request.property == NONE { target } else { request.property };
    let put = |bytes: &[u8]| x.change_property8(PropMode::REPLACE, requestor, property, target, bytes);
    let sent = if target == atoms.TARGETS {
        let mut targets: Vec<Atom> = vec![atoms.TARGETS, atoms.UTF8_STRING, atoms.PLAIN];
        targets.extend(html.map(|_| atoms.HTML));
        targets.extend(secret.then_some(atoms.SECRET));
        x.change_property32(PropMode::REPLACE, requestor, property, AtomEnum::ATOM, &targets)
    } else if target == atoms.UTF8_STRING || target == atoms.PLAIN {
        put(text.as_bytes())
    } else if let Some(html) = html.filter(|_| target == atoms.HTML) {
        put(html.as_bytes())
    } else if secret && target == atoms.SECRET {
        put(b"secret")
    } else {
        Err(x11rb::errors::ConnectionError::UnsupportedExtension)
    };
    // Si quien lo pidió ya no está, no es un fallo nuestro.
    let sent = sent.is_ok_and(|sent| sent.check().is_ok());
    let property = if sent { property } else { NONE };
    let notify =
        SelectionNotifyEvent { response_type: SELECTION_NOTIFY_EVENT, sequence: 0, time, requestor, selection, target, property };
    x.send_event(false, requestor, EventMask::NO_EVENT, notify)?.ignore_error();
    x.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn paste(target: &str) -> String {
        let output = Command::new("xclip").args(["-o", "-selection", "clipboard", "-t", target]).output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    #[ignore = "cambia el portapapeles; necesita X11 y xclip"]
    fn serves_every_format_it_announces_and_only_clears_its_own_copy() {
        let offer = |seconds| {
            let copy = thread::spawn(move || {
                super::text("contraseña", Some("<b>contraseña</b>"), true, Some(Instant::now() + Duration::from_secs(seconds)))
                    .unwrap()
            });
            thread::sleep(Duration::from_millis(400));
            copy
        };
        let first = offer(20);
        for target in ["UTF8_STRING", "text/plain;charset=utf-8"] {
            assert_eq!(paste(target), "contraseña", "{target}");
        }
        assert_eq!(paste("text/html"), "<b>contraseña</b>");
        assert_eq!(paste("x-kde-passwordManagerHint"), "secret");
        assert!(paste("TARGETS").contains("text/plain;charset=utf-8"));

        let second = offer(2);
        first.join().unwrap();
        assert_eq!(paste("UTF8_STRING"), "contraseña", "la primera copia vació la segunda");
        second.join().unwrap();
        assert_eq!(paste("UTF8_STRING"), "");
    }
}
