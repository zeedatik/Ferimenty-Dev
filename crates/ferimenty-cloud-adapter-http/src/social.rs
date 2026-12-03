use super::{Http, HttpResult, input, no_store};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use ferimenty_cloud_core::social::SocialSubmission;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submissions {
    solicitudes: Vec<SocialSubmission>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Redemption {
    cupones: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    version: u64,
    aprobar: bool,
}

pub(super) fn routes() -> Router<Http> {
    Router::new()
        .route("/v1/web/promos/social", get(wallet).post(submit))
        .route("/v1/web/promos/social/canje", post(redeem))
        .route("/v1/web/promos/social/revision", get(pending))
        .route("/v1/web/promos/social/revision/{id}", post(review))
}

async fn wallet(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let s = h.session(&headers, false).await?;
    Ok(no_store(
        Json(h.cloud.my_social_wallet(&s).await?).into_response(),
    ))
}

async fn submit(
    State(h): State<Http>,
    headers: HeaderMap,
    body: Result<Json<Submissions>, JsonRejection>,
) -> HttpResult {
    let s = h.session(&headers, true).await?;
    Ok(no_store(
        Json(h.cloud.submit_social(&s, input(body)?.solicitudes).await?).into_response(),
    ))
}

async fn redeem(
    State(h): State<Http>,
    headers: HeaderMap,
    body: Result<Json<Redemption>, JsonRejection>,
) -> HttpResult {
    let s = h.session(&headers, true).await?;
    Ok(no_store(
        Json(h.cloud.redeem_social(&s, input(body)?.cupones).await?).into_response(),
    ))
}

async fn pending(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let s = h.session(&headers, false).await?;
    Ok(no_store(
        Json(h.cloud.pending_social(&s).await?).into_response(),
    ))
}

async fn review(
    State(h): State<Http>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Result<Json<Decision>, JsonRejection>,
) -> HttpResult {
    let s = h.session(&headers, true).await?;
    let decision = input(body)?;
    h.cloud
        .review_social(&s, &id, decision.version, decision.aprobar)
        .await?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}
