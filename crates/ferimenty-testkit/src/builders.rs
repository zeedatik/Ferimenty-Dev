//! Constructores de datos de prueba (solo tipos del contrato).

use chrono::{DateTime, Utc};
use ferimenty_domain::{
    EventKind, Job, JobId, JobStatus, NewEvent, PipelineState, Project, ProjectId, ProjectSettings,
    Script, Stage,
};

/// Proyecto vacío en `Borrador`, `version = 1`.
pub fn sample_project(id: &str, nombre: &str, actualizado_en: DateTime<Utc>) -> Project {
    Project {
        id: ProjectId::new(id),
        nombre: nombre.into(),
        prompt_inicial: format!("idea de {nombre}"),
        duracion_objetivo_seg: 60.0,
        estado: PipelineState::Borrador,
        version: 1,
        ajustes: ProjectSettings::default(),
        guion: Script::default(),
        personajes: Vec::new(),
        beats: Vec::new(),
        siguiente_beat: 1,
        creado_en: actualizado_en,
        actualizado_en,
    }
}

pub fn sample_job(id: &str, project: &str, status: JobStatus, creado_en: DateTime<Utc>) -> Job {
    Job {
        id: JobId::new(id),
        project_id: ProjectId::new(project),
        stage: Some(Stage::Script),
        status,
        percent: 0.0,
        message: String::new(),
        result: None,
        error: None,
        creado_en,
        iniciado_en: None,
        terminado_en: None,
    }
}

pub fn sample_event(project: &str, n: u32) -> NewEvent {
    NewEvent {
        project_id: ProjectId::new(project),
        job_id: None,
        kind: EventKind::Progress {
            stage: Stage::Script,
            step: n,
            total: 100,
            percent: n as f32,
            message: format!("paso {n}"),
            beat_id: None,
            tok_s: None,
        },
    }
}
