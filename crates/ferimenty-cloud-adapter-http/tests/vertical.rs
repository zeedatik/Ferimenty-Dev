use async_trait::async_trait;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use ed25519_dalek::{Signature, SigningKey};
use ferimenty_cloud_adapter_http::router;
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::dto::Consentimiento;
use ferimenty_cloud_core::install::pow_challenge;
use ferimenty_cloud_core::ports::MailKind;
use ferimenty_cloud_core::time::day_of;
use ferimenty_cloud_core::util::{b64url, b64url_decode};
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_cloud_testkit::fixture::Fixture;
use ferimenty_licensing::license::verify_license;
use ferimenty_licensing::possession::sign_possession;
use ferimenty_licensing::types::{Plan, SubjectKind};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::sync::Arc;
use tower::ServiceExt;

const ORIGIN: &str = "https://ferimenty.test";

struct Captcha;

#[async_trait]
impl CaptchaVerifier for Captcha {
    async fn verify(&self, token: &str) -> Result<bool, ApiError> {
        Ok(token == "test-captcha")
    }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap()
    }

    fn verify(&self, fixture: &Fixture) {
        let header = self.headers["ferimenty-response-signature"]
            .to_str()
            .unwrap();
        let (kid, raw) = header.split_once('.').unwrap();
        assert_eq!(kid, fixture.cloud.keys().kid);
        let signature = Signature::from_slice(&b64url_decode(raw).unwrap()).unwrap();
        fixture
            .cloud
            .keys()
            .signing()
            .verifying_key()
            .verify_strict(&self.bytes, &signature)
            .unwrap();
        assert!(self.json()["hora_servidor"].is_string());
    }
}

async fn call(router: &Router, request: Request<Body>) -> Reply {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    Reply {
        status: parts.status,
        headers: parts.headers,
        bytes: to_bytes(body, 64 * 1024).await.unwrap().to_vec(),
    }
}

fn web(method: &str, path: &str, body: Value, headers: &[(&str, &str)]) -> Request<Body> {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .extension(ConnectInfo("192.0.2.4:8765".parse::<SocketAddr>().unwrap()));
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    req.body(Body::from(body.to_string())).unwrap()
}

fn device(
    fixture: &Fixture,
    key: &SigningKey,
    path: &str,
    body: Value,
    operation: u64,
) -> Request<Body> {
    let op = format!("123e4567-e89b-42d3-a456-{operation:012x}");
    let bytes = if body.is_null() {
        Vec::new()
    } else {
        serde_json::to_vec(&body).unwrap()
    };
    let signature = sign_possession(
        key,
        "POST",
        &format!("{}{path}", fixture.cloud.config().api_host),
        &bytes,
        &op,
        fixture.cloud.now(),
        fixture.cloud.now() + 60,
    )
    .unwrap();
    Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .header("ferimenty-operation", op)
        .header("ferimenty-signature", signature)
        .extension(ConnectInfo("192.0.2.4:8765".parse::<SocketAddr>().unwrap()))
        .body(Body::from(bytes))
        .unwrap()
}

fn acceptances(fixture: &Fixture, when: &str) -> Vec<Value> {
    fixture.cloud.legal().vigentes(when, Some("es")).into_iter().filter(|doc| doc.modo == "aceptacion")
        .map(|doc| json!({"documento_codigo": doc.documento_codigo, "version": doc.version, "idioma": doc.idioma, "sha256": doc.sha256})).collect()
}

async fn login(router: &Router, fixture: &Fixture) -> (String, String) {
    let origin = [("origin", ORIGIN)];
    let account = json!({"correo": "cuenta@example.test", "usuario": "cuenta", "contrasena": "una-clave-de-prueba-901", "aceptaciones": acceptances(fixture, "registro")});
    let first = call(
        router,
        web("POST", "/v1/web/registro", account.clone(), &origin),
    )
    .await;
    let repeated = call(router, web("POST", "/v1/web/registro", account, &origin)).await;
    assert_eq!(first.status, StatusCode::ACCEPTED, "{}", first.json());
    assert_eq!(first.bytes, repeated.bytes);
    let login = |email| {
        web(
            "POST",
            "/v1/web/login/paso1",
            json!({"correo": email, "contrasena": "una-clave-de-prueba-901"}),
            &origin,
        )
    };
    let challenge = call(router, login("cuenta@example.test")).await;
    let missing = call(router, login("otra@example.test")).await;
    assert_eq!(challenge.status, missing.status);
    assert_eq!(challenge.json()["mensaje"], missing.json()["mensaje"]);
    let mail = fixture.mail.take();
    assert_eq!(mail.len(), 1);
    assert_eq!(mail[0].kind, MailKind::LoginCode);
    let challenge_id = challenge.json()["desafio_id"].clone();
    let login2 = |domain| {
        web(
            "POST",
            "/v1/web/login/paso2",
            json!({"desafio_id": challenge_id, "codigo": mail[0].vars["codigo"]}),
            &[("origin", domain)],
        )
    };
    assert_eq!(
        call(router, login2("https://otra.test")).await.status,
        StatusCode::FORBIDDEN
    );
    let reply = call(router, login2(ORIGIN)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.json());
    assert_eq!(
        call(router, login2(ORIGIN)).await.status,
        StatusCode::UNAUTHORIZED
    );
    let cookie = reply.headers["set-cookie"].to_str().unwrap();
    assert!(cookie.ends_with("; Path=/; Secure; HttpOnly; SameSite=Lax"));
    let csrf = reply.json()["csrf_token"].as_str().unwrap().to_owned();
    (cookie.split(';').next().unwrap().into(), csrf)
}

#[tokio::test]
async fn register_login_install_and_device_link_use_the_http_boundary() {
    let f = Fixture::new(|_| {});
    let http = router(f.cloud.clone(), Arc::new(Captcha));
    let (cookie, csrf) = login(&http, &f).await;
    let auth = [
        ("origin", ORIGIN),
        ("cookie", cookie.as_str()),
        ("x-csrf-token", csrf.as_str()),
    ];
    let key = SigningKey::from_bytes(&[33; 32]);
    let id = "24a00000000000000000000000000000";
    let keys = json!({"firma_ed25519": b64url(key.verifying_key().as_bytes()), "cifrado_x25519": b64url(&[44; 32])});
    let challenge = pow_challenge(id, &day_of(f.cloud.now()));
    let solution = (0..100_000)
        .map(|n| n.to_string())
        .find(|n| {
            Sha256::digest(format!("{challenge}:{n}").as_bytes())[0].leading_zeros()
                >= f.cloud.config().pow_bits
        })
        .unwrap();
    let installed = call(&http, device(&f, &key, "/v1/instalaciones", json!({"install_id": id, "claves": keys, "aceptaciones": acceptances(&f, "instalacion"), "integridad": {"build_id": "test-build"}, "prueba_trabajo": {"desafio": challenge, "solucion": solution}}), 1)).await;
    assert_eq!(
        installed.status,
        StatusCode::CREATED,
        "{}",
        installed.json()
    );
    installed.verify(&f);
    let guest = verify_license(
        installed.json()["licencia"]["frl1"].as_str().unwrap(),
        &f.cloud.keys().trust,
        f.cloud.now(),
    )
    .unwrap();
    assert_eq!(guest.sub_tipo, SubjectKind::Instalacion);
    assert_eq!(guest.tope_dia, Some(1));
    let refreshed = call(
        &http,
        device(
            &f,
            &key,
            "/v1/licencia/renovar",
            json!({"install_id": id, "integridad": {"build_id": "test-build"}}),
            10,
        ),
    )
    .await;
    assert_eq!(refreshed.status, StatusCode::OK, "{}", refreshed.json());
    refreshed.verify(&f);
    let fresh = verify_license(
        refreshed.json()["frl1"].as_str().unwrap(),
        &f.cloud.keys().trust,
        f.cloud.now(),
    )
    .unwrap();
    assert_eq!(fresh.tope_dia, Some(1));
    let authorize_path = "/v1/app/dispositivo/autorizar";
    let consent_path = "/v1/web/vincular/codigo";
    let decision = "/v1/web/vincular/codigo/decision";
    let token_path = "/v1/app/dispositivo/token";
    let authorize = call(&http, device(&f, &key, authorize_path, Value::Null, 2)).await;
    assert_eq!(
        authorize.status,
        StatusCode::CREATED,
        "{}",
        authorize.json()
    );
    authorize.verify(&f);
    let pending = authorize.json();
    assert_eq!(
        call(
            &http,
            web(
                "POST",
                consent_path,
                json!({"user_code": pending["user_code"]}),
                &auth
            )
        )
        .await
        .status,
        StatusCode::OK
    );
    let other = call(&http, device(&f, &key, authorize_path, Value::Null, 20)).await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.json());
    let other = other.json();
    assert_eq!(
        call(
            &http,
            web(
                "POST",
                consent_path,
                json!({"user_code": other["user_code"]}),
                &auth
            )
        )
        .await
        .status,
        StatusCode::OK
    );
    for operation in 100..131 {
        let reply = call(
            &http,
            device(
                &f,
                &key,
                token_path,
                json!({"device_code": pending["device_code"], "install_id": id, "claves": keys}),
                operation,
            ),
        )
        .await;
        assert_eq!(
            reply.json()["code"],
            "authorization_pending",
            "{}",
            reply.json()
        );
        f.clock.advance(5);
    }
    for retired in [
        "/v1/app/autorizaciones",
        "/v1/app/token",
        "/v1/web/app/autorizaciones/old/decision",
    ] {
        let response = call(&http, web("POST", retired, Value::Null, &auth)).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND);
        assert!(!response.headers.contains_key("location"));
    }
    let body = json!({"decision": "aprobar", "user_code": pending["user_code"]});
    let without_csrf = call(&http, web("POST", decision, body.clone(), &auth[..2])).await;
    assert_eq!(without_csrf.status, StatusCode::FORBIDDEN);
    let reply = call(&http, web("POST", decision, body, &auth)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.json());
    assert!(!reply.headers.contains_key("location"));
    let linked = call(
        &http,
        device(
            &f,
            &key,
            token_path,
            json!({"device_code": pending["device_code"], "install_id": id, "claves": keys}),
            3,
        ),
    )
    .await;
    assert_eq!(linked.status, StatusCode::OK, "{}", linked.json());
    let other = call(
        &http,
        device(
            &f,
            &key,
            token_path,
            json!({"device_code": other["device_code"], "install_id": id, "claves": keys}),
            21,
        ),
    )
    .await;
    assert_eq!(
        other.json()["code"],
        "authorization_pending",
        "{}",
        other.json()
    );
    linked.verify(&f);
    assert_eq!(linked.json()["cuenta"]["usuario"], "cuenta");
    assert!(linked.json()["token_acceso"].is_string());
    let body = linked.json();
    assert_eq!(body["licencia"]["tipo"], "corto");
    let license = verify_license(
        body["licencia"]["frl1"].as_str().unwrap(),
        &f.cloud.keys().trust,
        f.cloud.now(),
    )
    .unwrap();
    assert_eq!(license.plan, Plan::Gratis);
    assert_eq!(license.sub_tipo, SubjectKind::Cuenta);
    assert_eq!(license.tope_dia, Some(4));
    let refreshed = call(
        &http,
        device(
            &f,
            &key,
            "/v1/licencia/renovar",
            json!({"install_id": id, "integridad": {"build_id": "test-build"}}),
            11,
        ),
    )
    .await;
    assert_eq!(refreshed.status, StatusCode::OK, "{}", refreshed.json());
    refreshed.verify(&f);
    let fresh = verify_license(
        refreshed.json()["frl1"].as_str().unwrap(),
        &f.cloud.keys().trust,
        f.cloud.now(),
    )
    .unwrap();
    assert_eq!(fresh.tope_dia, Some(4));
    // Una fixture pagada no autoriza un lease si todavía no existe el sellado de P-9.
    use ferimenty_cloud_core::ports::{Currency, InvoiceStatus, PlanKind};
    use ferimenty_cloud_core::records::{AppLink, InvoiceRec, Subscription};
    use ferimenty_cloud_core::store::{self, DocStore};
    let account = body["cuenta"]["id"].as_str().unwrap();
    let link_id = body["vinculo_id"].as_str().unwrap();
    let previous = store::load::<AppLink>(f.store.as_ref(), link_id)
        .await
        .unwrap()
        .unwrap();
    let now = f.cloud.now();
    let subscription = Subscription {
        cuenta_id: account.into(),
        proveedor: "stripe".into(),
        sub_ref: "sub_test".into(),
        customer_ref: "customer_test".into(),
        estado_proveedor: "active".into(),
        plan: PlanKind::Mensual,
        moneda: Currency::MXN,
        cancel_at_period_end: false,
        facturas: vec![InvoiceRec {
            invoice_ref: "invoice_test".into(),
            estado: InvoiceStatus::Pagada,
            total_minor: 3500,
            periodo_inicio: now - 100,
            periodo_fin: now + 100,
        }],
        sincronizado_en: now,
        v: 0,
    };
    f.store
        .transact(vec![store::ins(&subscription)])
        .await
        .unwrap();
    let refresh = call(
        &http,
        device(
            &f,
            &key,
            "/v1/app/token/renovar",
            json!({"token_actualizacion": body["token_actualizacion"]}),
            4,
        ),
    )
    .await;
    assert_eq!(
        refresh.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        refresh.json()
    );
    refresh.verify(&f);
    let still_current = store::load::<AppLink>(f.store.as_ref(), link_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(still_current.refresh_hash, previous.refresh_hash);
    assert_eq!(still_current.v, previous.v);

    assert_eq!(
        call(&http, web("POST", "/v1/web/logout", Value::Null, &auth))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&http, web("GET", "/v1/web/sesion", Value::Null, &auth))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn waitlist_post_confirmation_is_required() {
    let f = Fixture::new(|cfg| {
        cfg.waitlist_consent = Some(Consentimiento {
            texto_version: "w0-01".into(),
            sha256: "a".repeat(64),
        })
    });
    let http = router(f.cloud.clone(), Arc::new(Captcha));
    let origin = [("origin", ORIGIN)];
    let signup = json!({"correo": "w0@example.test", "captcha_token": "test-captcha", "consentimiento": {"texto_version": "w0-01", "sha256": "a".repeat(64)}});
    let reply = call(
        &http,
        web("POST", "/v1/registro-anticipado", signup, &origin),
    )
    .await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.json());
    let token = f.mail.take().pop().unwrap().vars["token"].clone();
    let path = format!("/v1/registro-anticipado/confirmar?token={token}");
    assert_eq!(
        call(&http, web("GET", &path, Value::Null, &origin))
            .await
            .status,
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
        call(&http, web("POST", &path, Value::Null, &origin))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(f.mail.take().pop().unwrap().kind, MailKind::WaitlistWelcome);
}

#[tokio::test]
async fn subscription_status_is_read_only_and_scoped_to_the_session() {
    use ferimenty_cloud_core::store::{DocStore, Op, lookup};
    let f = Fixture::new(|_| {});
    let http = router(f.cloud.clone(), Arc::new(Captcha));
    let (cookie, _) = login(&http, &f).await;
    let own = lookup(f.store.as_ref(), "correo:cuenta@example.test")
        .await
        .unwrap()
        .unwrap();
    let mine = "01234567890123456789012345678901";
    let foreign = "01234567890123456789012345678902";
    let missing = "01234567890123456789012345678903";
    for (id, account) in [(mine, own.as_str()), (foreign, "cuenta-de-otra-persona")] {
        f.store.transact(vec![Op::Insert { coll: "intentos_pago", id: id.into(), doc: json!({"intento_id": id, "cuenta_id": account, "estado": "pagado_pendiente_webhook", "plan": "mensual", "origen": "web", "creado_en": f.cloud.now(), "expira_en": f.cloud.now()+60}) }]).await.unwrap();
    }
    let get = |id| {
        web(
            "GET",
            &format!("/v1/suscripciones/estado/{id}"),
            Value::Null,
            &[("cookie", &cookie)],
        )
    };
    let reply = call(&http, get(mine)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.json());
    assert_eq!(reply.headers["cache-control"], "no-store");
    assert_eq!(
        reply.json(),
        json!({"intento_id": mine, "estado": "pagado_pendiente_webhook"})
    );
    let other = call(&http, get(foreign)).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);
    assert_eq!(other.bytes, call(&http, get(missing)).await.bytes);
    assert!(
        f.store
            .find("derechos", &[], None, 10)
            .await
            .unwrap()
            .is_empty()
    );
}
