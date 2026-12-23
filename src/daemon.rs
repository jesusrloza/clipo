//! Vigila el portapapeles y guarda cada copia. Cómo se entera de que hay una nueva depende del sistema: `watch_linux.rs`
//! y `watch_desktop.rs`.
use crate::lang::tr;
use crate::{config, history};
use image::RgbaImage;
use std::io;
use std::path::Path;

const MAX_BYTES: usize = 1024 * 1024;

pub enum Copied {
    Text(String),
    Image(arboard::ImageData<'static>),
}

/// Lo que hay en el portapapeles.
pub fn read(clipboard: &mut arboard::Clipboard) -> Result<Copied, arboard::Error> {
    // Cualquier fallo con el texto lleva a probar la imagen: algunas apps contestan con un tipo equivocado.
    clipboard.get_text().map(Copied::Text).or_else(|_| clipboard.get_image().map(Copied::Image))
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
        Copied::Text(text) if text.trim().is_empty() => return Ok(()),
        Copied::Text(text) if text.len() > MAX_BYTES => {
            return Err(io::Error::other(format!("{} bytes > {MAX_BYTES}", text.len())));
        }
        Copied::Text(text) => history::add_text(dir, &text)?,
        Copied::Image(image) => {
            let pixels = RgbaImage::from_raw(image.width as u32, image.height as u32, image.bytes.into_owned())
                .ok_or(io::ErrorKind::InvalidData)?;
            history::add_image(dir, &history::encode_png(&pixels)?)?;
        }
    }
    history::trim(dir, &config::load()?)
}
