use super::{JobId, ProjectId, Stage};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Canceled,
    Interrupted,
}

/// Trabajo de una etapa (o `run_all`, con `stage = None`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Job {
    pub id: JobId,
    pub project_id: ProjectId,
    pub stage: Option<Stage>,
    pub status: JobStatus,
    pub percent: f32,
    pub message: String,
    pub result: Option<serde_json::Value>,
    pub error: Option<JobError>,
    pub creado_en: DateTime<Utc>,
    pub iniciado_en: Option<DateTime<Utc>>,
    pub terminado_en: Option<DateTime<Utc>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct JobError {
    /// Código de `FerimentyError::code()`.
    pub code: String,
    pub message: String,
}
