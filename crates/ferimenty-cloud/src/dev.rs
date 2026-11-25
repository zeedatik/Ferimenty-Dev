//! Componentes de DESARROLLO del servidor Cloud. Nada de aquí es apto para producción:
//! llaves derivadas de un secreto local, correo a un archivo y captcha permisivo.

use async_trait::async_trait;
use ed25519_dalek::SigningKey;
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::keys::ServiceKeys;
use ferimenty_cloud_core::ports::{
    CheckoutRequest, CheckoutSession, Clock, Mail, MailError, Mailer, PaymentError,
    PaymentProvider, ProviderSubscription, Random,
};
use ferimenty_cloud_core::time::Instant;
use ferimenty_cloud_core::util::hmac_sha256;
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_licensing::keys::{KeyDesc, KeySetDoc, KeySetStatus, seal_keyset};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Reloj del sistema (UTC, segundos Unix).
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
    }
}

/// Aleatoriedad del sistema operativo.
pub struct OsRandom;

impl Random for OsRandom {
    fn fill(&self, buf: &mut [u8]) {
        getrandom::fill(buf).expect("el sistema operativo no entregó bytes aleatorios");
    }
}

/// Derivación determinista de la raíz y la llave de servicio de DESARROLLO a partir del secreto
/// maestro. La raíz real vive fuera de línea (Q12, P-8): esto jamás se usa en producción.
pub fn dev_keys(master_secret: &[u8], now: Instant) -> Result<ServiceKeys, String> {
    let seed = |purpose: &[u8]| {
        SigningKey::from_bytes(&hmac_sha256(master_secret, &[b"dev-keys", purpose]))
    };
    let root = seed(b"root");
    let service = seed(b"service");
    let kid = "svc-dev";
    let doc = KeySetDoc::new(
        1,
        now,
        vec![KeyDesc {
            kid: kid.into(),
            pk: hex::encode(service.verifying_key().as_bytes()),
            status: KeySetStatus::Active,
            verify_until: None,
        }],
    );
    let fks1 = seal_keyset(&doc, &root).map_err(|e| e.to_string())?;
    ServiceKeys::new(
        root.verifying_key(),
        kid,
        service,
        &fks1,
        master_secret.to_vec(),
        now,
    )
    .map_err(|e| e.to_string())
}

/// Escribe cada correo como una línea JSON en un archivo (para leer códigos en las pruebas E2E).
/// Los códigos son secretos: el archivo solo debe existir en el entorno de desarrollo.
pub struct FileMailer {
    path: Option<PathBuf>,
    lock: Mutex<()>,
}

impl FileMailer {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }
}

impl Mailer for FileMailer {
    fn enqueue(&self, mail: Mail) -> Result<(), MailError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let line = serde_json::json!({
            "to": mail.to,
            "kind": format!("{:?}", mail.kind),
            "vars": mail.vars,
        });
        let _guard = self.lock.lock().map_err(|_| MailError("bloqueo".into()))?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|_| MailError("no se pudo abrir el archivo de correo".into()))?;
        writeln!(file, "{line}").map_err(|_| MailError("no se pudo escribir".into()))
    }
}

/// Captcha de desarrollo: acepta cualquier token no vacío.
pub struct DevCaptcha;

#[async_trait]
impl CaptchaVerifier for DevCaptcha {
    async fn verify(&self, token: &str) -> Result<bool, ApiError> {
        Ok(!token.is_empty())
    }
}

/// Pagos deshabilitados: cuando no hay configuración de Stripe el servidor arranca y rechaza cobros.
pub struct DisabledPayments;

#[async_trait]
impl PaymentProvider for DisabledPayments {
    fn name(&self) -> &'static str {
        "disabled"
    }
    async fn create_checkout(&self, _: CheckoutRequest) -> Result<CheckoutSession, PaymentError> {
        Err(PaymentError("cobro no configurado".into()))
    }
    async fn fetch_subscription(
        &self,
        _: &str,
    ) -> Result<Option<ProviderSubscription>, PaymentError> {
        Err(PaymentError("cobro no configurado".into()))
    }
}
