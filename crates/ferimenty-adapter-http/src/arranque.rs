//! Primer arranque (docs/contratos/PRIMER-ARRANQUE.md). El adaptador solo traduce: el estado, Ollama, el
//! espacio en disco y la conexión de la IA los resuelve el puerto `FirstRun`; la voz sale del catálogo.

use crate::{
    HttpState,
    problem::{Payload, Problem},
};
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

const CLIENTS: [&str; 4] = ["auto", "codex", "claude-code", "claude-desktop"];

async fn snapshot(s: &HttpState) -> Value {
    let voice = s.catalog.voice_engine_status().await;
    let mut status = s.first_run.status(&voice.estado).await;
    if let Some(obj) = status.as_object_mut() {
        obj.insert("voz".into(), json!(voice));
    }
    status
}

/// `GET /arranque`
pub async fn status(State(s): State<HttpState>) -> Json<Value> {
    Json(snapshot(&s).await)
}

#[derive(Debug, Deserialize)]
pub struct Terms {
    version: String,
}

/// `POST /arranque/terminos`
pub async fn accept_terms(
    State(s): State<HttpState>,
    Payload(body): Payload<Terms>,
) -> Result<Json<Value>, Problem> {
    s.first_run.accept_terms(&body.version).await?;
    Ok(Json(snapshot(&s).await))
}

/// `POST /arranque/modelo-local/instalar`
pub async fn install_model(
    State(s): State<HttpState>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    s.first_run.install_local_model().await?;
    Ok((StatusCode::ACCEPTED, Json(snapshot(&s).await)))
}

/// `POST /arranque/modelo-local/cancelar`
pub async fn cancel_model(State(s): State<HttpState>) -> Json<Value> {
    s.first_run.cancel_local_model().await;
    Json(snapshot(&s).await)
}

/// `POST /arranque/modelo-local/omitir`
pub async fn skip_model(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    s.first_run.skip_local_model().await?;
    Ok(Json(snapshot(&s).await))
}

#[derive(Debug, Deserialize)]
pub struct Connect {
    #[serde(default = "auto")]
    client: String,
    /// Reemplaza una conexión `ferimenty` anterior y distinta.
    #[serde(default)]
    replace: bool,
}

fn auto() -> String {
    "auto".into()
}

/// `POST /arranque/conectar-ia`
pub async fn connect_ai(
    State(s): State<HttpState>,
    Payload(body): Payload<Connect>,
) -> Result<Json<Value>, Problem> {
    if !CLIENTS.contains(&body.client.as_str()) {
        return Err(Problem::bad_request(
            "client debe ser auto, codex, claude-code o claude-desktop",
        ));
    }
    Ok(Json(
        s.first_run.connect_ai(&body.client, body.replace).await?,
    ))
}
