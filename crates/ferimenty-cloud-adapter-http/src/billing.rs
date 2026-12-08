//! Transporte del cobro: Checkout, portal, cancelación, «mi suscripción», webhook de Stripe y
//! `/readyz`. El webhook usa el cuerpo en bruto (la firma cubre los bytes exactos).

use super::{Http, HttpResult, Problem, accepted, input, no_store};
use axum::body::Bytes;
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::dto::CheckoutSolicitud;
use serde_json::json;
use std::collections::BTreeMap;

/// Tope del cuerpo de un webhook (CLOUD-C1: 256 KiB).
const WEBHOOK_MAX_BYTES: usize = 256 * 1024;

pub(super) fn routes() -> Router<Http> {
    Router::new()
        .route("/v1/suscripciones/checkout", post(checkout))
        .route("/v1/suscripciones/transferencia", post(transfer))
        .route("/v1/suscripciones/portal", post(portal))
        .route("/v1/suscripciones/cancelar", post(cancel))
        .route("/v1/suscripciones/mia", get(mine))
        .route(
            "/v1/webhooks/stripe",
            post(stripe_webhook).layer(DefaultBodyLimit::max(WEBHOOK_MAX_BYTES)),
        )
        .route("/readyz", get(ready))
}

async fn checkout(
    State(h): State<Http>,
    headers: HeaderMap,
    body: Result<Json<CheckoutSolicitud>, JsonRejection>,
) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    let reply = h.cloud.create_checkout(&ctx, input(body)?).await?;
    Ok(no_store((StatusCode::CREATED, Json(reply)).into_response()))
}

/// Crea el intento de transferencia directa: devuelve el código y el concepto (sin URL de pago).
async fn transfer(
    State(h): State<Http>,
    headers: HeaderMap,
    body: Result<Json<CheckoutSolicitud>, JsonRejection>,
) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    let reply = h.cloud.transfer_create(&ctx, input(body)?).await?;
    Ok(no_store((StatusCode::CREATED, Json(reply)).into_response()))
}

async fn portal(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    let reply = h.cloud.create_portal(&ctx).await?;
    Ok(no_store((StatusCode::CREATED, Json(reply)).into_response()))
}

async fn cancel(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    h.cloud.cancel_subscription(&ctx).await?;
    Ok(accepted(StatusCode::ACCEPTED))
}

async fn mine(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let ctx = h.session(&headers, false).await?;
    Ok(no_store(
        Json(h.cloud.my_subscription(&ctx).await?).into_response(),
    ))
}

/// Verifica la firma, persiste el evento y SOLO ENTONCES responde 2xx; aplicar el evento ocurre
/// después, en segundo plano. Sin verificador configurado la ruta responde 404 uniforme.
async fn stripe_webhook(State(h): State<Http>, headers: HeaderMap, body: Bytes) -> HttpResult {
    let Some(verifier) = h.stripe.clone() else {
        return Err(Problem(ApiError::new(
            ferimenty_cloud_core::error::Code::NoEncontrado,
        )));
    };
    let map: BTreeMap<String, String> = headers
        .iter()
        .filter_map(|(k, v)| {
            Some((
                k.as_str().to_ascii_lowercase(),
                v.to_str().ok()?.to_string(),
            ))
        })
        .collect();
    let key = h
        .cloud
        .receive_webhook(verifier.as_ref(), &map, &body)
        .await?;
    let cloud = h.cloud.clone();
    tokio::spawn(async move {
        // `apply_event` ya registra el fallo; el evento queda `pendiente` con backoff y
        // `process_pending` lo retoma.
        let _ = cloud.apply_event(&key).await;
    });
    Ok(no_store(Json(json!({"ok": true})).into_response()))
}

/// 200 si el almacén admite transacciones (réplica disponible); 503 si no.
async fn ready(State(h): State<Http>) -> HttpResult {
    match h.cloud.store().ready().await {
        Ok(true) => Ok(no_store(Json(json!({"ok": true})).into_response())),
        _ => Err(Problem(ApiError::unavailable())),
    }
}
