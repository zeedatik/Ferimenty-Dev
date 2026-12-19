//! Router Cloud de fase A. Se compone con un almacén y puertos explícitos.

mod admin;
mod app;
mod billing;
mod social;

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use ferimenty_cloud_core::auth::SessionCtx;
use ferimenty_cloud_core::dto::{
    Aceptado, CodigoUsuario, DecisionVinculo, LoginPaso1, LoginPaso2, Recuperar,
    RecuperarConfirmar, RegistroAnticipado, WebRegistro,
};
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::ratelimit::NetId;
use ferimenty_cloud_core::subscriptions::WebhookVerifier;
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_cloud_core::{ApiError, Cloud};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;

#[derive(Clone)]
struct Http {
    cloud: Cloud,
    captcha: Arc<dyn CaptchaVerifier>,
    production: bool,
    /// Verificador del webhook de Stripe; sin él la ruta no atiende.
    stripe: Option<Arc<dyn WebhookVerifier>>,
}

/// Componer con `into_make_service_with_connect_info::<SocketAddr>()` en el listener.
/// Solo se confía en la dirección del par; los encabezados de proxy requieren una integración propia.
pub fn router(cloud: Cloud, captcha: Arc<dyn CaptchaVerifier>) -> Router {
    router_with_billing(cloud, captcha, None)
}

/// Igual que [`router`], con el verificador del webhook de Stripe (cobro).
pub fn router_with_billing(
    cloud: Cloud,
    captcha: Arc<dyn CaptchaVerifier>,
    stripe: Option<Arc<dyn WebhookVerifier>>,
) -> Router {
    assemble(cloud, captcha, stripe, false)
}

/// El backend de producción se conecta a un proxy privado que sobrescribe la IP del visitante.
pub fn production_router(cloud: Cloud, captcha: Arc<dyn CaptchaVerifier>) -> Router {
    assemble(cloud, captcha, None, true)
}

fn assemble(
    cloud: Cloud,
    captcha: Arc<dyn CaptchaVerifier>,
    stripe: Option<Arc<dyn WebhookVerifier>>,
    production: bool,
) -> Router {
    let http = Http {
        cloud,
        captcha,
        production,
        stripe,
    };
    let router = Router::new();
    let router = if production {
        router.route("/v1/claves", get(service_keys))
    } else {
        router
    };
    router
        .route("/v1/legal/documentos/vigentes", get(legal_current))
        .route("/v1/web/registro", post(register))
        .route("/v1/web/login/paso1", post(login_1))
        .route("/v1/web/login/paso2", post(login_2))
        .route("/v1/web/sesion", get(session))
        .route("/v1/web/logout", post(logout))
        .route("/v1/web/dispositivos", get(devices))
        .route("/v1/web/dispositivos/{vinculo_id}", delete(revoke_device))
        .route("/v1/web/recuperar", post(recover))
        .route("/v1/web/recuperar/confirmar", post(recover_confirm))
        .route("/v1/web/vincular/codigo", post(link_code_consent))
        .route("/v1/web/vincular/codigo/decision", post(link_code_decide))
        .route(
            "/v1/suscripciones/estado/{intento_id}",
            get(subscription_state),
        )
        .route("/v1/registro-anticipado", post(wait_signup))
        .route("/v1/registro-anticipado/confirmar", post(wait_confirm))
        .route("/v1/registro-anticipado/baja", post(wait_leave))
        .merge(app::routes(&http))
        .merge(billing::routes())
        .merge(social::routes())
        .merge(admin::routes())
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(http)
}

fn no_store(mut res: Response) -> Response {
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

struct Problem(ApiError);

type HttpResult = Result<Response, Problem>;

impl From<ApiError> for Problem {
    fn from(error: ApiError) -> Self {
        Self(error)
    }
}

impl Problem {
    fn response(self, now: Option<i64>) -> Response {
        let e = self.0;
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let (title, detail) = e.code.texts();
        let mut body = json!({"type": "about:blank", "status": e.status, "code": e.code.as_str(), "title": title, "detail": detail});
        if let Some(delay) = e.retry_after_s {
            body["retry_after_s"] = json!(delay);
        }
        if let Some(instance) = e.instance {
            body["instance"] = json!(instance);
        }
        if let Some(at) = now {
            body["hora_servidor"] = json!(ferimenty_cloud_core::time::rfc3339(at));
        }
        let mut res = no_store((status, Json(body)).into_response());
        res.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if let Some(delay) = e
            .retry_after_s
            .and_then(|delay| HeaderValue::from_str(&delay.to_string()).ok())
        {
            res.headers_mut().insert(header::RETRY_AFTER, delay);
        }
        res
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        self.response(None)
    }
}

impl Http {
    fn net(&self, peer: SocketAddr, headers: &HeaderMap) -> NetId {
        let ip = self
            .production
            .then(|| header(headers, "x-ferimenty-client-ip"))
            .flatten()
            .and_then(|value| value.parse().ok())
            .unwrap_or(peer.ip());
        self.cloud.net_id(ip, self.cloud.now())
    }

    async fn challenge(&self, token: Option<&str>) -> Result<(), Problem> {
        if self.production && !self.captcha.verify(token.unwrap_or_default()).await? {
            return Err(ApiError::validation().into());
        }
        Ok(())
    }

    fn origin(&self, headers: &HeaderMap) -> Result<(), Problem> {
        if header(headers, "origin") == Some(self.cloud.config().site_origin.as_str()) {
            return Ok(());
        }
        Err(ApiError::new(Code::Prohibido).into())
    }

    async fn session(&self, headers: &HeaderMap, write: bool) -> Result<SessionCtx, Problem> {
        if write {
            self.origin(headers)?;
        }
        let mut cookies = headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|line| line.to_str().ok())
            .flat_map(|line| line.split(';'))
            .filter_map(|pair| pair.trim().strip_prefix("__Host-fsid="));
        let sid = cookies.next();
        if cookies.next().is_some() {
            return Err(ApiError::new(Code::NoAutenticado).into());
        }
        let ctx = self.cloud.authenticate_session(sid).await?;
        if write {
            self.cloud
                .verify_csrf(&ctx, header(headers, "x-csrf-token"))?;
        }
        Ok(ctx)
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn input<T>(value: Result<Json<T>, JsonRejection>) -> Result<T, Problem> {
    value.map(|Json(body)| body).map_err(|err| {
        let status = match err.status() {
            StatusCode::PAYLOAD_TOO_LARGE => StatusCode::PAYLOAD_TOO_LARGE,
            _ => StatusCode::BAD_REQUEST,
        };
        ApiError::validation().with_status(status.as_u16()).into()
    })
}

fn accepted(status: StatusCode) -> Response {
    no_store((status, Json(Aceptado { ok: true })).into_response())
}

async fn register(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<WebRegistro>, JsonRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    let body = input(body)?;
    h.challenge(body.captcha_token.as_deref()).await?;
    h.cloud.web_registro(&h.net(peer, &headers), body).await?;
    Ok(accepted(StatusCode::ACCEPTED))
}

async fn login_1(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<LoginPaso1>, JsonRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    let body = input(body)?;
    h.challenge(body.captcha_token.as_deref()).await?;
    let deadline = tokio::time::Instant::now()
        + std::time::Duration::from_millis(h.cloud.config().login_latency_floor_ms);
    let result = h.cloud.web_login1(&h.net(peer, &headers), body).await;
    tokio::time::sleep_until(deadline).await;
    Ok(no_store(Json(result?).into_response()))
}

async fn login_2(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<LoginPaso2>, JsonRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    let (sid, session) = h
        .cloud
        .web_login2(&h.net(peer, &headers), input(body)?)
        .await?;
    let cookie = format!("__Host-fsid={sid}; Path=/; Secure; HttpOnly; SameSite=Lax");
    let cookie = HeaderValue::from_str(&cookie).map_err(|_| ApiError::unavailable())?;
    Ok(no_store(
        ([(header::SET_COOKIE, cookie)], Json(session)).into_response(),
    ))
}

async fn devices(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let account = h.session(&headers, false).await?;
    Ok(no_store(
        Json(h.cloud.web_dispositivos(&account).await?).into_response(),
    ))
}

async fn revoke_device(
    State(h): State<Http>,
    headers: HeaderMap,
    Path(link): Path<String>,
) -> HttpResult {
    let account = h.session(&headers, true).await?;
    h.cloud.web_dispositivo_revocar(&account, &link).await?;
    Ok(accepted(StatusCode::NO_CONTENT))
}

async fn session(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let ctx = h.session(&headers, false).await?;
    Ok(no_store(Json(h.cloud.web_sesion(&ctx)).into_response()))
}

async fn logout(State(h): State<Http>, headers: HeaderMap) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    h.cloud.web_logout(&ctx).await?;
    let clear = "__Host-fsid=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax";
    Ok(no_store(
        (StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear)]).into_response(),
    ))
}

async fn recover(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<Recuperar>, JsonRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    let body = input(body)?;
    h.challenge(body.captcha_token.as_deref()).await?;
    h.cloud.web_recuperar(&h.net(peer, &headers), body).await?;
    Ok(accepted(StatusCode::ACCEPTED))
}

async fn recover_confirm(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<RecuperarConfirmar>, JsonRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    h.cloud
        .web_recuperar_confirmar(&h.net(peer, &headers), input(body)?)
        .await?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}

async fn link_code_consent(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<CodigoUsuario>, JsonRejection>,
) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    Ok(no_store(
        Json(
            h.cloud
                .web_vincular_codigo(&h.net(peer, &headers), &ctx, input(body)?)
                .await?,
        )
        .into_response(),
    ))
}

async fn link_code_decide(
    State(h): State<Http>,
    headers: HeaderMap,
    body: Result<Json<DecisionVinculo>, JsonRejection>,
) -> HttpResult {
    let ctx = h.session(&headers, true).await?;
    h.cloud.web_vincular_decision(&ctx, input(body)?).await?;
    Ok(accepted(StatusCode::OK))
}

async fn wait_signup(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<RegistroAnticipado>, JsonRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    h.cloud
        .waitlist_signup(&h.net(peer, &headers), input(body)?, h.captcha.as_ref())
        .await?;
    Ok(accepted(StatusCode::ACCEPTED))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenQuery {
    token: String,
}

async fn wait_confirm(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    query: Result<Query<TokenQuery>, axum::extract::rejection::QueryRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    let Query(query) = query.map_err(|_| ApiError::validation())?;
    h.cloud
        .waitlist_confirm(&h.net(peer, &headers), &query.token)
        .await?;
    Ok(accepted(StatusCode::OK))
}

async fn wait_leave(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    query: Result<Query<TokenQuery>, axum::extract::rejection::QueryRejection>,
) -> HttpResult {
    h.origin(&headers)?;
    let Query(query) = query.map_err(|_| ApiError::validation())?;
    h.cloud
        .waitlist_unsubscribe(&h.net(peer, &headers), &query.token)
        .await?;
    Ok(accepted(StatusCode::OK))
}

async fn subscription_state(
    State(h): State<Http>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> HttpResult {
    let ctx = h.session(&headers, false).await?;
    Ok(no_store(
        Json(h.cloud.web_subscription_state(&ctx, &id).await?).into_response(),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegalQuery {
    momento: String,
    idioma: Option<String>,
}

async fn legal_current(
    State(h): State<Http>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    query: Result<Query<LegalQuery>, axum::extract::rejection::QueryRejection>,
) -> HttpResult {
    h.cloud
        .hit_net(
            "legal_web",
            &h.net(peer, &headers),
            h.cloud.config().rates.legal_red,
        )
        .await?;
    let Query(query) = query.map_err(|_| ApiError::validation())?;
    if !ferimenty_cloud_core::legal::MOMENTOS.contains(&query.momento.as_str())
        || !matches!(query.idioma.as_deref(), None | Some("es" | "en"))
    {
        return Err(ApiError::validation().into());
    }
    Ok(no_store(
        Json(
            h.cloud
                .legal()
                .vigentes(&query.momento, query.idioma.as_deref()),
        )
        .into_response(),
    ))
}

async fn service_keys(State(h): State<Http>) -> Response {
    no_store(Json(json!({"fks1": h.cloud.keys().fks1})).into_response())
}
