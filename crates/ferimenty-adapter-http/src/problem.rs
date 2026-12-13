use axum::{
    Json,
    extract::{FromRequest, Request, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use ferimenty_domain::FerimentyError;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub(crate) struct Problem {
    pub status: StatusCode,
    code: &'static str,
    message: String,
    details: Value,
}

impl Problem {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            details: Value::Null,
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "SCHEMA_INVALID", message)
    }

    /// Tu IA de pago está trabajando en el proyecto: correr etapas a la vez causaría un empalme.
    pub fn ai_controls() -> Self {
        Self::new(
            StatusCode::CONFLICT,
            "IA_CONTROLA",
            "Tu IA está trabajando en este proyecto. Espera a que termine o retoma el control desde el proyecto.",
        )
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "PATH_DENIED", message)
    }

    pub fn timeout() -> Self {
        Self::new(
            StatusCode::REQUEST_TIMEOUT,
            "TIMEOUT",
            "Tiempo de espera agotado",
        )
    }

    pub async fn not_found() -> Self {
        FerimentyError::NotFound("ruta desconocida".into()).into()
    }

    pub fn precondition(error: FerimentyError, apply: bool) -> Self {
        let mut problem = Self::from(error);
        if apply && problem.code == "CONFLICT" {
            problem.status = StatusCode::PRECONDITION_FAILED;
        }
        problem
    }
}

impl From<FerimentyError> for Problem {
    fn from(error: FerimentyError) -> Self {
        use FerimentyError::*;
        let (status, details) = match &error {
            NotFound(_) => (StatusCode::NOT_FOUND, Value::Null),
            InvalidTransition { from, to } => {
                (StatusCode::CONFLICT, json!({"from": from, "to": to}))
            }
            StageRunning(_) | ResourceBusy(_) | Cancelled => (StatusCode::CONFLICT, Value::Null),
            Conflict { expected, actual } => (
                StatusCode::CONFLICT,
                json!({"expected": expected, "actual": actual}),
            ),
            Validation(report) => (StatusCode::UNPROCESSABLE_ENTITY, json!(report)),
            External { .. } | LlmOutput(_) => (StatusCode::BAD_GATEWAY, Value::Null),
            ToolMissing(_) => (StatusCode::SERVICE_UNAVAILABLE, Value::Null),
            PathDenied(_) => (StatusCode::FORBIDDEN, Value::Null),
            QuotaExceeded(_) => (StatusCode::TOO_MANY_REQUESTS, Value::Null),
            Unavailable(_) => (StatusCode::SERVICE_UNAVAILABLE, Value::Null),
            Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, Value::Null),
        };
        let message = match error {
            Internal(_) => "Error interno".to_owned(),
            _ => error.to_string(),
        };
        Self {
            status,
            code: error.code(),
            message,
            details,
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (
            self.status,
            [(header::CONTENT_TYPE, "application/problem+json")],
            Json(json!({"code": self.code, "message": self.message, "details": self.details})),
        )
            .into_response()
    }
}

/// Mantiene el mismo formato de error para JSON ausente, inválido o excesivo.
pub(crate) struct Payload<T>(pub T);

impl<S, T> FromRequest<S> for Payload<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Problem;

    async fn from_request(req: Request, state: &S) -> Result<Self, Problem> {
        Json::<T>::from_request(req, state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(|rejection: JsonRejection| {
                Problem::new(rejection.status(), "SCHEMA_INVALID", rejection.body_text())
            })
    }
}
