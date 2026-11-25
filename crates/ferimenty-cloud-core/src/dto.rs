//! Cuerpos de la API (espejo de `components.schemas` de `cloud-api.openapi.yaml`).
//! Las peticiones rechazan campos desconocidos (`additionalProperties: false`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClavesDispositivo {
    pub firma_ed25519: String,
    pub cifrado_x25519: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Integridad {
    pub build_id: String,
    pub mascara_v: Option<u32>,
    pub mascara: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AceptacionEnvio {
    pub documento_codigo: String,
    pub version: String,
    pub idioma: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PruebaTrabajo {
    pub desafio: String,
    pub solucion: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AltaInstalacion {
    pub install_id: String,
    pub claves: ClavesDispositivo,
    pub aceptaciones: Vec<AceptacionEnvio>,
    pub integridad: Integridad,
    pub prueba_trabajo: PruebaTrabajo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenciaDto {
    pub frl1: String,
    pub tipo: String,
    pub exp: String,
    pub alcance: Vec<String>,
    pub rev_epoch: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub llave_lease_sellada: Option<String>,
    pub hora_servidor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AltaRespuesta {
    pub install_id: String,
    pub estado: String,
    pub creada: bool,
    pub licencia: LicenciaDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recibo_aceptacion_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReciboEliminacion {
    pub install_id: String,
    pub eliminada_en: String,
    pub hash_cadena_aceptaciones: String,
    pub token_constancia: String,
    pub conservar_evidencia_hasta: String,
    pub tickets_anulados: u32,
    pub firma: String,
    pub kid: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConstanciaSolicitud {
    pub install_id: String,
    pub token_constancia: Option<String>,
    pub clave_publica: Option<String>,
    pub firma: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutorizacionAppSolicitud {
    pub install_id: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub state_hash: String,
    pub puerto_loopback: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutorizacionAppRespuesta {
    pub req_id: String,
    pub expira_en: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TokenSolicitud {
    pub code: String,
    pub code_verifier: String,
    pub install_id: String,
    pub claves: ClavesDispositivo,
    pub integridad: Option<Integridad>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuentaRef {
    pub id: String,
    pub usuario: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResultadoFusion {
    pub recompensas_migradas: u32,
    pub canjes_heredados: u32,
    pub canjes_en_conflicto: u32,
    pub usos_del_dia_sumados: u32,
    pub tickets_abiertos_conservados: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenRespuesta {
    pub token_actualizacion: String,
    pub token_acceso: String,
    pub token_acceso_expira_en: String,
    pub vinculo_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cuenta: Option<CuentaRef>,
    pub licencia: LicenciaDto,
    pub fusion: ResultadoFusion,
    pub hora_servidor: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RenovarToken {
    pub token_actualizacion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispositivoAutorizarRespuesta {
    pub device_code: String,
    pub user_code: String,
    pub expires_in: i64,
    pub interval: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DispositivoTokenSolicitud {
    pub device_code: String,
    pub install_id: String,
    pub claves: ClavesDispositivo,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LicenciaSolicitud {
    pub install_id: String,
    pub integridad: Integridad,
    pub recibos_offline: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RevocarSolicitud {
    pub tipo: String,
    pub valor: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevocarRespuesta {
    pub rev_epoch: u64,
    pub revocadas: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListaRevocacion {
    pub rev_epoch: u64,
    pub publicado_en: String,
    pub kid: String,
    pub frv1: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConjuntoClaves {
    pub serial: u64,
    pub fks1: String,
    pub hora_servidor: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TicketSolicitud {
    pub tipo: String,
    pub esfuerzo: String,
    pub modo: String,
    pub proyecto_ref: String,
    pub padre_ticket_id: Option<String>,
    pub nonce: String,
    pub accion_hash: Option<String>,
    pub aprobacion_hash: Option<String>,
    pub integridad: Integridad,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fuente {
    pub tipo: String,
    pub periodo: String,
    pub cantidad_original: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cuota {
    pub restante_hoy: Option<u32>,
    pub reinicio_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketRespuesta {
    pub ticket_id: String,
    pub ftk1: String,
    pub estado: String,
    pub reutilizado: bool,
    pub exp_activacion: String,
    pub cierre_hasta: Option<String>,
    pub fuente: Fuente,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cuota: Option<Cuota>,
    pub rev_epoch: u64,
    pub hora_servidor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivarRespuesta {
    pub ticket_id: String,
    pub estado: String,
    pub cierre_hasta: String,
    pub fta1: String,
    pub llave_contenido_sellada: String,
    pub bundle_version: u32,
    pub reintento_idempotente: bool,
    pub hora_servidor: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompletarSolicitud {
    pub huella_ensamblado: String,
    pub integridad: Option<Integridad>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnularSolicitud {
    pub motivo: String,
    pub diagnostico_firmado: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketEstado {
    pub ticket_id: String,
    pub estado: String,
    pub exp_activacion: String,
    pub cierre_hasta: Option<String>,
    pub repuesto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoSuscripcionApp {
    pub intento_id: String,
    pub estado: String,
    pub derechos_version: u64,
    pub plan_efectivo: String,
    pub premium_hasta: Option<String>,
    pub sugerir_renovar_licencia: bool,
    pub siguiente_consulta_s: u32,
    pub hora_servidor: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IntentoApp {
    pub plan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentoAppRespuesta {
    pub intento_id: String,
    pub expira_en: String,
    pub ruta_web: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckoutSolicitud {
    pub intento_id: Option<String>,
    pub plan: String,
    pub moneda: String,
    pub oferta_id: String,
    pub idioma: String,
    pub aceptaciones: Vec<AceptacionEnvio>,
    pub importe_visible_minor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckoutRespuesta {
    pub intento_id: String,
    pub proveedor: String,
    pub checkout_url: String,
    pub expira_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortalRespuesta {
    pub portal_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Derechos {
    pub version: u64,
    pub plan_efectivo: String,
    pub esfuerzo_max: String,
    pub premium_hasta_nominal: Option<String>,
    pub lease_hasta_max: Option<String>,
    pub bloqueos: Vec<String>,
    pub videos_extra: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuscripcionMia {
    pub estado_proveedor: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moneda: Option<String>,
    pub periodo_actual_fin: Option<String>,
    pub cancel_at_period_end: bool,
    pub derechos: Derechos,
    pub proximo_aviso: Option<serde_json::Value>,
    pub reembolso_elegible: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmacionPago {
    pub intento_id: String,
    pub plan: String,
    pub moneda: String,
    pub importe_final_minor: i64,
    pub impuesto_minor: i64,
    pub descuento_minor: i64,
    pub fecha_primer_cobro: String,
    pub fecha_renovacion: String,
    pub descriptor: String,
    pub aceptaciones_hash: String,
    pub firma: String,
    pub kid: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentoVigente {
    pub documento_codigo: String,
    pub version: String,
    pub idioma: String,
    pub sha256: String,
    pub modo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texto_md: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AceptacionesEnvio {
    pub aceptaciones: Vec<AceptacionEnvio>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Consentimiento {
    pub texto_version: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistroAnticipado {
    pub correo: String,
    pub consentimiento: Consentimiento,
    pub captcha_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aceptado {
    pub ok: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WebRegistro {
    pub correo: String,
    pub usuario: String,
    pub contrasena: String,
    pub aceptaciones: Vec<AceptacionEnvio>,
    pub captcha_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoginPaso1 {
    pub correo: String,
    pub contrasena: String,
    pub captcha_token: Option<String>,
}

pub const MENSAJE_LOGIN: &str = "Si los datos son correctos, recibirás un código por correo.";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginDesafio {
    pub desafio_id: String,
    pub mensaje: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoginPaso2 {
    pub desafio_id: String,
    pub codigo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sesion {
    pub autenticado: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expira_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csrf_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Recuperar {
    pub correo: String,
    pub captcha_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecuperarConfirmar {
    pub token: String,
    pub contrasena_nueva: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentimientoVinculo {
    pub equipo: String,
    pub solicitado_en: String,
    pub dispositivos_activos: u32,
    pub dispositivos_max: u32,
}

/// DIVERGENCIA propuesta: `state` (opcional en el OpenAPI, obligatorio para aprobar o rechazar un
/// enlace por loopback) porque el servidor solo guarda `state_hash` y debe devolver `state` en el 303.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionVinculo {
    pub decision: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CodigoUsuario {
    pub user_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dispositivo {
    pub vinculo_id: String,
    pub equipo: String,
    pub creado_en: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ultimo_uso_dia: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Salud {
    pub estado: String,
    pub version_contrato: u32,
    pub hora_servidor: String,
}
