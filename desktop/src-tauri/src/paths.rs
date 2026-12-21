//! Rutas de datos y de salida. Consultarlas nunca crea carpetas.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "fravelz-tts";

#[derive(Debug, Clone)]
pub struct AppPaths {
    /// Carpetas de datos por orden de preferencia.
    data_dirs: Vec<PathBuf>,
    output_dir: PathBuf,
    home: PathBuf,
}

impl AppPaths {
    /// `xdg_data_home` es el valor de `XDG_DATA_HOME`. Igual que hace
    /// `install-voices.sh`, tiene prioridad; `~/.local/share`, donde busca la
    /// app anterior, queda de respaldo.
    pub fn new(home: &Path, xdg_data_home: Option<PathBuf>) -> Self {
        let fallback = home.join(".local/share").join(APP_DIR);
        let mut data_dirs: Vec<PathBuf> = xdg_data_home
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(APP_DIR))
            .into_iter()
            .collect();
        if !data_dirs.contains(&fallback) {
            data_dirs.push(fallback);
        }
        Self {
            data_dirs,
            output_dir: home.join("Videos/recursos/tts"),
            home: home.to_owned(),
        }
    }

    pub fn from_env() -> Option<Self> {
        let home = std::env::home_dir().filter(|home| home.is_absolute())?;
        let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        Some(Self::new(&home, xdg))
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn output_dir(&self) -> &Path {
        &self.output_dir
    }

    /// Carpeta de Piper: la primera que tenga el binario o, si no hay ninguna,
    /// la preferida.
    pub fn piper_dir(&self) -> PathBuf {
        self.data_dirs
            .iter()
            .map(|dir| dir.join("piper"))
            .find(|dir| is_executable(&dir.join("piper")))
            .unwrap_or_else(|| self.data_dirs[0].join("piper"))
    }

    /// CLI del entorno Python propio, si está instalada.
    pub fn edge_venv_cli(&self) -> Option<PathBuf> {
        self.data_dirs
            .iter()
            .map(|dir| dir.join("edge-venv/bin/edge-tts"))
            .find(|cli| is_executable(cli))
    }
}

/// Orden para ejecutar uno de los scripts de instalación: los del paquete
/// (`/usr/share/fravelz-tts-next/scripts`) o los del repositorio.
pub fn script_command(name: &str) -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    script_command_from(&exe, name)
}

fn script_command_from(exe: &Path, name: &str) -> String {
    let script = exe
        .ancestors()
        .flat_map(|dir| {
            [
                dir.join("share/fravelz-tts-next/scripts"),
                dir.join("scripts"),
            ]
        })
        .map(|dir| dir.join(name))
        .find(|script| script.is_file())
        .unwrap_or_else(|| Path::new("scripts").join(name));
    let script = script.to_string_lossy();
    let plain = |c: char| c.is_alphanumeric() || "/._-".contains(c);
    if script.chars().all(plain) {
        format!("bash {script}")
    } else {
        format!("bash '{}'", script.replace('\'', r"'\''"))
    }
}

pub fn is_executable(path: &Path) -> bool {
    path.metadata().is_ok_and(|meta| {
        meta.is_file() && meta.len() > 0 && meta.permissions().mode() & 0o111 != 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn executable(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn conserva_las_rutas_de_la_app_anterior() {
        let paths = AppPaths::new(Path::new("/home/x"), None);
        assert_eq!(paths.output_dir(), Path::new("/home/x/Videos/recursos/tts"));
        assert_eq!(
            paths.piper_dir(),
            Path::new("/home/x/.local/share/fravelz-tts/piper")
        );
    }

    #[test]
    fn xdg_tiene_prioridad_y_la_ruta_actual_queda_de_respaldo() {
        let tmp = tempfile::tempdir().unwrap();
        let (home, xdg) = (tmp.path().join("home"), tmp.path().join("xdg"));
        let paths = AppPaths::new(&home, Some(xdg.clone()));
        assert_eq!(paths.piper_dir(), xdg.join("fravelz-tts/piper"));

        let legacy = home.join(".local/share/fravelz-tts");
        executable(&legacy.join("piper/piper"));
        executable(&legacy.join("edge-venv/bin/edge-tts"));
        assert_eq!(paths.piper_dir(), legacy.join("piper"));
        assert_eq!(
            paths.edge_venv_cli(),
            Some(legacy.join("edge-venv/bin/edge-tts"))
        );

        executable(&xdg.join("fravelz-tts/piper/piper"));
        assert_eq!(paths.piper_dir(), xdg.join("fravelz-tts/piper"));
    }

    #[test]
    fn ignora_un_xdg_relativo() {
        let paths = AppPaths::new(Path::new("/home/x"), Some("datos".into()));
        assert_eq!(
            paths.piper_dir(),
            Path::new("/home/x/.local/share/fravelz-tts/piper")
        );
    }

    #[test]
    fn consultar_no_crea_carpetas() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path(), None);
        paths.piper_dir();
        paths.edge_venv_cli();
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn la_orden_de_instalacion_apunta_al_script_que_existe() {
        let tmp = tempfile::tempdir().unwrap();
        let script = |dir: &str| {
            let path = tmp.path().join(dir).join("install-voices.sh");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            path
        };
        let command = |exe: &str| script_command_from(&tmp.path().join(exe), "install-voices.sh");
        assert_eq!(command("otro/app"), "bash scripts/install-voices.sh");

        let packaged = script("usr/share/fravelz-tts-next/scripts");
        assert_eq!(
            command("usr/bin/fravelz-tts-next"),
            format!("bash {}", packaged.display())
        );
        let repo = script("mi repo/scripts");
        assert_eq!(
            command("mi repo/desktop/src-tauri/target/debug/app"),
            format!("bash '{}'", repo.display())
        );
    }
}
