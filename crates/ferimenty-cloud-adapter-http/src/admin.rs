use super::{Http, HttpResult, input, no_store};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use ferimenty_cloud_core::admin::AdminUpdate;
use serde::Deserialize;

#[derive(Deserialize)]
struct UsersQuery {
    desde: Option<String>,
    buscar: Option<String>,
}

pub(super) fn routes() -> Router<Http> {
    Router::new()
        .route("/v1/web/soporte/usuarios", get(users))
        .route("/v1/web/soporte/metricas", get(metrics))
        .route("/v1/web/soporte/usuarios/{id}", post(update))
        .route("/v1/web/soporte/usuarios/{id}/recuperacion", post(recover))
}

async fn users(
    State(h): State<Http>,
    headers: HeaderMap,
    Query(q): Query<UsersQuery>,
) -> HttpResult {
    let session = h.session(&headers, false).await?;
    let result = h
        .cloud
        .admin_users(&session, q.desde.as_deref(), q.buscar.as_deref())
        .await?;
    Ok(no_store(Json(result).into_response()))
}

async fn metrics(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let session = h.session(&headers, false).await?;
    Ok(no_store(
        Json(h.cloud.admin_metrics(&session).await?).into_response(),
    ))
}

async fn update(
    State(h): State<Http>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Result<Json<AdminUpdate>, JsonRejection>,
) -> HttpResult {
    let session = h.session(&headers, true).await?;
    let result = h.cloud.admin_update(&session, &id, input(body)?).await?;
    Ok(no_store(Json(result).into_response()))
}

async fn recover(State(h): State<Http>, headers: HeaderMap, Path(id): Path<String>) -> HttpResult {
    let session = h.session(&headers, true).await?;
    h.cloud.admin_recover(&session, &id).await?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}
