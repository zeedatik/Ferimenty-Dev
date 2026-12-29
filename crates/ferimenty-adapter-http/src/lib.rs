//! API local del núcleo de Ferimenty. Las rutas llaman a los mismos puertos que MCP y la CLI.

mod api;
mod arranque;
mod control;
mod cuenta;
mod equipo;
mod events;
mod illustration;
mod media;
mod problem;
mod style_library;
mod style_refs;

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderName, HeaderValue, Method, header},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, patch, post, put},
};
use ferimenty_ports::{
    Account, ArtifactStore, CatalogService, EventQuery, FirstRun, IllustrationService,
    LocalEnvironment, PipelineService, ProjectService, SceneEditService,
};
use problem::Problem;
use std::{path::Path, sync::Arc, time::Duration};

#[derive(Clone)]
pub struct HttpState {
    pub projects: Arc<dyn ProjectService>,
    pub pipeline: Arc<dyn PipelineService>,
    pub scenes: Arc<dyn SceneEditService>,
    pub catalog: Arc<dyn CatalogService>,
    pub events: Arc<dyn EventQuery>,
    pub artifacts: Arc<dyn ArtifactStore>,
    pub environment: Arc<dyn LocalEnvironment>,
    pub illustration: Arc<dyn IllustrationService>,
    pub first_run: Arc<dyn FirstRun>,
    pub account: Arc<dyn Account>,
}

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob: data:; media-src 'self'; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'";

/// Router local para el front y la API. El proceso de composición selecciona el transporte.
pub fn router(state: HttpState, front_dir: &Path) -> Router {
    let api = Router::new()
        .route("/salud", get(api::health))
        .route("/sistema", get(api::system))
        .route("/equipo", get(equipo::hardware))
        .route("/conexiones/sondeo", get(equipo::probe))
        .route("/arranque", get(arranque::status))
        .route("/arranque/terminos", post(arranque::accept_terms))
        .route(
            "/arranque/modelo-local/instalar",
            post(arranque::install_model),
        )
        .route(
            "/arranque/modelo-local/cancelar",
            post(arranque::cancel_model),
        )
        .route("/arranque/modelo-local/omitir", post(arranque::skip_model))
        .route(
            "/arranque/vision-local/instalar",
            post(arranque::install_vision),
        )
        .route(
            "/arranque/vision-local/cancelar",
            post(arranque::cancel_vision),
        )
        .route("/arranque/vision-local/omitir", post(arranque::skip_vision))
        .route(
            "/arranque/difusion-local/instalar",
            post(arranque::install_diffusion),
        )
        .route(
            "/arranque/difusion-local/cancelar",
            post(arranque::cancel_diffusion),
        )
        .route(
            "/arranque/difusion-local/omitir",
            post(arranque::skip_diffusion),
        )
        .route("/arranque/conectar-ia", post(arranque::connect_ai))
        .route("/cuenta", get(cuenta::status))
        .route(
            "/cuenta/vincular",
            get(cuenta::link_status).post(cuenta::start_link),
        )
        .route(
            "/cuenta/continuar-sin-cuenta",
            post(cuenta::continue_without),
        )
        .route("/cuenta/cerrar-sesion", post(cuenta::sign_out))
        .route("/cuenta/abrir-web", post(cuenta::open_web))
        .route(
            "/configuracion/idioma",
            get(arranque::ui_language).put(arranque::set_ui_language),
        )
        .route(
            "/configuracion/modelo-local",
            get(arranque::local_model)
                .put(arranque::set_local_model)
                .delete(arranque::clear_local_model),
        )
        .route("/presets-estilo", get(api::styles))
        .route("/animacion-3d", get(api::animation_3d))
        .route("/tonos-guion", get(api::tones))
        .route("/restricciones-guion", get(api::restrictions))
        .route("/voces", get(api::voices))
        .route("/voces/atestacion", get(api::voice_attestation))
        .route("/voces/modelo", get(api::voice_engine))
        .route("/voces/modelo/descargar", post(api::voice_engine_install))
        .route("/voces/modelo/cancelar", post(api::voice_engine_cancel))
        .route(
            "/voces/propias",
            // La subida de una muestra lleva su propio tope; el resto de la API sigue en 128 KiB.
            post(api::clone_voice).layer(DefaultBodyLimit::max(
                ferimenty_domain::SAMPLE_MAX_UPLOAD_BYTES as usize,
            )),
        )
        .route("/voces/{id}/preview", get(api::voice_preview))
        .route("/voces/{id}", delete(api::forget_voice))
        .route("/biblioteca", get(api::library_search))
        .route("/biblioteca/{id}/svg", get(api::library_symbol))
        .route(
            "/proyectos",
            get(api::list_projects).post(api::create_project),
        )
        .route(
            "/proyectos/{id}",
            get(api::get_project)
                .patch(api::update_project)
                .delete(api::delete_project),
        )
        .route("/proyectos/{id}/estado", get(api::project_status))
        .route(
            "/proyectos/{id}/animacion-3d",
            get(api::project_animation_3d),
        )
        .route("/proyectos/{id}/eventos", get(events::subscribe))
        .route("/proyectos/{id}/progreso", get(events::progress))
        .route("/proyectos/{id}/exportaciones", post(api::export_videos))
        .route("/proyectos/{id}/renders", get(media::renders))
        .route("/proyectos/{id}/etapas/{stage}", post(api::run_stage))
        .route("/proyectos/{id}/correr-automatico", post(api::run_all))
        .route(
            "/proyectos/{id}/control-ia",
            get(control::status).delete(control::release),
        )
        .route("/proyectos/{id}/cancelar", post(api::cancel))
        .route(
            "/proyectos/{id}/marcas",
            get(illustration::marks).put(illustration::set_marks),
        )
        .route("/proyectos/{id}/ilustraciones", get(illustration::tasks))
        .route(
            "/proyectos/{id}/estilo/referencias",
            // Cada imagen lleva su propio tope (5 MiB); el resto de la API sigue en 128 KiB.
            post(style_refs::add).layer(DefaultBodyLimit::max(
                ferimenty_domain::STYLE_REFERENCE_MAX_BYTES as usize + 1024,
            )),
        )
        .route(
            "/proyectos/{id}/estilo/referencias/{reference}",
            delete(style_refs::remove),
        )
        .route(
            "/estilos",
            get(style_library::list).post(style_library::create),
        )
        .route(
            "/estilos/{id}",
            put(style_library::update).delete(style_library::delete),
        )
        .route(
            "/estilos/{id}/imagenes",
            post(style_library::add_image).layer(DefaultBodyLimit::max(
                ferimenty_domain::STYLE_REFERENCE_MAX_BYTES as usize + 1024,
            )),
        )
        .route(
            "/estilos/{id}/imagenes/{image}",
            get(style_library::image).delete(style_library::remove_image),
        )
        .route("/proyectos/{id}/guion/aprobar", post(api::approve))
        .route(
            "/proyectos/{id}/guion/memoria",
            get(api::script_memory).post(api::refresh_memory),
        )
        .route("/proyectos/{id}/reabrir", post(api::reopen))
        .route("/proyectos/{id}/nodos", post(api::add_beat))
        .route("/proyectos/{id}/nodos/reordenar", post(api::reorder_beats))
        .route(
            "/proyectos/{id}/nodos/{beat}",
            patch(api::edit_beat).delete(api::delete_beat),
        )
        .route(
            "/proyectos/{id}/nodos/{beat}/regenerar-imagen",
            post(api::regenerate_scene),
        )
        .route(
            "/proyectos/{id}/nodos/{beat}/regenerar-audio",
            post(api::regenerate_voice),
        )
        .route("/proyectos/{id}/escenas", get(api::list_scenes))
        .route("/proyectos/{id}/escenas/{beat}", get(api::get_scene))
        .route(
            "/proyectos/{id}/escenas/{beat}/brief",
            get(api::scene_brief),
        )
        .route("/proyectos/{id}/escenas/{beat}/spec", put(api::submit_spec))
        .route(
            "/proyectos/{id}/escenas/{beat}/prompt",
            get(api::scene_prompt).put(api::regenerate_with_direction),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/prompt/validar",
            post(api::check_direction),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/rehacer",
            post(api::redo_scene),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/narracion",
            put(api::edit_narration),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/voz",
            put(api::set_scene_voice),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/imagen/revertir",
            post(api::revert_image),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/validar",
            post(api::validate_scene),
        )
        .route(
            "/proyectos/{id}/escenas/{beat}/movimiento/vista-previa",
            post(api::preview_motion),
        )
        .route(
            "/proyectos/{id}/variantes",
            get(api::get_variants).post(api::create_variant),
        )
        .route("/proyectos/{id}/salidas", get(api::get_outputs))
        .route(
            "/proyectos/{id}/publicacion",
            get(api::get_publication).put(api::put_publication),
        )
        .route("/entrega/abrir", post(api::open_delivery))
        .route("/trabajos/{id}", get(api::get_job))
        .fallback(Problem::not_found);
    Router::new()
        .nest("/api", api)
        .route("/media/proyectos/{id}/{kind}/{file}", get(media::file))
        .merge(media::static_front(front_dir))
        .layer(DefaultBodyLimit::max(128 * 1024))
        .layer(middleware::from_fn(local_headers))
        .with_state(state)
}

/// Espera máxima de un handler. La vista previa de una voz puede pagar la carga en frío del
/// modelo neuronal (decenas de segundos): solo esa ruta tiene un margen mayor.
fn request_timeout(path: &str) -> Duration {
    let cold_voice = path.strip_prefix("/api/voces/").is_some_and(|rest| {
        rest.ends_with("/preview") && !rest.trim_end_matches("/preview").contains('/')
    });
    Duration::from_secs(if cold_voice { 150 } else { 30 })
}

async fn local_headers(req: Request, next: Next) -> Result<Response, Problem> {
    let host = match req.headers().get(header::HOST) {
        Some(value) => Some(
            value
                .to_str()
                .ok()
                .and_then(|value| value.parse::<axum::http::uri::Authority>().ok())
                .ok_or_else(|| Problem::bad_request("Host inválido"))?,
        ),
        None => req.uri().authority().cloned(),
    };
    if host.as_ref().is_some_and(|host| {
        !host.host().eq_ignore_ascii_case("localhost")
            && !host
                .host()
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|addr| addr.is_loopback())
    }) {
        return Err(Problem::forbidden("Host fuera de loopback"));
    }
    // Los clientes directos no envían Origin. Un navegador sí lo envía en escrituras.
    if !matches!(*req.method(), Method::GET | Method::HEAD)
        && let Some(origin) = req.headers().get(header::ORIGIN)
        && !host.is_some_and(|host| {
            origin.as_bytes() == format!("http://{host}").as_bytes()
                || origin.as_bytes() == format!("https://{host}").as_bytes()
        })
    {
        return Err(Problem::forbidden("Origen distinto al servicio local"));
    }
    // La espera límite solo cubre el handler hasta las cabeceras, no el stream de medios o SSE.
    let limit = request_timeout(req.uri().path());
    let response = tokio::time::timeout(limit, next.run(req))
        .await
        .map_err(|_| Problem::timeout())?;
    let (mut parts, body) = response.into_parts();
    for (name, value) in [
        ("content-security-policy", CSP),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cross-origin-resource-policy", "same-origin"),
        ("cache-control", "no-store"),
    ] {
        parts.headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    Ok(Response::from_parts(parts, body))
}

/// Arranca el router ya compuesto. Permite que el binario añada el router HTTP de MCP.
pub async fn serve(
    listener: impl axum::serve::Listener<Addr = std::net::SocketAddr>,
    router: Router,
) -> std::io::Result<()> {
    axum::serve(listener, router).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json,
        body::{Body, to_bytes},
        http::StatusCode,
    };
    use problem::Payload;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    fn boundary() -> Router {
        Router::new()
            .route(
                "/",
                post(|Payload(body): Payload<Value>| async move { Json(body) }),
            )
            .layer(DefaultBodyLimit::max(128 * 1024))
            .layer(middleware::from_fn(local_headers))
    }

    #[test]
    fn only_the_voice_preview_waits_for_a_cold_model() {
        assert_eq!(
            request_timeout("/api/voces/qwen-es-f/preview").as_secs(),
            150
        );
        for path in [
            "/api/salud",
            "/api/voces",
            "/api/voces/modelo",
            "/api/voces/a/b/preview",
        ] {
            assert_eq!(request_timeout(path).as_secs(), 30, "{path}");
        }
    }

    #[tokio::test]
    async fn browser_write_requires_same_origin_and_loopback_host() {
        for (host, origin, status) in [
            ("127.0.0.1:8787", "http://127.0.0.1:8787", StatusCode::OK),
            ("127.0.0.1:8787", "https://127.0.0.1:8787", StatusCode::OK),
            (
                "127.0.0.1:8787",
                "http://localhost:9999",
                StatusCode::FORBIDDEN,
            ),
            (
                "outside.invalid:8787",
                "http://outside.invalid:8787",
                StatusCode::FORBIDDEN,
            ),
            ("invalid host", "http://localhost", StatusCode::BAD_REQUEST),
        ] {
            let request = Request::builder()
                .uri("/")
                .method(Method::POST)
                .header(header::HOST, host)
                .header(header::ORIGIN, origin)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap();
            let response = boundary().oneshot(request).await.unwrap();
            assert_eq!(response.status(), status, "{host} {origin}");
        }
    }

    #[tokio::test]
    async fn json_errors_use_problem_details_including_body_limit() {
        for (body, status) in [
            ("{".to_owned(), StatusCode::BAD_REQUEST),
            (
                json!({"field": "a".repeat(129 * 1024)}).to_string(),
                StatusCode::PAYLOAD_TOO_LARGE,
            ),
        ] {
            let request = Request::builder()
                .uri("/")
                .method(Method::POST)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap();
            let response = boundary().oneshot(request).await.unwrap();
            assert_eq!(response.status(), status);
            assert_eq!(
                response.headers()[header::CONTENT_TYPE],
                "application/problem+json"
            );
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            let problem: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(problem["code"], "SCHEMA_INVALID");
        }
    }
}
