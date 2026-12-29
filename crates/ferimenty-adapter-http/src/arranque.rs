//! Primer arranque (docs/contratos/PRIMER-ARRANQUE.md). El adaptador solo traduce: el estado, Ollama, el
//! espacio en disco y la conexión de la IA los resuelve el puerto `FirstRun`; la voz sale del catálogo.

use crate::{
    HttpState,
    problem::{Payload, Problem},
};
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

const CLIENTS: [&str; 7] = [
    "auto",
    "estado",
    "codex",
    "claude-code",
    "claude-desktop",
    "opencode",
    "openclaw",
];

async fn snapshot(s: &HttpState) -> Value {
    let voice = s.catalog.voice_engine_status().await;
    let mut status = s.first_run.status(&voice.estado).await;
    if let Some(obj) = status.as_object_mut() {
        obj.insert("voz".into(), json!(voice));
        // La cuenta es opcional (DD-1): no entra en `completo`.
        obj.insert("cuenta".into(), json!({"decidido": s.account.decided()}));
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

/// `POST /arranque/vision-local/instalar`
pub async fn install_vision(
    State(s): State<HttpState>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    s.first_run.install_vision_model().await?;
    Ok((StatusCode::ACCEPTED, Json(snapshot(&s).await)))
}

/// `POST /arranque/vision-local/cancelar`
pub async fn cancel_vision(State(s): State<HttpState>) -> Json<Value> {
    s.first_run.cancel_vision_model().await;
    Json(snapshot(&s).await)
}

/// `POST /arranque/vision-local/omitir`
pub async fn skip_vision(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    s.first_run.skip_vision_model().await?;
    Ok(Json(snapshot(&s).await))
}

/// `POST /arranque/difusion-local/instalar`
pub async fn install_diffusion(
    State(s): State<HttpState>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    s.first_run.install_diffusion().await?;
    Ok((StatusCode::ACCEPTED, Json(snapshot(&s).await)))
}

/// `POST /arranque/difusion-local/cancelar`
pub async fn cancel_diffusion(State(s): State<HttpState>) -> Json<Value> {
    s.first_run.cancel_diffusion().await;
    Json(snapshot(&s).await)
}

/// `POST /arranque/difusion-local/omitir`
pub async fn skip_diffusion(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    s.first_run.skip_diffusion().await?;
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
            "client debe ser auto, estado, codex, claude-code, claude-desktop, opencode u openclaw",
        ));
    }
    Ok(Json(
        s.first_run.connect_ai(&body.client, body.replace).await?,
    ))
}

/// `GET /configuracion/modelo-local`: lo que hay abierto en esta máquina y la elección actual.
pub async fn local_model(State(s): State<HttpState>) -> Json<Value> {
    let found = s.environment.probe_servers().await;
    Json(json!({
        "actual": s.first_run.local_model_choice().await,
        "servidores": found["servidores"],
    }))
}

#[derive(Debug, Deserialize)]
pub struct LocalModel {
    adapter: String,
    base_url: String,
    model: String,
}

/// `PUT /configuracion/modelo-local`
pub async fn set_local_model(
    State(s): State<HttpState>,
    Payload(body): Payload<LocalModel>,
) -> Result<Json<Value>, Problem> {
    s.first_run
        .set_local_model_choice(&body.adapter, &body.base_url, &body.model)
        .await?;
    Ok(Json(
        json!({"actual": s.first_run.local_model_choice().await}),
    ))
}

/// `DELETE /configuracion/modelo-local`
pub async fn clear_local_model(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    s.first_run.clear_local_model_choice().await?;
    Ok(Json(json!({"actual": Value::Null})))
}

#[derive(Deserialize)]
pub struct UiLanguage {
    idioma: String,
}

pub async fn ui_language(State(s): State<HttpState>) -> Json<Value> {
    Json(json!({"idioma": s.first_run.ui_language()}))
}

pub async fn set_ui_language(
    State(s): State<HttpState>,
    Payload(body): Payload<UiLanguage>,
) -> Result<Json<Value>, Problem> {
    s.first_run.set_ui_language(&body.idioma)?;
    Ok(Json(json!({"idioma": s.first_run.ui_language()})))
}
