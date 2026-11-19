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
