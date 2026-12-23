//! El icono de la barra superior: está mientras el daemon vigila, y desaparece con él.
use crate::lang::tr;
use crate::{config, history};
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
    start().inspect_err(|e| eprintln!("clipo: {}: {e}", tr("no tray icon", "sin icono en la barra"))).ok()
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
            Err(e) => self.error = Some(format!("{}: {e}", tr("Could not open the window", "No pude abrir la ventana"))),
        }
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "clipo".into()
    }

    fn title(&self) -> String {
        tr("clipo: watching the clipboard", "clipo: vigilando el portapapeles").into()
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

    /// La ventana, que es otro proceso, puede haber cambiado el idioma. Unos ajustes ilegibles dejan el que había.
    fn menu_about_to_show(&mut self) {
        let _ = config::load();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let info = |label: String| StandardItem { label, enabled: false, ..Default::default() }.into();
        let mut items = vec![info(match history::count(&self.history) {
            Ok(1) => tr("Watching · 1 copy", "Vigilando · 1 copia").into(),
            Ok(count) => format!("{} · {count} {}", tr("Watching", "Vigilando"), tr("copies", "copias")),
            Err(e) => format!("{}: {e}", tr("Could not read the history", "No pude leer el historial")),
        })];
        items.extend(self.error.clone().map(info));
        items.extend([
            MenuItem::Separator,
            StandardItem {
                label: tr("Open clipo", "Abrir clipo").into(),
                activate: Box::new(Self::open_window),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr("Stop watching", "Dejar de vigilar").into(),
                activate: Box::new(|_| exit(0)),
                ..Default::default()
            }
            .into(),
        ]);
        items
    }
}

/// GNOME lee el icono de una carpeta; va dentro del ejecutable y se escribe en la temporal de la sesión.
fn install_icon() -> io::Result<PathBuf> {
    let dir = PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").ok_or(io::Error::other(tr("XDG_RUNTIME_DIR is missing", "falta XDG_RUNTIME_DIR")))?,
    )
    .join("clipo");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("clipo-symbolic.svg"), include_bytes!("../assets/clipo-symbolic.svg"))?;
    Ok(dir)
}
