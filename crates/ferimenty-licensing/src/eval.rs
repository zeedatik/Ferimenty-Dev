//! Evaluacion PURA del estado de una licencia en un instante dado y derechos efectivos
//! (docs/18 §9.7 y §9.7bis, LIC-07, LIC-08, LIC-17, LIC-18).
//!
//! # Reloj (LIC-08)
//! El tiempo local no autoriza nada. Tres senales (todas con tolerancia de 5 min):
//! 1. `last_seen_time` (maximo reloj de pared visto) por encima de `now` => el reloj retrocedio.
//! 2. `server_time_hint` (ancla `hora_servidor` + reloj monotono, ya extrapolada por quien llama)
//!    por encima de `now` => el reloj local esta atrasado respecto al servidor.
//! 3. `iat` de la licencia en el futuro respecto a la referencia.
//!
//! Cualquiera => `ClockTampered` (exige renovar en linea y levanta `clock_tamper`). Si no hay
//! manipulacion, la referencia es el tiempo del servidor si existe, o `max(now, last_seen)`.
//!
//! # Tiempo (sin manipulacion)
//! - Gratis: `Valid` hasta `exp` (48 h), `InGrace` hasta `iat + 72 h`, luego `Expired`.
//! - Premium: `ExpiringSoon{days_left}` desde 4 dias antes de `min(premium_hasta, exp)`; `InGrace`
//!   entre `premium_hasta` y `exp` (la gracia de mora ya esta dentro de `exp`: una sola);
//!   `Expired` desde `exp`.
//!
//! Para relojes honestos la evaluacion es monotona: `Valid < ExpiringSoon < InGrace < Expired`.

use crate::error::VerifyError;
use crate::keys::TrustStore;
use crate::license::{BANNER_SECS, FREE_GRACE_FROM_IAT_SECS, License, verify_license};
use crate::revocation::RevocationList;
use crate::time::{Instant, SECS_PER_DAY};
use crate::types::{Effort, Plan, Version};

/// Tolerancia de reloj (LIC-08): 5 min.
pub const CLOCK_TOLERANCE_SECS: i64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseState {
    Valid,
    /// Banner «Conectate a internet para verificar la fecha de tu suscripcion» (<= 4 dias).
    ExpiringSoon {
        days_left: u32,
    },
    /// Pasado el vencimiento nominal pero dentro de la gracia unica (premium) o de las 72 h (gratis).
    InGrace,
    Expired,
    Revoked,
    ClockTampered,
    UnknownKey,
    BadSignature,
    /// Binario por debajo de `min_version`, build bloqueado, o formato/campo critico no entendido.
    VersionTooOld,
    /// El cliente tiene una lista de revocacion mas vieja que la que exige la licencia (`rev_epoch`).
    /// Anadido sobre la lista de docs/18 para no fallar abierto: renovar en linea.
    RevocationListStale,
}

impl LicenseState {
    /// Rango temporal para propiedades de monotonia (solo estados de tiempo).
    pub fn time_rank(&self) -> Option<u8> {
        match self {
            LicenseState::Valid => Some(0),
            LicenseState::ExpiringSoon { .. } => Some(1),
            LicenseState::InGrace => Some(2),
            LicenseState::Expired => Some(3),
            _ => None,
        }
    }

    /// Nombre estable usado en los vectores de prueba.
    pub fn name(&self) -> &'static str {
        match self {
            LicenseState::Valid => "Valid",
            LicenseState::ExpiringSoon { .. } => "ExpiringSoon",
            LicenseState::InGrace => "InGrace",
            LicenseState::Expired => "Expired",
            LicenseState::Revoked => "Revoked",
            LicenseState::ClockTampered => "ClockTampered",
            LicenseState::UnknownKey => "UnknownKey",
            LicenseState::BadSignature => "BadSignature",
            LicenseState::VersionTooOld => "VersionTooOld",
            LicenseState::RevocationListStale => "RevocationListStale",
        }
    }
}

/// Evaluacion de tiempo y reloj (sin firma, revocacion ni version).
pub fn evaluate_license(
    l: &License,
    now: Instant,
    server_time_hint: Option<Instant>,
    last_seen_time: Option<Instant>,
) -> LicenseState {
    let behind = |t: Option<Instant>| t.is_some_and(|t| t - now > CLOCK_TOLERANCE_SECS);
    if behind(last_seen_time) || behind(server_time_hint) {
        return LicenseState::ClockTampered;
    }
    let reference = server_time_hint.unwrap_or_else(|| now.max(last_seen_time.unwrap_or(now)));
    if l.iat - reference > CLOCK_TOLERANCE_SECS {
        return LicenseState::ClockTampered;
    }
    match l.plan {
        Plan::Gratis => {
            if reference < l.exp {
                LicenseState::Valid
            } else if reference < l.exp.max(l.iat + FREE_GRACE_FROM_IAT_SECS) {
                LicenseState::InGrace
            } else {
                LicenseState::Expired
            }
        }
        Plan::Premium => {
            let nominal = l.premium_hasta.unwrap_or(l.exp);
            if reference >= l.exp {
                return LicenseState::Expired;
            }
            if reference >= nominal {
                return LicenseState::InGrace;
            }
            let end = nominal.min(l.exp);
            if reference >= end - BANNER_SECS {
                let left = end - reference;
                let days =
                    u32::try_from((left + SECS_PER_DAY - 1) / SECS_PER_DAY).unwrap_or(u32::MAX);
                return LicenseState::ExpiringSoon {
                    days_left: days.max(1),
                };
            }
            LicenseState::Valid
        }
    }
}

/// Contexto completo de evaluacion.
#[derive(Debug, Clone, Copy)]
pub struct EvalEnv<'a> {
    pub now: Instant,
    pub server_time_hint: Option<Instant>,
    pub last_seen_time: Option<Instant>,
    /// Version del binario `major.minor.patch`.
    pub app_version: Option<&'a str>,
    pub build_id: Option<&'a str>,
    /// Ultima lista de revocacion verificada que tiene el cliente.
    pub revocations: Option<&'a RevocationList>,
}

impl<'a> EvalEnv<'a> {
    pub fn at(now: Instant) -> Self {
        Self {
            now,
            server_time_hint: None,
            last_seen_time: None,
            app_version: None,
            build_id: None,
            revocations: None,
        }
    }
}

/// Evaluacion de una licencia ya verificada: revocacion, reloj, version y tiempo, en ese orden.
pub fn evaluate_verified(l: &License, env: &EvalEnv<'_>) -> LicenseState {
    if let Some(r) = env.revocations
        && (r.is_jti_revoked(&l.jti) || r.is_did_revoked(&l.cnf) || r.is_kid_revoked(&l.kid))
    {
        return LicenseState::Revoked;
    }
    let time = evaluate_license(l, env.now, env.server_time_hint, env.last_seen_time);
    if time == LicenseState::ClockTampered {
        return time;
    }
    let too_old = |min: &str| match (
        env.app_version.and_then(Version::parse),
        Version::parse(min),
    ) {
        (Some(app), Some(min)) => app < min,
        (None, Some(_)) => false, // sin version conocida no se puede comparar (la app siempre la aporta)
        _ => true,
    };
    if too_old(&l.min_version)
        || env.revocations.is_some_and(|r| {
            too_old(&r.min_version) || env.build_id.is_some_and(|b| r.is_build_blocked(b))
        })
    {
        return LicenseState::VersionTooOld;
    }
    if l.rev_epoch > 0 && env.revocations.is_none_or(|r| r.rev_epoch < l.rev_epoch) {
        return LicenseState::RevocationListStale;
    }
    time
}

/// Evaluacion de extremo a extremo desde el token (firma estricta incluida).
pub fn evaluate_token(token: &str, trust: &TrustStore, env: &EvalEnv<'_>) -> LicenseState {
    let at = env.server_time_hint.unwrap_or(env.now);
    match verify_license(token, trust, at) {
        Ok(l) => evaluate_verified(&l, env),
        Err(e) => state_for_error(&e),
    }
}

/// Traduccion de errores de verificacion a estado.
pub fn state_for_error(e: &VerifyError) -> LicenseState {
    match e {
        VerifyError::UnknownKey(_) | VerifyError::KeyRetired(_) => LicenseState::UnknownKey,
        VerifyError::KeyRevoked(_) => LicenseState::Revoked,
        VerifyError::UnsupportedVersion(_) | VerifyError::UnknownCriticalField(_) => {
            LicenseState::VersionTooOld
        }
        VerifyError::BadSignature
        | VerifyError::Malformed(_)
        | VerifyError::NonCanonical
        | VerifyError::InvalidClaims(_) => LicenseState::BadSignature,
    }
}

/// Limite numerico de un derecho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Capped(u32),
    Unlimited,
}

/// Modelo de cuota que corresponde al derecho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaModel {
    /// 4 videos por dia UTC, regeneracion limitada, sin `high` (servidor autoritativo).
    FreeDaily,
    /// Premium local/MCP: sin topes (DD-12). Los creditos solo existen en la web.
    PremiumLocalUnlimited,
    /// Sin derechos de generacion: solo lectura y edicion.
    None,
}

/// Derechos efectivos que la UI y el `EntitlementGate` pintan; el servidor sigue siendo la autoridad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entitlements {
    pub plan: Plan,
    pub max_effort: Effort,
    pub regen_per_video: Limit,
    pub daily_videos: Limit,
    pub quota_model: QuotaModel,
    /// Puede pedir tickets (requiere red).
    pub generate_online: bool,
    /// Puede generar sin red con el lease (solo premium con suscripcion).
    pub generate_offline: bool,
    /// Abrir, editar, consultar y exportar lo ya generado: nunca se pierde (RE-20).
    pub edit: bool,
}

impl Entitlements {
    pub const fn read_only() -> Self {
        Self {
            plan: Plan::Gratis,
            max_effort: Effort::Medium,
            regen_per_video: Limit::Capped(0),
            daily_videos: Limit::Capped(0),
            quota_model: QuotaModel::None,
            generate_online: false,
            generate_offline: false,
            edit: true,
        }
    }
}

/// Derechos efectivos de `l` en el estado `state`.
pub fn entitlements(l: &License, state: &LicenseState) -> Entitlements {
    let active = match (state, l.plan) {
        (LicenseState::Valid | LicenseState::ExpiringSoon { .. }, _) => true,
        // La gracia de mora conserva los derechos premium; la gracia gratis solo evita cortar el trabajo.
        (LicenseState::InGrace, Plan::Premium) => true,
        _ => false,
    };
    if !active {
        return Entitlements::read_only();
    }
    match l.plan {
        Plan::Gratis => Entitlements {
            plan: Plan::Gratis,
            max_effort: l.esfuerzo_max,
            regen_per_video: l.regen_por_video.map_or(Limit::Capped(0), Limit::Capped),
            daily_videos: l.tope_dia.map_or(Limit::Capped(0), Limit::Capped),
            quota_model: QuotaModel::FreeDaily,
            generate_online: true,
            generate_offline: false,
            edit: true,
        },
        Plan::Premium => Entitlements {
            plan: Plan::Premium,
            max_effort: l.esfuerzo_max,
            regen_per_video: Limit::Unlimited,
            daily_videos: Limit::Unlimited,
            quota_model: QuotaModel::PremiumLocalUnlimited,
            generate_online: true,
            generate_offline: l.lease.as_ref().is_some_and(|x| x.generacion_offline),
            edit: true,
        },
    }
}
