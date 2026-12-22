//! En Windows y macOS no hay bus de la sesión: cada nombre es un archivo bloqueado mientras vive su proceso, y otro con
//! su número (en Windows no se puede leer uno bloqueado).
use crate::history;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{io, process, thread};

/// Reserva el nombre para este proceso; `None` si ya lo tiene otro. Se libera al soltar el archivo.
pub fn claim(name: &'static str) -> io::Result<Option<File>> {
    claim_in(&history::open()?, name)
}

/// Número del proceso que tiene el nombre, si está en marcha.
pub fn pid(name: &'static str) -> io::Result<Option<u32>> {
    pid_in(&history::open()?, name)
}

fn claim_in(dir: &Path, name: &str) -> io::Result<Option<File>> {
    let file = lock_file(dir, name)?;
    // Se insiste un momento: puede tenerlo solo quien está consultando `pid`.
    for _ in 0..10 {
        if try_lock(&file)? {
            fs::write(pid_file(dir, name), process::id().to_string())?;
            return Ok(Some(file));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(None)
}

fn pid_in(dir: &Path, name: &str) -> io::Result<Option<u32>> {
    if try_lock(&lock_file(dir, name)?)? {
        return Ok(None);
    }
    Ok(fs::read_to_string(pid_file(dir, name)).ok().and_then(|pid| pid.parse().ok()))
}

fn try_lock(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

fn lock_file(dir: &Path, name: &str) -> io::Result<File> {
    OpenOptions::new().write(true).create(true).truncate(false).open(dir.join(format!("{name}.lock")))
}

fn pid_file(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.pid"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_process_has_the_name() {
        let dir = std::env::temp_dir();
        let name = format!("clipo-nombre-{}", process::id());
        assert_eq!(pid_in(&dir, &name).unwrap(), None);
        let claimed = claim_in(&dir, &name).unwrap().unwrap();
        assert_eq!(pid_in(&dir, &name).unwrap(), Some(process::id()));
        assert!(claim_in(&dir, &name).unwrap().is_none());
        drop(claimed);
        assert_eq!(pid_in(&dir, &name).unwrap(), None);
        fs::remove_file(pid_file(&dir, &name)).unwrap();
        fs::remove_file(dir.join(format!("{name}.lock"))).unwrap();
    }
}
