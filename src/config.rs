//! Ajustes en el archivo `config` de la carpeta de clipo (en Linux, `~/.config/clipo`), una línea `clave=valor` por ajuste.
use crate::qr;
use std::path::PathBuf;
use std::{env, fs, io};

#[cfg(target_os = "linux")]
const FONT: &str = "FiraCode Nerd Font";
#[cfg(windows)]
const FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
const FONT: &str = "Menlo";

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub max_clips: usize,
    /// 0 = las copias no caducan.
    pub max_days: u64,
    pub font: String,
    /// Atajos para abrir y cerrar la ventana, separados por comas. En Linux no se usan: los pone el escritorio.
    pub shortcuts: String,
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
    Ok(base.ok_or_else(|| io::Error::other("no encuentro tu carpeta personal"))?.join("clipo"))
}

fn path() -> io::Result<PathBuf> {
    Ok(folder("XDG_CONFIG_HOME", ".config")?.join("config"))
}

pub fn load() -> io::Result<Config> {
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
        let unreadable = || io::Error::other(format!("valor no válido en la configuración: {key}={value}"));
        let bad = |_| unreadable();
        match key.trim() {
            "max_clips" => config.max_clips = value.trim().parse().map_err(bad)?,
            "max_days" => config.max_days = value.trim().parse().map_err(bad)?,
            "font" => config.font = value.trim().into(),
            "shortcuts" => config.shortcuts = value.trim().into(),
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
    let Config { max_clips, max_days, font, shortcuts, qr, qr_profiles } = config;
    let mut text = format!("max_clips={max_clips}\nmax_days={max_days}\nfont={font}\nshortcuts={shortcuts}\nqr={qr}\n");
    for qr::Profile { name, style } in qr_profiles {
        text += &format!("qr_profile={name}|{style}\n");
    }
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_keys_and_rejects_bad_numbers() {
        let text = "max_clips = 20\nmax_days=7\nfont=Hack\nshortcuts=Ctrl+F9, Alt+Shift+V\notra=x\nqr_profile=Mi = marca|dots|#152F4A|#C09F77|#152F4A|#FFFFFF|";
        let config = parse(text).unwrap();
        let style = qr::Style::parse("dots|#152F4A|#C09F77|#152F4A|#FFFFFF|").unwrap();
        let qr_profiles = vec![qr::Profile { name: "Mi = marca".into(), style }];
        let shortcuts = "Ctrl+F9, Alt+Shift+V".into();
        let expected = Config { shortcuts, max_clips: 20, max_days: 7, font: "Hack".into(), qr_profiles, ..Config::default() };
        assert_eq!(config, expected);
        assert!(parse("qr_profile=Marca|dots|rojo").is_err());
        assert_eq!(parse("").unwrap(), Config::default());
        assert!(parse("max_clips=muchas").is_err());
    }
}
