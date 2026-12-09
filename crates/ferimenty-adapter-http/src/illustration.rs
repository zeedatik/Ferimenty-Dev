//! Marcas de escenas a mejorar y tareas para la IA externa. El adaptador solo traduce: la lógica es de la app.

use crate::{HttpState, problem::Payload, problem::Problem};
use axum::{
    Json,
    extract::{Path, State},
};
use ferimenty_domain::{BeatId, ProjectId};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarksBody {
    /// Ids de beat (`b01`…) que la persona quiere mejorar. Reemplazan sus marcas manuales anteriores.
    pub escenas: Vec<String>,
}

/// `GET /api/proyectos/{id}/marcas`: recalcula las marcas automáticas (con su motivo) y devuelve todas.
pub async fn marks(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(
        json!({"marcas": s.illustration.refresh_marks(&id).await?}),
    ))
}

/// `PUT /api/proyectos/{id}/marcas`
pub async fn set_marks(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<MarksBody>,
) -> Result<Json<Value>, Problem> {
    if body.escenas.len() > 60 {
        return Err(Problem::bad_request("Hay más de 60 escenas"));
    }
    let beats = body.escenas.into_iter().map(BeatId::new).collect();
    Ok(Json(
        json!({"marcas": s.illustration.set_manual_marks(&id, beats).await?}),
    ))
}

/// `GET /api/proyectos/{id}/ilustraciones`: lo que debe ilustrar la IA externa, según el modo.
pub async fn tasks(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(json!(s.illustration.illustration_tasks(&id).await?)))
}
