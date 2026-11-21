//! Ticket FTK1 y recibo de activacion FTA1 (docs/18 §7.4 y §9.4, docs/20 H-03 y H-04).
//!
//! H-03: dos vencimientos. `activar_hasta` (antes de activar) va firmado en FTK1; `cerrar_hasta`
//! (despues de activar) va firmado en el recibo FTA1. Un ticket vale para UN proyecto y UN dispositivo.

use crate::error::VerifyError;
use crate::keys::TrustStore;
use crate::time::{Instant, SECS_PER_HOUR, parse_day};
use crate::types::{Effort, Mode, ReserveSource, SubjectKind, TicketKind, Version, is_hex32};
use crate::wire::{self, MAGIC_ACTIVATION, MAGIC_TICKET};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};

/// Plazo provisional para activar (CA-4, recomendacion de docs/20 H-03): 15 min.
pub const ACTIVATE_WINDOW_SECS: i64 = 15 * 60;
/// Maximo admitido para `activar_hasta - emitido` (TTL historico de 6 h de docs/18 §7.4).
pub const MAX_ACTIVATE_WINDOW_SECS: i64 = 6 * SECS_PER_HOUR;
/// Plazo provisional para cerrar desde la activacion (CA-4): 12 h.
pub const CLOSE_WINDOW_SECS: i64 = 12 * SECS_PER_HOUR;

/// Reserva acunada al emitir (se devuelve a esta fuente y periodo, como maximo una vez).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reserva {
    pub fuente: ReserveSource,
    /// Dia UTC `YYYY-MM-DD` en que se acuno la unidad.
    pub periodo: String,
    /// Unidades (videos, regeneraciones o medios creditos).
    pub cantidad: u32,
    /// Concesion de `videos_extra` de origen (solo `extra`).
    pub grant_id: Option<String>,
}

/// Carga FTK1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub ver: u32,
    pub iss: String,
    pub kid: String,
    /// Id unico del ticket (el `jti` de docs/20: anti-replay y un solo consumo).
    pub tid: String,
    pub sub: String,
    pub sub_tipo: SubjectKind,
    /// Dispositivo (SHA-256 hex de su clave Ed25519): el ticket no es transferible.
    pub did: String,
    pub tipo: TicketKind,
    pub esfuerzo: Effort,
    pub modo: Mode,
    /// Hash opaco del proyecto (un ticket = un proyecto/video).
    pub proyecto_ref: String,
    /// Obligatorio en `regen`: ticket de video del que cuelga.
    pub parent_tid: Option<String>,
    /// Aleatorio del cliente (>= 32 hex): ata la emision a la peticion.
    pub nonce: String,
    pub idx_ledger: u64,
    pub emitido: Instant,
    pub activar_hasta: Instant,
    pub min_version: String,
    pub rev_epoch: u64,
    pub reserva: Reserva,
}

pub const TICKET_FIELDS: &[&str] = &[
    "ver",
    "iss",
    "kid",
    "tid",
    "sub",
    "sub_tipo",
    "did",
    "tipo",
    "esfuerzo",
    "modo",
    "proyecto_ref",
    "parent_tid",
    "nonce",
    "idx_ledger",
    "emitido",
    "activar_hasta",
    "min_version",
    "rev_epoch",
    "reserva",
    "crit",
];

fn bad(m: impl Into<String>) -> VerifyError {
    VerifyError::InvalidClaims(m.into())
}

impl Ticket {
    pub fn validate(&self) -> Result<(), VerifyError> {
        if self.ver != crate::FORMAT_VERSION {
            return Err(VerifyError::UnsupportedVersion(self.ver.into()));
        }
        if self.iss != crate::ISSUER || !wire::valid_kid(&self.kid) {
            return Err(bad("iss/kid"));
        }
        for (n, v) in [("tid", &self.tid), ("sub", &self.sub)] {
            if v.is_empty() || v.len() > 128 {
                return Err(bad(format!("{n} vacio o demasiado largo")));
            }
        }
        if !is_hex32(&self.did) || !is_hex32(&self.proyecto_ref) {
            return Err(bad("did/proyecto_ref deben ser SHA-256 hex"));
        }
        if self.nonce.len() < 32
            || self.nonce.len() > 128
            || !self
                .nonce
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(bad("nonce: >= 32 hex"));
        }
        if Version::parse(&self.min_version).is_none() {
            return Err(bad("min_version"));
        }
        match (self.tipo, &self.parent_tid) {
            (TicketKind::Regen, None) => return Err(bad("regen exige parent_tid")),
            (TicketKind::Video, Some(_)) => return Err(bad("video no lleva parent_tid")),
            (TicketKind::Regen, Some(p)) if p.is_empty() || *p == self.tid => {
                return Err(bad("parent_tid invalido"));
            }
            _ => {}
        }
        if self.activar_hasta <= self.emitido
            || self.activar_hasta - self.emitido > MAX_ACTIVATE_WINDOW_SECS
        {
            return Err(bad("activar_hasta fuera de (emitido, emitido + 6 h]"));
        }
        let r = &self.reserva;
        if parse_day(&r.periodo).is_none() {
            return Err(bad("reserva.periodo no es YYYY-MM-DD"));
        }
        let ok = match r.fuente {
            ReserveSource::Libre => r.cantidad == 0 && r.grant_id.is_none(),
            ReserveSource::Dia => {
                self.tipo == TicketKind::Video && r.cantidad == 1 && r.grant_id.is_none()
            }
            ReserveSource::Extra => {
                self.tipo == TicketKind::Video
                    && r.cantidad == 1
                    && r.grant_id.is_some()
                    && self.esfuerzo != Effort::High // Q-06
            }
            ReserveSource::Regen => {
                self.tipo == TicketKind::Regen && r.cantidad == 1 && r.grant_id.is_none()
            }
            ReserveSource::Credito => {
                self.modo == Mode::Web
                    && r.cantidad == self.esfuerzo.credit_cost_half()
                    && r.grant_id.is_none()
            }
        };
        if !ok {
            return Err(bad("reserva incoherente con tipo/esfuerzo/modo"));
        }
        Ok(())
    }
}

/// Recibo de activacion FTA1: fija el plazo de cierre (H-03) y la operacion que consumio el ticket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activation {
    pub ver: u32,
    pub iss: String,
    pub kid: String,
    pub tid: String,
    pub did: String,
    /// Identificador de la operacion autenticada: reintentarla devuelve el mismo recibo sin otro consumo.
    pub op_id: String,
    pub activado_en: Instant,
    pub cerrar_hasta: Instant,
}

pub const ACTIVATION_FIELDS: &[&str] = &[
    "ver",
    "iss",
    "kid",
    "tid",
    "did",
    "op_id",
    "activado_en",
    "cerrar_hasta",
    "crit",
];

impl Activation {
    pub fn validate(&self) -> Result<(), VerifyError> {
        if self.ver != crate::FORMAT_VERSION
            || self.iss != crate::ISSUER
            || !wire::valid_kid(&self.kid)
        {
            return Err(bad("ver/iss/kid"));
        }
        if self.tid.is_empty() || self.op_id.is_empty() || !is_hex32(&self.did) {
            return Err(bad("tid/op_id/did"));
        }
        if self.cerrar_hasta <= self.activado_en
            || self.cerrar_hasta - self.activado_en > CLOSE_WINDOW_SECS
        {
            return Err(bad("cerrar_hasta fuera de (activado_en, +12 h]"));
        }
        Ok(())
    }
}

pub fn seal_ticket(t: &Ticket, sk: &SigningKey) -> Result<String, VerifyError> {
    t.validate()?;
    wire::seal_doc(MAGIC_TICKET, t, sk)
}

pub fn verify_ticket(token: &str, trust: &TrustStore, at: Instant) -> Result<Ticket, VerifyError> {
    let map = wire::open_verified(MAGIC_TICKET, token, trust, at, TICKET_FIELDS)?;
    let t: Ticket = wire::from_map(map)?;
    t.validate()?;
    Ok(t)
}

pub fn seal_activation(a: &Activation, sk: &SigningKey) -> Result<String, VerifyError> {
    a.validate()?;
    wire::seal_doc(MAGIC_ACTIVATION, a, sk)
}

pub fn verify_activation(
    token: &str,
    trust: &TrustStore,
    at: Instant,
) -> Result<Activation, VerifyError> {
    let map = wire::open_verified(MAGIC_ACTIVATION, token, trust, at, ACTIVATION_FIELDS)?;
    let a: Activation = wire::from_map(map)?;
    a.validate()?;
    Ok(a)
}
