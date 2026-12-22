//! Lo que arboard no cuenta del portapapeles de Windows y macOS: si ha cambiado y si lo copiado es privado.
pub use imp::{change_count, is_secret};

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::System::DataExchange::{
        GetClipboardSequenceNumber, IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };

    /// Sube con cada copia, de cualquier programa.
    pub fn change_count() -> i64 {
        // SAFETY: no recibe nada.
        unsafe { GetClipboardSequenceNumber() }.into()
    }

    /// Los gestores de contraseñas ponen estas marcas a lo que no debe guardarse.
    pub fn is_secret() -> bool {
        ["ExcludeClipboardContentFromMonitorProcessing", "CanIncludeInClipboardHistory", "Clipboard Viewer Ignore"].iter().any(
            |mark| {
                let name: Vec<u16> = mark.encode_utf16().chain([0]).collect();
                // SAFETY: `name` acaba en cero y vive durante la llamada.
                unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(name.as_ptr())) != 0 }
            },
        )
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::NSPasteboard;

    /// Sube con cada copia, de cualquier programa.
    pub fn change_count() -> i64 {
        autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount() as i64)
    }

    /// Marcas acordadas en nspasteboard.org para lo que no debe guardarse.
    pub fn is_secret() -> bool {
        autoreleasepool(|_| {
            let types = NSPasteboard::generalPasteboard().types();
            types.is_some_and(|types| {
                let marks = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"];
                types.iter().any(|kind| marks.contains(&kind.to_string().as_str()))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_copies_and_private_ones() {
        let mut clipboard = arboard::Clipboard::new().unwrap();
        let before = change_count();
        clipboard.set_text("normal").unwrap();
        assert_ne!(change_count(), before);
        assert!(!is_secret());
        crate::window::private(clipboard.set()).text("secreta").unwrap();
        assert!(is_secret());
        clipboard.clear().unwrap();
        assert!(!is_secret());
    }
}
