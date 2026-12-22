// En Windows, sin consola: si no, con la ventana saldría también una de terminal.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod config;
mod daemon;
mod history;
mod kind;
mod ocr;
#[cfg(not(target_os = "linux"))]
mod pasteboard;
mod qr;
mod secrets;
mod service;
#[cfg(not(target_os = "linux"))]
mod shortcuts;
mod theme;
#[cfg_attr(target_os = "linux", path = "tray_linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "tray_desktop.rs")]
mod tray;
#[cfg_attr(target_os = "linux", path = "watch_linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "watch_desktop.rs")]
mod watch;
mod window;

use std::error::Error;

const HELP: &str = "clipo: historial del portapapeles

  clipo          abre la ventana (y arranca el daemon si hace falta)
  clipo toggle   abre la ventana, o la cierra si ya está abierta; para un atajo de teclado
  clipo start    arranca el daemon en segundo plano
  clipo stop     lo para
  clipo status   dice si está en marcha
  clipo daemon   lo ejecuta en esta terminal, para ver sus mensajes
  clipo help     esta ayuda";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `start` espera a tener el daemon en marcha: si no, él heredaría la terminal y se cerraría con ella.
    if !matches!(args.first().map(String::as_str), None | Some("toggle" | "start" | "forget")) {
        use_terminal();
    }
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => window::run(history::open()?),
        ["toggle"] => {
            if service::close(service::WINDOW)? {
                return Ok(());
            }
            window::run(history::open()?)
        }
        ["daemon"] => watch::run(&history::open()?),
        ["start"] => {
            let started = service::start();
            use_terminal();
            started
        }
        // Interno: lo lanza la ventana al copiar una contraseña.
        #[cfg(not(target_os = "linux"))]
        ["forget", count] => window::forget(count.parse()?),
        ["stop"] => service::stop(),
        ["status"] => {
            match service::pid(service::DAEMON)? {
                Some(pid) => println!("en marcha (proceso {pid}), {} copias", history::count(&history::open()?)?),
                None => println!("parado; arráncalo con «clipo start»"),
            }
            Ok(())
        }
        ["help" | "-h" | "--help"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(format!("no conozco esa orden\n\n{HELP}").into()),
    }
}

/// Un programa de Windows sin consola no escribe en la terminal desde la que se abrió, salvo que lo pida.
fn use_terminal() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: sin punteros. Falla si no se abrió desde una terminal, y entonces no hay a quién escribir.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}
