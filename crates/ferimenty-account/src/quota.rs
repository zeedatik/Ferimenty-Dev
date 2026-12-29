//! Cuota local de videos (DD-1) sobre el motor `ferimenty_licensing::quota`: 1 al día sin cuenta, 4 con cuenta,
//! premium sin tope en local y MCP. El día de cuota es UTC y la hora es la estimada del servidor.
//!
//! Los límites solo se aplican con una licencia FIRMADA y vigente que los marque; sin ella (sin conexión, sin
//! llaves de confianza, vencida) no se aplica nada y la app sigue usable. Esta cuota local es una barrera de
//! cortesía y de información: la autoridad real será el ticket emitido por el servidor (tarea pendiente).

use crate::state::Video3d;
use ferimenty_licensing::eval::{EvalEnv, LicenseState, evaluate_verified};
use ferimenty_licensing::license::{LeaseSource, License};
use ferimenty_licensing::quota::{
    Decision, DenyReason, FREE_VIDEOS_PER_DAY, GUEST_VIDEOS_PER_DAY, Ledger, LedgerEvent,
    PremiumSource, PremiumSourceKind, Request, Reserve, Rights, decide_for,
};
use ferimenty_licensing::time::{Instant, day_index, next_day_start};
use ferimenty_licensing::types::{Effort, Mode, Plan, SubjectKind, TicketKind};
use std::collections::{BTreeMap, BTreeSet};

/// Qué derechos y límites rigen ahora.
#[derive(Debug, Clone)]
pub struct Entitlement {
    /// `true` si hay una licencia firmada vigente: solo entonces se rechazan videos.
    pub enforce: bool,
    pub plan: Plan,
    pub subject: SubjectKind,
    /// Videos por día; `None` = sin tope (premium).
    pub limit: Option<u32>,
    rights: Rights,
}

/// Límite nominal por estado cuando no hay licencia aplicable: se muestra, no se aplica.
pub fn nominal_limit(linked: bool) -> u32 {
    if linked {
        FREE_VIDEOS_PER_DAY
    } else {
        GUEST_VIDEOS_PER_DAY
    }
}

/// Estados en que una licencia firmada sigue marcando límites. `ClockTampered` cuenta: un reloj movido no debe
/// levantar el límite. Vencida, revocada o ilegible = sin licencia vigente.
pub fn state_enforces(state: &LicenseState) -> bool {
    matches!(
        state,
        LicenseState::Valid
            | LicenseState::ExpiringSoon { .. }
            | LicenseState::InGrace
            | LicenseState::ClockTampered
    )
}

pub fn rights_of(l: &License, now: Instant) -> Rights {
    match (l.plan, l.premium_hasta) {
        (Plan::Premium, Some(hasta)) => Rights {
            sources: vec![PremiumSource {
                kind: match l.lease.as_ref().map(|x| x.fuente) {
                    Some(LeaseSource::Pase) => PremiumSourceKind::PaseDia,
                    Some(LeaseSource::Referido) => PremiumSourceKind::DiasReferido,
                    _ => PremiumSourceKind::Suscripcion,
                },
                desde: l.iat.min(now),
                hasta,
            }],
            web_period: None,
        },
        _ => Rights::free(),
    }
}

/// Evalúa la licencia (si la hay) y devuelve los derechos efectivos. `linked` solo sirve para el límite
/// nominal cuando no hay licencia aplicable.
pub fn entitlement(
    license: Option<&License>,
    now: Instant,
    last_seen: Option<Instant>,
    linked: bool,
) -> Entitlement {
    let Some(l) = license else {
        return none(linked);
    };
    let state = evaluate_verified(
        l,
        &EvalEnv {
            now,
            server_time_hint: None,
            last_seen_time: last_seen,
            app_version: Some(env!("CARGO_PKG_VERSION")),
            build_id: None,
            revocations: None,
        },
    );
    if !state_enforces(&state) {
        return none(linked);
    }
    Entitlement {
        enforce: true,
        plan: l.plan,
        subject: l.sub_tipo,
        limit: match l.plan {
            Plan::Premium => None,
            Plan::Gratis => l.tope_dia,
        },
        rights: rights_of(l, now),
    }
}

fn none(linked: bool) -> Entitlement {
    Entitlement {
        enforce: false,
        plan: Plan::Gratis,
        subject: if linked {
            SubjectKind::Cuenta
        } else {
            SubjectKind::Instalacion
        },
        limit: Some(nominal_limit(linked)),
        rights: Rights::free(),
    }
}

/// Videos nuevos ya contados en el día UTC de `now` (no repuestos).
pub fn used_today(ledger: &Ledger, now: Instant) -> u32 {
    let refunded: BTreeSet<&str> = ledger
        .events()
        .iter()
        .filter_map(|e| match e {
            LedgerEvent::Refund { tid, .. } => Some(tid.as_str()),
            _ => None,
        })
        .collect();
    ledger
        .events()
        .iter()
        .filter(|e| {
            matches!(e, LedgerEvent::Ticket { tid, kind: TicketKind::Video, reserve, .. }
                if reserve.day == day_index(now) && !refunded.contains(tid.as_str()))
        })
        .count() as u32
}

/// Medianoche UTC siguiente.
pub fn resets_at(now: Instant) -> Instant {
    next_day_start(now)
}

pub struct Denied {
    pub retry_at: Instant,
}

/// Videos con 3D por día UTC sin premium (con o sin cuenta, y también sin licencia).
pub const FREE_3D_PER_DAY: u32 = 1;

/// Premium para el 3D: licencia firmada vigente y del plan premium. Un reloj manipulado (`ClockTampered`)
/// sigue marcando límites de videos, pero aquí NO concede premium: moverlo no puede alargar un derecho.
pub fn premium_now(license: Option<&License>, now: Instant, last_seen: Option<Instant>) -> bool {
    license.is_some_and(|l| {
        let state = evaluate_verified(
            l,
            &EvalEnv {
                now,
                server_time_hint: None,
                last_seen_time: last_seen,
                app_version: Some(env!("CARGO_PKG_VERSION")),
                build_id: None,
                revocations: None,
            },
        );
        l.plan == Plan::Premium && state_enforces(&state) && state != LicenseState::ClockTampered
    })
}

/// Videos 3D gratis contados en el día UTC de `now`.
pub fn used_3d(videos: &BTreeMap<String, Video3d>, now: Instant) -> u32 {
    videos
        .values()
        .filter(|v| !v.premium && v.dia == day_index(now))
        .count() as u32
}

/// ¿Puede `project` producir un video con 3D sin gastar un cupo nuevo?
pub fn holds_3d(
    videos: &BTreeMap<String, Video3d>,
    premium: bool,
    project: &str,
    now: Instant,
) -> bool {
    videos
        .get(project)
        .is_some_and(|v| v.hecho || (v.dia == day_index(now) && (premium || !v.premium)))
}

pub fn reserve_3d(
    videos: &mut BTreeMap<String, Video3d>,
    premium: bool,
    project: &str,
    now: Instant,
) -> Result<(), Denied> {
    if holds_3d(videos, premium, project, now) {
        return Ok(());
    }
    // Las reservas sin video de días anteriores ya no valen.
    videos.retain(|_, v| v.hecho || v.dia >= day_index(now));
    if !premium && used_3d(videos, now) >= FREE_3D_PER_DAY {
        return Err(Denied {
            retry_at: next_day_start(now),
        });
    }
    videos.insert(
        project.to_owned(),
        Video3d {
            dia: day_index(now),
            hecho: false,
            premium,
        },
    );
    Ok(())
}

pub fn finish_3d(
    videos: &mut BTreeMap<String, Video3d>,
    project: &str,
    now: Instant,
    produced: bool,
) {
    if produced {
        videos
            .entry(project.to_owned())
            .or_insert(Video3d {
                dia: day_index(now),
                hecho: false,
                premium: false,
            })
            .hecho = true;
    } else if videos.get(project).is_some_and(|v| !v.hecho) {
        videos.remove(project);
    }
}

/// Reserva un video para `project` (idempotente: el mismo proyecto no vuelve a contar). Con `enforce` falso
/// se anota si cabe y, si no cabe, se deja pasar sin anotar.
pub fn reserve_video(
    ledger: &mut Ledger,
    ent: &Entitlement,
    project: &str,
    now: Instant,
) -> Result<(), Denied> {
    let req = Request {
        request_id: format!("video:{project}"),
        tid: format!("local-{project}"),
        kind: TicketKind::Video,
        parent_tid: None,
        effort: Effort::Medium,
        mode: Mode::Local,
    };
    match decide_for(ledger, ent.subject, &ent.rights, &req, now) {
        Decision::Allow { reserve, replayed } => {
            if !replayed {
                record(ledger, &req, reserve, now);
            }
            Ok(())
        }
        Decision::Deny(reason) => {
            if !ent.enforce {
                return Ok(());
            }
            Err(Denied {
                retry_at: match reason {
                    DenyReason::DailyVideoLimit { retry_at } => retry_at,
                    _ => next_day_start(now),
                },
            })
        }
    }
}

fn record(ledger: &mut Ledger, req: &Request, reserve: Reserve, now: Instant) {
    // Los identificadores son únicos por proyecto; un duplicado solo puede ser una carrera ya contada.
    let _ = ledger.record(req, reserve, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Instant = 1_795_176_000;

    fn guest() -> Entitlement {
        Entitlement {
            enforce: true,
            plan: Plan::Gratis,
            subject: SubjectKind::Instalacion,
            limit: Some(1),
            rights: Rights::free(),
        }
    }

    fn account() -> Entitlement {
        Entitlement {
            subject: SubjectKind::Cuenta,
            limit: Some(4),
            ..guest()
        }
    }

    fn premium() -> Entitlement {
        Entitlement {
            plan: Plan::Premium,
            subject: SubjectKind::Cuenta,
            limit: None,
            rights: Rights {
                sources: vec![PremiumSource {
                    kind: PremiumSourceKind::Suscripcion,
                    desde: NOW - 10,
                    hasta: NOW + 30 * 86_400,
                }],
                web_period: None,
            },
            ..guest()
        }
    }

    #[test]
    fn guest_gets_one_video_a_day_and_the_same_project_does_not_count_twice() {
        let mut l = Ledger::new();
        assert!(reserve_video(&mut l, &guest(), "a", NOW).is_ok());
        assert!(reserve_video(&mut l, &guest(), "a", NOW + 5).is_ok());
        assert_eq!(used_today(&l, NOW), 1);
        let denied = reserve_video(&mut l, &guest(), "b", NOW + 10).unwrap_err();
        assert_eq!(denied.retry_at, next_day_start(NOW));
    }

    #[test]
    fn account_gets_four_and_the_day_resets_at_utc_midnight() {
        let mut l = Ledger::new();
        for p in ["a", "b", "c", "d"] {
            assert!(reserve_video(&mut l, &account(), p, NOW).is_ok());
        }
        assert!(reserve_video(&mut l, &account(), "e", NOW).is_err());
        let tomorrow = next_day_start(NOW);
        assert!(reserve_video(&mut l, &account(), "e", tomorrow - 1).is_err());
        assert!(reserve_video(&mut l, &account(), "e", tomorrow).is_ok());
        assert_eq!(used_today(&l, tomorrow), 1);
    }

    #[test]
    fn premium_has_no_cap() {
        let mut l = Ledger::new();
        for n in 0..25 {
            assert!(reserve_video(&mut l, &premium(), &format!("p{n}"), NOW).is_ok());
        }
        assert_eq!(used_today(&l, NOW), 25);
    }

    #[test]
    fn without_a_valid_license_nothing_is_rejected() {
        let mut l = Ledger::new();
        let ent = none(false);
        assert!(!ent.enforce);
        for n in 0..5 {
            assert!(reserve_video(&mut l, &ent, &format!("p{n}"), NOW).is_ok());
        }
        // Se anota hasta donde cabe, para que el contador sea honesto al volver la conexión.
        assert_eq!(used_today(&l, NOW), 1);
    }
}
