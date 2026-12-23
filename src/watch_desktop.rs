//! Windows y macOS dejan leer el portapapeles a cualquier programa y llevan la cuenta de los cambios: basta con mirarla.
use crate::lang::tr;
use crate::pasteboard::{change_count, is_secret};
use crate::tray::Event;
use crate::{daemon, ocr, service, tray};
use std::error::Error;
use std::path::Path;
use std::thread;
use std::time::Duration;
use winit::event_loop::EventLoopProxy;

pub fn run(dir: &Path) -> Result<(), Box<dyn Error>> {
    // Lo que ya estuviera copiado no se guarda, igual que en Linux.
    let start = change_count();
    let Some(_name) = service::claim(service::DAEMON)? else {
        println!("{}", tr("clipo is already running.", "clipo ya está en marcha."));
        return Ok(());
    };
    eprintln!("clipo: {} {}", tr("watching the clipboard; history in", "vigilando el portapapeles; historial en"), dir.display());
    let history = dir.to_path_buf();
    tray::run(dir, move |events| {
        if let Err(e) = watch(&history, start, &events) {
            let _ = events.send_event(Event::Copied(Some(format!(
                "{}: {e}",
                tr("Cannot read the clipboard", "No puedo leer el portapapeles")
            ))));
        }
    })
}

fn watch(dir: &Path, mut seen: i64, events: &EventLoopProxy<Event>) -> Result<(), arboard::Error> {
    let mut reader = arboard::Clipboard::new()?;
    let read_images = ocr::start(dir);
    loop {
        thread::sleep(Duration::from_millis(250));
        let now = change_count();
        if now == seen {
            continue;
        }
        let secret = is_secret();
        let copied = daemon::read(&mut reader);
        // Otro programa lo tiene abierto, o hubo otra copia entre las dos lecturas: se lee de nuevo.
        if matches!(copied, Err(arboard::Error::ClipboardOccupied)) || change_count() != now {
            continue;
        }
        seen = now;
        if let Some((is_image, error)) = daemon::keep(dir, copied, secret) {
            if events.send_event(Event::Copied(error)).is_err() {
                return Ok(());
            }
            if is_image {
                let _ = read_images.send(()); // el hilo vive tanto como el daemon
            }
        }
    }
}
