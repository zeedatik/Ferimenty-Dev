use crate::model::{PipelineState, ValidationReport};
use serde::{Deserialize, Serialize};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FerimentyError {
    #[error("proyecto no encontrado: {0}")]
    NotFound(String),
    #[error("transición no permitida: {from:?} -> {to:?}")]
    InvalidTransition {
        from: PipelineState,
        to: PipelineState,
    },
    /// HTTP 409
    #[error("etapa en curso en el proyecto {0}")]
    StageRunning(String),
    /// HTTP 409
    #[error("versión desactualizada: esperada {expected}, actual {actual}")]
    Conflict { expected: u64, actual: u64 },
    /// HTTP 400/422; MCP: `isError` con cuerpo.
    #[error("validación: {0}")]
    Validation(ValidationReport),
    /// HTTP 409
    #[error("recurso pesado ocupado: {0}")]
    ResourceBusy(String),
    /// No es un fallo.
    #[error("operación cancelada")]
    Cancelled,
    #[error("dependencia externa: {service}: {message}")]
    External {
        service: String,
        message: String,
        retryable: bool,
    },
    /// Reintentable con feedback.
    #[error("salida del LLM inválida: {0}")]
    LlmOutput(String),
    /// ffmpeg, chromium...
    #[error("herramienta ausente: {0}")]
    ToolMissing(String),
    #[error("ruta no permitida: {0}")]
    PathDenied(String),
    /// Cuota diaria del plan agotada (HTTP 429). El mensaje ya es legible para la persona e incluye el enlace
    /// a los planes.
    #[error("{0}")]
    QuotaExceeded(String),
    /// Un servicio opcional (cuenta, Cloud) no responde. HTTP 503; el mensaje ya es legible para la persona.
    #[error("{0}")]
    Unavailable(String),
    #[error("interno: {0}")]
    Internal(String),
}

impl FerimentyError {
    /// Rechazo de validación con un solo hallazgo (`SCHEMA_INVALID`, HTTP 422).
    pub fn invalid(code: &str, path: &str, message: impl Into<String>, hint: &str) -> Self {
        Self::from_issues(vec![crate::ValidationIssue {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            hint: Some(hint.into()),
            fix: None,
        }])
    }

    pub fn from_issues(issues: Vec<crate::ValidationIssue>) -> Self {
        Self::Validation(crate::ValidationReport {
            ok: false,
            errors: issues,
            ..Default::default()
        })
    }

    /// Código estable para HTTP (`problem+json`) y MCP.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "NOT_FOUND",
            Self::InvalidTransition { .. } => "INVALID_TRANSITION",
            Self::StageRunning(_) => "STAGE_RUNNING",
            Self::Conflict { .. } => "CONFLICT",
            Self::Validation(_) => "SCHEMA_INVALID",
            Self::ResourceBusy(_) => "RESOURCE_BUSY",
            Self::Cancelled => "CANCELLED",
            Self::External { .. } => "EXTERNAL",
            Self::LlmOutput(_) => "LLM_OUTPUT",
            Self::ToolMissing(_) => "TOOL_MISSING",
            Self::PathDenied(_) => "PATH_DENIED",
            Self::QuotaExceeded(_) => "quota_exceeded",
            Self::Unavailable(_) => "UNAVAILABLE",
            Self::Internal(_) => "INTERNAL",
        }
    }
}
