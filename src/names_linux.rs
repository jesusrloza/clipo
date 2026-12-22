//! Nombres en el bus de la sesión.
use zbus::blocking::{Connection, fdo::DBusProxy};
use zbus::fdo::RequestNameFlags;

/// Reserva el nombre para este proceso; `None` si ya lo tiene otro. Se libera al soltar la conexión.
pub fn claim(name: &'static str) -> zbus::Result<Option<Connection>> {
    let connection = Connection::session()?;
    match connection.request_name_with_flags(name, RequestNameFlags::DoNotQueue.into()) {
        Ok(_) => Ok(Some(connection)),
        Err(zbus::Error::NameTaken) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Número del proceso que tiene el nombre, si está en marcha.
pub fn pid(name: &'static str) -> zbus::Result<Option<u32>> {
    let bus = DBusProxy::new(&Connection::session()?)?;
    if !bus.name_has_owner(name.try_into()?)? {
        return Ok(None);
    }
    Ok(Some(bus.get_connection_unix_process_id(name.try_into()?)?))
}
