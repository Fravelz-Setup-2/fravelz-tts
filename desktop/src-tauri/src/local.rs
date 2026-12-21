//! Lo que los motores locales de Python reutilizan de este equipo: entornos,
//! modelos ya descargados y audios de referencia. Nada de esto se crea aquí.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::audio;
use crate::error::{AppError, ErrorCode, Result};
use crate::paths::is_executable;

pub const DEFAULT_REFERENCE: &str = "ref_clean.wav";

/// Rutas que se pueden cambiar en los ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PathKey {
    KokoroPython,
    ChatterboxPython,
    MeloPython,
    ReferencesDir,
    HfCache,
}

impl PathKey {
    pub const ALL: [Self; 5] = [
        Self::KokoroPython,
        Self::ChatterboxPython,
        Self::MeloPython,
        Self::ReferencesDir,
        Self::HfCache,
    ];

    pub fn is_python(self) -> bool {
        !matches!(self, Self::ReferencesDir | Self::HfCache)
    }

    /// Valor por defecto, relativo a la carpeta personal. El de MeloTTS es
    /// donde se espera: todavía no existe ningún entorno con ese paquete.
    fn default_path(self) -> &'static str {
        match self {
            Self::KokoroPython => {
                "Documentos/programacion/herramientas/palitos-studio/voice/.venv-kokoro/bin/python"
            }
            Self::ChatterboxPython => {
                "Documentos/programacion/herramientas/Chatterbox/.venv/bin/python"
            }
            Self::MeloPython => "Documentos/programacion/herramientas/MeloTTS/.venv/bin/python",
            Self::ReferencesDir => "Documentos/programacion/herramientas/Chatterbox/refs",
            Self::HfCache => ".cache/huggingface/hub",
        }
    }
}

/// Rutas propias; `null` es la de por defecto. La ventana no puede cambiarlas:
/// salen de un diálogo que abre Rust o de editar `settings.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EnginePaths {
    pub kokoro_python: Option<PathBuf>,
    pub chatterbox_python: Option<PathBuf>,
    pub melo_python: Option<PathBuf>,
    pub references_dir: Option<PathBuf>,
    pub hf_cache: Option<PathBuf>,
}

impl EnginePaths {
    pub fn get(&self, key: PathKey) -> Option<&PathBuf> {
        match key {
            PathKey::KokoroPython => &self.kokoro_python,
            PathKey::ChatterboxPython => &self.chatterbox_python,
            PathKey::MeloPython => &self.melo_python,
            PathKey::ReferencesDir => &self.references_dir,
            PathKey::HfCache => &self.hf_cache,
        }
        .as_ref()
    }

    pub fn set(&mut self, key: PathKey, path: Option<PathBuf>) {
        *match key {
            PathKey::KokoroPython => &mut self.kokoro_python,
            PathKey::ChatterboxPython => &mut self.chatterbox_python,
            PathKey::MeloPython => &mut self.melo_python,
            PathKey::ReferencesDir => &mut self.references_dir,
            PathKey::HfCache => &mut self.hf_cache,
        } = path;
    }
}

/// Una ruta tal como la enseña la interfaz.
#[derive(Debug, Clone, Serialize)]
pub struct PathStatus {
    pub key: PathKey,
    pub path: PathBuf,
    /// Si la eligió el usuario.
    pub custom: bool,
    pub error: Option<AppError>,
}

/// Audio que Chatterbox puede imitar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    /// Nombre dentro de la carpeta de referencias o ruta del archivo propio.
    pub id: String,
    pub name: String,
    /// `null` si el audio no se puede leer.
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct LocalConfig {
    home: PathBuf,
    pub paths: EnginePaths,
    /// Referencia elegida fuera de la carpeta habitual.
    pub custom_reference: Option<PathBuf>,
}

pub type SharedConfig = Arc<RwLock<LocalConfig>>;

impl LocalConfig {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            paths: EnginePaths::default(),
            custom_reference: None,
        }
    }

    pub fn shared(self) -> SharedConfig {
        Arc::new(RwLock::new(self))
    }

    pub fn path(&self, key: PathKey) -> PathBuf {
        match self.paths.get(key) {
            Some(path) => path.clone(),
            None => self.home.join(key.default_path()),
        }
    }

    /// La ruta, después de comprobar que es lo que se espera.
    pub fn checked(&self, key: PathKey) -> Result<PathBuf> {
        validate(key, &self.path(key))
    }

    pub fn status(&self) -> Vec<PathStatus> {
        PathKey::ALL
            .into_iter()
            .map(|key| PathStatus {
                key,
                path: self.path(key),
                custom: self.paths.get(key).is_some(),
                error: self.checked(key).err(),
            })
            .collect()
    }

    /// Carpeta con la versión descargada de un modelo (`org/nombre`).
    pub fn snapshot(&self, repo: &str) -> Option<PathBuf> {
        let model = self
            .path(PathKey::HfCache)
            .join(format!("models--{}", repo.replace('/', "--")));
        let revision = std::fs::read_to_string(model.join("refs/main")).ok()?;
        let revision = revision.trim();
        let plain = !revision.is_empty() && revision.chars().all(|c| c.is_ascii_alphanumeric());
        let snapshot = model.join("snapshots").join(revision);
        (plain && snapshot.is_dir()).then_some(snapshot)
    }

    /// Los WAV de la carpeta de referencias y, al final, el archivo propio.
    pub fn references(&self) -> Vec<Reference> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(self.path(PathKey::ReferencesDir))
            .into_iter()
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| is_wav(path))
            .collect();
        // La de por defecto va primero.
        found.sort_by_key(|path| (!path.ends_with(DEFAULT_REFERENCE), path.clone()));
        let mut references: Vec<_> = found
            .iter()
            .map(|path| {
                let name = file_name(path);
                reference(name.clone(), name, path)
            })
            .collect();
        if let Some(path) = &self.custom_reference {
            let id = path.to_string_lossy().into_owned();
            references.push(reference(id, file_name(path), path));
        }
        references
    }

    /// Archivo de una referencia. Solo admite un nombre de la carpeta
    /// configurada o el archivo que el usuario eligió en el diálogo.
    pub fn reference(&self, id: &str) -> Result<PathBuf> {
        let missing = |name: &str| {
            AppError::new(
                ErrorCode::ReferenceMissing,
                format!("No se encuentra el audio de referencia {name}"),
            )
            .with_hint("Elige otra referencia en los ajustes de voz")
        };
        if let Some(custom) = &self.custom_reference
            && custom.as_os_str() == id
        {
            return if is_wav(custom) {
                Ok(custom.clone())
            } else {
                Err(missing(&file_name(custom)))
            };
        }
        if Path::new(id).file_name().is_none_or(|name| name != id) {
            return Err(missing("pedido"));
        }
        let path = self.path(PathKey::ReferencesDir).join(id);
        if is_wav(&path) {
            Ok(path)
        } else {
            Err(missing(id))
        }
    }
}

fn reference(id: String, name: String, path: &Path) -> Reference {
    Reference {
        id,
        name,
        duration_ms: audio::duration(path)
            .ok()
            .map(|duration| duration.as_millis() as u64),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn is_wav(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
        && path.metadata().is_ok_and(|meta| meta.is_file())
}

/// Referencia elegida en el diálogo: un WAV que de verdad suena.
pub fn validate_reference(path: &Path) -> Result<PathBuf> {
    let readable = is_wav(path) && audio::duration(path).is_ok_and(|duration| !duration.is_zero());
    if path.is_absolute() && readable {
        Ok(path.to_owned())
    } else {
        Err(AppError::new(
            ErrorCode::ReferenceMissing,
            "Ese archivo no es un audio WAV que se pueda leer",
        ))
    }
}

/// Un Python tiene que ser el de un entorno virtual, y así ningún otro programa
/// sirve como motor. También vale la carpeta del entorno.
pub fn validate(key: PathKey, path: &Path) -> Result<PathBuf> {
    let shown = path.display();
    if !key.is_python() {
        return if path.is_absolute() && path.is_dir() {
            Ok(path.to_owned())
        } else {
            Err(AppError::new(
                ErrorCode::PathInvalid,
                format!("No existe la carpeta {shown}"),
            ))
        };
    }
    let python = if path.is_dir() {
        path.join("bin/python")
    } else {
        path.to_owned()
    };
    let name = file_name(&python);
    let version = name.strip_prefix("python");
    let named = version.is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'));
    let in_venv = python
        .parent()
        .and_then(Path::parent)
        .is_some_and(|venv| venv.join("pyvenv.cfg").is_file());
    if python.is_absolute() && named && in_venv && is_executable(&python) {
        Ok(python)
    } else {
        Err(AppError::new(
            ErrorCode::PathInvalid,
            format!("No hay un entorno de Python en {shown}"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn venv(dir: &Path) -> PathBuf {
        let python = dir.join("bin/python");
        fs::create_dir_all(python.parent().unwrap()).unwrap();
        fs::write(dir.join("pyvenv.cfg"), "").unwrap();
        fs::write(&python, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&python, fs::Permissions::from_mode(0o755)).unwrap();
        python
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn por_defecto_apunta_a_lo_instalado_en_el_equipo() {
        let config = LocalConfig::new(Path::new("/home/x"));
        let tools = "/home/x/Documentos/programacion/herramientas";
        let expected = [
            format!("{tools}/palitos-studio/voice/.venv-kokoro/bin/python"),
            format!("{tools}/Chatterbox/.venv/bin/python"),
            format!("{tools}/MeloTTS/.venv/bin/python"),
            format!("{tools}/Chatterbox/refs"),
            "/home/x/.cache/huggingface/hub".into(),
        ];
        for (key, expected) in PathKey::ALL.into_iter().zip(expected) {
            assert_eq!(config.path(key), Path::new(&expected));
            assert_eq!(
                config.checked(key).unwrap_err().code,
                ErrorCode::PathInvalid
            );
        }
        assert!(config.status().iter().all(|path| !path.custom));
    }

    #[test]
    fn solo_vale_el_python_de_un_entorno_virtual() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("venv");
        let python = venv(&dir);
        let key = PathKey::KokoroPython;
        assert_eq!(validate(key, &python).unwrap(), python);
        assert_eq!(
            validate(key, &dir).unwrap(),
            python,
            "la carpeta también vale"
        );

        let other = dir.join("bin/pip");
        fs::copy(&python, &other).unwrap();
        fs::set_permissions(&python, fs::Permissions::from_mode(0o644)).unwrap();
        for path in [&other, &python, Path::new("/bin/sh"), Path::new("python")] {
            assert!(validate(key, path).is_err(), "{}", path.display());
        }
        fs::set_permissions(&python, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_file(dir.join("pyvenv.cfg")).unwrap();
        assert!(validate(key, &python).is_err(), "sin pyvenv.cfg");
    }

    #[test]
    fn las_referencias_salen_de_la_carpeta_configurada_o_del_dialogo() {
        let tmp = tempfile::tempdir().unwrap();
        let mut config = LocalConfig::new(tmp.path());
        assert_eq!(config.references(), []);
        let refs = tmp.path().join("mis refs");
        fs::create_dir(&refs).unwrap();
        config.paths.set(PathKey::ReferencesDir, Some(refs.clone()));
        for name in ["a.wav", "ref_clean.wav"] {
            fs::copy(fixture("corto.wav"), refs.join(name)).unwrap();
        }
        fs::write(refs.join("rota.WAV"), "no es audio").unwrap();
        fs::write(refs.join("notas.txt"), "").unwrap();
        let outside = tmp.path().join("fuera.wav");
        fs::copy(fixture("corto.wav"), &outside).unwrap();

        let ids = |config: &LocalConfig| -> Vec<String> {
            config.references().into_iter().map(|r| r.id).collect()
        };
        assert_eq!(ids(&config), ["ref_clean.wav", "a.wav", "rota.WAV"]);
        assert!(config.references()[0].duration_ms.unwrap() > 3_000);
        assert_eq!(config.references()[2].duration_ms, None);
        assert_eq!(config.reference("a.wav").unwrap(), refs.join("a.wav"));

        let outside_id = outside.to_str().unwrap();
        for id in [outside_id, "../fuera.wav", "no.wav", "notas.txt", "", ".."] {
            assert_eq!(
                config.reference(id).unwrap_err().code,
                ErrorCode::ReferenceMissing,
                "{id}"
            );
        }
        config.custom_reference = Some(validate_reference(&outside).unwrap());
        assert_eq!(config.reference(outside_id).unwrap(), outside);
        assert_eq!(ids(&config).last().unwrap(), outside_id);
        assert!(validate_reference(&refs.join("rota.WAV")).is_err());
        assert!(validate_reference(&refs.join("notas.txt")).is_err());
    }

    #[test]
    fn el_modelo_es_la_version_que_marca_la_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let config = LocalConfig::new(tmp.path());
        let model = tmp.path().join(".cache/huggingface/hub/models--org--uno");
        assert_eq!(config.snapshot("org/uno"), None);
        fs::create_dir_all(model.join("snapshots/abc123")).unwrap();
        fs::create_dir_all(model.join("refs")).unwrap();
        fs::write(model.join("refs/main"), "abc123\n").unwrap();
        assert_eq!(
            config.snapshot("org/uno"),
            Some(model.join("snapshots/abc123"))
        );
        fs::write(model.join("refs/main"), "../..").unwrap();
        assert_eq!(config.snapshot("org/uno"), None);
    }
}
