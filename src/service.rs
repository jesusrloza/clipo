//! Arrancar, parar y consultar el daemon, y cerrar la ventana. A cada uno se le encuentra por su nombre; daemon solo hay
//! uno a la vez.
#[cfg_attr(target_os = "linux", path = "names_linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "names_desktop.rs")]
mod names;

use crate::lang::tr;
pub use names::{claim, pid};
use std::error::Error;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, thread};

pub const DAEMON: &str = "lab.clipo.Daemon";
pub const WINDOW: &str = "lab.clipo.Window";

/// Arranca el daemon si no está en marcha: como servicio si está instalado y, si no, suelto.
pub fn start() -> Result<(), Box<dyn Error>> {
    if pid(DAEMON)?.is_some() {
        return Ok(());
    }
    if !systemctl("start") {
        let mut daemon = Command::new(env::current_exe()?);
        daemon.arg("daemon").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // En su propio grupo de procesos, para que Ctrl+C en la terminal no lo cierre.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut daemon, 0);
        daemon.spawn()?;
    }
    for _ in 0..40 {
        if pid(DAEMON)?.is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(tr(
        "the daemon does not start; run \"clipo daemon\" to see the error",
        "el daemon no arranca; ejecuta «clipo daemon» para ver el error",
    )
    .into())
}

pub fn stop() -> Result<(), Box<dyn Error>> {
    systemctl("stop");
    // Si no era el servicio, sigue en marcha.
    close(DAEMON)?;
    Ok(())
}

/// Cierra el proceso que tiene el nombre. Devuelve si lo había.
pub fn close(name: &'static str) -> Result<bool, Box<dyn Error>> {
    let Some(pid) = pid(name)? else { return Ok(false) };
    #[cfg(unix)]
    let mut kill = Command::new("kill");
    #[cfg(windows)]
    let mut kill = {
        let mut kill = Command::new("taskkill");
        let hidden = windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        std::os::windows::process::CommandExt::creation_flags(kill.args(["/F", "/PID"]), hidden);
        kill
    };
    kill.arg(pid.to_string()).stdout(Stdio::null()).status()?;
    Ok(true)
}

/// Solo Linux instala un servicio; en Windows y macOS la sesión arranca el daemon directamente.
fn systemctl(action: &str) -> bool {
    if cfg!(not(target_os = "linux")) {
        return false;
    }
    let mut command = Command::new("systemctl");
    command.args(["--user", action, "clipo"]).stdout(Stdio::null()).stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}
