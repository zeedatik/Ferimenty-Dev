use crate::settings::Production;
use async_trait::async_trait;
use ed25519_dalek::{SigningKey, VerifyingKey};
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::keys::ServiceKeys;
use ferimenty_cloud_core::ports::{Clock, Mail, MailError, MailKind, Mailer};
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use reqwest::Client;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

pub fn service_keys(
    prod: &Production,
    master: Vec<u8>,
    now: i64,
) -> Result<ServiceKeys, Box<dyn std::error::Error>> {
    let mut root = [0; 32];
    hex::decode_to_slice(&prod.root_public, &mut root)?;
    let mut seed = [0; 32];
    hex::decode_to_slice(&prod.signing_key, &mut seed)?;
    let root = VerifyingKey::from_bytes(&root)?;
    let service = SigningKey::from_bytes(&seed);
    if service.verifying_key() == root {
        return Err("la clave de servicio debe ser distinta de la raíz".into());
    }
    Ok(ServiceKeys::new(
        root,
        &prod.signing_kid,
        service,
        std::fs::read_to_string(&prod.keyset)?.trim(),
        master,
        now,
    )?)
}

pub fn provider_client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
}

pub struct Turnstile {
    pub client: Client,
    pub secret: String,
    pub hostname: String,
}

#[derive(Deserialize)]
struct Verification {
    success: bool,
    hostname: Option<String>,
    action: Option<String>,
}

#[async_trait]
impl CaptchaVerifier for Turnstile {
    async fn verify(&self, token: &str) -> Result<bool, ApiError> {
        if token.is_empty() || token.len() > 2048 {
            return Ok(false);
        }
        let result: Verification = self
            .client
            .post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
            .json(&serde_json::json!({"secret": self.secret, "response": token}))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|_| ApiError::unavailable())?
            .json()
            .await
            .map_err(|_| ApiError::unavailable())?;
        Ok(result.success
            && result.hostname.as_deref() == Some(&self.hostname)
            && result.action.as_deref() == Some("ferimenty"))
    }
}

pub struct ResendMailer {
    db: Mutex<Connection>,
    client: Client,
    key: String,
    from: String,
    site: Url,
    clock: Arc<dyn Clock>,
}

impl ResendMailer {
    pub fn new(
        prod: &Production,
        client: Client,
        site: Url,
        clock: Arc<dyn Clock>,
    ) -> rusqlite::Result<Self> {
        let db = Connection::open(&prod.mail_db)?;
        db.execute_batch(
            "PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS mail (
                 id TEXT PRIMARY KEY, payload TEXT NOT NULL, expires INTEGER NOT NULL,
                 next_attempt INTEGER NOT NULL
             );",
        )?;
        Ok(Self {
            db: Mutex::new(db),
            client,
            key: prod.resend_key.clone(),
            from: prod.mail_from.clone(),
            site,
            clock,
        })
    }

    pub async fn run(&self) {
        loop {
            if self.deliver_one().await.is_err() {
                tracing::warn!("no se pudo procesar la cola de Resend");
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    async fn deliver_one(&self) -> Result<(), rusqlite::Error> {
        let now = self.clock.now();
        let next: Option<(String, String)> = {
            let db = self.db.lock().expect("cola de Resend");
            db.execute("DELETE FROM mail WHERE expires <= ?1", [now])?;
            db.query_row(
                "SELECT id, payload FROM mail WHERE next_attempt <= ?1
                 ORDER BY next_attempt, expires, id LIMIT 1",
                [now],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
        };
        let Some((id, payload)) = next else {
            return Ok(());
        };
        let response = self
            .client
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.key)
            .header("Idempotency-Key", &id)
            .header("Content-Type", "application/json")
            .body(payload)
            .send()
            .await;
        let status = response.as_ref().ok().map(reqwest::Response::status);
        let db = self.db.lock().expect("cola de Resend");
        if status.is_some_and(|s| s.is_success()) {
            db.execute("DELETE FROM mail WHERE id = ?1", [&id])?;
        } else {
            tracing::warn!(?status, "Resend no aceptó el correo");
            let next = self.clock.now() + 60;
            if status.is_some_and(|s| s.as_u16() == 429 || s.as_u16() == 401 || s.as_u16() == 403) {
                db.execute(
                    "UPDATE mail SET next_attempt = max(next_attempt, ?1)",
                    [next],
                )?;
            } else {
                db.execute(
                    "UPDATE mail SET next_attempt = ?1 WHERE id = ?2",
                    params![next, id],
                )?;
            }
        }
        Ok(())
    }
}

impl Mailer for ResendMailer {
    fn enqueue(&self, mail: Mail) -> Result<(), MailError> {
        let (subject, text, ttl) = render(&self.site, &mail)?;
        let payload = serde_json::json!({
            "from": self.from,
            "to": [mail.to],
            "subject": subject,
            "text": text,
        });
        let now = self.clock.now();
        let id = ferimenty_cloud_core::util::sha256_hex(mail.idem.as_bytes());
        let result = self.db.lock().expect("cola de Resend").execute(
            "INSERT OR IGNORE INTO mail (id, payload, expires, next_attempt) VALUES (?1, ?2, ?3, ?4)",
            params![id, payload.to_string(), now + ttl, now],
        );
        result.map(|_| ()).map_err(|_| {
            tracing::warn!("no se pudo guardar el correo pendiente");
            MailError("cola de Resend no disponible".into())
        })
    }
}

fn render(site: &Url, mail: &Mail) -> Result<(&'static str, String, i64), MailError> {
    let var = |name| {
        mail.vars
            .get(name)
            .ok_or_else(|| MailError("faltan datos para el correo".into()))
    };
    let link = |path, name| {
        let mut url = site.clone();
        url.set_path(path);
        url.query_pairs_mut().append_pair("token", var(name)?);
        Ok::<_, MailError>(url)
    };
    Ok(match mail.kind {
        MailKind::LoginCode => (
            "Tu código de acceso a Ferimenty",
            format!(
                "Tu código de acceso es {}. Vence en 10 minutos.",
                var("codigo")?
            ),
            600,
        ),
        MailKind::Recovery => (
            "Recupera tu cuenta de Ferimenty",
            format!(
                "Elige una contraseña nueva en {}",
                link("/recuperar/", "token")?
            ),
            3_600,
        ),
        MailKind::PasswordChanged => (
            "Cambió tu contraseña de Ferimenty",
            "La contraseña de tu cuenta se actualizó.".into(),
            86_400,
        ),
        MailKind::WaitlistConfirm => (
            "Confirma tu registro anticipado en Ferimenty",
            format!(
                "Confirma tu correo en {}\nPara darte de baja, visita {}",
                link("/lista-de-espera/confirmar/", "token")?,
                link("/lista-de-espera/baja/", "baja_token")?
            ),
            86_400,
        ),
        MailKind::WaitlistWelcome => (
            "Ya estás en la lista de espera de Ferimenty",
            format!(
                "Confirmamos tu registro. Para darte de baja, visita {}",
                link("/lista-de-espera/baja/", "baja_token")?
            ),
            86_400,
        ),
        MailKind::DeviceLinked => (
            "Se vinculó un equipo a tu cuenta de Ferimenty",
            "Puedes revisar tus equipos en Mi cuenta.".into(),
            86_400,
        ),
        MailKind::SocialCouponReady => (
            "Tu cupón de Ferimenty está listo",
            format!("Activa tu cupón desde {site}cuenta/"),
            86_400,
        ),
    })
}
