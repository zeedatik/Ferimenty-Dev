//! «Conexiones locales»: análisis del equipo y sondeo de servidores de modelos. El adaptador solo traduce: quien
//! sabe cómo se detecta el equipo es la raíz de composición, que implementa `LocalEnvironment`.

use crate::{HttpState, problem::Problem};
use axum::{Json, extract::State};
use serde_json::Value;

/// `GET /equipo`
pub async fn hardware(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    Ok(Json(s.environment.hardware().await?))
}

/// `GET /conexiones/sondeo`
pub async fn probe(State(s): State<HttpState>) -> Json<Value> {
    Json(s.environment.probe_servers().await)
}
