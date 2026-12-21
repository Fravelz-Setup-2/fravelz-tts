//! Catálogo fijo de voces. Es la única fuente: la interfaz lo pide por IPC.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    /// edge-tts. Conserva el nombre con el que se guardó en los ajustes.
    Online,
    /// Piper. Igual.
    Offline,
    Kokoro,
    /// Clona la voz de un audio de referencia.
    Chatterbox,
    Melo,
}

impl EngineKind {
    pub const ALL: [Self; 5] = [
        Self::Online,
        Self::Offline,
        Self::Kokoro,
        Self::Chatterbox,
        Self::Melo,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub id: &'static str,
    pub label: &'static str,
    /// `H`, `M` o vacío si depende de la referencia.
    pub gender: &'static str,
    pub engine: EngineKind,
    /// Nombre del modelo de Piper, sin `.onnx`.
    pub piper_model: Option<&'static str>,
    /// Nombre de la voz de Kokoro, sin `.pt`.
    pub kokoro_voice: Option<&'static str>,
}

const fn voice(
    engine: EngineKind,
    id: &'static str,
    label: &'static str,
    gender: &'static str,
) -> Voice {
    Voice {
        id,
        label,
        gender,
        engine,
        piper_model: None,
        kokoro_voice: None,
    }
}

const fn online(id: &'static str, label: &'static str, gender: &'static str) -> Voice {
    voice(EngineKind::Online, id, label, gender)
}

const fn offline(
    id: &'static str,
    label: &'static str,
    gender: &'static str,
    model: &'static str,
) -> Voice {
    Voice {
        piper_model: Some(model),
        ..voice(EngineKind::Offline, id, label, gender)
    }
}

const fn kokoro(
    id: &'static str,
    label: &'static str,
    gender: &'static str,
    name: &'static str,
) -> Voice {
    Voice {
        kokoro_voice: Some(name),
        ..voice(EngineKind::Kokoro, id, label, gender)
    }
}

pub const VOICES: &[Voice] = &[
    online("es-CO-GonzaloNeural", "Colombia · Gonzalo (H)", "H"),
    online("es-CO-SalomeNeural", "Colombia · Salomé (M)", "M"),
    online("es-MX-JorgeNeural", "México · Jorge (H)", "H"),
    online("es-MX-DaliaNeural", "México · Dalia (M)", "M"),
    online("es-AR-TomasNeural", "Argentina · Tomás (H)", "H"),
    online("es-AR-ElenaNeural", "Argentina · Elena (M)", "M"),
    online("es-US-AlonsoNeural", "EE.UU. · Alonso (H)", "H"),
    online("es-US-PalomaNeural", "EE.UU. · Paloma (M)", "M"),
    offline(
        "piper-davefx",
        "Offline · Dave (H, ES)",
        "H",
        "es_ES-davefx-medium",
    ),
    offline(
        "piper-mls9972",
        "Offline · MLS 9972 (M, ES)",
        "M",
        "es_ES-mls_9972-low",
    ),
    kokoro("kokoro-em_alex", "Alex (H, ES)", "H", "em_alex"),
    kokoro("kokoro-ef_dora", "Dora (M, ES)", "M", "ef_dora"),
    kokoro("kokoro-em_santa", "Santa (H, ES)", "H", "em_santa"),
    voice(
        EngineKind::Chatterbox,
        "chatterbox-clon",
        "Clonada de la referencia",
        "",
    ),
    voice(EngineKind::Melo, "melo-es", "Español (ES)", ""),
];

pub fn find(id: &str) -> Option<&'static Voice> {
    VOICES.iter().find(|voice| voice.id == id)
}

/// Primera voz de un motor, que es la que se ofrece por defecto.
pub fn default_for(engine: EngineKind) -> &'static Voice {
    VOICES
        .iter()
        .find(|voice| voice.engine == engine)
        .expect("cada motor tiene al menos una voz")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Lee el catálogo de la app Python para que los dos no se separen
    /// mientras convivan. Los modelos locales nuevos solo están en esta.
    #[test]
    fn coincide_con_el_catalogo_de_la_app_anterior() {
        let python = include_str!("../../../src/fravelz_tts/voices.py");
        for voice in VOICES
            .iter()
            .filter(|voice| matches!(voice.engine, EngineKind::Online | EngineKind::Offline))
        {
            for field in [Some(voice.id), Some(voice.label), voice.piper_model] {
                let Some(field) = field else { continue };
                assert!(python.contains(&format!("\"{field}\"")), "falta {field}");
            }
        }
        assert_eq!(python.matches("EngineKind.ONLINE)").count(), 8);
        let count = |kind| VOICES.iter().filter(|v| v.engine == kind).count();
        assert_eq!(
            (count(EngineKind::Online), count(EngineKind::Offline)),
            (8, 2)
        );
    }

    #[test]
    fn los_motores_conservan_los_nombres_guardados_y_tienen_voz() {
        let names = EngineKind::ALL.map(|kind| serde_json::to_value(kind).unwrap());
        assert_eq!(names, ["online", "offline", "kokoro", "chatterbox", "melo"]);
        let defaults = EngineKind::ALL.map(|kind| default_for(kind).id);
        assert_eq!(
            defaults[2..],
            ["kokoro-em_alex", "chatterbox-clon", "melo-es"]
        );
    }

    #[test]
    fn los_ids_son_unicos_y_se_encuentran() {
        let ids: HashSet<_> = VOICES.iter().map(|voice| voice.id).collect();
        assert_eq!(ids.len(), VOICES.len());
        assert_eq!(find("piper-davefx").unwrap().gender, "H");
        assert!(find("es-XX-Nadie").is_none());
    }
}
