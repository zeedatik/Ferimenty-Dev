//! Cuenta de la persona (DD-1, DD-13). El adaptador solo traduce: el estado, el vínculo y el navegador los
//! resuelve el puerto `Account`.

use crate::{
    HttpState,
    problem::{Payload, Problem},
};
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::Value;

/// Cuerpo vacío `{}`: no admite campos.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

/// `GET /cuenta`
pub async fn status(State(s): State<HttpState>) -> Json<Value> {
    Json(s.account.status().await)
}

/// `POST /cuenta/vincular`
pub async fn start_link(
    State(s): State<HttpState>,
    Payload(_): Payload<Empty>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok((StatusCode::ACCEPTED, Json(s.account.start_link().await?)))
}

/// `GET /cuenta/vincular`
pub async fn link_status(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    Ok(Json(s.account.link_status().await?))
}

/// `POST /cuenta/continuar-sin-cuenta`
pub async fn continue_without(
    State(s): State<HttpState>,
    Payload(_): Payload<Empty>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.account.continue_without_account().await?))
}

/// `POST /cuenta/cerrar-sesion`
pub async fn sign_out(
    State(s): State<HttpState>,
    Payload(_): Payload<Empty>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.account.sign_out().await?))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Web {
    destino: String,
}

/// `POST /cuenta/abrir-web`
pub async fn open_web(
    State(s): State<HttpState>,
    Payload(body): Payload<Web>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.account.open_web(&body.destino).await?))
}
