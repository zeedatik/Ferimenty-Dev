use super::{Http, HttpResult, input, no_store};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use ferimenty_cloud_core::admin::AdminUpdate;
use ferimenty_cloud_core::transfer::TransferenciaConfirmacion;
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
        .route(
            "/v1/web/soporte/transferencias/{codigo}/confirmar",
            post(confirm_transfer),
        )
        .route(
            "/v1/web/soporte/transferencias/{codigo}/rechazar",
            post(reject_transfer),
        )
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

async fn confirm_transfer(
    State(h): State<Http>,
    headers: HeaderMap,
    Path(codigo): Path<String>,
    body: Result<Json<TransferenciaConfirmacion>, JsonRejection>,
) -> HttpResult {
    let session = h.session(&headers, true).await?;
    let body = input(body)?;
    h.cloud
        .admin_transfer_confirm(&session, &codigo, body.importe_recibido_minor)
        .await?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}

async fn reject_transfer(
    State(h): State<Http>,
    headers: HeaderMap,
    Path(codigo): Path<String>,
) -> HttpResult {
    let session = h.session(&headers, true).await?;
    h.cloud.admin_transfer_reject(&session, &codigo).await?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}
