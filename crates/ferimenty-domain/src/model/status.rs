use super::{JobId, PipelineState, ProjectId, Stage};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub nombre: String,
    pub estado: PipelineState,
    pub actualizado_en: DateTime<Utc>,
}

/// Qué quedó marcado como obsoleto por `reopen_from` / una edición (nunca se borra).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StaleMark {
    pub stage: Stage,
    pub beat_id: Option<String>,
    /// "audio" | "png" | "scene" | "video" | ...
    pub artifact: String,
}

/// Vista de estado del pipeline (docs/14 §3.8).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PipelineStatus {
    pub estado: PipelineState,
    pub version: u64,
    pub etapas: Vec<StageStatus>,
    pub nodos: Vec<BeatStatus>,
    pub job_activo: Option<ActiveJob>,
    pub siguientes_pasos: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StageRunState {
    Pendiente,
    EnCurso,
    Hecha,
    Fallida,
    Cancelada,
    Bloqueada,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StageStatus {
    pub etapa: Stage,
    pub estado: StageRunState,
    pub obsoleta: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detalle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progreso: Option<StageProgress>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct StageProgress {
    pub paso: u32,
    pub total: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BeatStatus {
    pub id: String,
    /// "pendiente" | "lista" | "obsoleta" (texto libre del contrato JSON).
    pub audio: String,
    /// "pendiente" | "valida" | "capturada" | ...
    pub escena: String,
    pub obsoleto: bool,
    pub errores: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ActiveJob {
    pub id: JobId,
    pub etapa: Stage,
    pub iniciado_en: DateTime<Utc>,
}
