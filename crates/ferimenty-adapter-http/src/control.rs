//! Control de una IA de pago sobre un proyecto. Mientras la IA actúa (cada acción suya renueva una marca de 15
//! minutos en `ia-control.json`), la interfaz no lanza etapas por su cuenta: dos controles a la vez se empalman.
//! La marca la escribe el servidor MCP; aquí solo se lee, se informa y se libera.

use crate::{HttpState, problem::Problem};
use axum::{
    Json,
    extract::{Path, State},
};
use ferimenty_domain::ProjectId;
use serde_json::{Value, json};

const LEASE_FILE: &str = "ia-control.json";

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Segundos que le quedan a la marca de control de la IA (0 si no hay o venció).
pub(crate) async fn remaining(s: &HttpState, id: &ProjectId) -> u64 {
    let Ok(path) = s.artifacts.resolve(id, LEASE_FILE).await else {
        return 0;
    };
    let Ok(bytes) = tokio::fs::read(path).await else {
        return 0;
    };
    serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|v| v["hasta"].as_u64())
        .map_or(0, |until| until.saturating_sub(now()))
}

/// Rechaza lanzar etapas mientras la IA controla el proyecto.
pub(crate) async fn ensure_free(s: &HttpState, id: &ProjectId) -> Result<(), Problem> {
    if remaining(s, id).await > 0 {
        Err(Problem::ai_controls())
    } else {
        Ok(())
    }
}

/// `GET /proyectos/{id}/control-ia`
pub async fn status(State(s): State<HttpState>, Path(id): Path<ProjectId>) -> Json<Value> {
    let left = remaining(&s, &id).await;
    Json(json!({"activa": left > 0, "restan_s": left}))
}

/// `DELETE /proyectos/{id}/control-ia`: la persona retoma el control.
pub async fn release(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    s.artifacts.remove_file(&id, LEASE_FILE).await?;
    Ok(Json(json!({"activa": false, "restan_s": 0})))
}
