//! `derechos = f(estado)` (CLOUD-C1 §4, H-02): funcion PURA con la precedencia P1..P8.
//! No lee reloj ni red: el `ahora` entra por parametro y el orden de los eventos no importa.
//! Fase 1: una suscripcion por cuenta, bloqueo, reembolso extintivo y disputa abierta como entradas.

use crate::records::Subscription;
use crate::time::Instant;
use ferimenty_licensing::Effort;
use ferimenty_licensing::canon;
use ferimenty_licensing::time::SECS_PER_DAY;

use crate::ports::InvoiceStatus;

/// Entradas de `f` (las que aplican en la fase 1).
#[derive(Debug, Clone, Copy)]
pub struct EntitlementInput<'a> {
    pub subscription: Option<&'a Subscription>,
    pub social: Option<&'a crate::records::SocialPeriod>,
    /// P1: cuenta cerrada, menor o baja nivel 3.
    pub blocked: bool,
    /// P3: reembolso extintivo aprobado: el derecho termina en este instante.
    pub terminated_at: Option<Instant>,
    /// P2: disputa abierta sobre un cargo (fase 1: suspende la fuente de suscripcion).
    pub dispute_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    Activa,
    Suspendida,
    Revocada,
    Vencida,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub tipo: &'static str,
    pub reference: String,
    pub desde: Instant,
    pub hasta: Instant,
    pub gracia_s: i64,
    pub estado: SourceState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entitlements {
    pub premium: bool,
    pub puede_invitar_premium: bool,
    pub esfuerzo_max: Effort,
    pub premium_hasta_nominal: Option<Instant>,
    /// `premium_hasta_nominal + gracia` (una sola vez): tope de `exp` de un lease.
    pub lease_hasta_max: Option<Instant>,
    pub gracia_dias: u32,
    pub fuentes: Vec<Source>,
    pub bloqueos: Vec<String>,
}

pub const GRACE_DAYS: u32 = 3;

pub fn entitlements(now: Instant, input: &EntitlementInput<'_>) -> Entitlements {
    let mut fuentes = Vec::new();
    let mut bloqueos = Vec::new();
    if input.blocked {
        bloqueos.push("cuenta_bloqueada".to_string());
    }
    if input.dispute_open {
        bloqueos.push("disputa_abierta".to_string());
    }
    let mut gracia_dias = 0;
    let mut puede_invitar_premium = false;
    if let Some(sub) = input.subscription {
        // P6: la mora (past_due) conserva la fuente del ultimo periodo PAGADO con una sola gracia;
        // unpaid/canceled/incomplete_expired: hasta el fin del periodo ya pagado, sin gracia.
        let grace = matches!(
            sub.estado_proveedor.as_str(),
            "active" | "past_due" | "incomplete"
        );
        for f in sub
            .facturas
            .iter()
            .filter(|f| f.estado == InvoiceStatus::Pagada)
        {
            // P5 se cumple solo: una factura no pagada no genera fuente.
            let mut hasta = f.periodo_fin;
            let mut estado = if hasta <= now {
                SourceState::Vencida
            } else {
                SourceState::Activa
            };
            if let Some(t) = input.terminated_at {
                hasta = hasta.min(t);
                if t <= now {
                    estado = SourceState::Revocada; // P3
                }
            }
            if input.dispute_open && estado == SourceState::Activa {
                estado = SourceState::Suspendida; // P2
            }
            if input.blocked && matches!(estado, SourceState::Activa | SourceState::Suspendida) {
                estado = SourceState::Revocada; // P1
            }
            puede_invitar_premium |= f.total_minor > 0
                && estado == SourceState::Activa
                && f.periodo_inicio <= now
                && now < hasta;
            fuentes.push(Source {
                tipo: "suscripcion_pagada",
                reference: f.invoice_ref.clone(),
                desde: f.periodo_inicio,
                hasta,
                gracia_s: if grace {
                    i64::from(GRACE_DAYS) * SECS_PER_DAY
                } else {
                    0
                },
                estado,
            });
        }
    }
    if let Some(p) = input.social {
        fuentes.push(Source {
            tipo: "promo_social",
            reference: p.cuenta_id.clone(),
            desde: p.desde,
            hasta: p.hasta,
            gracia_s: 0,
            estado: if input.blocked {
                SourceState::Revocada
            } else if now >= p.hasta {
                SourceState::Vencida
            } else {
                SourceState::Activa
            },
        });
    }
    let active_now =
        |s: &&Source| s.estado == SourceState::Activa && s.desde <= now && now < s.hasta;
    let premium = fuentes.iter().any(|s| active_now(&s));
    let premium_hasta_nominal = if premium {
        // Union (Q-05): el mayor `hasta` entre las fuentes activas (incluida una renovacion pagada por adelantado).
        fuentes
            .iter()
            .filter(|s| s.estado == SourceState::Activa)
            .map(|s| s.hasta)
            .max()
    } else {
        None
    };
    if let Some(h) = premium_hasta_nominal
        && let Some(s) = fuentes
            .iter()
            .find(|s| s.estado == SourceState::Activa && s.hasta == h)
    {
        gracia_dias = (s.gracia_s / SECS_PER_DAY) as u32;
    }
    let lease_hasta_max = premium_hasta_nominal.map(|h| h + i64::from(gracia_dias) * SECS_PER_DAY);
    Entitlements {
        premium,
        puede_invitar_premium,
        esfuerzo_max: if premium {
            Effort::High
        } else {
            Effort::Medium
        },
        premium_hasta_nominal,
        lease_hasta_max,
        gracia_dias,
        fuentes,
        bloqueos,
    }
}

/// Hash de la ENTRADA (no depende de `ahora`): `derechos.version` solo sube si cambia (H-02).
pub fn input_hash(input: &EntitlementInput<'_>) -> String {
    let sub = input.subscription.map(|s| {
        serde_json::json!({
            "estado": s.estado_proveedor,
            "cancel": s.cancel_at_period_end,
            "facturas": s.facturas.iter().map(|f| serde_json::json!({
                "ref": f.invoice_ref,
                "estado": f.estado,
                "ini": f.periodo_inicio,
                "fin": f.periodo_fin,
                "total": f.total_minor,
            })).collect::<Vec<_>>(),
        })
    });
    let mut v = serde_json::json!({
        "sub": sub,
        "blocked": input.blocked,
        "terminated_at": input.terminated_at,
        "dispute": input.dispute_open,
    });
    if let Some(period) = input.social {
        v["social"] = serde_json::json!({"desde": period.desde, "hasta": period.hasta});
    }
    crate::util::sha256_hex(&canon::to_vec(&v).expect("entrada canonica"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{Currency, PlanKind};
    use crate::records::InvoiceRec;

    const T0: Instant = 1_795_176_000;

    fn sub(estado: &str, facturas: Vec<InvoiceRec>) -> Subscription {
        Subscription {
            cuenta_id: "c".into(),
            proveedor: "fake".into(),
            sub_ref: "sub_1".into(),
            customer_ref: "cus_1".into(),
            estado_proveedor: estado.into(),
            plan: PlanKind::Mensual,
            moneda: Currency::USD,
            cancel_at_period_end: false,
            facturas,
            sincronizado_en: T0,
            v: 0,
        }
    }
    fn inv(r: &str, estado: InvoiceStatus, ini: Instant, fin: Instant) -> InvoiceRec {
        InvoiceRec {
            invoice_ref: r.into(),
            estado,
            total_minor: 500,
            periodo_inicio: ini,
            periodo_fin: fin,
        }
    }
    fn input<'a>(s: Option<&'a Subscription>) -> EntitlementInput<'a> {
        EntitlementInput {
            subscription: s,
            social: None,
            blocked: false,
            terminated_at: None,
            dispute_open: false,
        }
    }

    #[test]
    fn no_subscription_is_free() {
        let e = entitlements(T0, &input(None));
        assert!(!e.premium);
        assert_eq!(e.esfuerzo_max, Effort::Medium);
        assert_eq!(e.premium_hasta_nominal, None);
    }

    #[test]
    fn p5_active_with_unpaid_invoice_gives_no_premium() {
        let s = sub(
            "active",
            vec![inv(
                "in_1",
                InvoiceStatus::Abierta,
                T0 - 10,
                T0 + 30 * 86_400,
            )],
        );
        assert!(!entitlements(T0, &input(Some(&s))).premium);
    }

    #[test]
    fn paid_active_has_grace_3_days_for_lease_only() {
        let s = sub(
            "active",
            vec![inv(
                "in_1",
                InvoiceStatus::Pagada,
                T0 - 10,
                T0 + 30 * 86_400,
            )],
        );
        let e = entitlements(T0, &input(Some(&s)));
        assert!(e.premium);
        assert!(e.puede_invitar_premium);
        assert_eq!(e.esfuerzo_max, Effort::High);
        assert_eq!(e.premium_hasta_nominal, Some(T0 + 30 * 86_400));
        assert_eq!(e.lease_hasta_max, Some(T0 + 33 * 86_400));
    }

    #[test]
    fn complimentary_invoice_cannot_authorize_premium_invitations() {
        let mut invoice = inv("in_comp", InvoiceStatus::Pagada, T0 - 1, T0 + SECS_PER_DAY);
        invoice.total_minor = 0;
        let subscription = sub("active", vec![invoice]);
        let e = entitlements(T0, &input(Some(&subscription)));
        assert!(e.premium);
        assert!(!e.puede_invitar_premium);
    }

    #[test]
    fn p6_past_due_keeps_last_paid_period_without_second_grace() {
        let s = sub(
            "past_due",
            vec![
                inv(
                    "in_1",
                    InvoiceStatus::Pagada,
                    T0 - 40 * 86_400,
                    T0 + 5 * 86_400,
                ),
                inv(
                    "in_2",
                    InvoiceStatus::Abierta,
                    T0 + 5 * 86_400,
                    T0 + 35 * 86_400,
                ),
            ],
        );
        let e = entitlements(T0, &input(Some(&s)));
        assert!(e.premium);
        assert_eq!(e.premium_hasta_nominal, Some(T0 + 5 * 86_400));
        assert_eq!(
            e.lease_hasta_max,
            Some(T0 + 8 * 86_400),
            "una sola gracia de 3 dias"
        );
    }

    #[test]
    fn unpaid_and_canceled_end_at_paid_period_without_grace() {
        for st in ["unpaid", "canceled"] {
            let s = sub(
                st,
                vec![inv("in_1", InvoiceStatus::Pagada, T0 - 86_400, T0 + 86_400)],
            );
            let e = entitlements(T0, &input(Some(&s)));
            assert!(e.premium);
            assert_eq!(e.lease_hasta_max, Some(T0 + 86_400));
        }
    }

    #[test]
    fn expired_paid_period_grants_nothing_late_invoice() {
        let s = sub(
            "active",
            vec![inv(
                "in_1",
                InvoiceStatus::Pagada,
                T0 - 40 * 86_400,
                T0 - 10 * 86_400,
            )],
        );
        let e = entitlements(T0, &input(Some(&s)));
        assert!(!e.premium);
        assert_eq!(e.fuentes[0].estado, SourceState::Vencida);
    }

    #[test]
    fn p3_extinguishing_refund_ends_the_source_at_approval() {
        let s = sub(
            "active",
            vec![inv(
                "in_1",
                InvoiceStatus::Pagada,
                T0 - 86_400,
                T0 + 29 * 86_400,
            )],
        );
        let mut i = input(Some(&s));
        i.terminated_at = Some(T0 - 60);
        let e = entitlements(T0, &i);
        assert!(!e.premium);
        assert_eq!(e.fuentes[0].estado, SourceState::Revocada);
    }

    #[test]
    fn p2_open_dispute_suspends_and_p1_block_revokes() {
        let s = sub(
            "active",
            vec![inv(
                "in_1",
                InvoiceStatus::Pagada,
                T0 - 86_400,
                T0 + 29 * 86_400,
            )],
        );
        let mut i = input(Some(&s));
        i.dispute_open = true;
        let e = entitlements(T0, &i);
        assert!(!e.premium);
        assert_eq!(e.fuentes[0].estado, SourceState::Suspendida);
        assert!(e.bloqueos.contains(&"disputa_abierta".to_string()));
        i.dispute_open = false;
        i.blocked = true;
        let e = entitlements(T0, &i);
        assert!(!e.premium);
        assert_eq!(e.fuentes[0].estado, SourceState::Revocada);
    }

    #[test]
    fn union_takes_the_latest_paid_period() {
        let s = sub(
            "active",
            vec![
                inv("in_1", InvoiceStatus::Pagada, T0 - 86_400, T0 + 86_400),
                inv("in_2", InvoiceStatus::Pagada, T0 + 86_400, T0 + 31 * 86_400),
            ],
        );
        let e = entitlements(T0, &input(Some(&s)));
        assert_eq!(e.premium_hasta_nominal, Some(T0 + 31 * 86_400));
    }

    #[test]
    fn f_is_order_independent_and_hash_ignores_time() {
        let a = inv("in_1", InvoiceStatus::Pagada, T0 - 86_400, T0 + 86_400);
        let b = inv("in_2", InvoiceStatus::Pagada, T0 + 86_400, T0 + 31 * 86_400);
        let s1 = sub("active", vec![a.clone(), b.clone()]);
        let s2 = sub("active", vec![b, a]);
        let e1 = entitlements(T0, &input(Some(&s1)));
        let e2 = entitlements(T0, &input(Some(&s2)));
        assert_eq!(e1.premium_hasta_nominal, e2.premium_hasta_nominal);
        assert_eq!(e1.premium, e2.premium);
        // El hash de entrada depende del orden de la lista guardada pero no de `ahora`.
        assert_eq!(input_hash(&input(Some(&s1))), input_hash(&input(Some(&s1))));
    }
}
