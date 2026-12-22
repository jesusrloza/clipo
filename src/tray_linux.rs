//! El icono de la barra superior: está mientras el daemon vigila, y desaparece con él.
use crate::history;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem};
use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::{env, fs, io, thread};

pub struct Tray {
    history: PathBuf,
    icons: PathBuf,
    error: Option<String>,
}

/// Pone el icono. Si no se puede, el daemon sigue vigilando sin él.
pub fn show(history: &Path) -> Option<Handle<Tray>> {
    let start = || -> Result<_, Box<dyn std::error::Error>> {
        let tray = Tray { history: history.into(), icons: install_icon()?, error: None };
        // Al iniciar sesión el daemon puede arrancar antes que la barra: espera a que aparezca en vez de fallar.
        Ok(tray.assume_sni_available(true).spawn()?)
    };
    start().inspect_err(|e| eprintln!("clipo: sin icono en la barra: {e}")).ok()
}

/// Actualiza el menú tras una copia; `error` si no se pudo guardar.
pub fn refresh(tray: &Option<Handle<Tray>>, error: Option<String>) {
    if let Some(tray) = tray {
        tray.update(|tray| tray.error = error);
    }
}

impl Tray {
    fn open_window(&mut self) {
        match env::current_exe().and_then(|exe| Command::new(exe).spawn()) {
            // La ventana puede seguir viva como dueña del portapapeles: se espera aparte para no dejar un zombi.
            Ok(mut window) => drop(thread::spawn(move || window.wait())),
            Err(e) => self.error = Some(format!("No pude abrir la ventana: {e}")),
        }
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "clipo".into()
    }

    fn title(&self) -> String {
        "clipo: vigilando el portapapeles".into()
    }

    fn icon_theme_path(&self) -> String {
        self.icons.to_string_lossy().into()
    }

    fn icon_name(&self) -> String {
        "clipo-symbolic".into()
    }

    fn activate(&mut self, _: i32, _: i32) {
        self.open_window();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let info = |label: String| StandardItem { label, enabled: false, ..Default::default() }.into();
        let mut items = vec![info(match history::count(&self.history) {
            Ok(1) => "Vigilando · 1 copia".into(),
            Ok(count) => format!("Vigilando · {count} copias"),
            Err(e) => format!("No pude leer el historial: {e}"),
        })];
        items.extend(self.error.clone().map(info));
        items.extend([
            MenuItem::Separator,
            StandardItem { label: "Abrir clipo".into(), activate: Box::new(Self::open_window), ..Default::default() }.into(),
            StandardItem { label: "Dejar de vigilar".into(), activate: Box::new(|_| exit(0)), ..Default::default() }.into(),
        ]);
        items
    }
}

/// GNOME lee el icono de una carpeta; va dentro del ejecutable y se escribe en la temporal de la sesión.
fn install_icon() -> io::Result<PathBuf> {
    let dir = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or(io::Error::other("falta XDG_RUNTIME_DIR"))?).join("clipo");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("clipo-symbolic.svg"), include_bytes!("../assets/clipo-symbolic.svg"))?;
    Ok(dir)
}
