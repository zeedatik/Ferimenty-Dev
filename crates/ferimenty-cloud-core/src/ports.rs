//! Puertos salientes de la nube: reloj, azar, correo, cobro y hash de contrasenas.

use crate::time::Instant;
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Reloj del servidor (CLOUD-C1 §3.1): la unica fuente de tiempo de negocio.
pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

/// Fuente de bytes aleatorios criptograficos.
pub trait Random: Send + Sync {
    fn fill(&self, buf: &mut [u8]);
}

// ---------------------------------------------------------------- correo

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MailKind {
    /// Codigo de acceso (A2F por correo).
    LoginCode,
    /// Enlace/token de recuperacion de contrasena.
    Recovery,
    /// Aviso de contrasena cambiada.
    PasswordChanged,
    /// Confirmacion de la lista de registro anticipado (W0).
    WaitlistConfirm,
    /// Bienvenida tras confirmar el correo W0.
    WaitlistWelcome,
    /// Aviso de que se vinculo un equipo (sin enlaces de acceso).
    DeviceLinked,
    /// Cupón de un día verificado, pendiente de activación por el titular.
    SocialCouponReady,
}

/// Mensaje estructurado: el adaptador lo renderiza. `vars` puede llevar secretos (codigo): los
/// adaptadores NO deben registrarlas.
#[derive(Clone)]
pub struct Mail {
    pub to: String,
    pub kind: MailKind,
    pub lang: &'static str,
    pub vars: BTreeMap<String, String>,
    /// Clave de idempotencia del envio.
    pub idem: String,
}

impl std::fmt::Debug for Mail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Nunca el cuerpo ni las variables.
        write!(f, "Mail({:?}, idem={})", self.kind, self.idem)
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("cola de correo: {0}")]
pub struct MailError(pub String);

/// Cola de salida de correo: `enqueue` no bloquea ni revela si el envio funciono (anti-enumeracion).
pub trait Mailer: Send + Sync {
    fn enqueue(&self, mail: Mail) -> Result<(), MailError>;
}

// ---------------------------------------------------------------- pagos

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanKind {
    Mensual,
    Anual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Currency {
    USD,
    MXN,
}

#[derive(Debug, Clone)]
pub struct CheckoutRequest {
    pub intento_id: String,
    pub cuenta_id: String,
    pub plan: PlanKind,
    pub moneda: Currency,
    pub oferta_id: String,
    pub importe_visible_minor: i64,
    /// `Idempotency-Key` de proveedor: `intento:<id>`.
    pub idempotency_key: String,
}

#[derive(Debug, Clone)]
pub struct CheckoutSession {
    pub session_id: String,
    pub url: String,
    pub expira_en: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderSubStatus {
    Incomplete,
    IncompleteExpired,
    Active,
    PastDue,
    Unpaid,
    Canceled,
}

impl ProviderSubStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderSubStatus::Incomplete => "incomplete",
            ProviderSubStatus::IncompleteExpired => "incomplete_expired",
            ProviderSubStatus::Active => "active",
            ProviderSubStatus::PastDue => "past_due",
            ProviderSubStatus::Unpaid => "unpaid",
            ProviderSubStatus::Canceled => "canceled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    Pagada,
    Abierta,
    Borrador,
    Anulada,
    Incobrable,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProviderInvoice {
    pub invoice_ref: String,
    pub estado: InvoiceStatus,
    pub total_minor: i64,
    pub periodo_inicio: Instant,
    pub periodo_fin: Instant,
}

/// Lectura del objeto del proveedor: el efecto se calcula releyendo (CLOUD-C1 H-01), no del payload.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProviderSubscription {
    pub sub_ref: String,
    pub customer_ref: String,
    pub estado: ProviderSubStatus,
    pub plan: PlanKind,
    pub moneda: Currency,
    pub cancel_at_period_end: bool,
    /// Facturas conocidas, de la mas antigua a la mas reciente.
    pub facturas: Vec<ProviderInvoice>,
    /// `intento_id` del Checkout que la creo (metadata), si existe.
    pub intento_id: Option<String>,
    pub cuenta_id: String,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("proveedor de pago: {0}")]
pub struct PaymentError(pub String);

/// Puerto de cobro. Fase 1: adaptador falso; el de Stripe es de la fase 2.
#[async_trait]
pub trait PaymentProvider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn create_checkout(&self, req: CheckoutRequest) -> Result<CheckoutSession, PaymentError>;
    async fn fetch_subscription(
        &self,
        sub_ref: &str,
    ) -> Result<Option<ProviderSubscription>, PaymentError>;
    /// URL de una sesión del portal de cliente del proveedor (`customer_ref` del proveedor).
    async fn create_portal(&self, _customer_ref: &str) -> Result<String, PaymentError> {
        Err(PaymentError(
            "portal no disponible en este proveedor".into(),
        ))
    }
    /// Pide la cancelación al final del periodo; el estado resultante llega por webhook.
    async fn cancel_at_period_end(&self, _sub_ref: &str) -> Result<(), PaymentError> {
        Err(PaymentError(
            "cancelación no disponible en este proveedor".into(),
        ))
    }
}

// ---------------------------------------------------------------- hash de contrasenas

/// Parametros de Argon2id (AUT-01). Los de produccion se calibran a ~100-250 ms.
#[derive(Debug, Clone, Copy)]
pub struct Argon2Params {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
}

impl Argon2Params {
    /// Minimo OWASP (19 MiB, t=2, p=1).
    pub const OWASP_MIN: Argon2Params = Argon2Params {
        m_kib: 19 * 1024,
        t: 2,
        p: 1,
    };
    /// Solo para pruebas.
    pub const TEST: Argon2Params = Argon2Params {
        m_kib: 64,
        t: 1,
        p: 1,
    };
}

pub type SharedClock = Arc<dyn Clock>;
pub type SharedRandom = Arc<dyn Random>;
