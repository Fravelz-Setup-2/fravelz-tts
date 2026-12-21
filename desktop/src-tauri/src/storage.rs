//! Copia de un audio a la ubicación que elige el usuario.

use std::fs::{self, File};
use std::io;
use std::path::Path;

/// Copia `source` en `target` conservando la fecha. El destino solo cambia
/// cuando la copia está completa, y guardar un audio sobre sí mismo no lo toca.
pub fn copy_audio(source: &Path, target: &Path) -> io::Result<()> {
    // Si el destino es un enlace, se escribe en el archivo al que apunta.
    let target = target.canonicalize().unwrap_or_else(|_| target.to_owned());
    if source.canonicalize()? == target {
        return Ok(());
    }
    let mut name = std::ffi::OsString::from(".");
    name.push(target.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    name.push(format!(".{}.part", std::process::id()));
    let partial = target.with_file_name(name);

    let copied = fs::copy(source, &partial).and_then(|_| {
        let modified = source.metadata()?.modified()?;
        File::options()
            .write(true)
            .open(&partial)?
            .set_modified(modified)?;
        fs::rename(&partial, &target)
    });
    if copied.is_err() {
        let _ = fs::remove_file(&partial);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copia_sobrescribe_y_conserva_la_fecha() {
        let tmp = tempfile::tempdir().unwrap();
        let (source, target) = (tmp.path().join("a.wav"), tmp.path().join("b.wav"));
        fs::write(&source, "nuevo").unwrap();
        fs::write(&target, "viejo").unwrap();
        copy_audio(&source, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "nuevo");
        let modified = |path: &Path| path.metadata().unwrap().modified().unwrap();
        assert_eq!(modified(&source), modified(&target));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }

    #[test]
    fn guardar_sobre_si_mismo_no_lo_vacia() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("a.wav");
        fs::write(&source, "audio").unwrap();
        let link = tmp.path().join("enlace.wav");
        std::os::unix::fs::symlink(&source, &link).unwrap();
        copy_audio(&source, &source).unwrap();
        copy_audio(&source, &link).unwrap();
        assert_eq!(fs::read_to_string(&source).unwrap(), "audio");
    }

    #[test]
    fn un_fallo_no_deja_copias_a_medias() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("a.wav");
        fs::write(&source, "audio").unwrap();
        let blocked = tmp.path().join("carpeta");
        fs::create_dir(&blocked).unwrap();
        assert!(copy_audio(&source, &blocked).is_err());
        assert!(copy_audio(&source, &tmp.path().join("no/existe.wav")).is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}
