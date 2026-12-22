//! Las contraseñas viven cifradas en el llavero del sistema, no en la carpeta de clipo.
#[cfg_attr(target_os = "linux", path = "keyring_linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "keyring_desktop.rs")]
mod store;

use std::io;
pub use store::{delete, load, save};

/// Sin los caracteres que se confunden al leerlos: 0 O, 1 l I.
const LETTERS: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const SYMBOLS: &[u8] = b"!@#$%&*-_=+?";

/// Contraseña al azar de `length` caracteres (8 como mínimo), con minúscula, mayúscula, número y, si se piden, símbolo.
pub fn generate(length: usize, symbols: bool) -> io::Result<String> {
    let alphabet = if symbols { [LETTERS, SYMBOLS].concat() } else { LETTERS.to_vec() };
    // Los bytes que sobran del último múltiplo se descartan: si no, unas letras saldrían más que otras.
    let limit = 256 - 256 % alphabet.len();
    loop {
        let mut password = String::new();
        while password.len() < length.max(8) {
            let mut byte = [0];
            getrandom::fill(&mut byte).map_err(io::Error::other)?;
            if (byte[0] as usize) < limit {
                password.push(alphabet[byte[0] as usize % alphabet.len()] as char);
            }
        }
        let has = |test: fn(&char) -> bool| password.chars().any(|c| test(&c));
        if has(char::is_ascii_lowercase)
            && has(char::is_ascii_uppercase)
            && has(char::is_ascii_digit)
            && (!symbols || has(char::is_ascii_punctuation))
        {
            return Ok(password);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_passwords_follow_the_options() {
        for length in [8, 20, 64] {
            let password = generate(length, true).unwrap();
            assert_eq!(password.len(), length);
            assert!(password.bytes().any(|b| SYMBOLS.contains(&b)));
            assert!(generate(length, false).unwrap().bytes().all(|b| LETTERS.contains(&b)));
        }
        assert_ne!(generate(20, true).unwrap(), generate(20, true).unwrap());
    }
}
