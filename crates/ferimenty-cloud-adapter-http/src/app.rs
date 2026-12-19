//! Transporte de la app: FPP1 usa el cuerpo y destino recibidos; la respuesta firma los bytes emitidos.

use super::{Http, HttpResult, Problem, header, no_store};
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{ConnectInfo, OriginalUri, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header as headers};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use ed25519_dalek::Signer;
use ferimenty_cloud_core::device::DeviceRequest;
use ferimenty_cloud_core::dto::{
    AltaInstalacion, DispositivoTokenSolicitud, LicenciaSolicitud, RenovarToken,
};
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::time::rfc3339;
use ferimenty_cloud_core::{ApiError, util::b64url};
use serde::de::DeserializeOwned;
use std::net::SocketAddr;

pub(super) fn routes(http: &Http) -> Router<Http> {
    Router::new()
        .route("/v1/instalaciones", post(install))
        .route("/v1/licencia/renovar", post(renew_license))
        .route("/v1/app/token/renovar", post(refresh))
        .route("/v1/app/cerrar-sesion", post(close_session))
        .route("/v1/app/dispositivo/autorizar", post(device_authorize))
        .route("/v1/app/dispositivo/token", post(device_token))
        .route_layer(middleware::from_fn_with_state(http.clone(), sign))
}

fn request<'a>(
    method: &'a Method,
    uri: &'a Uri,
    headers: &'a HeaderMap,
    body: &'a [u8],
) -> DeviceRequest<'a> {
    DeviceRequest {
        method: method.as_str(),
        path_and_query: uri
            .path_and_query()
            .map_or(uri.path(), |value| value.as_str()),
        body,
        op_id: header(headers, "ferimenty-operation"),
        signature: header(headers, "ferimenty-signature"),
    }
}

fn decode<T: DeserializeOwned>(headers: &HeaderMap, body: &[u8]) -> Result<T, Problem> {
    let content_type = header(headers, "content-type").and_then(|value| value.split(';').next());
    if content_type != Some("application/json") {
        return Err(ApiError::validation().into());
    }
    serde_json::from_slice(body).map_err(|_| ApiError::validation().into())
}

async fn sign(State(http): State<Http>, req: Request, next: Next) -> Response {
    let response = next.run(req).await;
    let (mut parts, body) = response.into_parts();
    let at = http.cloud.now();
    let wrapped = async {
        if parts.status == StatusCode::NO_CONTENT {
            return Some(Vec::new());
        }
        let bytes = to_bytes(body, 128 * 1024).await.ok()?;
        let mut document = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?;
        let object = document.as_object_mut()?;
        object
            .entry("hora_servidor")
            .or_insert_with(|| serde_json::Value::String(rfc3339(at)));
        serde_json::to_vec(&document).ok()
    }
    .await;
    let bytes = match wrapped {
        Some(bytes) => bytes,
        None => {
            let status = parts.status.as_u16();
            let problem = if parts.status.is_client_error() {
                ApiError::validation().with_status(status)
            } else {
                ApiError::unavailable()
            };
            let (fallback, body) = Problem(problem).response(Some(at)).into_parts();
            parts = fallback;
            match to_bytes(body, 16 * 1024).await {
                Ok(body) => body.to_vec(),
                Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
            }
        }
    };
    let keys = http.cloud.keys();
    let signature = keys.signing().sign(&bytes);
    let value = format!("{}.{}", keys.kid, b64url(&signature.to_bytes()));
    let Ok(value) = HeaderValue::from_str(&value) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    parts.headers.remove(headers::CONTENT_LENGTH);
    parts.headers.insert("ferimenty-response-signature", value);
    no_store(Response::from_parts(parts, Body::from(bytes)))
}

async fn install(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResult {
    let req = request(&method, &uri, &headers, &body);
    let data: AltaInstalacion = decode(&headers, &body)?;
    let (status, result) = h
        .cloud
        .alta_instalacion(&h.net(peer, &headers), &req, data)
        .await?;
    Ok((
        StatusCode::from_u16(status).map_err(|_| ApiError::unavailable())?,
        Json(result),
    )
        .into_response())
}

fn bearer(headers: &HeaderMap) -> Result<Option<&str>, ApiError> {
    let Some(value) = headers.get(headers::AUTHORIZATION) else {
        return Ok(None);
    };
    value
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty())
        .map(Some)
        .ok_or_else(|| ApiError::new(Code::NoAutenticado))
}

async fn close_session(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResult {
    let req = request(&method, &uri, &headers, &body);
    let ctx = h.cloud.authenticate_device(&req).await?;
    if !body.is_empty() {
        return Err(ApiError::validation().into());
    }
    let token = bearer(&headers)?.ok_or_else(|| ApiError::new(Code::NoAutenticado))?;
    h.cloud
        .app_cerrar_sesion(&h.net(peer, &headers), &ctx, token)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn renew_license(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResult {
    let req = request(&method, &uri, &headers, &body);
    let ctx = h.cloud.authenticate_device(&req).await?;
    let data: LicenciaSolicitud = decode(&headers, &body)?;
    let bearer = bearer(&headers)?;
    Ok(Json(
        h.cloud
            .licencia_renovar(&h.net(peer, &headers), &ctx, bearer, data)
            .await?,
    )
    .into_response())
}

async fn refresh(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResult {
    let req = request(&method, &uri, &headers, &body);
    let ctx = h.cloud.authenticate_device(&req).await?;
    let data: RenovarToken = decode(&headers, &body)?;
    Ok(Json(
        h.cloud
            .app_token_renovar(&h.net(peer, &headers), &ctx, data)
            .await?,
    )
    .into_response())
}

async fn device_authorize(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResult {
    let req = request(&method, &uri, &headers, &body);
    let ctx = h.cloud.authenticate_device(&req).await?;
    if !body.is_empty() {
        return Err(ApiError::validation().into());
    }
    Ok((
        StatusCode::CREATED,
        Json(
            h.cloud
                .dispositivo_autorizar(&h.net(peer, &headers), &ctx)
                .await?,
        ),
    )
        .into_response())
}

async fn device_token(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> HttpResult {
    let req = request(&method, &uri, &headers, &body);
    let ctx = h.cloud.authenticate_device(&req).await?;
    let data: DispositivoTokenSolicitud = decode(&headers, &body)?;
    Ok(Json(
        h.cloud
            .dispositivo_token(&h.net(peer, &headers), &ctx, data)
            .await?,
    )
    .into_response())
}
