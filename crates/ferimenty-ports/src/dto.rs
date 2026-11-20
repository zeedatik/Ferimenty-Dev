//! DTOs de los puertos entrantes (peticiones y respuestas de los casos de uso).

use ferimenty_domain::{
    Aspect, BeatId, BeatType, Emotion, FrameSize, Phase, PngArtifact, ProjectSettings,
    SceneAuthoring, SceneBrief, SceneDirection, SceneStatus, ValidationIssue, ValidationReport,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct CreateProject {
    pub nombre: String,
    pub prompt_inicial: String,
    pub duracion_objetivo_seg: f32,
    #[serde(default)]
    pub ajustes: ProjectSettings,
}

/// Parche parcial; los campos `None` no se tocan.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ProjectPatch {
    #[serde(default)]
    pub nombre: Option<String>,
    #[serde(default)]
    pub prompt_inicial: Option<String>,
    #[serde(default)]
    pub duracion_objetivo_seg: Option<f32>,
    #[serde(default)]
    pub ajustes: Option<ProjectSettings>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScriptParagraph {
    pub text: String,
    pub emotion: Emotion,
    pub phase: Phase,
    #[serde(default)]
    pub emphasis: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScriptSubmitReport {
    pub ok: bool,
    pub script_version: u32,
    pub words: u32,
    pub est_seconds: f32,
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BeatInput {
    #[serde(default)]
    pub beat_id: Option<BeatId>,
    pub texto_narracion: String,
    pub concepto: String,
    pub tipo: BeatType,
    pub emocion: Emotion,
    pub fase: Phase,
    #[serde(default)]
    pub personajes_presentes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct BeatPatch {
    #[serde(default)]
    pub texto_narracion: Option<String>,
    #[serde(default)]
    pub concepto: Option<String>,
    #[serde(default)]
    pub tipo: Option<BeatType>,
    #[serde(default)]
    pub emocion: Option<Emotion>,
    #[serde(default)]
    pub fase: Option<Phase>,
    #[serde(default)]
    pub personajes_presentes: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneSummary {
    pub scene_id: String,
    pub beat_id: BeatId,
    pub estado: Option<SceneStatus>,
    pub obsoleta: bool,
    pub spec_hash: Option<String>,
    pub png_hash: Option<String>,
}

/// Contexto vigente de un momento clave y su dirección, como mentor para un LLM externo (v7).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneBriefView {
    pub scene_authoring: SceneAuthoring,
    pub brief: SceneBrief,
    /// Dirección persistida con la escena (etapa 1), si existe.
    pub direction: Option<SceneDirection>,
    /// La dirección se escribió con otro contexto (memoria, tono, estilo o narración cambiaron).
    pub direction_stale: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneSubmitReport {
    pub ok: bool,
    pub validation: ValidationReport,
    pub spec_hash: Option<String>,
    pub auto_fixes_applied: Vec<String>,
    pub png: Option<PngArtifact>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ValidateLevel {
    Schema,
    Full,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum RegenMode {
    Llm,
    Template,
    ApplySpec(serde_json::Value),
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StylePresetInfo {
    pub id: String,
    pub nombre: String,
    pub aspectos: Vec<Aspect>,
    pub plantillas: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct TemplateInfo {
    pub id: String,
    pub for_types: Vec<BeatType>,
    pub slots: Vec<String>,
    pub limits: serde_json::Value,
}

/// `GET /api/salud`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct HealthReport {
    pub status: String,
    pub version: String,
    /// {llm: "ollama:qwen3...", tts: "say", ...}
    pub adapters: BTreeMap<String, String>,
    /// {ffmpeg: true, chromium: true, ollama: false}
    pub tools: BTreeMap<String, bool>,
    /// Esfuerzos del guion que el perfil puede ejecutar (`low` siempre; `medium` y `high` con modelo
    /// de razonamiento). Contrato v8; falta en respuestas anteriores.
    #[serde(default)]
    pub esfuerzos_disponibles: Vec<ferimenty_domain::ScriptEffort>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ExportFormat {
    pub aspecto: Aspect,
    #[serde(default)]
    pub resolucion: Option<FrameSize>,
}

impl ExportFormat {
    pub fn size(self) -> (u32, u32) {
        self.resolucion
            .map_or_else(|| self.aspecto.size(), FrameSize::size)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ExportVideos {
    pub formatos: Vec<ExportFormat>,
    #[serde(default)]
    pub incluir_subtitulos: Option<bool>,
}
