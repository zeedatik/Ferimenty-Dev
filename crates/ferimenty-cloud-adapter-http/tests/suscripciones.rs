//! Transporte del cobro: Checkout, portal, cancelación, `mia`, webhook de Stripe y `/readyz`.

use async_trait::async_trait;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use ferimenty_cloud_adapter_http::{router, router_with_billing};
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::ports::{
    Currency, InvoiceStatus, MailKind, PlanKind, ProviderInvoice, ProviderSubStatus,
    ProviderSubscription,
};
use ferimenty_cloud_core::records::{Account, WebhookEvent};
use ferimenty_cloud_core::store::{self, DocStore, lookup};
use ferimenty_cloud_core::subscriptions::{
    Provider, VerificationError, VerifiedEvent, WebhookVerifier,
};
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_cloud_testkit::fixture::{FakePayments, Fixture, NOW};
use serde_json::{Value, json};
use std::collections::BTreeMap;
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

/// Acepta solo `stripe-signature: valido`; `roto` simula que no puede verificar (503).
struct Verifier;

#[async_trait]
impl WebhookVerifier for Verifier {
    fn provider(&self) -> Provider {
        Provider::Stripe
    }
    async fn verify(
        &self,
        headers: &BTreeMap<String, String>,
        raw: &[u8],
    ) -> Result<VerifiedEvent, VerificationError> {
        match headers.get("stripe-signature").map(String::as_str) {
            Some("valido") => {}
            Some("roto") => return Err(VerificationError::Unavailable),
            _ => return Err(VerificationError::Invalid),
        }
        let event_id = format!("evt_{}", raw.len());
        Ok(VerifiedEvent {
            economic_key: format!("stripe:test:{event_id}"),
            event_id,
            kind: "invoice.paid".into(),
            object_kind: "subscription".into(),
            object_ref: "sub_1".into(),
        })
    }
}

struct Reply {
    status: StatusCode,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

async fn call(router: &Router, request: Request<Body>) -> Reply {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    Reply {
        status: parts.status,
        bytes: to_bytes(body, 1024 * 1024).await.unwrap().to_vec(),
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

fn raw(path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> Request<Body> {
    let mut req = Request::builder()
        .method("POST")
        .uri(path)
        .extension(ConnectInfo("192.0.2.4:8765".parse::<SocketAddr>().unwrap()));
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    req.body(Body::from(body)).unwrap()
}

fn acceptances(fixture: &Fixture, when: &str) -> Vec<Value> {
    fixture
        .cloud
        .legal()
        .vigentes(when, Some("es"))
        .into_iter()
        .filter(|doc| doc.modo == "aceptacion")
        .map(|doc| {
            json!({"documento_codigo": doc.documento_codigo, "version": doc.version,
                   "idioma": doc.idioma, "sha256": doc.sha256})
        })
        .collect()
}

/// Registro y login completos por HTTP; devuelve (cookie, csrf, cuenta_id).
async fn login(router: &Router, f: &Fixture) -> (String, String, String) {
    let origin = [("origin", ORIGIN)];
    let account = json!({"correo": "cuenta@example.test", "usuario": "cuenta",
        "contrasena": "una-clave-de-prueba-901", "aceptaciones": acceptances(f, "registro")});
    let reply = call(router, web("POST", "/v1/web/registro", account, &origin)).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);
    let step1 = call(
        router,
        web(
            "POST",
            "/v1/web/login/paso1",
            json!({"correo": "cuenta@example.test", "contrasena": "una-clave-de-prueba-901"}),
            &origin,
        ),
    )
    .await;
    let mail = f.mail.take();
    let code = mail
        .iter()
        .find(|m| m.kind == MailKind::LoginCode)
        .unwrap()
        .vars["codigo"]
        .clone();
    let response = router
        .clone()
        .oneshot(web(
            "POST",
            "/v1/web/login/paso2",
            json!({"desafio_id": step1.json()["desafio_id"], "codigo": code}),
            &origin,
        ))
        .await
        .unwrap();
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_string();
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let csrf = serde_json::from_slice::<Value>(&body).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    let account_id = lookup(f.store.as_ref(), "correo:cuenta@example.test")
        .await
        .unwrap()
        .unwrap();
    (cookie.split(';').next().unwrap().into(), csrf, account_id)
}

fn setup() -> (Fixture, Arc<FakePayments>, Router) {
    let payments = Arc::new(FakePayments::default());
    let f = Fixture::with_payments(payments.clone(), |_| {});
    let http = router_with_billing(f.cloud.clone(), Arc::new(Captcha), Some(Arc::new(Verifier)));
    (f, payments, http)
}

fn checkout_body(f: &Fixture) -> Value {
    json!({"plan": "mensual", "moneda": "USD", "oferta_id": "premium-mensual-usd-v1",
           "idioma": "es", "importe_visible_minor": 199, "aceptaciones": acceptances(f, "pago")})
}

fn remote(account_id: &str) -> ProviderSubscription {
    ProviderSubscription {
        sub_ref: "sub_1".into(),
        customer_ref: "cus_1".into(),
        estado: ProviderSubStatus::Active,
        plan: PlanKind::Mensual,
        moneda: Currency::USD,
        cancel_at_period_end: false,
        facturas: vec![ProviderInvoice {
            invoice_ref: "in_1".into(),
            estado: InvoiceStatus::Pagada,
            total_minor: 199,
            periodo_inicio: NOW,
            periodo_fin: NOW + 30 * 86_400,
        }],
        intento_id: None,
        cuenta_id: account_id.into(),
    }
}

async fn wait_for_event(f: &Fixture, estado: &str) -> WebhookEvent {
    for _ in 0..100 {
        let events = store::find::<WebhookEvent>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap();
        if let Some(e) = events.into_iter().find(|e| e.estado == estado) {
            return e;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("el evento no llegó al estado `{estado}`");
}

// ---------------------------------------------------------------- webhook

#[tokio::test]
async fn webhook_with_a_bad_signature_is_400_and_persists_nothing() {
    // CT-WH-10
    let (f, _, http) = setup();
    for headers in [vec![], vec![("stripe-signature", "falso")]] {
        let reply = call(&http, raw("/v1/webhooks/stripe", &headers, b"{}".to_vec())).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    }
    assert!(
        store::find::<WebhookEvent>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn webhook_is_persisted_before_the_2xx_and_applied_afterwards() {
    let (f, payments, http) = setup();
    let (_, _, account_id) = login(&http, &f).await;
    payments.set_subscription(remote(&account_id));
    let reply = call(
        &http,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "valido")],
            b"{}".to_vec(),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    let event = wait_for_event(&f, "aplicado").await;
    assert_eq!(event.proveedor, "stripe");
    let mia = call(&http, {
        let (cookie, _, _) = login_cookie(&http, &f).await;
        web(
            "GET",
            "/v1/suscripciones/mia",
            Value::Null,
            &[("cookie", &cookie)],
        )
    })
    .await;
    assert_eq!(mia.status, StatusCode::OK);
    assert_eq!(mia.json()["derechos"]["plan_efectivo"], "premium");
}

/// Nuevo login de la misma cuenta (el registro ya existe).
async fn login_cookie(router: &Router, f: &Fixture) -> (String, String, String) {
    let origin = [("origin", ORIGIN)];
    let step1 = call(
        router,
        web(
            "POST",
            "/v1/web/login/paso1",
            json!({"correo": "cuenta@example.test", "contrasena": "una-clave-de-prueba-901"}),
            &origin,
        ),
    )
    .await;
    let code = f
        .mail
        .take()
        .into_iter()
        .find(|m| m.kind == MailKind::LoginCode)
        .unwrap()
        .vars["codigo"]
        .clone();
    let response = router
        .clone()
        .oneshot(web(
            "POST",
            "/v1/web/login/paso2",
            json!({"desafio_id": step1.json()["desafio_id"], "codigo": code}),
            &origin,
        ))
        .await
        .unwrap();
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_string();
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let csrf = serde_json::from_slice::<Value>(&body).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    (
        cookie.split(';').next().unwrap().into(),
        csrf,
        String::new(),
    )
}

#[tokio::test]
async fn webhook_with_an_unavailable_store_or_verifier_is_503_and_never_2xx() {
    // CT-WH-9
    let (f, _, http) = setup();
    f.store.set_ready(false);
    let reply = call(
        &http,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "valido")],
            b"{}".to_vec(),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    f.store.set_ready(true);
    let reply = call(
        &http,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "roto")],
            b"{}".to_vec(),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        store::find::<WebhookEvent>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn webhook_body_limit_is_256_kib_and_the_route_is_absent_without_a_verifier() {
    let (_, _, http) = setup();
    let ok = call(
        &http,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "valido")],
            vec![b'x'; 100 * 1024],
        ),
    )
    .await;
    assert_ne!(ok.status, StatusCode::PAYLOAD_TOO_LARGE, "100 KiB cabe");
    let big = call(
        &http,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "valido")],
            vec![b'x'; 300 * 1024],
        ),
    )
    .await;
    assert_eq!(big.status, StatusCode::PAYLOAD_TOO_LARGE);

    let f = Fixture::new(|_| {});
    let plain = router(f.cloud.clone(), Arc::new(Captcha));
    let reply = call(
        &plain,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "valido")],
            b"{}".to_vec(),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------- rutas de cuenta

#[tokio::test]
async fn subscription_routes_require_a_session_origin_and_csrf() {
    let (f, _, http) = setup();
    let body = checkout_body(&f);
    let anonymous = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/checkout",
            body.clone(),
            &[("origin", ORIGIN)],
        ),
    )
    .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let (cookie, csrf, _) = login(&http, &f).await;
    let no_csrf = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/checkout",
            body.clone(),
            &[("origin", ORIGIN), ("cookie", &cookie)],
        ),
    )
    .await;
    assert!(
        matches!(
            no_csrf.status,
            StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED
        ),
        "{:?}",
        no_csrf.status
    );
    let wrong_origin = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/checkout",
            body,
            &[
                ("origin", "https://otra.test"),
                ("cookie", &cookie),
                ("x-csrf-token", &csrf),
            ],
        ),
    )
    .await;
    assert_eq!(wrong_origin.status, StatusCode::FORBIDDEN);
    let read = call(&http, web("GET", "/v1/suscripciones/mia", Value::Null, &[])).await;
    assert_eq!(read.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn checkout_over_http_returns_201_with_the_hosted_url_and_blocks_a_second_one() {
    let (f, payments, http) = setup();
    let (cookie, csrf, _) = login(&http, &f).await;
    let headers = [
        ("origin", ORIGIN),
        ("cookie", cookie.as_str()),
        ("x-csrf-token", csrf.as_str()),
    ];
    let first = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/checkout",
            checkout_body(&f),
            &headers,
        ),
    )
    .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.json());
    let reply = first.json();
    assert_eq!(reply["proveedor"], "stripe");
    assert_eq!(reply["checkout_url"], "https://checkout.test/c/cs_test_1");
    assert!(reply["intento_id"].as_str().unwrap().len() == 32);
    assert_eq!(payments.checkouts().len(), 1);
    let second = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/checkout",
            checkout_body(&f),
            &headers,
        ),
    )
    .await;
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert_eq!(second.json()["code"], "intento_en_curso");
    let mut tampered = checkout_body(&f);
    tampered["importe_visible_minor"] = json!(1);
    let rejected = call(
        &http,
        web("POST", "/v1/suscripciones/checkout", tampered, &headers),
    )
    .await;
    assert_eq!(rejected.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn portal_cancel_and_mia_follow_the_subscription_state() {
    let (f, payments, http) = setup();
    let (cookie, csrf, account_id) = login(&http, &f).await;
    let headers = [
        ("origin", ORIGIN),
        ("cookie", cookie.as_str()),
        ("x-csrf-token", csrf.as_str()),
    ];
    let none = call(
        &http,
        web(
            "GET",
            "/v1/suscripciones/mia",
            Value::Null,
            &[("cookie", &cookie)],
        ),
    )
    .await;
    assert_eq!(none.json()["estado_proveedor"], "ninguna");
    assert_eq!(
        call(
            &http,
            web("POST", "/v1/suscripciones/portal", json!({}), &headers)
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &http,
            web("POST", "/v1/suscripciones/cancelar", json!({}), &headers)
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    payments.set_subscription(remote(&account_id));
    let applied = call(
        &http,
        raw(
            "/v1/webhooks/stripe",
            &[("stripe-signature", "valido")],
            b"{}".to_vec(),
        ),
    )
    .await;
    assert_eq!(applied.status, StatusCode::OK);
    wait_for_event(&f, "aplicado").await;

    let portal = call(
        &http,
        web("POST", "/v1/suscripciones/portal", json!({}), &headers),
    )
    .await;
    assert_eq!(portal.status, StatusCode::CREATED);
    assert_eq!(portal.json()["portal_url"], "https://portal.test/p/cus_1");
    let cancel = call(
        &http,
        web("POST", "/v1/suscripciones/cancelar", json!({}), &headers),
    )
    .await;
    assert_eq!(cancel.status, StatusCode::ACCEPTED);
    let mia = call(
        &http,
        web(
            "GET",
            "/v1/suscripciones/mia",
            Value::Null,
            &[("cookie", &cookie)],
        ),
    )
    .await;
    assert_eq!(mia.json()["cancel_at_period_end"], true);
    assert_eq!(mia.json()["derechos"]["version"], 2);
}

// ---------------------------------------------------------------- readyz

#[tokio::test]
async fn readyz_reflects_the_store() {
    let (f, _, http) = setup();
    assert_eq!(
        call(&http, web("GET", "/readyz", Value::Null, &[]))
            .await
            .status,
        StatusCode::OK
    );
    f.store.set_ready(false);
    assert_eq!(
        call(&http, web("GET", "/readyz", Value::Null, &[]))
            .await
            .status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn transfer_over_http_creates_a_code_and_only_an_admin_confirms_it() {
    let (f, payments, http) = setup();
    let (cookie, csrf, account_id) = login(&http, &f).await;
    let headers = [
        ("origin", ORIGIN),
        ("cookie", cookie.as_str()),
        ("x-csrf-token", csrf.as_str()),
    ];
    // Sin sesión ni CSRF no hay intento.
    let anonymous = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/transferencia",
            checkout_body(&f),
            &[("origin", ORIGIN)],
        ),
    )
    .await;
    assert!(anonymous.status.is_client_error());
    let created = call(
        &http,
        web(
            "POST",
            "/v1/suscripciones/transferencia",
            checkout_body(&f),
            &headers,
        ),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.json());
    let reply = created.json();
    let code = reply["codigo"].as_str().unwrap().to_owned();
    assert!(code.starts_with("FER-"));
    assert_eq!(reply["concepto"], format!("{code} cuenta@example.test"));
    assert!(payments.checkouts().is_empty());
    // Una persona sin rol de administrador no puede confirmar ni rechazar.
    let confirm = format!("/v1/web/soporte/transferencias/{code}/confirmar");
    let denied = call(
        &http,
        web(
            "POST",
            &confirm,
            json!({"importe_recibido_minor": 199}),
            &headers,
        ),
    )
    .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    let reject = format!("/v1/web/soporte/transferencias/{code}/rechazar");
    assert_eq!(
        call(&http, web("POST", &reject, json!({}), &headers))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    // Se asciende la cuenta y entonces sí: un cuerpo con campos de más se rechaza, y el correcto concede Premium.
    let mut account = store::load::<Account>(f.store.as_ref(), &account_id)
        .await
        .unwrap()
        .unwrap();
    account.rol = "admin".into();
    f.store.transact(vec![store::put(&account)]).await.unwrap();
    let extra = call(
        &http,
        web(
            "POST",
            &confirm,
            json!({"importe_recibido_minor": 199, "otro": 1}),
            &headers,
        ),
    )
    .await;
    assert!(extra.status.is_client_error(), "{:?}", extra.status);
    let wrong = call(
        &http,
        web(
            "POST",
            &confirm,
            json!({"importe_recibido_minor": 5}),
            &headers,
        ),
    )
    .await;
    assert!(wrong.status.is_client_error());
    let ok = call(
        &http,
        web(
            "POST",
            &confirm,
            json!({"importe_recibido_minor": 199}),
            &headers,
        ),
    )
    .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    let mia = call(
        &http,
        web(
            "GET",
            "/v1/suscripciones/mia",
            Value::Null,
            &[("cookie", &cookie)],
        ),
    )
    .await;
    assert_eq!(mia.json()["derechos"]["plan_efectivo"], "premium");
    assert_eq!(mia.json()["proveedor"], "transferencia");
    assert_eq!(
        mia.json()["proveedores_habilitados"],
        json!(["stripe", "transferencia"])
    );
}
