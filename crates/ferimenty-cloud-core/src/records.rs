//! Registros persistidos (nombres de campo del contrato `cloud-mongo-schemas/` cuando existe la
//! coleccion; ids como texto hex en lugar de ObjectId: divergencia documentada en CLOUD-FASE1.md).

use crate::store::Record;
use ferimenty_licensing::Instant;
use serde::{Deserialize, Serialize};
use serde_json::Value;

macro_rules! record {
    ($t:ty, $coll:literal, $id:ident) => {
        impl Record for $t {
            const COLL: &'static str = $coll;
            fn id(&self) -> String {
                self.$id.clone()
            }
            fn ver(&self) -> u64 {
                self.v
            }
        }
    };
}

// ---------------------------------------------------------------- cuentas web

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub usuario: String,
    /// Correo normalizado (minusculas, sin espacios).
    pub correo: String,
    /// `pendiente_verificacion | activa | suspendida | cerrada`.
    pub estado: String,
    /// `usuario | admin`.
    pub rol: String,
    pub creado_en: Instant,
    pub correo_verificado_en: Option<Instant>,
    /// Cuenta de riesgo (baja nivel 1, disputa, banderas repetidas): lease de 7 dias (PD-5).
    #[serde(default)]
    pub riesgo: bool,
    #[serde(default)]
    pub v: u64,
}
record!(Account, "cuentas", id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Credential {
    /// = id de la cuenta.
    pub cuenta_id: String,
    /// Cadena PHC `$argon2id$v=19$m=..,t=..,p=..$salt$hash`.
    pub phc: String,
    pub actualizado_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(Credential, "credenciales", cuenta_id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSession {
    /// SHA-256 del identificador opaco de la cookie (nunca el valor).
    pub sid_hash: String,
    pub cuenta_id: String,
    pub rol: String,
    pub creada_en: Instant,
    pub ultimo_uso: Instant,
    pub expira_abs_en: Instant,
    pub revocada: bool,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(WebSession, "sesiones_web", sid_hash);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginChallenge {
    pub desafio_id: String,
    pub cuenta_id: String,
    /// HMAC-SHA-256 con clave de servidor del codigo de 8 digitos (AUT-09).
    pub code_mac: String,
    pub intentos: i64,
    pub expira_en: Instant,
    pub usado: bool,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(LoginChallenge, "desafios_login", desafio_id);

/// Token de un solo uso (recuperacion de contrasena).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OneTimeToken {
    pub token_hash: String,
    pub kind: String,
    pub cuenta_id: String,
    pub expira_en: Instant,
    pub usado: bool,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(OneTimeToken, "tokens_unicos", token_hash);

// ---------------------------------------------------------------- instalaciones

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Migration {
    pub cuenta_id: String,
    pub en: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installation {
    pub install_id: String,
    /// SHA-256 hex de la clave publica Ed25519 (`did`, igual a `clave_publica_hash`).
    pub did: String,
    pub kid: String,
    /// Claves publicas en base64url. DIVERGENCIA: el esquema del contrato solo guarda su hash, pero
    /// verificar FPP1 exige la clave publica (propuesta en CLOUD-FASE1.md).
    pub clave_ed25519: String,
    pub clave_x25519: String,
    pub clave_cifrado_hash: String,
    /// `activa | revocada | eliminada`.
    pub estado: String,
    pub creado_en: Instant,
    pub ultimo_uso_dia: String,
    pub build_id: String,
    pub aceptacion_ids: Vec<String>,
    pub cuenta_id: Option<String>,
    pub migracion: Option<Migration>,
    pub eliminada_en: Option<Instant>,
    /// Hash del token de constancia (lapida), solo si eliminada.
    pub constancia_hash: Option<String>,
    pub hash_cadena_final: Option<String>,
    pub purgar_en: Option<Instant>,
    #[serde(default)]
    pub v: u64,
}
record!(Installation, "instalaciones", install_id);

/// Dispositivo identificado por el `kid` de FPP1 (`dev-` + 16 hex del `did`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub kid: String,
    pub did: String,
    pub install_id: String,
    pub clave_ed25519: String,
    #[serde(default)]
    pub v: u64,
}
record!(Device, "dispositivos", kid);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Acceptance {
    pub id: String,
    /// `instalacion | cuenta`.
    pub sujeto_tipo: String,
    pub sujeto_id: String,
    pub seq: i64,
    pub documento_codigo: String,
    pub version: String,
    pub idioma: String,
    pub sha256: String,
    /// `instalacion | registro | reaceptacion | pago | instalacion_eliminada`.
    pub accion: String,
    /// Instante UTC en ISO-8601. NUNCA IP.
    pub momento: String,
    pub ctx: Option<Value>,
    pub hash_prev: String,
    pub hash: String,
    #[serde(default)]
    pub v: u64,
}
record!(Acceptance, "aceptaciones", id);

// ---------------------------------------------------------------- enlace de la app

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCode {
    pub device_code_hash: String,
    pub user_code_hash: String,
    pub install_id: String,
    pub did: String,
    /// `pendiente | aprobada | canjeada | expirada | rechazada | invalidada`.
    pub estado: String,
    pub intentos: i64,
    pub intervalo_s: i64,
    pub creado_en: Instant,
    pub expira_en: Instant,
    pub cuenta_id: Option<String>,
    pub ultima_consulta_en: Option<Instant>,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(DeviceCode, "codigos_dispositivo", device_code_hash);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppLink {
    pub vinculo_id: String,
    pub cuenta_id: String,
    pub install_id: String,
    pub dispositivo_id: String,
    pub equipo: String,
    pub refresh_hash: String,
    /// Hashes de tokens ya rotados de esta familia (deteccion de reuso).
    pub refresh_prev: Vec<String>,
    pub familia_id: String,
    /// `activo | revocado | reuso_detectado`.
    pub estado: String,
    pub creado_en: Instant,
    pub rotado_en: Instant,
    pub ultimo_uso_dia: String,
    pub expira_idle_en: Instant,
    pub expira_abs_en: Instant,
    pub revocado_en: Option<Instant>,
    pub motivo_revocacion: Option<String>,
    pub access_hash: Option<String>,
    pub access_exp: Option<Instant>,
    pub purgar_en: Option<Instant>,
    #[serde(default)]
    pub v: u64,
}
record!(AppLink, "vinculos_app", vinculo_id);

// ---------------------------------------------------------------- licencias y revocacion

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseRecord {
    pub jti: String,
    pub sujeto_tipo: String,
    pub sujeto_id: String,
    pub dispositivo_id: String,
    /// `gratis | premium`.
    pub plan: String,
    /// `corto | lease`.
    pub tipo: String,
    pub iat: Instant,
    pub exp: Instant,
    pub frl1: String,
    /// `vigente | revocada`.
    pub estado: String,
    pub derechos_version: u64,
    #[serde(default)]
    pub rev_epoch: u64,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(LicenseRecord, "licencias", jti);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Revocation {
    /// `<tipo>:<valor>`.
    pub key: String,
    /// `jti | did | kid`.
    pub tipo: String,
    pub valor: String,
    pub rev_epoch: u64,
    pub motivo: String,
    pub en: Instant,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(Revocation, "revocaciones", key);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub name: String,
    pub n: u64,
    #[serde(default)]
    pub v: u64,
}
record!(Meta, "meta", name);

// ---------------------------------------------------------------- tickets y ledger

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketRec {
    pub ticket_id: String,
    pub sujeto_tipo: String,
    pub sujeto_id: String,
    pub dispositivo_id: String,
    pub proyecto_ref: String,
    /// `video | regen`.
    pub tipo: String,
    pub esfuerzo: String,
    pub modo: String,
    pub parent_tid: Option<String>,
    pub nonce: String,
    pub idx_ledger: u64,
    /// `emitido | activado | completado | anulado | expirado_sin_activar | expirado_activado`.
    pub estado: String,
    pub operacion_emitir_id: String,
    pub operacion_activar_id: Option<String>,
    pub operacion_cerrar_id: Option<String>,
    pub emitido: Instant,
    pub exp_activacion: Instant,
    pub activado_en: Option<Instant>,
    pub cierre_hasta: Option<Instant>,
    pub terminal_en: Option<Instant>,
    pub fuente_tipo: String,
    pub fuente_periodo: String,
    pub fuente_cantidad: u32,
    pub fuente_grant_id: Option<String>,
    pub derecho_version: u64,
    pub ftk1: String,
    /// Respuesta de activacion ya construida (reintento idempotente devuelve esta).
    pub respuesta_activacion: Option<Value>,
    pub huella_ensamblado: Option<String>,
    pub repuesto: bool,
    pub accion_hash: Option<String>,
    pub aprobacion_hash: Option<String>,
    pub purgar_en: Option<Instant>,
    #[serde(default)]
    pub v: u64,
}
record!(TicketRec, "tickets", ticket_id);

/// Fila del ledger append-only. `idx` es contiguo por sujeto: la unicidad de `_id` es el CAS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerRow {
    pub key: String,
    pub sujeto_tipo: String,
    pub sujeto_id: String,
    pub idx: u64,
    /// `ferimenty_licensing::quota::LedgerEvent` serializado.
    pub evento: Value,
    pub ticket_id: Option<String>,
    pub instante: Instant,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(LedgerRow, "ledger_uso", key);

/// Idempotencia por (dispositivo, operacion): misma operacion con otro contenido -> 409.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpRecord {
    pub key: String,
    pub method: String,
    pub dest: String,
    pub body_sha256: String,
    pub creado_en: Instant,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(OpRecord, "ops", key);

// ---------------------------------------------------------------- suscripciones

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceRec {
    pub invoice_ref: String,
    pub estado: crate::ports::InvoiceStatus,
    pub total_minor: i64,
    pub periodo_inicio: Instant,
    pub periodo_fin: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub cuenta_id: String,
    pub proveedor: String,
    pub sub_ref: String,
    pub customer_ref: String,
    pub estado_proveedor: String,
    pub plan: crate::ports::PlanKind,
    pub moneda: crate::ports::Currency,
    pub cancel_at_period_end: bool,
    pub facturas: Vec<InvoiceRec>,
    pub sincronizado_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(Subscription, "suscripciones", cuenta_id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentAttempt {
    pub intento_id: String,
    pub cuenta_id: String,
    /// `creado | en_navegador | pagado_pendiente_webhook | confirmado | cancelado | expirado | fallido`.
    pub estado: String,
    pub plan: crate::ports::PlanKind,
    pub moneda: Option<crate::ports::Currency>,
    pub oferta_id: Option<String>,
    pub importe_visible_minor: Option<i64>,
    pub checkout_session_id: Option<String>,
    pub sub_ref: Option<String>,
    /// `app | web`.
    pub origen: String,
    pub creado_en: Instant,
    pub expira_en: Instant,
    pub confirmado_en: Option<Instant>,
    pub importe_final_minor: Option<i64>,
    pub purgar_en: Option<Instant>,
    #[serde(default)]
    pub v: u64,
}
record!(PaymentAttempt, "intentos_pago", intento_id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntitlementsRec {
    pub cuenta_id: String,
    pub version: u64,
    pub entrada_hash: String,
    pub plan_efectivo: String,
    pub esfuerzo_max: String,
    pub premium_hasta_nominal: Option<Instant>,
    pub lease_hasta_max: Option<Instant>,
    pub bloqueos: Vec<String>,
    pub calculado_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(EntitlementsRec, "derechos", cuenta_id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookEvent {
    pub proveedor: String,
    pub evento_id: String,
    pub tipo: String,
    pub objeto_tipo: String,
    pub objeto_ref: String,
    pub clave_economica: String,
    pub recibido_en: Instant,
    pub estado: String,
    pub intentos: u8,
    pub siguiente_intento_en: Instant,
    pub origen: String,
    pub payload_hash: String,
    pub alerta_emitida: bool,
    pub efectos: Vec<Value>,
    #[serde(default)]
    pub v: u64,
}

impl Record for WebhookEvent {
    const COLL: &'static str = "eventos_webhook";

    fn id(&self) -> String {
        format!("{}:{}", self.proveedor, self.evento_id)
    }

    fn ver(&self) -> u64 {
        self.v
    }
}

// ---------------------------------------------------------------- lista W0

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitlistEntry {
    /// HMAC del correo normalizado (clave de servidor).
    pub correo_mac: String,
    pub correo: String,
    /// `pendiente | confirmado | baja`.
    pub estado: String,
    pub texto_version: String,
    pub sha256: String,
    pub creado_en: Instant,
    pub expira_en: Instant,
    pub confirmado_en: Option<Instant>,
    pub confirm_hash: Option<String>,
    pub baja_hash: String,
    #[serde(default)]
    pub cupo_n: Option<u8>,
    pub purgar_en: Option<Instant>,
    #[serde(default)]
    pub v: u64,
}
record!(WaitlistEntry, "lista_registro", correo_mac);

// ---------------------------------------------------------------- senales y auditoria

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub key: String,
    pub hasta: Instant,
    pub nivel: i64,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(Block, "senales_tmp", key);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRec {
    pub id: String,
    pub evento: String,
    /// Referencia opaca (hash o id); nunca correo, IP ni secretos.
    pub sujeto: String,
    pub en: Instant,
    pub detalle: std::collections::BTreeMap<String, String>,
    pub purgar_en: Instant,
    #[serde(default)]
    pub v: u64,
}
record!(AuditRec, "auditoria", id);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SocialState {
    Pendiente,
    Disponible,
    Rechazado,
    Canjeado,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialClaim {
    pub id: String,
    pub cuenta_id: String,
    pub red: String,
    pub nombre: String,
    pub url: String,
    pub usuario: String,
    pub estado: SocialState,
    pub solicitado_en: Instant,
    pub correo_pendiente_en: Option<Instant>,
    pub v: u64,
}
record!(SocialClaim, "promos_social", id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialPeriod {
    pub cuenta_id: String,
    pub desde: Instant,
    pub hasta: Instant,
    pub v: u64,
}
record!(SocialPeriod, "periodos_social", cuenta_id);
