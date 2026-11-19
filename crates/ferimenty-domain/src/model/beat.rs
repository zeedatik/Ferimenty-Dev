use super::{BeatId, SceneSpec, ValidationReport};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Character {
    /// slug
    pub nombre: String,
    pub descripcion: String,
    /// Id del catálogo de símbolos SVG.
    pub symbol_id: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum BeatType {
    Title,
    Solo,
    Duo,
    Prop,
    Compare,
    Thought,
    Alert,
    Stat,
    Quote,
    List,
    Cta,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Emotion {
    Neutral,
    Tension,
    Humor,
    Revelation,
    Calm,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Gancho,
    Concepto,
    Mecanismo,
    Ejemplo,
    Peligro,
    Cierre,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Beat {
    pub id: BeatId,
    /// Sin "[sonido: ...]".
    pub texto_narracion: String,
    /// <= 8 palabras.
    pub concepto: String,
    pub tipo: BeatType,
    pub emocion: Emotion,
    pub fase: Phase,
    pub personajes_presentes: Vec<String>,
    /// palabras / 2.7
    pub duracion_estimada_seg: f32,
    pub audio: Option<AudioArtifact>,
    pub escena: Option<SceneState>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AudioArtifact {
    pub ruta: String,
    pub duracion_real_seg: f32,
    pub sha256: String,
    pub input_hash: String,
    pub palabras: Vec<AlignedWord>,
}

/// Tiempos LOCALES al audio del beat.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AlignedWord {
    pub texto: String,
    pub inicio_seg: f32,
    pub fin_seg: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneState {
    pub spec: SceneSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<SceneDirection>,
    pub spec_hash: String,
    pub origen: SceneOrigin,
    pub intentos: u32,
    pub estado: SceneStatus,
    pub informe: Option<ValidationReport>,
    pub png: Option<PngArtifact>,
}

/// Descripción breve del plano que justifica su composición visual.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneDirection {
    pub action: String,
    pub focal_point: String,
    pub composition: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SceneOrigin {
    Llm,
    Plantilla,
    Manual,
    ClienteMcp,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SceneStatus {
    Pendiente,
    Valida,
    Capturada,
    ConAdvertencias,
    Fallida,
    Respaldo,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PngArtifact {
    pub ruta: String,
    pub ancho: u32,
    pub alto: u32,
    pub sha256: String,
    pub input_hash: String,
}
