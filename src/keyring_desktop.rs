//! Administrador de credenciales de Windows o Llavero de macOS.
use crate::lang::tr;
use keyring::v1::{Entry, Error, Result};
use std::io;

/// El nombre visible no se guarda aquí: está en la ficha de clipo.
pub fn save(id: &str, _label: &str, password: &str) -> io::Result<()> {
    entry(id).and_then(|entry| entry.set_password(password)).map_err(explain)
}

pub fn load(id: &str) -> io::Result<String> {
    entry(id).and_then(|entry| entry.get_password()).map_err(explain)
}

pub fn delete(id: &str) -> io::Result<()> {
    match entry(id).and_then(|entry| entry.delete_credential()) {
        Err(Error::NoEntry) => Ok(()),
        result => result.map_err(explain),
    }
}

fn entry(id: &str) -> Result<Entry> {
    Entry::new("clipo", id)
}

fn explain(error: Error) -> io::Error {
    io::Error::other(match error {
        Error::NoEntry => tr("that password is not in the keychain", "esa contraseña no está en el llavero").into(),
        error => format!("{}: {error}", tr("the keychain failed", "el llavero ha fallado")),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn saves_loads_and_deletes() {
        let id = format!("prueba-{}", std::process::id());
        super::save(&id, "prueba", "cláve ñ").unwrap();
        assert_eq!(super::load(&id).unwrap(), "cláve ñ");
        super::delete(&id).unwrap();
        assert!(super::load(&id).is_err());
        super::delete(&id).unwrap();
    }
}
