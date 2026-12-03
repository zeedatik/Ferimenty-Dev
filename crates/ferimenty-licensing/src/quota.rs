//! Motor de cuotas (tarea C2): reglas Q-01..Q-12 de docs/18 §7.1 como funcion pura y determinista.
//!
//! `decide(ledger, rights, request, now) -> Decision`. El ledger es una estructura de eventos
//! append-only; todo contador se DERIVA de el (docs/18 §9.6: «un auditor offline recalcula contadores
//! desde el ledger»). El instante `now` es el reloj del SERVIDOR; el dia de cuota es el dia UTC (DD-3).
//!
//! | Regla | Implementacion |
//! |---|---|
//! | Q-01 | gratis: 1 sin cuenta y 4 con cuenta por dia UTC (`Reserve{Dia}`), suma de local, MCP y web |
//! | Q-02 | la unidad se cuenta al EMITIR (`Ledger::record`); `Refund` la repone a su fuente y dia originales, una vez |
//! | Q-03 | `high` solo con `esfuerzo_max = high` (premium) |
//! | Q-04 | gratis: 6 regeneraciones por video y 20 por dia; premium sin tope (nunca se rechaza) |
//! | Q-05 | `Rights` une fuentes premium: `premium_hasta = max(fuentes activas)` |
//! | Q-06 | `videos_extra` tras agotar la cuota del dia, caducan a los 30 dias, nunca con `high` |
//! | Q-07 | creditos web (bajo 1, medio 1.5, alto 2 => medios creditos 2/3/4), tope 40 (80 medios) por periodo, 3/dia en dias de regalo; SOLO en modo `web` |
//! | Q-09 | los derechos se evaluan al instante del ticket; cambiar de plan no devuelve ni quita usos |
//! | Q-12 | premium local/MCP: sin topes; el motor nunca lo rechaza salvo por `Request` malformada o por esfuerzo |
//!
//! Decision [D] fuera del texto de docs/18: en la web, la regeneracion del premium consume creditos
//! como un video del mismo esfuerzo (el coste de computo es del servidor).

use crate::lifecycle::Refund;
use crate::time::{Instant, SECS_PER_DAY, day_index, next_day_start};
use crate::types::{Effort, Mode, ReserveSource, SubjectKind, TicketKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

pub const FREE_VIDEOS_PER_DAY: u32 = 4;
pub const GUEST_VIDEOS_PER_DAY: u32 = 1;

pub const fn free_daily_cap(subject: SubjectKind) -> u32 {
    match subject {
        SubjectKind::Instalacion => GUEST_VIDEOS_PER_DAY,
        SubjectKind::Cuenta => FREE_VIDEOS_PER_DAY,
    }
}

pub const FREE_REGEN_PER_VIDEO: u32 = 6;
pub const FREE_REGEN_PER_DAY: u32 = 20;
pub const EXTRA_VIDEO_TTL_DAYS: i64 = 30;
/// Tope de creditos web por periodo, en medios creditos (40 creditos).
pub const WEB_PERIOD_CAP_HALF: u32 = 80;
/// Creditos por dia en dias de regalo, en medios creditos (3 creditos).
pub const WEB_GIFT_DAY_CAP_HALF: u32 = 6;
/// Anulaciones por fallo del sistema por dia (docs/18 §7.4).
pub const VOIDS_PER_DAY: u32 = 2;

// ---------------------------------------------------------------- derechos

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PremiumSourceKind {
    Suscripcion,
    PaseDia,
    DiasReferido,
    Otro,
}

/// Una fuente de dias premium vigente en `[desde, hasta)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PremiumSource {
    pub kind: PremiumSourceKind,
    pub desde: Instant,
    pub hasta: Instant,
}

/// Periodo de creditos web, en indices de dia UTC, ambos inclusivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebPeriod {
    pub start_day: i64,
    pub end_day: i64,
}

/// Derechos de un sujeto: UNION de fuentes premium (Q-05), no suma.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rights {
    pub sources: Vec<PremiumSource>,
    pub web_period: Option<WebPeriod>,
}

impl Rights {
    pub fn free() -> Self {
        Self::default()
    }

    fn active(&self, now: Instant) -> impl Iterator<Item = &PremiumSource> {
        self.sources
            .iter()
            .filter(move |s| s.desde <= now && now < s.hasta)
    }

    /// `premium_hasta = max(fuentes activas)`; `None` si ninguna esta activa.
    pub fn premium_until_at(&self, now: Instant) -> Option<Instant> {
        self.active(now).map(|s| s.hasta).max()
    }

    pub fn is_premium_at(&self, now: Instant) -> bool {
        self.active(now).next().is_some()
    }

    /// Premium solo por regalo (sin suscripcion activa): aplica el limite de 3 creditos/dia en web.
    pub fn gift_only_at(&self, now: Instant) -> bool {
        self.is_premium_at(now)
            && !self
                .active(now)
                .any(|s| s.kind == PremiumSourceKind::Suscripcion)
    }

    pub fn max_effort_at(&self, now: Instant) -> Effort {
        if self.is_premium_at(now) {
            Effort::High
        } else {
            Effort::Medium
        }
    }
}

// ---------------------------------------------------------------- ledger

/// Concesion de `videos_extra` (free-code, 2 al invitado).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub grant_id: String,
    pub units: u32,
    pub granted_at: Instant,
    pub expires_at: Instant,
}

impl Grant {
    /// `videos_extra` con caducidad a 30 dias (Q-06).
    pub fn videos_extra(grant_id: &str, units: u32, granted_at: Instant) -> Self {
        Self {
            grant_id: grant_id.into(),
            units,
            granted_at,
            expires_at: granted_at + EXTRA_VIDEO_TTL_DAYS * SECS_PER_DAY,
        }
    }
}

/// Unidad reservada por un ticket: fuente, dia original y cantidad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reserve {
    pub source: ReserveSource,
    /// Indice de dia UTC en que se acuno.
    pub day: i64,
    /// Videos/regeneraciones (1) o medios creditos.
    pub units: u32,
    pub grant_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefundCause {
    /// Ticket vencido sin activar.
    Expired,
    /// Anulado por fallo del sistema verificable (cuenta para el tope de 2/dia).
    Voided,
    Admin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LedgerEvent {
    Ticket {
        request_id: String,
        tid: String,
        at: Instant,
        kind: TicketKind,
        parent_tid: Option<String>,
        effort: Effort,
        mode: Mode,
        reserve: Reserve,
    },
    Refund {
        tid: String,
        at: Instant,
        cause: RefundCause,
    },
    Grant(Grant),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LedgerError {
    #[error("request_id repetido")]
    DuplicateRequest,
    #[error("tid repetido")]
    DuplicateTid,
    #[error("concesion repetida")]
    DuplicateGrant,
    #[error("ticket desconocido")]
    UnknownTicket,
    #[error("ya repuesto: una unidad se repone una sola vez")]
    AlreadyRefunded,
}

/// Ledger append-only (en servidor: coleccion `ledger_uso`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Ledger {
    events: Vec<LedgerEvent>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[LedgerEvent] {
        &self.events
    }

    /// Anade un evento validando unicidad e integridad referencial.
    pub fn append(&mut self, ev: LedgerEvent) -> Result<(), LedgerError> {
        match &ev {
            LedgerEvent::Ticket {
                request_id, tid, ..
            } => {
                for e in &self.events {
                    if let LedgerEvent::Ticket {
                        request_id: r,
                        tid: t,
                        ..
                    } = e
                    {
                        if r == request_id {
                            return Err(LedgerError::DuplicateRequest);
                        }
                        if t == tid {
                            return Err(LedgerError::DuplicateTid);
                        }
                    }
                }
            }
            LedgerEvent::Refund { tid, .. } => {
                if !self
                    .events
                    .iter()
                    .any(|e| matches!(e, LedgerEvent::Ticket { tid: t, .. } if t == tid))
                {
                    return Err(LedgerError::UnknownTicket);
                }
                if self
                    .events
                    .iter()
                    .any(|e| matches!(e, LedgerEvent::Refund { tid: t, .. } if t == tid))
                {
                    return Err(LedgerError::AlreadyRefunded);
                }
            }
            LedgerEvent::Grant(g) => {
                if self
                    .events
                    .iter()
                    .any(|e| matches!(e, LedgerEvent::Grant(x) if x.grant_id == g.grant_id))
                {
                    return Err(LedgerError::DuplicateGrant);
                }
            }
        }
        self.events.push(ev);
        Ok(())
    }

    /// Registra el ticket emitido segun la decision (Q-02: se cuenta al emitir).
    pub fn record(
        &mut self,
        req: &Request,
        reserve: Reserve,
        now: Instant,
    ) -> Result<(), LedgerError> {
        self.append(LedgerEvent::Ticket {
            request_id: req.request_id.clone(),
            tid: req.tid.clone(),
            at: now,
            kind: req.kind,
            parent_tid: req.parent_tid.clone(),
            effort: req.effort,
            mode: req.mode,
            reserve,
        })
    }

    /// Registra la reposicion generada por la maquina de estados del ticket.
    pub fn record_refund(
        &mut self,
        tid: &str,
        at: Instant,
        cause: RefundCause,
    ) -> Result<(), LedgerError> {
        self.append(LedgerEvent::Refund {
            tid: tid.into(),
            at,
            cause,
        })
    }

    /// Reposicion tal como la entrega [`crate::lifecycle`]: el ledger ya conoce fuente y dia por `tid`.
    pub fn apply_refund(
        &mut self,
        tid: &str,
        refund: &Refund,
        at: Instant,
        cause: RefundCause,
    ) -> Result<(), LedgerError> {
        let _ = refund; // fuente, periodo y cantidad se derivan del asiento original (nunca del periodo actual)
        self.record_refund(tid, at, cause)
    }

    fn refunded(&self) -> BTreeSet<&str> {
        self.events
            .iter()
            .filter_map(|e| match e {
                LedgerEvent::Refund { tid, .. } => Some(tid.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Tickets no repuestos: (kind, parent, reserve).
    fn live(&self) -> Vec<(&str, TicketKind, Option<&str>, &Reserve)> {
        let refunded = self.refunded();
        self.events
            .iter()
            .filter_map(|e| match e {
                LedgerEvent::Ticket {
                    tid,
                    kind,
                    parent_tid,
                    reserve,
                    ..
                } if !refunded.contains(tid.as_str()) => {
                    Some((tid.as_str(), *kind, parent_tid.as_deref(), reserve))
                }
                _ => None,
            })
            .collect()
    }

    fn grants(&self) -> impl Iterator<Item = &Grant> {
        self.events.iter().filter_map(|e| match e {
            LedgerEvent::Grant(g) => Some(g),
            _ => None,
        })
    }

    /// Anulaciones por fallo del sistema ya registradas en el dia UTC de `now`.
    pub fn voids_on_day(&self, now: Instant) -> u32 {
        let d = day_index(now);
        self.events
            .iter()
            .filter(|e| matches!(e, LedgerEvent::Refund { at, cause: RefundCause::Voided, .. } if day_index(*at) == d))
            .count() as u32
    }

    /// `true` si aun cabe una anulacion por fallo del sistema hoy (tope de 2/dia).
    pub fn can_void(&self, now: Instant) -> bool {
        self.voids_on_day(now) < VOIDS_PER_DAY
    }
}

// ---------------------------------------------------------------- decision

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// Idempotencia (`client_request_id`): repetirla devuelve la misma reserva sin descontar.
    pub request_id: String,
    /// Id con el que se emitira el ticket.
    pub tid: String,
    pub kind: TicketKind,
    pub parent_tid: Option<String>,
    pub effort: Effort,
    pub mode: Mode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum DenyReason {
    /// Q-03: el esfuerzo pedido supera `esfuerzo_max`.
    EffortNotAllowed,
    /// Q-01/Q-06: sin videos del dia ni `videos_extra`.
    DailyVideoLimit { retry_at: Instant },
    /// Q-04: 6 por video.
    RegenPerVideoLimit,
    /// Q-04: 20 por dia.
    RegenPerDayLimit { retry_at: Instant },
    /// La regeneracion gratis exige un ticket de video vigente del mismo sujeto.
    UnknownParent,
    /// Q-07 (solo web).
    WebCreditsExhausted { retry_at: Instant },
    /// Premium web sin periodo de creditos definido por el servidor.
    MissingWebPeriod,
    /// `regen` sin `parent_tid` o `video` con `parent_tid`.
    BadRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Decision {
    Allow { reserve: Reserve, replayed: bool },
    Deny(DenyReason),
}

/// Decide sin efectos: el llamante registra con [`Ledger::record`] si procede.
pub fn decide(ledger: &Ledger, rights: &Rights, req: &Request, now: Instant) -> Decision {
    decide_for(ledger, SubjectKind::Cuenta, rights, req, now)
}

/// `subject` se obtiene de la identidad validada por el servidor.
pub fn decide_for(
    ledger: &Ledger,
    subject: SubjectKind,
    rights: &Rights,
    req: &Request,
    now: Instant,
) -> Decision {
    // Idempotencia: la misma peticion devuelve la misma reserva (no descuenta otra vez).
    for e in ledger.events() {
        if let LedgerEvent::Ticket {
            request_id,
            reserve,
            ..
        } = e
            && *request_id == req.request_id
        {
            return Decision::Allow {
                reserve: reserve.clone(),
                replayed: true,
            };
        }
    }
    if req.kind != TicketKind::Regen && req.parent_tid.is_some()
        || req.kind == TicketKind::Regen && req.parent_tid.is_none()
    {
        return Decision::Deny(DenyReason::BadRequest);
    }
    if req.effort > rights.max_effort_at(now) {
        return Decision::Deny(DenyReason::EffortNotAllowed);
    }
    let day = day_index(now);
    let allow = |source, units, grant_id| Decision::Allow {
        reserve: Reserve {
            source,
            day,
            units,
            grant_id,
        },
        replayed: false,
    };

    if rights.is_premium_at(now) {
        if req.mode != Mode::Web {
            // Q-12 / DD-12: sin topes en local ni MCP.
            return allow(ReserveSource::Libre, 0, None);
        }
        return web_credits(ledger, rights, req, now)
            .unwrap_or_else(|| allow(ReserveSource::Credito, req.effort.credit_cost_half(), None));
    }

    let live = ledger.live();
    match req.kind {
        TicketKind::Regen => {
            let parent = req.parent_tid.as_deref().unwrap_or_default();
            if !live
                .iter()
                .any(|(tid, k, _, _)| *tid == parent && *k == TicketKind::Video)
            {
                return Decision::Deny(DenyReason::UnknownParent);
            }
            let per_video = live
                .iter()
                .filter(|(_, k, p, _)| *k == TicketKind::Regen && *p == Some(parent))
                .count() as u32;
            if per_video >= FREE_REGEN_PER_VIDEO {
                return Decision::Deny(DenyReason::RegenPerVideoLimit);
            }
            let per_day = live
                .iter()
                .filter(|(_, k, _, r)| *k == TicketKind::Regen && r.day == day)
                .count() as u32;
            if per_day >= FREE_REGEN_PER_DAY {
                return Decision::Deny(DenyReason::RegenPerDayLimit {
                    retry_at: next_day_start(now),
                });
            }
            allow(ReserveSource::Regen, 1, None)
        }
        TicketKind::Video => {
            let used_today = live
                .iter()
                .filter(|(_, k, _, r)| {
                    *k == TicketKind::Video && r.source == ReserveSource::Dia && r.day == day
                })
                .count() as u32;
            if used_today < free_daily_cap(subject) {
                return allow(ReserveSource::Dia, 1, None);
            }
            // Q-06: extras solo tras agotar el dia, vigentes y nunca con `high`.
            if req.effort != Effort::High {
                let mut best: Option<&Grant> = None;
                for g in ledger
                    .grants()
                    .filter(|g| g.granted_at <= now && now < g.expires_at)
                {
                    let consumed = live
                        .iter()
                        .filter(|(_, _, _, r)| {
                            r.source == ReserveSource::Extra
                                && r.grant_id.as_deref() == Some(g.grant_id.as_str())
                        })
                        .count() as u32;
                    let better = best
                        .is_none_or(|b| (g.expires_at, &g.grant_id) < (b.expires_at, &b.grant_id));
                    if consumed < g.units && better {
                        best = Some(g);
                    }
                }
                if let Some(g) = best {
                    return allow(ReserveSource::Extra, 1, Some(g.grant_id.clone()));
                }
            }
            Decision::Deny(DenyReason::DailyVideoLimit {
                retry_at: next_day_start(now),
            })
        }
    }
}

/// `Some(Deny)` si los creditos web no alcanzan; `None` si alcanzan.
fn web_credits(ledger: &Ledger, rights: &Rights, req: &Request, now: Instant) -> Option<Decision> {
    let cost = req.effort.credit_cost_half();
    let day = day_index(now);
    let live = ledger.live();
    let used_in = |lo: i64, hi: i64| -> u32 {
        live.iter()
            .filter(|(_, _, _, r)| r.source == ReserveSource::Credito && (lo..=hi).contains(&r.day))
            .map(|(_, _, _, r)| r.units)
            .sum()
    };
    if rights.gift_only_at(now) {
        if used_in(day, day) + cost > WEB_GIFT_DAY_CAP_HALF {
            return Some(Decision::Deny(DenyReason::WebCreditsExhausted {
                retry_at: next_day_start(now),
            }));
        }
        return None;
    }
    match rights.web_period {
        Some(p) if (p.start_day..=p.end_day).contains(&day) => {
            if used_in(p.start_day, p.end_day) + cost > WEB_PERIOD_CAP_HALF {
                return Some(Decision::Deny(DenyReason::WebCreditsExhausted {
                    retry_at: (p.end_day + 1) * SECS_PER_DAY,
                }));
            }
            None
        }
        _ => Some(Decision::Deny(DenyReason::MissingWebPeriod)),
    }
}

/// Resumen derivado del ledger para pintar la UI (solo presentacion, nunca decide).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub videos_today: u32,
    pub videos_left_today: u32,
    pub extra_left: u32,
    pub regen_today: u32,
    /// Hora del proximo reinicio (00:00 UTC).
    pub resets_at: Instant,
}

pub fn usage(ledger: &Ledger, now: Instant) -> Usage {
    usage_for(ledger, SubjectKind::Cuenta, now)
}

pub fn usage_for(ledger: &Ledger, subject: SubjectKind, now: Instant) -> Usage {
    let day = day_index(now);
    let live = ledger.live();
    let videos_today = live
        .iter()
        .filter(|(_, k, _, r)| {
            *k == TicketKind::Video && r.source == ReserveSource::Dia && r.day == day
        })
        .count() as u32;
    let extra_left = ledger
        .grants()
        .filter(|g| g.granted_at <= now && now < g.expires_at)
        .map(|g| {
            let consumed = live
                .iter()
                .filter(|(_, _, _, r)| {
                    r.source == ReserveSource::Extra
                        && r.grant_id.as_deref() == Some(g.grant_id.as_str())
                })
                .count() as u32;
            g.units.saturating_sub(consumed)
        })
        .sum();
    let regen_today = live
        .iter()
        .filter(|(_, k, _, r)| *k == TicketKind::Regen && r.day == day)
        .count() as u32;
    Usage {
        videos_today,
        videos_left_today: free_daily_cap(subject).saturating_sub(videos_today),
        extra_left,
        regen_today,
        resets_at: next_day_start(now),
    }
}

#[cfg(test)]
mod subject_tests {
    use super::*;

    #[test]
    fn same_ledger_allows_one_guest_video_or_four_registered_videos() {
        let now = 1_795_176_000;
        for (subject, cap) in [(SubjectKind::Instalacion, 1), (SubjectKind::Cuenta, 4)] {
            let mut ledger = Ledger::new();
            let rights = Rights::free();
            for i in 0..cap {
                let req = video(i);
                let Decision::Allow { reserve, .. } =
                    decide_for(&ledger, subject, &rights, &req, now)
                else {
                    panic!("no reservó la unidad {i}");
                };
                ledger.record(&req, reserve, now).unwrap();
            }
            assert_eq!(usage_for(&ledger, subject, now).videos_left_today, 0);
            assert!(matches!(
                decide_for(&ledger, subject, &rights, &video(cap), now),
                Decision::Deny(DenyReason::DailyVideoLimit { .. })
            ));
            assert_eq!(
                usage_for(&ledger, subject, next_day_start(now)).videos_left_today,
                cap
            );
        }
    }

    fn video(i: u32) -> Request {
        Request {
            request_id: format!("request-{i}"),
            tid: format!("ticket-{i}"),
            kind: TicketKind::Video,
            parent_tid: None,
            effort: Effort::Low,
            mode: Mode::Local,
        }
    }
}
