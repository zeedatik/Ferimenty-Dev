//! El cliente de cuenta de la app (`ferimenty-account`) contra el servidor de Cloud en proceso, por TCP loopback.

use async_trait::async_trait;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use ferimenty_account::{AccountHandle, AccountService, AccountSettings, BrowserOpener};
use ferimenty_cloud_adapter_http::router;
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_cloud_testkit::fixture::Fixture;
use ferimenty_domain::{Clock, FerimentyError, ProjectId};
use ferimenty_licensing::keys::TrustStore;
use ferimenty_ports::{Account, VideoQuota};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const WEB_ORIGIN: &str = "https://ferimenty.test";

struct Captcha;

#[async_trait]
impl CaptchaVerifier for Captcha {
    async fn verify(&self, token: &str) -> Result<bool, ApiError> {
        Ok(token == "test-captcha")
    }
}

/// Reloj de la app = reloj del servidor de pruebas (así el día de cuota coincide).
fn server_clock(cloud: &ferimenty_cloud_core::Cloud) -> Arc<dyn Clock> {
    let cloud = cloud.clone();
    Arc::new(ferimenty_account::FnClock(Arc::new(move || cloud.now())))
}

#[derive(Default)]
struct Opener(Mutex<Vec<String>>);

#[async_trait]
impl BrowserOpener for Opener {
    async fn open(&self, url: &str) -> bool {
        self.0.lock().unwrap().push(url.to_owned());
        true
    }
}

struct World {
    f: Fixture,
    web: Router,
    origin: String,
    opener: Arc<Opener>,
    consent: Arc<AtomicBool>,
    dir: tempfile::TempDir,
}

async fn world() -> World {
    let f = Fixture::new(|c| c.api_host = "127.0.0.1".into());
    let web = router(f.cloud.clone(), Arc::new(Captcha));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = web
        .clone()
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    World {
        f,
        web,
        origin,
        opener: Arc::new(Opener::default()),
        consent: Arc::new(AtomicBool::new(true)),
        dir: tempfile::tempdir().unwrap(),
    }
}

fn settings(trust: TrustStore, origin: &str) -> AccountSettings {
    AccountSettings {
        origin: origin.into(),
        enabled: true,
        trust,
        root: None,
        keys_ready: true,
        build_id: "test-build".into(),
        auto_poll: false,
    }
}

fn account(w: &World, trust: TrustStore, origin: &str) -> (Arc<AccountService>, AccountHandle) {
    let consent = w.consent.clone();
    let svc = AccountService::new(
        settings(trust, origin),
        w.dir.path(),
        server_clock(&w.f.cloud),
        w.opener.clone(),
        Arc::new(move || consent.load(Ordering::SeqCst)),
    )
    .unwrap();
    let h = AccountHandle(svc.clone());
    (svc, h)
}

fn trusted(w: &World) -> (Arc<AccountService>, AccountHandle) {
    account(w, w.f.cloud.keys().trust.clone(), &w.origin.clone())
}

fn pid(n: &str) -> ProjectId {
    serde_json::from_value(json!(n)).unwrap()
}

// ---------- lado web (la persona vincula desde el navegador)

fn web_req(method: &str, path: &str, body: Value, headers: &[(&str, &str)]) -> Request<Body> {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .extension(ConnectInfo("192.0.2.4:8765".parse::<SocketAddr>().unwrap()));
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    req.body(Body::from(body.to_string())).unwrap()
}

async fn web_call(w: &World, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
    let r = w.web.clone().oneshot(req).await.unwrap();
    let (parts, body) = r.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn web_login(w: &World) -> (String, String) {
    let acceptances: Vec<Value> = w
        .f
        .cloud
        .legal()
        .vigentes("registro", Some("es"))
        .into_iter()
        .filter(|d| d.modo == "aceptacion")
        .map(|d| json!({"documento_codigo": d.documento_codigo, "version": d.version, "idioma": d.idioma, "sha256": d.sha256}))
        .collect();
    let origin = [("origin", WEB_ORIGIN)];
    let (s, _, b) = web_call(
        w,
        web_req(
            "POST",
            "/v1/web/registro",
            json!({"correo": "cuenta@example.test", "usuario": "cuenta", "contrasena": "una-clave-de-prueba-901", "aceptaciones": acceptances}),
            &origin,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::ACCEPTED, "{b}");
    let (_, _, ch) = web_call(
        w,
        web_req(
            "POST",
            "/v1/web/login/paso1",
            json!({"correo": "cuenta@example.test", "contrasena": "una-clave-de-prueba-901"}),
            &origin,
        ),
    )
    .await;
    let mail = w.f.mail.take();
    let (s, h, b) = web_call(
        w,
        web_req(
            "POST",
            "/v1/web/login/paso2",
            json!({"desafio_id": ch["desafio_id"], "codigo": mail[0].vars["codigo"]}),
            &origin,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let cookie = h["set-cookie"].to_str().unwrap();
    (
        cookie.split(';').next().unwrap().into(),
        b["csrf_token"].as_str().unwrap().into(),
    )
}

async fn web_approve(w: &World, session: &(String, String), user_code: &str) {
    let auth = [
        ("origin", WEB_ORIGIN),
        ("cookie", session.0.as_str()),
        ("x-csrf-token", session.1.as_str()),
    ];
    let (s, _, b) = web_call(
        w,
        web_req(
            "POST",
            "/v1/web/vincular/codigo",
            json!({"user_code": user_code}),
            &auth,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, _, b) = web_call(
        w,
        web_req(
            "POST",
            "/v1/web/vincular/codigo/decision",
            json!({"decision": "aprobar", "user_code": user_code}),
            &auth,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
}

// ---------- pruebas

#[tokio::test]
async fn guest_gets_the_free_license_and_one_video_a_day_with_utc_reset() {
    let w = world().await;
    let (_svc, acc) = trusted(&w);
    let v = acc.status().await;
    assert_eq!(v["estado"], "sin_decidir");
    assert_eq!(v["decidido"], false);
    assert!(!acc.decided());

    let v = acc.continue_without_account().await.unwrap();
    assert_eq!(v["estado"], "invitado");
    assert_eq!(v["decidido"], true);
    assert_eq!(v["plan"], "gratis");
    assert_eq!(v["conexion"], "ok");
    assert_eq!(v["cuota"]["limite"], 1);
    assert_eq!(v["cuota"]["restan"], 1);
    assert_eq!(v["cuota"]["aplicada"], true);
    assert_eq!(v["correo"], Value::Null);

    acc.reserve_video(&pid("p1")).await.unwrap();
    // El mismo proyecto no gasta otra unidad.
    acc.reserve_video(&pid("p1")).await.unwrap();
    let err = acc.reserve_video(&pid("p2")).await.unwrap_err();
    let FerimentyError::QuotaExceeded(msg) = &err else {
        panic!("{err:?}");
    };
    assert_eq!(err.code(), "quota_exceeded");
    assert!(msg.contains("/planes/"), "{msg}");
    assert!(!msg.to_lowercase().contains("token"), "{msg}");
    let v = acc.status().await;
    assert_eq!(v["cuota"]["usados"], 1);
    assert_eq!(v["cuota"]["restan"], 0);

    // Medianoche UTC: vuelve a haber cuota.
    let next = ferimenty_cloud_core::time::next_midnight(w.f.cloud.now());
    w.f.clock.advance(next - w.f.cloud.now());
    acc.reserve_video(&pid("p2")).await.unwrap();
    assert_eq!(acc.status().await["cuota"]["usados"], 1);
}

#[tokio::test]
async fn private_files_have_0600_permissions() {
    let w = world().await;
    let (_svc, acc) = trusted(&w);
    acc.continue_without_account().await.unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = w.dir.path().join("cuenta");
        for name in ["identidad.json", "estado.json"] {
            let mode = std::fs::metadata(dir.join(name))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "{name}");
        }
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    let ident = std::fs::read_to_string(w.dir.path().join("cuenta/identidad.json")).unwrap();
    assert!(ident.contains("install_id"));
    // La identidad es estable entre arranques.
    let (_s2, acc2) = trusted(&w);
    assert_eq!(acc2.status().await["estado"], "invitado");
    let again = std::fs::read_to_string(w.dir.path().join("cuenta/identidad.json")).unwrap();
    assert_eq!(ident, again);
}

#[tokio::test]
async fn device_code_flow_links_the_account_and_sign_out_returns_to_guest() {
    let w = world().await;
    let (svc, acc) = trusted(&w);
    let session = web_login(&w).await;
    assert!(acc.link_status().await.is_err());

    let v = acc.start_link().await.unwrap();
    let code = v["codigo"].as_str().unwrap().to_owned();
    assert_eq!(code.len(), 9);
    assert_eq!(
        v["url"],
        format!("{}/activar/?codigo={code}", w.origin).as_str()
    );
    assert_eq!(v["navegador_abierto"], true);
    assert_eq!(w.opener.0.lock().unwrap().len(), 1);
    // Un código vivo se reutiliza.
    assert_eq!(acc.start_link().await.unwrap()["codigo"], code.as_str());

    assert_eq!(svc.poll_link_once().await, "pendiente");
    let st = acc.status().await;
    assert_eq!(st["estado"], "sin_decidir");
    assert_eq!(st["vinculo"]["estado"], "pendiente");
    assert_eq!(st["vinculo"]["codigo"], code.as_str());

    web_approve(&w, &session, &code).await;
    w.f.clock.advance(10);
    assert_eq!(svc.poll_link_once().await, "vinculada");
    let st = acc.status().await;
    assert_eq!(st["estado"], "vinculada");
    assert_eq!(st["usuario"], "cuenta");
    assert_eq!(st["cuota"]["limite"], 4);
    assert_eq!(acc.link_status().await.unwrap()["estado"], "vinculada");
    assert!(acc.decided());

    for n in 0..4 {
        acc.reserve_video(&pid(&format!("c{n}"))).await.unwrap();
    }
    assert!(matches!(
        acc.reserve_video(&pid("c4")).await,
        Err(FerimentyError::QuotaExceeded(_))
    ));

    // Pasado más de medio periodo, el mantenimiento renueva la licencia con la sesión (y rota el token).
    w.f.clock.advance(25 * 3_600);
    svc.tick().await;
    assert_eq!(acc.status().await["estado"], "vinculada");
    assert_eq!(acc.status().await["cuota"]["aplicada"], true);

    let st = acc.sign_out().await.unwrap();
    assert_eq!(st["estado"], "invitado");
    assert_eq!(st["vinculo"], Value::Null);
    // El límite lo marca la licencia que entrega el servidor al dispositivo ya desvinculado (hoy Cloud sigue
    // tratándola como de cuenta, 4 al día); la app solo exige que siga habiendo una licencia aplicable.
    assert_eq!(st["cuota"]["aplicada"], true);
    // Sin tokens guardados.
    let saved = std::fs::read_to_string(w.dir.path().join("cuenta/estado.json")).unwrap();
    assert!(saved.contains("\"token_acceso\": null"), "{saved}");
}

#[tokio::test]
async fn an_unapproved_code_expires() {
    let w = world().await;
    let (svc, acc) = trusted(&w);
    acc.start_link().await.unwrap();
    assert_eq!(svc.poll_link_once().await, "pendiente");
    w.f.clock.advance(3_600);
    assert_eq!(svc.poll_link_once().await, "expirada");
    assert_eq!(acc.link_status().await.unwrap()["estado"], "expirada");
    assert_eq!(acc.status().await["estado"], "sin_decidir");
}

#[tokio::test]
async fn without_accepting_the_documents_nothing_is_sent() {
    let w = world().await;
    w.consent.store(false, Ordering::SeqCst);
    let (_svc, acc) = trusted(&w);
    let v = acc.continue_without_account().await.unwrap();
    assert_eq!(v["decidido"], true);
    assert_eq!(v["cuota"]["aplicada"], false);
    assert!(acc.start_link().await.is_err());
    assert!(!w.dir.path().join("cuenta/identidad.json").exists());
}

#[tokio::test]
async fn an_unreachable_cloud_leaves_the_app_usable_and_unlimited() {
    let w = world().await;
    // Puerto cerrado: se reserva uno y se suelta.
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let (_svc, acc) = account(&w, w.f.cloud.keys().trust.clone(), &closed);
    let v = acc.continue_without_account().await.unwrap();
    assert_eq!(v["estado"], "invitado");
    assert_eq!(v["conexion"], "sin_conexion");
    assert_eq!(v["cuota"]["aplicada"], false);
    for n in 0..5 {
        acc.reserve_video(&pid(&format!("o{n}"))).await.unwrap();
    }
    let err = acc.start_link().await.unwrap_err();
    assert!(matches!(err, FerimentyError::Unavailable(_)), "{err:?}");
    // Abrir la web no necesita conexión.
    let v = acc.open_web("planes").await.unwrap();
    assert_eq!(v["url"], format!("{closed}/planes/").as_str());
    assert!(acc.open_web("otro").await.is_err());
}

#[tokio::test]
async fn responses_signed_with_unknown_keys_are_rejected() {
    let w = world().await;
    // Confianza vacía: el servidor responde bien pero la app no puede verificarlo.
    let (_svc, acc) = account(&w, TrustStore::new(), &w.origin.clone());
    let v = acc.continue_without_account().await.unwrap();
    assert_eq!(v["cuota"]["aplicada"], false);
    assert_eq!(v["conexion"], "sin_conexion");
    assert!(
        !w.dir.path().join("cuenta/estado.json").exists()
            || !std::fs::read_to_string(w.dir.path().join("cuenta/estado.json"))
                .unwrap()
                .contains("FRL1")
    );
}

#[tokio::test]
async fn development_switch_turns_everything_off() {
    let w = world().await;
    let mut s = settings(w.f.cloud.keys().trust.clone(), &w.origin);
    s.enabled = false;
    let svc = AccountService::new(
        s,
        w.dir.path(),
        server_clock(&w.f.cloud),
        w.opener.clone(),
        Arc::new(|| true),
    )
    .unwrap();
    let acc = AccountHandle(svc);
    assert!(acc.start_link().await.is_err());
    for n in 0..6 {
        acc.reserve_video(&pid(&format!("d{n}"))).await.unwrap();
    }
}
