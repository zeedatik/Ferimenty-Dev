//! Eventos de progreso (docs/14 §3.7). Persistidos con `seq` monótono por proyecto.

use crate::model::{BeatId, JobId, PipelineState, ProjectId, SceneOrigin, Stage};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ProgressEvent {
    pub seq: u64,
    pub project_id: ProjectId,
    pub ts: DateTime<Utc>,
    pub job_id: Option<JobId>,
    #[serde(flatten)]
    pub kind: EventKind,
}

/// Evento aún sin `seq`/`ts` (los asigna el `EventStore`/`Clock`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct NewEvent {
    pub project_id: ProjectId,
    pub job_id: Option<JobId>,
    pub kind: EventKind,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    StageQueued {
        stage: Stage,
    },
    StageStarted {
        stage: Stage,
    },
    /// `percent = 100*(step-1)/total`, calculado por la etapa activa.
    Progress {
        stage: Stage,
        step: u32,
        total: u32,
        percent: f32,
        message: String,
        beat_id: Option<BeatId>,
        tok_s: Option<f32>,
    },
    Warning {
        stage: Stage,
        code: String,
        message: String,
    },
    SceneReady {
        beat_id: BeatId,
        spec_hash: String,
        origin: SceneOrigin,
        attempts: u32,
    },
    SceneFallback {
        beat_id: BeatId,
        reason: String,
    },
    SceneStale {
        beat_id: BeatId,
    },
    /// Edición manual de una escena que no lanza un trabajo (contrato v9): `action` es `prompt`,
    /// `narracion`, `voz`, `revertir` o `spec`.
    SceneEdited {
        beat_id: BeatId,
        action: String,
    },
    ScriptVersion {
        version: u32,
        score: Option<f32>,
    },
    StageCompleted {
        stage: Stage,
    },
    StageFailed {
        stage: Stage,
        code: String,
        message: String,
    },
    StageCanceled {
        stage: Stage,
    },
    StateChanged {
        from: PipelineState,
        to: PipelineState,
    },
}
