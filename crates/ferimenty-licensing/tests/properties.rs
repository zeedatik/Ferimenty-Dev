//! Propiedades (proptest): codificacion canonica, firma, evaluacion monotona, un solo consumo por
//! ticket y limites del motor de cuotas.

mod common;

use common::*;
use ferimenty_licensing::canon;
use ferimenty_licensing::eval::{EvalEnv, LicenseState, evaluate_license, evaluate_verified};
use ferimenty_licensing::license::{License, seal_license, verify_license};
use ferimenty_licensing::lifecycle::{TicketRecord, TicketState};
use ferimenty_licensing::quota::*;
use ferimenty_licensing::ticket::{seal_ticket, verify_ticket};
use ferimenty_licensing::time::{day_index, next_day_start};
use ferimenty_licensing::types::{Effort, Mode, ReserveSource, TicketKind};
use proptest::prelude::*;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- canon

fn arb_json() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (-9_007_199_254_740_991_i64..=9_007_199_254_740_991_i64)
            .prop_map(|n| Value::Number(n.into())),
        ".{0,12}".prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 48, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
            prop::collection::vec((".{0,6}", inner), 0..5)
                .prop_map(|kv| Value::Object(kv.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

proptest! {
    #[test]
    fn canonical_is_deterministic_and_round_trips(v in arb_json()) {
        let a = canon::to_vec(&v).unwrap();
        let b = canon::to_vec(&v.clone()).unwrap();
        prop_assert_eq!(&a, &b);
        let back = canon::from_canonical(&a).unwrap();
        prop_assert_eq!(&back, &v);
        prop_assert_eq!(canon::to_vec(&back).unwrap(), a);
    }

    #[test]
    fn canonical_never_has_insignificant_whitespace(v in arb_json()) {
        let s = canon::to_string(&v).unwrap();
        // Quitando los textos, no quedan espacios, saltos ni tabuladores.
        let mut in_str = false; let mut esc = false;
        for c in s.chars() {
            if in_str { if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { in_str = false } }
            else if c == '"' { in_str = true }
            else { prop_assert!(!c.is_whitespace()); }
        }
    }
}

// ---------------------------------------------------------------- firma

fn arb_free() -> impl Strategy<Value = License> {
    (
        0_i64..4_000_000_000,
        1_i64..=48 * 3600,
        "[a-z0-9-]{1,20}",
        0_u64..50,
        0_u32..5,
    )
        .prop_map(|(iat, life, jti, epoch, bundle)| {
            let mut l = free_license("svc-2026-11", iat);
            l.exp = iat + life;
            l.jti = jti;
            l.rev_epoch = epoch;
            l.bundle_min = bundle;
            l
        })
}

fn arb_premium() -> impl Strategy<Value = License> {
    (
        1_700_000_000_i64..2_500_000_000,
        1_i64..800,
        0_u32..=3,
        any::<bool>(),
    )
        .prop_map(|(iat, days, grace, adaptive)| {
            let hasta = iat + days * DAY;
            let mut l = premium_license("svc-2026-11", iat, hasta);
            let lease = l.lease.as_mut().unwrap();
            lease.gracia_dias = grace;
            lease.adaptable = adaptive;
            let mut exp = (hasta + i64::from(grace) * DAY).min(iat + 35 * DAY);
            if adaptive {
                exp = exp.min(iat + 7 * DAY);
            }
            l.exp = exp;
            l
        })
}

proptest! {
    #[test]
    fn sign_verify_round_trip(l in prop_oneof![arb_free(), arb_premium()]) {
        let tok = seal_license(&l, &test_sk("svc-2026-11")).unwrap();
        prop_assert_eq!(verify_license(&tok, &trust(), l.iat).unwrap(), l.clone());
        // determinista: Ed25519 + canonico => mismo token
        prop_assert_eq!(seal_license(&l, &test_sk("svc-2026-11")).unwrap(), tok);
    }

    #[test]
    fn any_single_byte_flip_in_payload_breaks_verification(l in arb_free(), idx in 0usize..4000, bit in 0u8..8) {
        let tok = seal_license(&l, &test_sk("svc-2026-11")).unwrap();
        let mut parts: Vec<String> = tok.split('.').map(String::from).collect();
        use base64::Engine;
        let mut p = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(&parts[2]).unwrap();
        let i = idx % p.len();
        p[i] ^= 1 << bit;
        parts[2] = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&p);
        prop_assert!(verify_license(&parts.join("."), &trust(), l.iat).is_err());
    }
}

// ---------------------------------------------------------------- evaluacion

proptest! {
    /// Con reloj honesto (last_seen = instante previo) el rango temporal nunca baja.
    #[test]
    fn evaluation_is_monotonic_in_time(l in prop_oneof![arb_free(), arb_premium()], a in 0_i64..60 * DAY, b in 0_i64..60 * DAY) {
        let (t1, t2) = (l.iat + a.min(b), l.iat + a.max(b));
        let s1 = evaluate_license(&l, t1, None, Some(t1));
        let s2 = evaluate_license(&l, t2, None, Some(t1));
        prop_assert!(s1.time_rank().is_some() && s2.time_rank().is_some());
        prop_assert!(s1.time_rank() <= s2.time_rank(), "{s1:?} -> {s2:?}");
        if let (LicenseState::ExpiringSoon { days_left: d1 }, LicenseState::ExpiringSoon { days_left: d2 }) = (s1, s2) {
            prop_assert!(d2 <= d1);
        }
    }

    /// Un retroceso de mas de 5 min respecto al maximo visto siempre se detecta; nunca extiende.
    #[test]
    fn clock_rollback_is_never_valid(l in prop_oneof![arb_free(), arb_premium()], t in 0_i64..40 * DAY, back in 301_i64..30 * DAY) {
        let seen = l.iat + t;
        prop_assert_eq!(evaluate_license(&l, seen - back, None, Some(seen)), LicenseState::ClockTampered);
        prop_assert_eq!(evaluate_license(&l, seen - back, Some(seen), None), LicenseState::ClockTampered);
    }

    /// Un reloj local atrasado nunca mejora el estado respecto al del servidor.
    #[test]
    fn local_clock_cannot_beat_server_time(l in arb_premium(), t in 0_i64..40 * DAY, skew in -30 * DAY..30 * DAY) {
        let server = l.iat + t;
        let local = server + skew;
        let with_hint = evaluate_license(&l, local, Some(server), None);
        let honest = evaluate_license(&l, server, Some(server), None);
        if skew >= -300 {
            prop_assert_eq!(with_hint, honest);
        } else {
            prop_assert_eq!(with_hint, LicenseState::ClockTampered);
        }
    }

    /// Una licencia revocada es siempre `Revoked`, sin importar el tiempo.
    #[test]
    fn revoked_wins_over_time(l in prop_oneof![arb_free(), arb_premium()], t in 0_i64..80 * DAY) {
        let mut r = ferimenty_licensing::revocation::RevocationList::new("svc-2026-11", 1, 0);
        r.jtis = vec![l.jti.clone()];
        let env = EvalEnv { now: l.iat + t, server_time_hint: None, last_seen_time: None, app_version: Some("0.1.0"), build_id: None, revocations: Some(&r) };
        let s = evaluate_verified(&l, &env);
        prop_assert!(s == LicenseState::Revoked || s == LicenseState::RevocationListStale);
        if l.rev_epoch <= 1 { prop_assert_eq!(s, LicenseState::Revoked); }
    }
}

// ---------------------------------------------------------------- ticket

#[derive(Debug, Clone)]
enum Op {
    Activate(u8, bool),
    Complete(u8, bool),
    Void(bool, bool),
    Tick,
}

fn arb_ops() -> impl Strategy<Value = Vec<(Op, i64)>> {
    prop::collection::vec(
        (
            prop_oneof![
                (0u8..3, any::<bool>()).prop_map(|(o, d)| Op::Activate(o, d)),
                (0u8..3, any::<bool>()).prop_map(|(o, d)| Op::Complete(o, d)),
                (any::<bool>(), any::<bool>()).prop_map(|(v, d)| Op::Void(v, d)),
                Just(Op::Tick),
            ],
            0_i64..20_000,
        ),
        1..24,
    )
}

proptest! {
    /// Un solo consumo y una sola reposicion, pase lo que pase.
    #[test]
    fn ticket_is_consumed_once_and_refunded_at_most_once(ops in arb_ops()) {
        let t = ticket("svc-2026-11", T0);
        let mut rec = TicketRecord::new(&t);
        let (a, b) = (did("device-A"), did("device-B"));
        let mut now = T0;
        let (mut applied_activations, mut refunds, mut voided) = (0, 0, false);
        let mut ever_activated = false;
        for (op, dt) in ops {
            now += dt;
            let dev = |good: bool| if good { a.clone() } else { b.clone() };
            let res = match op {
                Op::Activate(o, g) => rec.activate(&format!("op{o}"), &dev(g), now),
                Op::Complete(o, g) => rec.complete(&format!("op{o}"), &dev(g), now),
                Op::Void(v, g) => rec.void(v, &dev(g), now),
                Op::Tick => { if rec.tick(now).is_some() { refunds += 1; } continue; }
            };
            match res {
                Ok(o) => {
                    if matches!(op, Op::Activate(..)) && !o.replayed { applied_activations += 1; ever_activated = true; }
                    if matches!(o.state, TicketState::Voided { .. }) { voided = true; }
                    if o.refund.is_some() { refunds += 1; }
                }
                Err(ferimenty_licensing::lifecycle::TicketError::Expired { refund: Some(_) }) => refunds += 1,
                Err(_) => {}
            }
        }
        prop_assert!(applied_activations <= 1);
        prop_assert!(refunds <= 1);
        // Reposicion y consumo son excluyentes salvo la anulacion verificada.
        if refunds == 1 && ever_activated { prop_assert!(voided); }
        if ever_activated && !voided { prop_assert_eq!(refunds, 0); }
    }

    #[test]
    fn ticket_round_trips(emitido in 0_i64..4_000_000_000) {
        let t = ticket("svc-2026-11", emitido);
        let tok = seal_ticket(&t, &test_sk("svc-2026-11")).unwrap();
        prop_assert_eq!(verify_ticket(&tok, &trust(), emitido).unwrap(), t);
    }
}

// ---------------------------------------------------------------- cuotas

#[derive(Debug, Clone)]
struct Step {
    dt: i64,
    kind: TicketKind,
    parent: usize,
    effort: Effort,
    mode: Mode,
    refund: Option<usize>,
    grant: Option<u32>,
}

fn arb_steps() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(
        (
            0_i64..30_000,
            prop_oneof![3 => Just(TicketKind::Video), 2 => Just(TicketKind::Regen)],
            0usize..8,
            prop_oneof![Just(Effort::Low), Just(Effort::Medium), Just(Effort::High)],
            prop_oneof![Just(Mode::Local), Just(Mode::Mcp), Just(Mode::Web)],
            prop::option::weighted(0.15, 0usize..64),
            prop::option::weighted(0.05, 1u32..4),
        )
            .prop_map(|(dt, kind, parent, effort, mode, refund, grant)| Step {
                dt,
                kind,
                parent,
                effort,
                mode,
                refund,
                grant,
            }),
        1..120,
    )
}

struct Issued {
    tid: String,
    kind: TicketKind,
    parent: Option<String>,
    reserve: Reserve,
    refunded: bool,
}

fn run(rights: &Rights, steps: &[Step]) -> (Ledger, Vec<Issued>, Vec<Grant>) {
    let mut ledger = Ledger::new();
    let mut issued: Vec<Issued> = vec![];
    let mut grants = vec![];
    let mut now = T0;
    for (i, s) in steps.iter().enumerate() {
        now += s.dt;
        if let Some(units) = s.grant {
            let g = Grant::videos_extra(&format!("g{i}"), units, now);
            ledger.append(LedgerEvent::Grant(g.clone())).unwrap();
            grants.push(g);
        }
        if let Some(r) = s.refund
            && !issued.is_empty()
        {
            let idx = r % issued.len();
            if !issued[idx].refunded {
                ledger
                    .record_refund(&issued[idx].tid, now, RefundCause::Expired)
                    .unwrap();
                issued[idx].refunded = true;
            }
        }
        let videos: Vec<&Issued> = issued
            .iter()
            .filter(|x| x.kind == TicketKind::Video)
            .collect();
        let parent = match s.kind {
            TicketKind::Regen if !videos.is_empty() => {
                Some(videos[s.parent % videos.len()].tid.clone())
            }
            TicketKind::Regen => Some("tid-missing".to_string()),
            TicketKind::Video => None,
        };
        let req = Request {
            request_id: format!("r{i}"),
            tid: format!("t{i}"),
            kind: s.kind,
            parent_tid: parent.clone(),
            effort: s.effort,
            mode: s.mode,
        };
        let d1 = decide(&ledger, rights, &req, now);
        assert_eq!(
            d1,
            decide(&ledger, rights, &req, now),
            "decide debe ser determinista"
        );
        if let Decision::Allow { reserve, replayed } = d1 {
            assert!(!replayed);
            ledger.record(&req, reserve.clone(), now).unwrap();
            issued.push(Issued {
                tid: req.tid.clone(),
                kind: s.kind,
                parent,
                reserve: reserve.clone(),
                refunded: false,
            });
            // idempotencia: repetir no descuenta
            match decide(&ledger, rights, &req, now) {
                Decision::Allow {
                    reserve: r2,
                    replayed: true,
                } => assert_eq!(r2, reserve),
                other => panic!("se esperaba replay, hubo {other:?}"),
            }
        }
    }
    (ledger, issued, grants)
}

fn check_free_invariants(issued: &[Issued], grants: &[Grant]) {
    let live: Vec<&Issued> = issued.iter().filter(|x| !x.refunded).collect();
    let mut per_day: BTreeMap<i64, u32> = BTreeMap::new();
    let mut regen_day: BTreeMap<i64, u32> = BTreeMap::new();
    let mut regen_video: BTreeMap<&str, u32> = BTreeMap::new();
    let mut extra: BTreeMap<&str, u32> = BTreeMap::new();
    for x in &live {
        match x.reserve.source {
            ReserveSource::Dia => *per_day.entry(x.reserve.day).or_default() += 1,
            ReserveSource::Regen => {
                *regen_day.entry(x.reserve.day).or_default() += 1;
                *regen_video.entry(x.parent.as_deref().unwrap()).or_default() += 1;
            }
            ReserveSource::Extra => {
                *extra
                    .entry(x.reserve.grant_id.as_deref().unwrap())
                    .or_default() += 1
            }
            _ => {}
        }
    }
    assert!(
        per_day.values().all(|&n| n <= FREE_VIDEOS_PER_DAY),
        "mas de 4 videos/dia: {per_day:?}"
    );
    assert!(regen_day.values().all(|&n| n <= FREE_REGEN_PER_DAY));
    assert!(regen_video.values().all(|&n| n <= FREE_REGEN_PER_VIDEO));
    for g in grants {
        assert!(
            extra.get(g.grant_id.as_str()).copied().unwrap_or(0) <= g.units,
            "extras por encima de la concesion"
        );
    }
    // Todo extra se emitio con el dia agotado y concesion vigente (se ve en el ledger completo).
    for x in issued
        .iter()
        .filter(|x| x.reserve.source == ReserveSource::Extra)
    {
        let g = grants
            .iter()
            .find(|g| Some(g.grant_id.as_str()) == x.reserve.grant_id.as_deref())
            .unwrap();
        assert!(
            day_index(g.granted_at) <= x.reserve.day && x.reserve.day <= day_index(g.expires_at)
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// Gratis: la cuota nunca concede mas de lo permitido (Q-01, Q-03, Q-04, Q-06), con reposiciones.
    #[test]
    fn free_quota_never_over_grants(steps in arb_steps()) {
        let (ledger, issued, grants) = run(&Rights::free(), &steps);
        check_free_invariants(&issued, &grants);
        prop_assert!(issued.iter().all(|x| x.reserve.source != ReserveSource::Libre && x.reserve.source != ReserveSource::Credito));
        // gratis nunca obtiene high (se vio en la decision: ningun Allow con high)
        for (i, s) in steps.iter().enumerate() {
            let tid = format!("t{i}");
            if issued.iter().any(|x| x.tid == tid) { prop_assert!(s.effort != Effort::High); }
        }
        // el resumen derivado coincide con el recuento independiente
        let now = T0 + steps.iter().map(|s| s.dt).sum::<i64>();
        let u = usage(&ledger, now);
        let today = issued.iter().filter(|x| !x.refunded && x.reserve.source == ReserveSource::Dia && x.reserve.day == day_index(now)).count() as u32;
        prop_assert_eq!(u.videos_today, today);
        prop_assert_eq!(u.resets_at, next_day_start(now));
    }

    /// Premium: local y MCP nunca se rechazan por cuota (Q-12); en web los creditos respetan el tope.
    #[test]
    fn premium_never_limited_locally_and_web_credits_capped(steps in arb_steps(), gift in any::<bool>()) {
        let d0 = day_index(T0);
        let kind = if gift { PremiumSourceKind::PaseDia } else { PremiumSourceKind::Suscripcion };
        let rights = Rights {
            sources: vec![PremiumSource { kind, desde: T0 - DAY, hasta: T0 + 400 * DAY }],
            web_period: Some(WebPeriod { start_day: d0 - 1, end_day: d0 + 399 }),
        };
        let (_, issued, _) = run(&rights, &steps);
        // local/mcp: toda peticion bien formada se concedio, Libre y sin unidades
        let mut now = T0;
        let mut ledger = Ledger::new();
        for (i, s) in steps.iter().enumerate() {
            now += s.dt;
            if s.mode == Mode::Web { continue; }
            let parent = (s.kind == TicketKind::Regen).then(|| "tid-x".to_string());
            let req = Request { request_id: format!("p{i}"), tid: format!("pt{i}"), kind: s.kind, parent_tid: parent, effort: s.effort, mode: s.mode };
            match decide(&ledger, &rights, &req, now) {
                Decision::Allow { reserve, .. } => { prop_assert_eq!(reserve.source, ReserveSource::Libre); prop_assert_eq!(reserve.units, 0); ledger.record(&req, reserve, now).unwrap(); }
                other => prop_assert!(false, "premium local rechazado: {other:?}"),
            }
        }
        // web: creditos por dia (regalo) o por periodo
        let mut per_day: BTreeMap<i64, u32> = BTreeMap::new();
        let mut total = 0;
        for x in issued.iter().filter(|x| !x.refunded && x.reserve.source == ReserveSource::Credito) {
            *per_day.entry(x.reserve.day).or_default() += x.reserve.units;
            total += x.reserve.units;
        }
        if gift { prop_assert!(per_day.values().all(|&u| u <= WEB_GIFT_DAY_CAP_HALF)); }
        else { prop_assert!(total <= WEB_PERIOD_CAP_HALF); }
        prop_assert!(issued.iter().all(|x| x.reserve.source == ReserveSource::Libre || x.reserve.source == ReserveSource::Credito));
    }

    /// Q-05: la union nunca es la suma; premium_hasta es el maximo de las activas.
    #[test]
    fn premium_union_is_max(starts in prop::collection::vec((0_i64..20, 1_i64..30), 1..6), probe in 0_i64..60) {
        let sources: Vec<PremiumSource> = starts.iter().map(|(s, len)| PremiumSource { kind: PremiumSourceKind::PaseDia, desde: T0 + s * DAY, hasta: T0 + (s + len) * DAY }).collect();
        let r = Rights { sources: sources.clone(), web_period: None };
        let now = T0 + probe * DAY;
        let want = sources.iter().filter(|s| s.desde <= now && now < s.hasta).map(|s| s.hasta).max();
        prop_assert_eq!(r.premium_until_at(now), want);
        prop_assert_eq!(r.is_premium_at(now), want.is_some());
    }
}
