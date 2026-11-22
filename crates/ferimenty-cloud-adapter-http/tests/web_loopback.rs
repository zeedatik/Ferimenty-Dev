//! Smoke explícito de Node con el cliente JS real y Axum sobre TCP loopback efímero.

use async_trait::async_trait;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::routing::get;
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::dto::Consentimiento;
use ferimenty_cloud_core::ports::MailKind;
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_cloud_testkit::fixture::{Fixture, TestMail};
use serde_json::{Value, json};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

struct Captcha;

#[async_trait]
impl CaptchaVerifier for Captcha {
    async fn verify(&self, token: &str) -> Result<bool, ApiError> {
        Ok(token == "loopback-smoke")
    }
}

// Existe únicamente en este binario de prueba, sobre el listener efímero loopback.
async fn messages(State(mail): State<Arc<TestMail>>) -> Json<Vec<Value>> {
    let messages = mail
        .take()
        .into_iter()
        .filter_map(|mail| match mail.kind {
            MailKind::LoginCode => Some(json!({"kind": "login", "codigo": mail.vars["codigo"]})),
            MailKind::WaitlistConfirm => {
                Some(json!({"kind": "confirm", "token": mail.vars["token"]}))
            }
            MailKind::WaitlistWelcome => {
                Some(json!({"kind": "welcome", "baja_token": mail.vars["baja_token"]}))
            }
            _ => None,
        })
        .collect();
    Json(messages)
}

#[tokio::test]
#[ignore = "usa Node.js y TCP loopback; ejecutar con --ignored"]
async fn current_site_client_reaches_axum_accounts_and_waitlist() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let fixtures = Fixture::new(|cfg| {
        cfg.site_origin = base.clone();
        cfg.waitlist_consent = Some(Consentimiento {
            texto_version: "w0-loopback".into(),
            sha256: "a".repeat(64),
        });
    });
    let fixture_routes = Router::new()
        .route("/_fixture/mail", get(messages))
        .with_state(fixtures.mail.clone());
    let service = ferimenty_cloud_adapter_http::router(fixtures.cloud, Arc::new(Captcha))
        .merge(fixture_routes);
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            service.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut node = tokio::process::Command::new("node");
    node.current_dir(&repo)
        .arg("web/tests/cloud-loopback.mjs")
        .arg(&base)
        .kill_on_drop(true);
    let result = tokio::time::timeout(Duration::from_secs(20), node.output()).await;
    server.abort();
    let output = result
        .expect("Node tardó más de 20 s")
        .expect("Node.js disponible en PATH");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
