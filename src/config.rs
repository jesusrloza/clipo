//! Ajustes en el archivo `config` de la carpeta de clipo (en Linux, `~/.config/clipo`), una línea `clave=valor` por ajuste.
use crate::lang::tr;
use crate::{lang, qr};
use std::path::PathBuf;
use std::{env, fs, io};

#[cfg(target_os = "linux")]
pub const FONT: &str = "FiraCode Nerd Font";
#[cfg(windows)]
pub const FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
pub const FONT: &str = "Menlo";

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub max_clips: usize,
    /// 0 = las copias no caducan.
    pub max_days: u64,
    pub font: String,
    /// Atajos para abrir y cerrar la ventana, separados por comas. En Linux no se usan: los pone el escritorio.
    pub shortcuts: String,
    /// Interfaz en español; si no, en inglés.
    pub spanish: bool,
    /// El último diseño de QR usado.
    pub qr: qr::Style,
    pub qr_profiles: Vec<qr::Profile>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_clips: 500,
            max_days: 0,
            font: FONT.into(),
            shortcuts: String::new(),
            spanish: false,
            qr: qr::Style::default(),
            qr_profiles: Vec::new(),
        }
    }
}

/// Carpeta de clipo: en Linux, dentro de la XDG de `var` o de `fallback`; en Windows y macOS hay una sola,
/// `%LOCALAPPDATA%\clipo` o `~/Library/Application Support/clipo`.
pub fn folder(var: &str, fallback: &str) -> io::Result<PathBuf> {
    let (var, fallback) = match env::consts::OS {
        "windows" => (Some("LOCALAPPDATA"), "AppData/Local"),
        "macos" => (None, "Library/Application Support"),
        _ => (Some(var), fallback),
    };
    let base = var.and_then(env::var_os).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = base.or_else(|| env::home_dir().map(|home| home.join(fallback)));
    Ok(base
        .ok_or_else(|| io::Error::other(tr("cannot find your home folder", "no encuentro tu carpeta personal")))?
        .join("clipo"))
}

fn path() -> io::Result<PathBuf> {
    Ok(folder("XDG_CONFIG_HOME", ".config")?.join("config"))
}

/// Lee los ajustes y pone su idioma: así el daemon también cambia cuando la ventana lo guarda.
pub fn load() -> io::Result<Config> {
    let config = read()?;
    lang::set(config.spanish);
    Ok(config)
}

fn read() -> io::Result<Config> {
    match fs::read_to_string(path()?) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e),
    }
}

/// Un valor ilegible es un error, no el valor por defecto: con un límite menor se borrarían copias.
fn parse(text: &str) -> io::Result<Config> {
    let mut config = Config::default();
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        let unreadable = || {
            io::Error::other(format!(
                "{}: {key}={value}",
                tr("invalid value in the settings", "valor no válido en la configuración")
            ))
        };
        let bad = |_| unreadable();
        match key.trim() {
            "max_clips" => config.max_clips = value.trim().parse().map_err(bad)?,
            "max_days" => config.max_days = value.trim().parse().map_err(bad)?,
            "font" if value.trim().is_empty() => {} // sin nombre, la predeterminada
            "font" => config.font = value.trim().into(),
            "shortcuts" => config.shortcuts = value.trim().into(),
            "language" => {
                config.spanish = match value.trim() {
                    "en" => false,
                    "es" => true,
                    _ => return Err(unreadable()),
                }
            }
            "qr" => config.qr = qr::Style::parse(value.trim()).ok_or_else(unreadable)?,
            "qr_profile" => {
                let (name, style) = value.trim().split_once('|').ok_or_else(unreadable)?;
                let style = qr::Style::parse(style).ok_or_else(unreadable)?;
                config.qr_profiles.push(qr::Profile { name: name.into(), style });
            }
            _ => {}
        }
    }
    Ok(config)
}

pub fn save(config: &Config) -> io::Result<()> {
    let path = path()?;
    fs::create_dir_all(path.parent().expect("la ruta incluye la carpeta clipo"))?;
    let tmp = path.with_extension("tmp");
    let Config { max_clips, max_days, font, shortcuts, spanish, qr, qr_profiles } = config;
    let language = if *spanish { "es" } else { "en" };
    let mut text =
        format!("max_clips={max_clips}\nmax_days={max_days}\nfont={font}\nshortcuts={shortcuts}\nlanguage={language}\nqr={qr}\n");
    for qr::Profile { name, style } in qr_profiles {
        text += &format!("qr_profile={name}|{style}\n");
    }
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)?;
    lang::set(*spanish);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_keys_and_rejects_bad_numbers() {
        let text = "max_clips = 20\nmax_days=7\nfont=Hack\nshortcuts=Ctrl+F9, Alt+Shift+V\nlanguage=es\notra=x\nqr_profile=Mi = marca|dots|#152F4A|#C09F77|#152F4A|#FFFFFF|";
        let config = parse(text).unwrap();
        let style = qr::Style::parse("dots|#152F4A|#C09F77|#152F4A|#FFFFFF|").unwrap();
        let qr_profiles = vec![qr::Profile { name: "Mi = marca".into(), style }];
        let shortcuts = "Ctrl+F9, Alt+Shift+V".into();
        let expected = Config {
            shortcuts,
            spanish: true,
            max_clips: 20,
            max_days: 7,
            font: "Hack".into(),
            qr_profiles,
            ..Config::default()
        };
        assert_eq!(config, expected);
        assert!(parse("qr_profile=Marca|dots|rojo").is_err());
        assert_eq!(parse("").unwrap(), Config::default());
        assert_eq!(parse("font= ").unwrap().font, FONT);
        assert!(parse("language=fr").is_err());
        assert!(parse("max_clips=muchas").is_err());
    }
}
