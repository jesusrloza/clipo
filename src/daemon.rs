//! Vigila el portapapeles y guarda cada copia. Cómo se entera de que hay una nueva depende del sistema: `watch_linux.rs`
//! y `watch_desktop.rs`.
use crate::lang::tr;
use crate::{config, history};
use image::RgbaImage;
use std::io;
use std::path::Path;

const MAX_BYTES: usize = 1024 * 1024;

pub enum Copied {
    /// Con su HTML, si tiene formato.
    Text(String, Option<String>),
    Image(arboard::ImageData<'static>),
}

/// Lo que hay en el portapapeles.
pub fn read(clipboard: &mut arboard::Clipboard) -> Result<Copied, arboard::Error> {
    // Cualquier fallo con el texto lleva a probar la imagen: algunas apps contestan con un tipo equivocado.
    match clipboard.get_text() {
        Ok(text) => {
            // El formato es un extra: si no se puede leer, o es enorme, se guarda el texto solo.
            let html = clipboard.get().html().ok().filter(|html| !html.is_empty() && html.len() <= MAX_BYTES);
            Ok(Copied::Text(text, html))
        }
        Err(_) => clipboard.get_image().map(Copied::Image),
    }
}

/// Guarda lo copiado, salvo que sea privado. Devuelve si era una imagen y el error, o `None` si no había nada que guardar.
pub fn keep(dir: &Path, copied: Result<Copied, arboard::Error>, secret: bool) -> Option<(bool, Option<String>)> {
    match copied {
        Err(arboard::Error::ContentNotAvailable) => None,
        Err(e) => {
            eprintln!("clipo: {}: {e}", tr("could not read the copy", "no pude leer la copia"));
            None
        }
        Ok(_) if secret => {
            eprintln!("clipo: {}", tr("private copy skipped", "copia privada ignorada"));
            None
        }
        Ok(copied) => {
            let is_image = matches!(copied, Copied::Image(_));
            let error = store(dir, copied)
                .err()
                .map(|e| format!("{}: {e}", tr("Could not save the last copy", "No pude guardar la última copia")));
            if let Some(error) = &error {
                eprintln!("clipo: {error}");
            }
            Some((is_image, error))
        }
    }
}

fn store(dir: &Path, copied: Copied) -> io::Result<()> {
    match copied {
        Copied::Text(text, _) if text.trim().is_empty() => return Ok(()),
        Copied::Text(text, _) if text.len() > MAX_BYTES => {
            return Err(io::Error::other(format!("{} bytes > {MAX_BYTES}", text.len())));
        }
        Copied::Text(text, html) => history::add_text(dir, &text, html.as_deref())?,
        Copied::Image(image) => {
            let pixels = RgbaImage::from_raw(image.width as u32, image.height as u32, image.bytes.into_owned())
                .ok_or(io::ErrorKind::InvalidData)?;
            history::add_image(dir, &history::encode_png(&pixels)?)?;
        }
    }
    history::trim(dir, &config::load()?)
}
