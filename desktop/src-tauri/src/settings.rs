//! Preferencias. Las guarda `tauri-plugin-store` en la carpeta de datos de la app.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use tauri_plugin_store::{Store, StoreExt};

use crate::engines::CloneOptions;
use crate::error::{AppError, ErrorCode, Result};
use crate::local::{self, EnginePaths, LocalConfig, PathKey, SharedConfig};
use crate::service::normalize_rate;
use crate::voices::{self, EngineKind};

const FILE: &str = "settings.json";
const KEY: &str = "settings";
const VISIBLE_KEY: &str = "temaVisible";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Sistema,
    Claro,
    Oscuro,
}

/// El tema que se ve, ya resuelto. Con «Sistema» da el color de la ventana
/// antes de cargar la página: `window.theme()` no siempre coincide con ella.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VisibleTheme {
    Claro,
    Oscuro,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub engine: EngineKind,
    pub rate_percent: u16,
    /// Última voz elegida en cada motor.
    pub online_voice: String,
    pub offline_voice: String,
    pub kokoro_voice: String,
    /// Referencia y parámetros de Chatterbox.
    pub clone: CloneOptions,
    /// Ruta propia de la CLI `edge-tts`. Solo se cambia editando el archivo:
    /// la interfaz no puede decidir qué programa se ejecuta.
    pub edge_cli_path: Option<PathBuf>,
    /// Entornos y carpetas de los motores locales, y la referencia elegida fuera
    /// de su carpeta. La ventana los lee, pero lo que envíe se ignora: solo
    /// cambian con el diálogo que abre Rust.
    pub engine_paths: EnginePaths,
    pub custom_reference: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            engine: EngineKind::Online,
            rate_percent: 100,
            online_voice: voices::default_for(EngineKind::Online).id.into(),
            offline_voice: voices::default_for(EngineKind::Offline).id.into(),
            kokoro_voice: voices::default_for(EngineKind::Kokoro).id.into(),
            clone: CloneOptions::default(),
            edge_cli_path: None,
            engine_paths: EnginePaths::default(),
            custom_reference: None,
        }
    }
}

impl Settings {
    /// Corrige lo que no sea válido: una voz retirada o una velocidad fuera de rango.
    fn normalized(mut self) -> Self {
        self.rate_percent = normalize_rate(self.rate_percent);
        for (voice, engine) in [
            (&mut self.online_voice, EngineKind::Online),
            (&mut self.offline_voice, EngineKind::Offline),
            (&mut self.kokoro_voice, EngineKind::Kokoro),
        ] {
            if voices::find(voice).is_none_or(|found| found.engine != engine) {
                *voice = voices::default_for(engine).id.into();
            }
        }
        self.clone = self.clone.normalized();
        self
    }
}

pub struct SettingsStore<R: Runtime> {
    store: Arc<Store<R>>,
    current: Mutex<Settings>,
    /// Lo que leen los motores locales. Sigue siempre a `current`.
    local: SharedConfig,
}

impl<R: Runtime> SettingsStore<R> {
    /// Un archivo ausente o dañado equivale a los valores por defecto.
    pub fn load(app: &AppHandle<R>, home: &Path) -> Result<Self> {
        let store = app
            .store_builder(FILE)
            .disable_auto_save()
            .build()
            .map_err(store_error)?;
        let current = store
            .get(KEY)
            .and_then(|value| serde_json::from_value::<Settings>(value).ok())
            .unwrap_or_default()
            .normalized();
        let mut local = LocalConfig::new(home);
        local.paths = current.engine_paths.clone();
        local.custom_reference = current.custom_reference.clone();
        Ok(Self {
            store,
            current: Mutex::new(current),
            local: local.shared(),
        })
    }

    /// Ruta de la CLI en el formato que espera el motor en línea.
    pub fn edge_cli(&self) -> Arc<RwLock<Option<PathBuf>>> {
        Arc::new(RwLock::new(self.get().edge_cli_path))
    }

    pub fn local(&self) -> SharedConfig {
        Arc::clone(&self.local)
    }

    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().clone()
    }

    /// El último tema que se vio, si se guardó.
    pub fn visible_theme(&self) -> Option<VisibleTheme> {
        serde_json::from_value(self.store.get(VISIBLE_KEY)?).ok()
    }

    pub fn remember_visible_theme(&self, theme: VisibleTheme) -> Result<()> {
        // El mismo cerrojo que `change`: los dos escriben el archivo.
        let _current = self.current.lock().unwrap();
        if self.visible_theme() == Some(theme) {
            return Ok(());
        }
        self.store.set(VISIBLE_KEY, serde_json::json!(theme));
        self.store.save().map_err(store_error)
    }

    pub fn set(&self, settings: Settings) -> Result<Settings> {
        self.change(|current| Settings {
            edge_cli_path: current.edge_cli_path.clone(),
            engine_paths: current.engine_paths.clone(),
            custom_reference: current.custom_reference.clone(),
            ..settings
        })
    }

    /// Fija una ruta elegida en el diálogo, o vuelve a la de por defecto.
    pub fn set_path(&self, key: PathKey, path: Option<&Path>) -> Result<Settings> {
        let path = path.map(|path| local::validate(key, path)).transpose()?;
        self.change(|current| {
            let mut settings = current.clone();
            settings.engine_paths.set(key, path);
            settings
        })
    }

    /// Usa como referencia un archivo elegido en el diálogo.
    pub fn set_custom_reference(&self, path: &Path) -> Result<Settings> {
        let path = local::validate_reference(path)?;
        self.change(|current| {
            let mut settings = current.clone();
            settings.clone.reference = path.to_string_lossy().into_owned();
            settings.custom_reference = Some(path);
            settings
        })
    }

    fn change(&self, change: impl FnOnce(&Settings) -> Settings) -> Result<Settings> {
        let mut current = self.current.lock().unwrap();
        let settings = change(&current).normalized();
        let value = serde_json::to_value(&settings)
            .map_err(|error| AppError::new(ErrorCode::Io, error.to_string()))?;
        self.store.set(KEY, value);
        self.store.save().map_err(store_error)?;
        *current = settings.clone();
        let mut local = self.local.write().unwrap();
        local.paths = settings.engine_paths.clone();
        local.custom_reference = settings.custom_reference.clone();
        Ok(settings)
    }
}

fn store_error(error: tauri_plugin_store::Error) -> AppError {
    AppError::new(
        ErrorCode::Io,
        format!("No se pudieron guardar las preferencias: {error}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un archivo de antes de los motores locales conserva todo lo que tenía.
    #[test]
    fn unos_ajustes_antiguos_siguen_valiendo() {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "theme": "oscuro",
            "engine": "offline",
            "ratePercent": 120,
            "onlineVoice": "es-MX-JorgeNeural",
            "offlineVoice": "piper-mls9972",
            "edgeCliPath": "/opt/edge-tts"
        }))
        .unwrap();
        let expected = Settings {
            theme: Theme::Oscuro,
            engine: EngineKind::Offline,
            rate_percent: 120,
            online_voice: "es-MX-JorgeNeural".into(),
            offline_voice: "piper-mls9972".into(),
            edge_cli_path: Some("/opt/edge-tts".into()),
            ..Settings::default()
        };
        assert_eq!(settings.normalized(), expected);
        assert_eq!(expected.kokoro_voice, "kokoro-em_alex");
        assert_eq!(expected.clone.reference, "ref_clean.wav");
    }

    #[test]
    fn corrige_valores_que_ya_no_valen() {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "theme": "claro",
            "ratePercent": 999,
            "onlineVoice": "es-XX-Retirada",
            "offlineVoice": "es-CO-GonzaloNeural"
        }))
        .unwrap();
        let settings = settings.normalized();
        assert_eq!(settings.theme, Theme::Claro);
        assert_eq!(settings.engine, EngineKind::Online);
        assert_eq!(settings.rate_percent, 200);
        assert_eq!(settings.online_voice, "es-CO-GonzaloNeural");
        assert_eq!(settings.offline_voice, "piper-davefx");
    }
}
