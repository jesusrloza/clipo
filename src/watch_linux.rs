use crate::lang::tr;
use crate::{daemon, ocr, service, tray};
use std::error::Error;
use std::path::Path;
use std::time::Duration;
use x11_clipboard::{Atom, Clipboard, error::Error as ClipError};
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{ConnectionExt, SelectionEventMask};
use x11rb::wrapper::ConnectionExt as _;

/// Usa X11 (vía XWayland) porque GNOME no deja que una app Wayland sin foco lea el portapapeles.
pub fn run(dir: &Path) -> Result<(), Box<dyn Error>> {
    let Some(_name) = service::claim(service::DAEMON)? else {
        println!("{}", tr("clipo is already running.", "clipo ya está en marcha."));
        return Ok(());
    };
    let clipboard = Clipboard::new()?;
    let mut reader = arboard::Clipboard::new()?;
    let atoms = &clipboard.getter.atoms;
    let secret_hint = clipboard.getter.get_atom("x-kde-passwordManagerHint")?;

    // Conexión aparte solo para los avisos: `Clipboard::load_wait` pierde las copias hechas mientras procesa otra.
    let (changes, screen) = x11rb::connect(None)?;
    let root = changes.setup().roots[screen].root;
    changes.xfixes_query_version(5, 0)?.reply()?;
    changes.xfixes_select_selection_input(root, atoms.clipboard, SelectionEventMask::SET_SELECTION_OWNER)?.check()?;
    eprintln!("clipo: {} {}", tr("watching the clipboard; history in", "vigilando el portapapeles; historial en"), dir.display());

    let tray = tray::show(dir);
    let read_images = ocr::start(dir);
    let mut changed = false;
    loop {
        if !changed {
            changes.wait_for_event()?;
        }
        while changes.poll_for_event()?.is_some() {}

        // Los gestores de contraseñas marcan así lo que no debe guardarse.
        let secret = is_secret(&clipboard, secret_hint)?;
        // `x11_clipboard` tarda segundos con textos grandes; arboard no.
        let copied = daemon::read(&mut reader);

        // Si hubo otra copia entre las dos lecturas, la marca y el texto pueden no corresponderse: se lee de nuevo.
        changes.sync()?;
        changed = changes.poll_for_event()?.is_some();
        if changed {
            continue;
        }

        if let Some((is_image, error)) = daemon::keep(dir, copied, secret) {
            tray::refresh(&tray, error);
            if is_image {
                let _ = read_images.send(()); // el hilo vive tanto como el daemon
            }
        }
    }
}

fn is_secret(clipboard: &Clipboard, hint: Atom) -> Result<bool, ClipError> {
    let atoms = &clipboard.getter.atoms;
    match clipboard.load(atoms.clipboard, hint, atoms.property, Duration::from_secs(1)) {
        Ok(value) => Ok(value == b"secret"),
        // Algunas apps (xclip) contestan con el texto normal en vez de «no tengo esa marca».
        Err(ClipError::UnexpectedType(_)) => Ok(false),
        // Ante la duda, no se guarda.
        Err(ClipError::Timeout) => Ok(true),
        Err(e) => Err(e),
    }
}
