//! Secret Service: GNOME Keyring o KWallet.
use crate::lang::tr;
use secret_service::blocking::SecretService;
use secret_service::{EncryptionType, Error};
use std::collections::HashMap;
use std::io;

pub fn save(id: &str, label: &str, password: &str) -> io::Result<()> {
    let run = || {
        let service = SecretService::connect(EncryptionType::Dh)?;
        let keyring = service.get_default_collection()?;
        if keyring.is_locked()? {
            keyring.unlock()?;
        }
        keyring.create_item(&format!("clipo: {label}"), attributes(id), password.as_bytes(), true, "text/plain")?;
        Ok(())
    };
    run().map_err(explain)
}

pub fn load(id: &str) -> io::Result<String> {
    let run = || {
        let service = SecretService::connect(EncryptionType::Dh)?;
        let found = service.search_items(attributes(id))?;
        let item = found.unlocked.first().or(found.locked.first()).ok_or(Error::NoResult)?;
        if item.is_locked()? {
            item.unlock()?;
        }
        item.get_secret()
    };
    String::from_utf8(run().map_err(explain)?).map_err(io::Error::other)
}

pub fn delete(id: &str) -> io::Result<()> {
    let run = || {
        let service = SecretService::connect(EncryptionType::Dh)?;
        let found = service.search_items(attributes(id))?;
        for item in found.unlocked.iter().chain(&found.locked) {
            if item.is_locked()? {
                item.unlock()?;
            }
            item.delete()?;
        }
        Ok(())
    };
    run().map_err(explain)
}

fn attributes(id: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", "clipo"), ("id", id)])
}

fn explain(error: Error) -> io::Error {
    io::Error::other(match error {
        Error::Locked | Error::Prompt => tr("the keychain is locked", "el llavero está bloqueado").into(),
        Error::NoResult => tr("that password is not in the keychain", "esa contraseña no está en el llavero").into(),
        Error::Unavailable => {
            tr("no keychain is running (GNOME Keyring, KWallet…)", "no hay ningún llavero en marcha (GNOME Keyring, KWallet…)")
                .into()
        }
        error => format!("{}: {error}", tr("the keychain failed", "el llavero ha fallado")),
    })
}
