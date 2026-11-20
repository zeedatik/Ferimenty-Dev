use super::{Beat, Character};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Script {
    pub versiones: Vec<ScriptVersion>,
    pub aprobado_por_usuario: bool,
    pub version_aprobada: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScriptVersion {
    pub version: u32,
    pub texto: String,
    pub feedback: Option<CriticFeedback>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_memory: Option<StoryMemory>,
    /// Memoria enriquecida extraída del texto fijo (contrato v8). `ScriptVersion` no usa
    /// `deny_unknown_fields`: un binario anterior ignora el campo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<StoryContinuity>,
    pub creado_en: DateTime<Utc>,
}

impl Script {
    pub fn approved_version(&self) -> Option<&ScriptVersion> {
        if !self.aprobado_por_usuario {
            return None;
        }
        let version = self.version_aprobada?;
        self.versiones.iter().find(|item| item.version == version)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StoryMemory {
    pub setting: StorySetting,
    pub cast: Vec<CastAnchor>,
    pub style: StoryStyle,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StorySetting {
    pub place: String,
    pub era: String,
    pub backdrop: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct CastAnchor {
    pub name: String,
    pub symbol_id: String,
    pub anchor: String,
    pub accessories: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StoryStyle {
    pub preset: String,
    pub palette: Vec<String>,
}

impl StoryMemory {
    /// Solo las anclas del reparto declarado en este beat por nombre o símbolo.
    pub fn anchors_for<'a>(&'a self, beat: &Beat, characters: &[Character]) -> Vec<&'a CastAnchor> {
        self.cast
            .iter()
            .filter(|anchor| {
                beat.personajes_presentes.iter().any(|name| {
                    name.trim().to_lowercase() == anchor.name.trim().to_lowercase()
                        || name == &anchor.symbol_id
                        || characters.iter().any(|character| {
                            &character.nombre == name && character.symbol_id == anchor.symbol_id
                        })
                })
            })
            .collect()
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct CriticFeedback {
    /// 0..10
    pub score: f32,
    pub comentarios: String,
    /// Recalculado: score >= umbral.
    pub aprobado: bool,
}

/// Profundidad de la extracción de memoria (según el esfuerzo del guion).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum MemoryDepth {
    Basica,
    Estandar,
    Profunda,
}

/// Memoria enriquecida «v2» (contrato v8): campos hermanos de `story_memory` (que sigue
/// alimentando a las escenas sin cambios). Las claves están en inglés como las de `StoryMemory`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StoryContinuity {
    pub protagonist: ContinuityProtagonist,
    #[serde(default)]
    pub characters: Vec<ContinuityCharacter>,
    #[serde(default)]
    pub locations: Vec<ContinuityLocation>,
    #[serde(default)]
    pub recurring_props: Vec<ContinuityProp>,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub motifs: Vec<String>,
    pub meta: ContinuityMeta,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ContinuityProtagonist {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub appearance: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub flaw: String,
    #[serde(default)]
    pub distinguishing_features: Vec<String>,
    #[serde(default)]
    pub inferred: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ContinuityCharacter {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub appearance: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub relation: String,
    #[serde(default)]
    pub distinguishing_features: Vec<String>,
    #[serde(default)]
    pub inferred: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ContinuityLocation {
    pub id: String,
    pub name: String,
    /// `principal` o `secundaria`.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub light: String,
    #[serde(default)]
    pub time_of_day: String,
    #[serde(default)]
    pub weather: String,
    #[serde(default)]
    pub colors: Vec<String>,
    #[serde(default)]
    pub objects: Vec<String>,
    #[serde(default)]
    pub inferred: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ContinuityProp {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub accessory_id: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ContinuityMeta {
    /// Hash canónico del texto del que se extrajo (invalidación por edición).
    pub text_sha256: String,
    pub depth: MemoryDepth,
    pub extractor: String,
    /// Siempre `B` (escritor y extractor separados).
    pub architecture: String,
    pub created_at: DateTime<Utc>,
}

/// Vista fusionada de lectura para HTTP y MCP: `story_memory` v1 más `continuity` (`memory_schema: 2`).
pub fn merged_memory_view(version: &ScriptVersion) -> Option<serde_json::Value> {
    let memory = version.story_memory.as_ref();
    let continuity = version.continuity.as_ref();
    if memory.is_none() && continuity.is_none() {
        return None;
    }
    let mut view = serde_json::Map::new();
    if let Some(m) = memory
        && let Ok(serde_json::Value::Object(o)) = serde_json::to_value(m)
    {
        view.extend(o);
    }
    if let Some(c) = continuity {
        if let Ok(serde_json::Value::Object(o)) = serde_json::to_value(c) {
            view.extend(o);
        }
        view.insert("memory_schema".into(), 2.into());
    } else {
        view.insert("memory_schema".into(), 1.into());
    }
    Some(serde_json::Value::Object(view))
}
