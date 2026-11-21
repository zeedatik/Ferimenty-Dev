//! Ciclo de vida del ticket como maquina de estados pura (docs/18 §7.4, docs/20 H-03 y H-04).
//!
//! ```text
//! Issued --activate--> Consumed --complete--> Completed
//!   |                     |  \--void (fallo verificable)--> Voided   (devuelve la unidad, una vez)
//!   |                     \--now > cerrar_hasta--> Expired{after_activation:true}  (cuenta como usado)
//!   \--now > activar_hasta--> Expired{after_activation:false}                      (devuelve la unidad)
//! ```
//!
//! - Un solo consumo: solo la PRIMERA operacion de activacion transita; otra operacion sobre un ticket
//!   ya activado se rechaza (`AlreadyConsumed`); reintentar LA MISMA `op_id` devuelve el mismo
//!   resultado sin transicion ni descuento (`replayed = true`).
//! - La reposicion (`Refund`) sale a lo sumo una vez y lleva la fuente y el periodo originales: cruzar
//!   las 00:00 UTC o vencer la concesion nunca transfiere saldo al periodo actual.
//! - Vencimiento evaluado de forma perezosa con `now` explicito; los limites son inclusivos
//!   (`now == activar_hasta` aun activa).

use crate::ticket::{CLOSE_WINDOW_SECS, Reserva, Ticket};
use crate::time::Instant;
use crate::types::ReserveSource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

/// Unidad que vuelve al ledger, en su fuente y periodo originales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refund {
    pub fuente: ReserveSource,
    pub periodo: String,
    pub cantidad: u32,
    pub grant_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TicketState {
    Issued,
    Consumed {
        activated_at: Instant,
        close_by: Instant,
        op_id: String,
    },
    Completed {
        at: Instant,
        op_id: String,
    },
    Voided {
        at: Instant,
    },
    Expired {
        at: Instant,
        after_activation: bool,
    },
}

impl TicketState {
    pub fn is_terminal(&self) -> bool {
        !matches!(self, TicketState::Issued | TicketState::Consumed { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TicketError {
    #[error("el ticket pertenece a otro dispositivo")]
    WrongDevice,
    #[error("el ticket ya fue consumido por otra operacion")]
    AlreadyConsumed,
    #[error("el ticket expiro")]
    Expired { refund: Option<Refund> },
    #[error("el ticket no esta activado")]
    NotActivated,
    #[error("el ticket ya se cerro con otra operacion")]
    AlreadyClosed,
    #[error("estado terminal: {0}")]
    Terminal(&'static str),
    #[error("la anulacion exige un fallo del sistema verificable")]
    NotVerifiable,
}

/// Resultado de una operacion aceptada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// `true` si fue un reintento de la misma operacion: sin transicion ni descuento.
    pub replayed: bool,
    pub refund: Option<Refund>,
    pub state: TicketState,
}

/// Registro del servidor para un ticket emitido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketRecord {
    pub tid: String,
    pub did: String,
    pub activar_hasta: Instant,
    pub reserva: Reserva,
    pub state: TicketState,
    refunded: bool,
}

impl TicketRecord {
    pub fn new(t: &Ticket) -> Self {
        Self {
            tid: t.tid.clone(),
            did: t.did.clone(),
            activar_hasta: t.activar_hasta,
            reserva: t.reserva.clone(),
            state: TicketState::Issued,
            refunded: false,
        }
    }

    fn take_refund(&mut self) -> Option<Refund> {
        if self.refunded
            || self.reserva.fuente == ReserveSource::Libre
            || self.reserva.cantidad == 0
        {
            return None;
        }
        self.refunded = true;
        Some(Refund {
            fuente: self.reserva.fuente,
            periodo: self.reserva.periodo.clone(),
            cantidad: self.reserva.cantidad,
            grant_id: self.reserva.grant_id.clone(),
        })
    }

    /// Aplica el vencimiento si corresponde. Devuelve la reposicion generada (solo sin activar).
    /// Es idempotente: una segunda llamada no repone otra vez.
    pub fn tick(&mut self, now: Instant) -> Option<Refund> {
        match self.state.clone() {
            TicketState::Issued if now > self.activar_hasta => {
                self.state = TicketState::Expired {
                    at: now,
                    after_activation: false,
                };
                self.take_refund()
            }
            TicketState::Consumed { close_by, .. } if now > close_by => {
                // Ya se descifro contenido: cuenta como usado, sin reposicion.
                self.state = TicketState::Expired {
                    at: now,
                    after_activation: true,
                };
                None
            }
            _ => None,
        }
    }

    /// Activa (consume) el ticket. `op_id` identifica la operacion autenticada.
    pub fn activate(
        &mut self,
        op_id: &str,
        did: &str,
        now: Instant,
    ) -> Result<Outcome, TicketError> {
        if did != self.did {
            return Err(TicketError::WrongDevice);
        }
        let refund = self.tick(now);
        match &self.state {
            TicketState::Issued => {
                self.state = TicketState::Consumed {
                    activated_at: now,
                    close_by: now + CLOSE_WINDOW_SECS,
                    op_id: op_id.to_string(),
                };
                Ok(Outcome {
                    replayed: false,
                    refund: None,
                    state: self.state.clone(),
                })
            }
            TicketState::Consumed { op_id: first, .. } if first == op_id => Ok(Outcome {
                replayed: true,
                refund: None,
                state: self.state.clone(),
            }),
            TicketState::Consumed { .. } => Err(TicketError::AlreadyConsumed),
            TicketState::Expired { .. } => Err(TicketError::Expired { refund }),
            TicketState::Completed { .. } | TicketState::Voided { .. } => {
                Err(TicketError::AlreadyConsumed)
            }
        }
    }

    /// Cierra el ticket (`completar`). Reintentar la misma `op_id` tras el cierre es un reintento valido.
    pub fn complete(
        &mut self,
        op_id: &str,
        did: &str,
        now: Instant,
    ) -> Result<Outcome, TicketError> {
        if did != self.did {
            return Err(TicketError::WrongDevice);
        }
        let refund = self.tick(now);
        match &self.state {
            TicketState::Consumed { .. } => {
                self.state = TicketState::Completed {
                    at: now,
                    op_id: op_id.to_string(),
                };
                Ok(Outcome {
                    replayed: false,
                    refund: None,
                    state: self.state.clone(),
                })
            }
            TicketState::Completed { op_id: first, .. } if first == op_id => Ok(Outcome {
                replayed: true,
                refund: None,
                state: self.state.clone(),
            }),
            TicketState::Completed { .. } => Err(TicketError::AlreadyClosed),
            TicketState::Issued => Err(TicketError::NotActivated),
            TicketState::Voided { .. } => Err(TicketError::Terminal("anulado")),
            TicketState::Expired { .. } => Err(TicketError::Expired { refund }),
        }
    }

    /// Anula por fallo del sistema. `verified` debe ser `true` solo con diagnostico verificable
    /// (firma del modulo de captura/ensamblado con el `tid`). El tope de 2 por dia es del ledger.
    pub fn void(
        &mut self,
        verified: bool,
        did: &str,
        now: Instant,
    ) -> Result<Outcome, TicketError> {
        if did != self.did {
            return Err(TicketError::WrongDevice);
        }
        let refund = self.tick(now);
        match &self.state {
            TicketState::Consumed { .. } => {
                if !verified {
                    return Err(TicketError::NotVerifiable);
                }
                self.state = TicketState::Voided { at: now };
                let refund = self.take_refund();
                Ok(Outcome {
                    replayed: false,
                    refund,
                    state: self.state.clone(),
                })
            }
            TicketState::Voided { .. } => Ok(Outcome {
                replayed: true,
                refund: None,
                state: self.state.clone(),
            }),
            TicketState::Issued => Err(TicketError::NotActivated),
            TicketState::Completed { .. } => Err(TicketError::Terminal("completado")),
            TicketState::Expired { .. } => Err(TicketError::Expired { refund }),
        }
    }
}

/// Error de repeticion detectada.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("repeticion: {0} ya fue visto")]
pub struct Replay(pub String);

/// Guardia anti-replay en memoria para `tid`/`nonce`/`jti`: recuerda cada clave hasta `retain_until`.
#[derive(Debug, Clone, Default)]
pub struct ReplayGuard {
    seen: BTreeMap<String, Instant>,
}

impl ReplayGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra `key`; falla si ya estaba registrada y vigente en `now`.
    pub fn check_and_insert(
        &mut self,
        key: &str,
        retain_until: Instant,
        now: Instant,
    ) -> Result<(), Replay> {
        if let Some(&until) = self.seen.get(key)
            && until >= now
        {
            return Err(Replay(key.to_string()));
        }
        self.seen.insert(key.to_string(), retain_until);
        Ok(())
    }

    /// Descarta las claves ya vencidas.
    pub fn purge(&mut self, now: Instant) {
        self.seen.retain(|_, &mut until| until >= now);
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}
