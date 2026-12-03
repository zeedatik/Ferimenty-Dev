//! Licencia FRL1 (docs/18 §9.3, docs/19 LIC-xx) con el bloque `lease` de H-05.
//!
//! La licencia **no concede nada por si sola**: pinta la UI y valida sin red que nada fue alterado; la
//! autoridad en linea es el ticket (FTK1) y, sin red, el `lease` (solo premium con suscripcion pagada).

use crate::error::VerifyError;
use crate::keys::TrustStore;
use crate::time::{Instant, SECS_PER_DAY, SECS_PER_HOUR};
use crate::types::{Effort, Plan, SubjectKind, Version, is_hex32};
use crate::wire::{self, MAGIC_LICENSE};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};

/// Gratis: vida de la licencia (renovacion silenciosa cada 12 h con red).
pub const FREE_LIFETIME_SECS: i64 = 48 * SECS_PER_HOUR;
/// Gratis: gracia sin conexion contada desde `iat` (LIC-07).
pub const FREE_GRACE_FROM_IAT_SECS: i64 = 72 * SECS_PER_HOUR;
/// Tope del lease premium (DD-2).
pub const MAX_LEASE_SECS: i64 = 35 * SECS_PER_DAY;
/// Lease adaptable para cuentas de riesgo (§9.7bis, [D]).
pub const ADAPTIVE_LEASE_SECS: i64 = 7 * SECS_PER_DAY;
/// Pases y dias de referido (sin generacion offline): vida maxima de la licencia, `exp <= iat + 48 h` (PD-6).
pub const PROMO_LEASE_SECS: i64 = 48 * SECS_PER_HOUR;
/// Gracia maxima, UNICA (mora de Stripe): nunca se suma dos veces (H-05).
pub const MAX_GRACE_DAYS: u32 = 3;
/// Aviso de vencimiento (LIC-18).
pub const BANNER_SECS: i64 = 4 * SECS_PER_DAY;
pub const FREE_DAILY_CAP: u32 = crate::quota::FREE_VIDEOS_PER_DAY;
pub const FREE_REGEN_PER_VIDEO: u32 = 6;

/// Fuente que autoriza el lease (H-05: «alcance offline de pases y promociones»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeaseSource {
    Suscripcion,
    Pase,
    Referido,
}

/// Bloque `lease`: autorizacion firmada, vigente y ligada al dispositivo para trabajar sin red.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    /// Fuente autorizante.
    pub fuente: LeaseSource,
    /// Fin del periodo de la fuente SIN gracia (periodo pagado, pase o dias). `exp` deriva de aqui.
    pub fuente_hasta: Instant,
    /// Gracia unica en dias (0..=3). Solo la suscripcion puede tener gracia.
    pub gracia_dias: u32,
    /// `true` si el lease permite generar sin conexion. Provisional: solo `suscripcion` (doc 20, pregunta nueva).
    pub generacion_offline: bool,
    /// Lease corto de 7 dias para cuentas de riesgo.
    pub adaptable: bool,
    /// Ultima version de bundle P1 que abre la llave de lease (`bundle_min` esta en la licencia).
    pub bundle_max: u32,
    /// SHA-256 (hex) de la llave de contenido sellada que se entrega junto a la licencia.
    pub llave_sellada_sha256: String,
    /// SHA-256 (hex) de la clave publica X25519 del dispositivo a la que se sello la llave.
    pub cnf_cifrado: String,
}

/// Carga FRL1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct License {
    pub ver: u32,
    pub iss: String,
    pub sub: String,
    pub sub_tipo: SubjectKind,
    pub jti: String,
    pub kid: String,
    /// SHA-256 (hex) de la clave publica Ed25519 del dispositivo (vinculacion).
    pub cnf: String,
    pub plan: Plan,
    pub esfuerzo_max: Effort,
    /// Union de fuentes premium (`max`), o `null` en gratis (Q-05).
    pub premium_hasta: Option<Instant>,
    /// 1 como invitado o 4 con cuenta, `null` (sin tope) en premium (DD-12).
    pub tope_dia: Option<u32>,
    /// 6 en gratis; `null` en premium (DD-12).
    pub regen_por_video: Option<u32>,
    /// IANA, solo para mostrar la hora local del reinicio UTC (DD-3).
    pub zona: String,
    pub iat: Instant,
    pub exp: Instant,
    pub bundle_min: u32,
    pub rev_epoch: u64,
    pub min_version: String,
    /// Obligatorio en premium, `null` en gratis.
    pub lease: Option<Lease>,
}

pub const LICENSE_FIELDS: &[&str] = &[
    "ver",
    "iss",
    "sub",
    "sub_tipo",
    "jti",
    "kid",
    "cnf",
    "plan",
    "esfuerzo_max",
    "premium_hasta",
    "tope_dia",
    "regen_por_video",
    "zona",
    "iat",
    "exp",
    "bundle_min",
    "rev_epoch",
    "min_version",
    "lease",
    "crit",
];

fn bad(m: impl Into<String>) -> VerifyError {
    VerifyError::InvalidClaims(m.into())
}

impl License {
    /// Reglas estructurales (se aplican al firmar y al verificar).
    pub fn validate(&self) -> Result<(), VerifyError> {
        if self.ver != crate::FORMAT_VERSION {
            return Err(VerifyError::UnsupportedVersion(self.ver.into()));
        }
        if self.iss != crate::ISSUER {
            return Err(bad("iss"));
        }
        if self.sub.is_empty()
            || self.sub.len() > 128
            || self.jti.is_empty()
            || self.jti.len() > 128
        {
            return Err(bad("sub/jti vacios o demasiado largos"));
        }
        if !wire::valid_kid(&self.kid) {
            return Err(bad("kid"));
        }
        if !is_hex32(&self.cnf) {
            return Err(bad("cnf debe ser SHA-256 hex"));
        }
        if self.zona.is_empty() || self.zona.len() > 64 {
            return Err(bad("zona"));
        }
        if Version::parse(&self.min_version).is_none() {
            return Err(bad("min_version"));
        }
        if self.exp <= self.iat {
            return Err(bad("exp <= iat"));
        }
        match self.plan {
            Plan::Gratis => {
                if self.premium_hasta.is_some() || self.lease.is_some() {
                    return Err(bad("gratis no lleva premium_hasta ni lease"));
                }
                if self.esfuerzo_max != Effort::Medium {
                    return Err(bad("gratis: esfuerzo_max medium (Q-03)"));
                }
                // También se pueden verificar licencias de invitado ya emitidas con cuota 4.
                let valid_daily_cap = self.tope_dia
                    == Some(crate::quota::free_daily_cap(self.sub_tipo))
                    || (self.sub_tipo == SubjectKind::Instalacion
                        && self.tope_dia == Some(FREE_DAILY_CAP));
                if !valid_daily_cap || self.regen_por_video != Some(FREE_REGEN_PER_VIDEO) {
                    return Err(bad(
                        "gratis: tope_dia por sujeto y regen_por_video=6 (Q-01, Q-04)",
                    ));
                }
                if self.exp > self.iat + FREE_LIFETIME_SECS {
                    return Err(bad("gratis: exp <= iat + 48 h"));
                }
            }
            Plan::Premium => {
                // §7.5 regla 6: el derecho anonimo no puede ser premium.
                if self.sub_tipo != SubjectKind::Cuenta {
                    return Err(bad("premium exige sub_tipo=cuenta"));
                }
                let hasta = self
                    .premium_hasta
                    .ok_or_else(|| bad("premium exige premium_hasta"))?;
                if hasta <= self.iat {
                    return Err(bad("premium_hasta <= iat"));
                }
                if self.tope_dia.is_some() || self.regen_por_video.is_some() {
                    return Err(bad("premium: sin topes locales (DD-12)"));
                }
                let l = self
                    .lease
                    .as_ref()
                    .ok_or_else(|| bad("premium exige lease"))?;
                self.validate_lease(l)?;
            }
        }
        Ok(())
    }

    fn validate_lease(&self, l: &Lease) -> Result<(), VerifyError> {
        if l.gracia_dias > MAX_GRACE_DAYS {
            return Err(bad("gracia_dias > 3"));
        }
        if l.fuente != LeaseSource::Suscripcion && (l.gracia_dias != 0 || l.generacion_offline) {
            return Err(bad(
                "solo la suscripcion tiene gracia y generacion sin conexion",
            ));
        }
        if !is_hex32(&l.llave_sellada_sha256) || !is_hex32(&l.cnf_cifrado) {
            return Err(bad("lease: huellas SHA-256 hex"));
        }
        if self.bundle_min > l.bundle_max {
            return Err(bad("bundle_min > bundle_max"));
        }
        // H-05: un solo vencimiento derivado de la fuente, una sola gracia, tope de 35 dias.
        let derived = (l.fuente_hasta + i64::from(l.gracia_dias) * SECS_PER_DAY)
            .min(self.iat + MAX_LEASE_SECS);
        let derived = if l.adaptable {
            derived.min(self.iat + ADAPTIVE_LEASE_SECS)
        } else {
            derived
        };
        let derived = if l.fuente != LeaseSource::Suscripcion {
            derived.min(self.iat + PROMO_LEASE_SECS)
        } else {
            derived
        };
        if self.exp > derived {
            return Err(bad(
                "exp excede min(fuente_hasta + gracia, iat + 35 d [, iat + 7 d | iat + 48 h en pase/referido])",
            ));
        }
        // La fuente no puede superar a la union.
        if Some(l.fuente_hasta) > self.premium_hasta {
            return Err(bad("fuente_hasta > premium_hasta"));
        }
        Ok(())
    }
}

/// Firma una licencia (valida antes de firmar).
pub fn seal_license(l: &License, sk: &SigningKey) -> Result<String, VerifyError> {
    l.validate()?;
    wire::seal_doc(MAGIC_LICENSE, l, sk)
}

/// Verifica firma estricta, forma canonica, version, campos criticos y reglas estructurales.
/// `at` es el instante de referencia (solo afecta a claves en retiro).
pub fn verify_license(
    token: &str,
    trust: &TrustStore,
    at: Instant,
) -> Result<License, VerifyError> {
    let map = wire::open_verified(MAGIC_LICENSE, token, trust, at, LICENSE_FIELDS)?;
    let l: License = wire::from_map(map)?;
    l.validate()?;
    Ok(l)
}
