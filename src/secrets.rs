//! Las contraseñas viven cifradas en el llavero del sistema, no en la carpeta de clipo.
#[cfg_attr(target_os = "linux", path = "keyring_linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "keyring_desktop.rs")]
mod store;

use std::io;
pub use store::{delete, load, save};

pub const LENGTHS: std::ops::RangeInclusive<usize> = 8..=64;
/// Los que se confunden al leerlos.
const LOOKALIKES: &str = "0O1lI";

/// Cómo se genera una contraseña.
#[derive(Clone, Copy)]
pub struct Recipe {
    pub length: usize,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Sin caracteres que se confunden.
    pub readable: bool,
}

impl Default for Recipe {
    fn default() -> Self {
        Recipe { length: 20, upper: true, lower: true, digits: true, symbols: true, readable: true }
    }
}

/// Contraseña al azar, con al menos un carácter de cada tipo elegido.
pub fn generate(recipe: &Recipe) -> io::Result<String> {
    let sets: Vec<String> = [
        (recipe.upper, "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        (recipe.lower, "abcdefghijklmnopqrstuvwxyz"),
        (recipe.digits, "0123456789"),
        (recipe.symbols, "!@#$%&*-_=+?"),
    ]
    .into_iter()
    .filter(|(chosen, _)| *chosen)
    .map(|(_, set)| set.chars().filter(|c| !recipe.readable || !LOOKALIKES.contains(*c)).collect())
    .collect();
    let alphabet = sets.concat().into_bytes();
    if alphabet.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Los bytes que sobran del último múltiplo se descartan: si no, unas letras saldrían más que otras.
    let limit = 256 - 256 % alphabet.len();
    loop {
        let mut password = String::new();
        while password.len() < recipe.length.max(*LENGTHS.start()) {
            let mut byte = [0];
            getrandom::fill(&mut byte).map_err(io::Error::other)?;
            if (byte[0] as usize) < limit {
                password.push(alphabet[byte[0] as usize % alphabet.len()] as char);
            }
        }
        if sets.iter().all(|set| password.contains(|c| set.contains(c))) {
            return Ok(password);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_passwords_follow_the_recipe() {
        for length in [8, 20, 64] {
            for bits in 0..32u8 {
                let on = |bit: u8| bits & (1 << bit) != 0;
                let recipe = Recipe { length, upper: on(0), lower: on(1), digits: on(2), symbols: on(3), readable: on(4) };
                let Ok(password) = generate(&recipe) else {
                    assert_eq!(bits & 0b1111, 0);
                    continue;
                };
                assert_eq!(password.len(), length);
                assert_eq!(password.contains(|c: char| c.is_ascii_uppercase()), recipe.upper);
                assert_eq!(password.contains(|c: char| c.is_ascii_lowercase()), recipe.lower);
                assert_eq!(password.contains(|c: char| c.is_ascii_digit()), recipe.digits);
                assert_eq!(password.contains(|c: char| c.is_ascii_punctuation()), recipe.symbols);
                assert!(!recipe.readable || !password.contains(|c| LOOKALIKES.contains(c)));
            }
        }
        let recipe = Recipe::default();
        assert_ne!(generate(&recipe).unwrap(), generate(&recipe).unwrap());
    }
}
