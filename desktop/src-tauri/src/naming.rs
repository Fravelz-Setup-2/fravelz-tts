//! Nombre de los audios y publicación del archivo terminado.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const SLUG_MAX: usize = 40;

/// Mismas reglas que `_slug` en la app Python, también en el orden: los
/// guiones de los extremos se quitan antes de cortar.
pub fn slug(text: &str) -> String {
    let mut slug = String::new();
    let mut in_space = false;
    for c in text.trim().to_lowercase().chars() {
        if c.is_whitespace() {
            if !in_space {
                slug.push('-');
            }
            in_space = true;
            continue;
        }
        in_space = false;
        if c.is_ascii_lowercase() || c.is_ascii_digit() || "áéíóúñ-".contains(c) {
            slug.push(c);
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(SLUG_MAX).collect();
    if slug.is_empty() { "tts".into() } else { slug }
}

/// `AAAAMMDD-HHMMSS-slug`, sin extensión.
pub fn stem(text: &str, now: chrono::NaiveDateTime) -> String {
    format!("{}-{}", now.format("%Y%m%d-%H%M%S"), slug(text))
}

/// Archivo a medio escribir. Vive oculto en la carpeta de salida y se borra
/// solo si no llega a publicarse.
#[derive(Debug)]
pub struct PartialFile {
    path: PathBuf,
}

impl PartialFile {
    pub fn new(dir: &Path, job: &str, extension: &str) -> Self {
        let pid = std::process::id();
        Self {
            path: dir.join(format!(".fravelz-tts-{pid}-{job}.part.{extension}")),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Da al archivo su nombre definitivo sin pisar nunca otro: si ya existe,
    /// prueba con `-2`, `-3`…
    pub fn publish(self, dir: &Path, stem: &str, extension: &str) -> io::Result<PathBuf> {
        let mut attempt = 1;
        loop {
            let name = match attempt {
                1 => format!("{stem}.{extension}"),
                n => format!("{stem}-{n}.{extension}"),
            };
            let target = dir.join(name);
            match claim(&self.path, &target) {
                Ok(()) => return Ok(target),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => attempt += 1,
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for PartialFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// `rename` sobrescribe en silencio; un enlace duro falla si el destino existe.
fn claim(source: &Path, target: &Path) -> io::Result<()> {
    match fs::hard_link(source, target) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists && source.exists() => {
            // Sistema de archivos sin enlaces duros: reserva el nombre y lo
            // sustituye por el audio.
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target)?;
            fs::rename(source, target).inspect_err(|_| {
                let _ = fs::remove_file(target);
            })
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los valores esperados salen de ejecutar `_slug` de `app.py`.
    #[test]
    fn slug_igual_que_en_python() {
        let cases: Vec<(String, String)> =
            serde_json::from_str(include_str!("../tests/fixtures/slugs.json")).unwrap();
        assert!(cases.len() > 10);
        for (text, expected) in cases {
            assert_eq!(slug(&text), expected, "texto: {text:?}");
        }
    }

    #[test]
    fn el_nombre_lleva_fecha_hora_y_slug() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 3, 4)
            .unwrap()
            .and_hms_opt(5, 6, 7)
            .unwrap();
        assert_eq!(stem("Hola mundo", now), "20260304-050607-hola-mundo");
    }

    fn partial(dir: &Path, job: &str, content: &str) -> PartialFile {
        let file = PartialFile::new(dir, job, "wav");
        fs::write(file.path(), content).unwrap();
        file
    }

    #[test]
    fn una_colision_anade_sufijo_y_no_pisa_nada() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for (job, expected) in [("1", "a.wav"), ("2", "a-2.wav"), ("3", "a-3.wav")] {
            let path = partial(dir, job, job).publish(dir, "a", "wav").unwrap();
            assert_eq!(path, dir.join(expected));
            assert_eq!(fs::read_to_string(path).unwrap(), job);
        }
        assert_eq!(fs::read_dir(dir).unwrap().count(), 3);
    }

    #[test]
    fn sin_publicar_no_deja_rastro() {
        let tmp = tempfile::tempdir().unwrap();
        drop(partial(tmp.path(), "1", "a medias"));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn publicar_un_archivo_ausente_falla_sin_reservar_el_nombre() {
        let tmp = tempfile::tempdir().unwrap();
        let file = PartialFile::new(tmp.path(), "1", "wav");
        assert!(file.publish(tmp.path(), "a", "wav").is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
}
