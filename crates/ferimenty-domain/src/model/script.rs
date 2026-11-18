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
    pub creado_en: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct CriticFeedback {
    /// 0..10
    pub score: f32,
    pub comentarios: String,
    /// Recalculado: score >= umbral.
    pub aprobado: bool,
}
