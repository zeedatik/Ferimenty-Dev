//! Configuracion de negocio. Los valores marcados PD-n / CA-n son PROVISIONALES (CLOUD-C1 §8):
//! el dueno puede cambiarlos y solo se toca esta tabla (o el TOML del binario).

use crate::dto::Consentimiento;
use crate::ports::Argon2Params;
use ferimenty_licensing::ticket::{ACTIVATE_WINDOW_SECS, CLOSE_WINDOW_SECS};

#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub limit: i64,
    pub window_s: i64,
}

const fn r(limit: i64, window_s: i64) -> Rule {
    Rule { limit, window_s }
}

/// Limites de tasa (18 §10.2, `x-rate-limit` del OpenAPI). Calibrables.
#[derive(Debug, Clone)]
pub struct RateRules {
    pub alta_red: Rule,                     // 5 altas nuevas/dia por HMAC de IP (Q-10)
    pub eliminar_red: Rule,                 // 20/dia
    pub constancia_red: Rule,               // 10/dia
    pub constancia_sujeto: Rule,            // 3/dia por install_id
    pub registro_red: Rule,                 // 5/dia
    pub login1_red: Rule,                   // 10/15 min (429 solo por red)
    pub login1_cuenta: Rule,                // 5 fallos/15 min por cuenta (silencioso)
    pub login2_red: Rule,                   // 20/hora
    pub recuperar_red: Rule,                // 10/hora
    pub recuperar_cuenta: Rule,             // 3/hora (silencioso)
    pub recuperar_conf_red: Rule,           // 10/hora
    pub renovar_red: Rule,                  // 60/hora
    pub renovar_vinculo: Rule,              // 10/hora
    pub dispositivo_auth_red: Rule,         // 30/hora
    pub dispositivo_token_red: Rule,        // 240/10 min
    pub vincular_codigo_red: Rule,          // 30/hora
    pub vincular_codigo_cuenta: Rule,       // 10/hora
    pub cerrar_sesion: Rule,                // 10/hora por vinculo
    pub intento_vinculo: Rule,              // 10/hora
    pub estado_red: Rule,                   // 120/hora
    pub licencia_renovar_red: Rule,         // 60/hora
    pub licencia_renovar_dispositivo: Rule, // 10/hora
    pub tickets_gratis_red: Rule,           // 120/hora
    pub tickets_gratis_dispositivo: Rule,   // 30/hora
    pub ticket_ops_dispositivo: Rule,       // 60/hora
    pub anular_sujeto: Rule,                // 2/dia (tambien lo impone el ledger)
    pub consulta_red: Rule,                 // 60/hora (claves, lista, estado)
    pub legal_red: Rule,                    // 120/hora
    pub web_cuenta: Rule,                   // 60/hora por cuenta (lecturas web)
    pub web_cuenta_escritura: Rule,         // 20/hora
    pub lista_red: Rule,                    // 5/dia
    pub lista_confirmar_red: Rule,          // 20/hora
}

impl Default for RateRules {
    fn default() -> Self {
        Self {
            alta_red: r(5, 86_400),
            eliminar_red: r(20, 86_400),
            constancia_red: r(10, 86_400),
            constancia_sujeto: r(3, 86_400),
            registro_red: r(5, 86_400),
            login1_red: r(10, 900),
            login1_cuenta: r(5, 900),
            login2_red: r(20, 3_600),
            recuperar_red: r(10, 3_600),
            recuperar_cuenta: r(3, 3_600),
            recuperar_conf_red: r(10, 3_600),
            renovar_red: r(60, 3_600),
            renovar_vinculo: r(10, 3_600),
            dispositivo_auth_red: r(30, 3_600),
            dispositivo_token_red: r(240, 600),
            vincular_codigo_red: r(30, 3_600),
            vincular_codigo_cuenta: r(10, 3_600),
            cerrar_sesion: r(10, 3_600),
            intento_vinculo: r(10, 3_600),
            estado_red: r(120, 3_600),
            licencia_renovar_red: r(60, 3_600),
            licencia_renovar_dispositivo: r(10, 3_600),
            tickets_gratis_red: r(120, 3_600),
            tickets_gratis_dispositivo: r(30, 3_600),
            ticket_ops_dispositivo: r(60, 3_600),
            anular_sujeto: r(2, 86_400),
            consulta_red: r(60, 3_600),
            legal_red: r(120, 3_600),
            web_cuenta: r(60, 3_600),
            web_cuenta_escritura: r(20, 3_600),
            lista_red: r(5, 86_400),
            lista_confirmar_red: r(20, 3_600),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CloudConfig {
    /// Origen publico del sitio (dominio oficial ferimenty.com; configurable, nunca fijo en la logica).
    pub site_origin: String,
    /// Host de la API para construir `dest` de FPP1 (minusculas, sin esquema).
    pub api_host: String,
    pub zona_default: String,
    pub min_version: String,
    pub bundle_min: u32,
    pub bundle_max: u32,
    /// `None` = cualquier `build_id`; `Some` = lista blanca (DD-14).
    pub allowed_builds: Option<Vec<String>>,
    /// Bits cero iniciales de la prueba de trabajo del alta (18 §10.2).
    pub pow_bits: u32,

    // -- cuentas y sesiones web (AUT-03, AUT-09)
    pub argon2: Argon2Params,
    pub password_min_len: usize,
    pub production_accounts: bool,
    pub admin_email: Option<String>,
    pub session_abs_secs: i64,
    pub session_idle_secs: i64,
    pub login_code_ttl_secs: i64,
    pub login_code_attempts: i64,
    pub recovery_ttl_secs: i64,
    pub verify_ttl_secs: i64,
    pub waitlist_confirm_ttl_secs: i64,
    pub waitlist_cap: i64,
    /// Versión y hash del texto publicado. Sin ellos el alta W0 permanece cerrada.
    pub waitlist_consent: Option<Consentimiento>,
    /// Piso de latencia del login (el adaptador HTTP lo aplica; H-09).
    pub login_latency_floor_ms: u64,
    /// Bloqueo de red: fallos/hora para bloquear, y duraciones (18 §10.2).
    pub ip_block_fail_threshold: i64,
    pub ip_block_secs: i64,
    pub ip_block_repeat_secs: i64,

    // -- enlace de la app (18 §7.6)
    pub device_code_ttl_secs: i64,
    pub device_interval_s: i64,
    pub device_user_code_attempts: i64,
    pub max_devices: i64,
    pub access_token_ttl_secs: i64,
    pub refresh_idle_secs: i64,
    pub refresh_abs_secs: i64,

    // -- licencias y tickets
    pub free_lease_secs: i64,
    /// PD-5: lease de 7 dias para cuentas de riesgo (la constante vive en el crate).
    pub grace_days: u32,
    /// CA-4 / PD-3 provisional: 15 min para activar, 12 h para cerrar.
    pub activate_window_secs: i64,
    pub close_window_secs: i64,
    /// PD-7: `regen` hasta 72 h tras `completado`.
    pub regen_after_complete_secs: i64,
    /// Retencion de tickets terminales (H-04: +35 d).
    pub ticket_retention_secs: i64,
    pub ledger_retention_secs: i64,
    /// Fase W (web con IA) aun no habilitada: `modo=web` se rechaza.
    pub web_phase_enabled: bool,
    /// Cobro por transferencia directa con activación manual (apagado por defecto; ver COBRO-TRANSFERENCIA-MANUAL.md).
    pub transfer_enabled: bool,

    pub social_networks: Vec<crate::social::SocialNetwork>,
    pub rates: RateRules,
}

impl Default for CloudConfig {
    fn default() -> Self {
        Self {
            site_origin: "https://ferimenty.com".into(),
            api_host: "api.ferimenty.com".into(),
            zona_default: "America/Mexico_City".into(),
            min_version: "0.1.0".into(),
            bundle_min: 1,
            bundle_max: 1,
            allowed_builds: None,
            pow_bits: 12,
            argon2: Argon2Params::OWASP_MIN,
            production_accounts: false,
            admin_email: None,
            password_min_len: 12,
            session_abs_secs: 14 * 86_400,
            session_idle_secs: 24 * 3_600,
            login_code_ttl_secs: 600,
            login_code_attempts: 5,
            recovery_ttl_secs: 3_600,
            verify_ttl_secs: 24 * 3_600,
            waitlist_confirm_ttl_secs: 48 * 3_600,
            waitlist_cap: 50,
            waitlist_consent: None,
            login_latency_floor_ms: 400,
            ip_block_fail_threshold: 30,
            ip_block_secs: 3_600,
            ip_block_repeat_secs: 86_400,
            device_code_ttl_secs: 600,
            device_interval_s: 5,
            device_user_code_attempts: 5,
            max_devices: 3,
            access_token_ttl_secs: 600,
            refresh_idle_secs: 60 * 86_400,
            refresh_abs_secs: 180 * 86_400,
            free_lease_secs: ferimenty_licensing::license::FREE_LIFETIME_SECS,
            grace_days: 3,
            activate_window_secs: ACTIVATE_WINDOW_SECS,
            close_window_secs: CLOSE_WINDOW_SECS,
            regen_after_complete_secs: 72 * 3_600,
            ticket_retention_secs: 35 * 86_400,
            ledger_retention_secs: 400 * 86_400,
            web_phase_enabled: false,
            transfer_enabled: false,
            social_networks: Vec::new(),
            rates: RateRules::default(),
        }
    }
}

impl CloudConfig {
    /// Configuracion de pruebas: Argon2 barato y PoW trivial.
    pub fn for_tests() -> Self {
        Self {
            api_host: "api.ferimenty.test".into(),
            site_origin: "https://ferimenty.test".into(),
            argon2: Argon2Params::TEST,
            pow_bits: 4,
            login_latency_floor_ms: 0,
            transfer_enabled: true,
            ..Self::default()
        }
    }
}
