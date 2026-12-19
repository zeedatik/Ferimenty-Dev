//! Cobro de suscripciones: Checkout, portal, cancelación, lectura de «mi suscripción» y aplicación
//! CONVERGENTE de eventos del proveedor (CLOUD-C1 H-01, H-02).
//!
//! El efecto se calcula releyendo el objeto del proveedor, nunca del payload del evento: el orden
//! de llegada no importa y una reentrega no duplica nada. Alcance de esta fase: sin outbox,
//! reconciliación ni reintentos con trabajador completo (ver `process_pending`).

use crate::auth::SessionCtx;
use crate::dto::{CheckoutRespuesta, CheckoutSolicitud, Derechos, PortalRespuesta, SuscripcionMia};
use crate::entitlements::{EntitlementInput, entitlements, input_hash};
use crate::error::{ApiError, Code};
use crate::install::acceptance_rows;
use crate::ports::{
    CheckoutRequest, Currency, InvoiceStatus, PlanKind, ProviderSubStatus, ProviderSubscription,
};
use crate::records::{
    Account, EntitlementsRec, InvoiceRec, PaymentAttempt, SocialPeriod, Subscription, WebhookEvent,
};
use crate::service::Cloud;
use crate::store::{self, Cond, Op};
use crate::time::rfc3339;
use crate::util::{is_hex, random_hex};
use serde_json::json;

/// Oferta publicada. Valores PROVISIONALES (docs/21, Q1 abierta): el importe lo fija el servidor.
#[derive(Debug, Clone, Copy)]
pub struct Offer {
    pub id: &'static str,
    pub plan: PlanKind,
    pub moneda: Currency,
    pub importe_minor: i64,
}

pub const OFFERS: &[Offer] = &[
    Offer {
        id: "premium-mensual-usd-v1",
        plan: PlanKind::Mensual,
        moneda: Currency::USD,
        importe_minor: 199,
    },
    Offer {
        id: "premium-anual-usd-v1",
        plan: PlanKind::Anual,
        moneda: Currency::USD,
        importe_minor: 1_499,
    },
];

/// Vida de un intento de Checkout sin completar.
const ATTEMPT_TTL_SECS: i64 = 3_600;
/// Lease de un evento en proceso (H-01): pasado este tiempo otro proceso puede reclamarlo.
const EVENT_LEASE_SECS: i64 = 60;
/// Tras estos intentos fallidos el evento queda `fallido` (sin trabajador completo).
const MAX_EVENT_ATTEMPTS: u8 = 8;

pub(crate) fn plan_name(plan: PlanKind) -> &'static str {
    match plan {
        PlanKind::Mensual => "mensual",
        PlanKind::Anual => "anual",
    }
}

pub(crate) fn currency_name(c: Currency) -> &'static str {
    match c {
        Currency::USD => "USD",
        Currency::MXN => "MXN",
    }
}

/// Oferta, importe o identificador inválidos: el OpenAPI de `checkout` define 422 (no 400).
pub(crate) fn invalid_offer() -> ApiError {
    ApiError::validation().with_status(422)
}

pub(crate) fn payable_key(cuenta_id: &str) -> String {
    format!("intento_pagable:{cuenta_id}")
}

pub(crate) fn terminal_subscription(estado: &str) -> bool {
    matches!(estado, "canceled" | "incomplete_expired")
}

pub(crate) fn terminal_attempt(estado: &str) -> bool {
    matches!(estado, "confirmado" | "cancelado" | "expirado" | "fallido")
}

pub(crate) fn blocked(acc: &Account) -> bool {
    matches!(acc.estado.as_str(), "suspendida" | "cerrada")
}

/// Resultado de converger una suscripción con el proveedor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Converged {
    /// Se escribió el estado (y las operaciones extra, p. ej. marcar el evento `aplicado`).
    Applied,
    /// Otra suscripción vigente de la cuenta manda; no se escribió nada.
    Skipped,
    /// El proveedor no conoce la suscripción o la cuenta no existe; no se escribió nada.
    Missing,
}

impl Cloud {
    /// `POST /v1/suscripciones/checkout`: reserva el único intento pagable de la cuenta, registra
    /// las aceptaciones de pago y crea la sesión de Checkout alojada.
    pub async fn create_checkout(
        &self,
        session: &SessionCtx,
        body: CheckoutSolicitud,
    ) -> Result<CheckoutRespuesta, ApiError> {
        self.hit_subject(
            "checkout_web",
            &session.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let offer = OFFERS
            .iter()
            .find(|o| o.id == body.oferta_id)
            .ok_or_else(invalid_offer)?;
        if plan_name(offer.plan) != body.plan
            || currency_name(offer.moneda) != body.moneda
            || offer.importe_minor != body.importe_visible_minor
        {
            return Err(invalid_offer());
        }
        let docs = self.legal.require("pago", &body.aceptaciones)?;
        let intento_id = match body.intento_id {
            Some(id) if is_hex(&id, 32) => id,
            Some(_) => return Err(invalid_offer()),
            None => random_hex(self.rng.as_ref(), 16),
        };
        let store = self.store.as_ref();
        let cuenta_id = session.cuenta_id.clone();
        let account = store::load::<Account>(store, &cuenta_id)
            .await?
            .ok_or_else(|| ApiError::new(Code::NoAutenticado))?;
        // Solo una cuenta `activa` (correo verificado) puede pagar: ni `pendiente_verificacion`
        // ni `suspendida` ni `cerrada`.
        if account.estado != "activa" {
            return Err(ApiError::new(Code::Prohibido));
        }
        if self.has_domain_premium(&account) {
            return Err(ApiError::new(Code::SuscripcionActiva));
        }
        // Mientras exista una suscripción no terminal (también con `cancel_at_period_end`) no se
        // cobra otra: `converge_subscription` no reemplaza una suscripción vigente y el pago nuevo
        // quedaría sin derechos. Las sucesoras están fuera de alcance (docs/contratos, H-20).
        if let Some(sub) = store::load::<Subscription>(store, &cuenta_id).await?
            && !terminal_subscription(&sub.estado_proveedor)
            && !crate::transfer::lapsed(&sub, self.clock.now())
        {
            return Err(ApiError::new(Code::SuscripcionActiva));
        }
        let now = self.clock.now();
        let key = payable_key(&cuenta_id);
        let mut ops: Vec<Op> = Vec::new();
        match store::lookup(store, &key).await? {
            None => ops.push(store::reserve(&key, &intento_id)),
            Some(previous) => {
                let stale = match store::load::<PaymentAttempt>(store, &previous).await? {
                    None => None,
                    Some(p) if p.estado == "pagado_pendiente_webhook" => {
                        return Err(ApiError::new(Code::IntentoEnCurso));
                    }
                    Some(p) if !terminal_attempt(&p.estado) && p.expira_en > now => {
                        return Err(ApiError::new(Code::IntentoEnCurso));
                    }
                    Some(p) => Some(p),
                };
                // Intento vencido o terminal: se libera con control de versión (carrera segura).
                if let Some(mut p) = stale {
                    if !terminal_attempt(&p.estado) {
                        p.estado = "expirado".into();
                    }
                    ops.push(store::put(&p));
                }
                ops.push(store::retarget(&key, &intento_id));
            }
        }
        let attempt = PaymentAttempt {
            intento_id: intento_id.clone(),
            cuenta_id: cuenta_id.clone(),
            estado: "creado".into(),
            plan: offer.plan,
            moneda: Some(offer.moneda),
            oferta_id: Some(offer.id.into()),
            importe_visible_minor: Some(offer.importe_minor),
            checkout_session_id: None,
            sub_ref: None,
            origen: "web".into(),
            creado_en: now,
            expira_en: now + ATTEMPT_TTL_SECS,
            confirmado_en: None,
            importe_final_minor: None,
            purgar_en: None,
            v: 0,
        };
        ops.push(store::ins(&attempt));
        let ctx = json!({
            "intento_id": intento_id,
            "oferta_id": offer.id,
            "importe_visible_minor": offer.importe_minor,
        });
        for row in
            acceptance_rows(self, "cuenta", &cuenta_id, "pago", &docs, Some(ctx), now).await?
        {
            ops.push(store::ins(&row));
        }
        match store.transact(ops).await {
            Ok(()) => {}
            Err(e) if e.is_duplicate() || e.is_conflict() => {
                return Err(ApiError::new(Code::IntentoEnCurso));
            }
            Err(e) => return Err(e.into()),
        }
        let created = self
            .payments
            .create_checkout(CheckoutRequest {
                intento_id: intento_id.clone(),
                cuenta_id: cuenta_id.clone(),
                plan: offer.plan,
                moneda: offer.moneda,
                oferta_id: offer.id.into(),
                importe_visible_minor: offer.importe_minor,
                idempotency_key: format!("intento:{intento_id}"),
            })
            .await;
        let mut current = store::load::<PaymentAttempt>(store, &intento_id)
            .await?
            .ok_or_else(ApiError::unavailable)?;
        match created {
            Ok(checkout) => {
                current.estado = "en_navegador".into();
                current.checkout_session_id = Some(checkout.session_id);
                current.expira_en = checkout.expira_en;
                // Si no se persiste, el webhook igualmente converge por la metadata del intento.
                let _ = store.transact(vec![store::put(&current)]).await;
                Ok(CheckoutRespuesta {
                    intento_id,
                    proveedor: self.payments.name().into(),
                    checkout_url: checkout.url,
                    expira_en: rfc3339(checkout.expira_en),
                })
            }
            Err(_) => {
                current.estado = "fallido".into();
                let _ = store
                    .transact(vec![store::put(&current), store::release(&key)])
                    .await;
                Err(ApiError::unavailable())
            }
        }
    }

    /// `POST /v1/suscripciones/portal`.
    pub async fn create_portal(&self, session: &SessionCtx) -> Result<PortalRespuesta, ApiError> {
        self.hit_subject(
            "portal_web",
            &session.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let sub = self.current_subscription(&session.cuenta_id).await?;
        if sub.proveedor == crate::transfer::PROVIDER {
            return Err(ApiError::unavailable());
        }
        let url = self
            .payments
            .create_portal(&sub.customer_ref)
            .await
            .map_err(|_| ApiError::unavailable())?;
        Ok(PortalRespuesta { portal_url: url })
    }

    /// `POST /v1/suscripciones/cancelar`: pide cancelar al fin del periodo y converge el estado.
    pub async fn cancel_subscription(
        &self,
        session: &SessionCtx,
    ) -> Result<SuscripcionMia, ApiError> {
        self.hit_subject(
            "cancelar_web",
            &session.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let sub = self.current_subscription(&session.cuenta_id).await?;
        if sub.proveedor == crate::transfer::PROVIDER {
            // Sin renovación automática: no hay nada que cancelar, vence sola.
            return self.my_subscription(session).await;
        }
        self.payments
            .cancel_at_period_end(&sub.sub_ref)
            .await
            .map_err(|_| ApiError::unavailable())?;
        self.converge_subscription(&sub.sub_ref, Vec::new()).await?;
        self.my_subscription(session).await
    }

    /// `GET /v1/suscripciones/mia`.
    pub async fn my_subscription(&self, session: &SessionCtx) -> Result<SuscripcionMia, ApiError> {
        self.hit_subject(
            "suscripcion_mia",
            &session.cuenta_id,
            self.cfg.rates.web_cuenta,
        )
        .await?;
        let store = self.store.as_ref();
        let sub = store::load::<Subscription>(store, &session.cuenta_id).await?;
        let rec = store::load::<EntitlementsRec>(store, &session.cuenta_id).await?;
        let acc = store::load::<Account>(store, &session.cuenta_id).await?;
        let social = store::load::<SocialPeriod>(store, &session.cuenta_id).await?;
        let active = entitlements(
            self.now(),
            &EntitlementInput {
                subscription: sub.as_ref(),
                social: social.as_ref(),
                blocked: acc.as_ref().is_none_or(|a| a.estado != "activa"),
                terminated_at: None,
                dispute_open: false,
            },
        );
        let premium_permanente = acc
            .as_ref()
            .is_some_and(|account| self.has_domain_premium(account));
        let premium = active.premium || premium_permanente;
        let derechos = Derechos {
            version: rec.map_or(0, |r| r.version) + social.as_ref().map_or(0, |p| p.v + 1),
            plan_efectivo: if premium { "premium" } else { "gratis" }.into(),
            premium_permanente,
            esfuerzo_max: if premium { "high" } else { "medium" }.into(),
            premium_hasta_nominal: if premium_permanente {
                None
            } else {
                active.premium_hasta_nominal.map(rfc3339)
            },
            lease_hasta_max: active.lease_hasta_max.map(rfc3339),
            bloqueos: active.bloqueos,
            videos_extra: 0,
            puede_invitar_premium: active.puede_invitar_premium,
        };
        Ok(match sub {
            None => SuscripcionMia {
                proveedores_habilitados: self.enabled_providers(),
                proveedor: None,
                estado_proveedor: "ninguna".into(),
                plan: None,
                moneda: None,
                periodo_actual_fin: None,
                cancel_at_period_end: false,
                derechos,
                proximo_aviso: None,
                reembolso_elegible: Vec::new(),
            },
            Some(s) => SuscripcionMia {
                proveedores_habilitados: self.enabled_providers(),
                proveedor: Some(s.proveedor.clone()),
                periodo_actual_fin: s
                    .facturas
                    .iter()
                    .rfind(|f| f.estado == InvoiceStatus::Pagada)
                    .map(|f| rfc3339(f.periodo_fin)),
                estado_proveedor: s.estado_proveedor,
                plan: Some(plan_name(s.plan).into()),
                moneda: Some(currency_name(s.moneda).into()),
                cancel_at_period_end: s.cancel_at_period_end,
                derechos,
                proximo_aviso: None,
                reembolso_elegible: Vec::new(),
            },
        })
    }

    /// Métodos de pago que hoy se pueden ofrecer: la pasarela configurada (si no está deshabilitada) y,
    /// si está activada, la transferencia manual.
    fn enabled_providers(&self) -> Vec<String> {
        let mut out = Vec::new();
        let gateway = self.payments.name();
        if !gateway.starts_with("disabled") {
            out.push(gateway.to_owned());
        }
        if self.cfg.transfer_enabled {
            out.push(crate::transfer::PROVIDER.to_owned());
        }
        out
    }

    async fn current_subscription(&self, cuenta_id: &str) -> Result<Subscription, ApiError> {
        store::load::<Subscription>(self.store.as_ref(), cuenta_id)
            .await?
            .filter(|s| !terminal_subscription(&s.estado_proveedor))
            .ok_or_else(|| ApiError::new(Code::NoEncontrado))
    }

    /// Aplica un evento YA persistido (`receive_webhook` devuelve su clave). Es idempotente: un
    /// evento `aplicado`, `descartado` o `fallido` no vuelve a procesarse, y un reclamo concurrente
    /// pierde por versión.
    pub async fn apply_event(&self, key: &str) -> Result<(), ApiError> {
        let store = self.store.as_ref();
        let Some(mut event) = store::load::<WebhookEvent>(store, key).await? else {
            return Ok(());
        };
        let now = self.clock.now();
        match event.estado.as_str() {
            "aplicado" | "descartado" | "fallido" => return Ok(()),
            "pendiente" | "en_proceso" if event.siguiente_intento_en > now => return Ok(()),
            _ => {}
        }
        if event.objeto_tipo != "subscription" || event.proveedor != self.payments.name() {
            event.estado = "descartado".into();
            return match store.transact(vec![store::put(&event)]).await {
                Err(e) if !e.is_conflict() => Err(e.into()),
                _ => Ok(()),
            };
        }
        // Reclamo con lease: si otro proceso lo reclamó primero, la versión no coincide.
        event.estado = "en_proceso".into();
        event.siguiente_intento_en = now + EVENT_LEASE_SECS;
        match store.transact(vec![store::put(&event)]).await {
            Ok(()) => {}
            Err(e) if e.is_conflict() => return Ok(()),
            Err(e) => return Err(e.into()),
        }
        let claimed = store::load::<WebhookEvent>(store, key)
            .await?
            .ok_or_else(ApiError::unavailable)?;
        let mut applied = claimed.clone();
        applied.estado = "aplicado".into();
        match self
            .converge_subscription(&claimed.objeto_ref, vec![store::put(&applied)])
            .await
        {
            Ok(Converged::Applied) => Ok(()),
            Ok(other) => {
                let mut done = claimed;
                done.estado = if other == Converged::Skipped {
                    "descartado"
                } else {
                    "fallido"
                }
                .into();
                if other == Converged::Skipped {
                    tracing::warn!(evento = %key, "evento descartado: la cuenta ya tiene otra suscripción vigente");
                } else {
                    tracing::error!(evento = %key, "evento de cobro fallido: suscripción o cuenta desconocida, requiere atención");
                }
                store.transact(vec![store::put(&done)]).await?;
                Ok(())
            }
            Err(error) => {
                let mut retry = claimed;
                retry.intentos = retry.intentos.saturating_add(1);
                if retry.intentos >= MAX_EVENT_ATTEMPTS {
                    retry.estado = "fallido".into();
                    retry.alerta_emitida = true;
                } else {
                    retry.estado = "pendiente".into();
                    let backoff = 30_i64 << u32::from(retry.intentos.min(10));
                    retry.siguiente_intento_en = now + backoff.min(86_400);
                }
                let failed = retry.estado == "fallido";
                let attempts = retry.intentos;
                if store.transact(vec![store::put(&retry)]).await.is_err() {
                    tracing::warn!(evento = %key, "no se pudo registrar el reintento; el evento se reclamará al vencer su lease");
                }
                if failed {
                    tracing::error!(evento = %key, intentos = attempts, "evento de cobro fallido tras agotar los reintentos: requiere atención");
                } else {
                    tracing::warn!(evento = %key, intentos = attempts, "no se pudo aplicar el evento; se reintentará");
                }
                Err(error)
            }
        }
    }

    /// Procesa eventos `pendiente` o `en_proceso` con lease vencido. Barrido mínimo (arranque y
    /// tic periódico del binario); NO sustituye al trabajador completo de H-01.
    pub async fn process_pending(&self, limit: usize) -> Result<usize, ApiError> {
        let now = self.clock.now();
        let mut done = 0;
        for estado in ["pendiente", "en_proceso"] {
            let due = store::find::<WebhookEvent>(
                self.store.as_ref(),
                &[
                    Cond::eq("estado", estado),
                    Cond::lte("siguiente_intento_en", now),
                ],
                None,
                limit,
            )
            .await?;
            for event in due {
                if self
                    .apply_event(&format!("{}:{}", event.proveedor, event.evento_id))
                    .await
                    .is_ok()
                {
                    done += 1;
                }
            }
        }
        Ok(done)
    }

    /// Relee la suscripción al proveedor y, en UNA transacción, escribe `suscripciones`, los
    /// `derechos` (versión +1 solo si cambió la entrada), el intento de pago y las operaciones extra.
    pub async fn converge_subscription(
        &self,
        sub_ref: &str,
        extra: Vec<Op>,
    ) -> Result<Converged, ApiError> {
        let remote = match self.payments.fetch_subscription(sub_ref).await {
            Ok(Some(remote)) => remote,
            Ok(None) => return Ok(Converged::Missing),
            Err(_) => return Err(ApiError::unavailable()),
        };
        self.converge_remote(self.payments.name(), remote, extra)
            .await
    }

    /// Escribe el estado ya leído de un proveedor (`proveedor` es el nombre que se guarda). Lo usa
    /// la transferencia manual, cuyo «proveedor» es una confirmación de administrador.
    pub(crate) async fn converge_remote(
        &self,
        proveedor: &str,
        remote: ProviderSubscription,
        extra: Vec<Op>,
    ) -> Result<Converged, ApiError> {
        let store = self.store.as_ref();
        let now = self.clock.now();
        let Some(account) = store::load::<Account>(store, &remote.cuenta_id).await? else {
            return Ok(Converged::Missing);
        };
        let existing = store::load::<Subscription>(store, &remote.cuenta_id).await?;
        if let Some(current) = &existing
            && current.sub_ref != remote.sub_ref
            && !terminal_subscription(&current.estado_proveedor)
        {
            return Ok(Converged::Skipped);
        }
        let sub = Subscription {
            cuenta_id: remote.cuenta_id.clone(),
            proveedor: proveedor.into(),
            sub_ref: remote.sub_ref.clone(),
            customer_ref: remote.customer_ref.clone(),
            estado_proveedor: remote.estado.as_str().into(),
            plan: remote.plan,
            moneda: remote.moneda,
            cancel_at_period_end: remote.cancel_at_period_end,
            facturas: remote
                .facturas
                .iter()
                .map(|f| InvoiceRec {
                    invoice_ref: f.invoice_ref.clone(),
                    estado: f.estado,
                    total_minor: f.total_minor,
                    periodo_inicio: f.periodo_inicio,
                    periodo_fin: f.periodo_fin,
                })
                .collect(),
            sincronizado_en: now,
            v: existing.as_ref().map_or(0, |s| s.v),
        };
        let mut ops: Vec<Op> = Vec::new();
        ops.push(if existing.is_some() {
            store::put(&sub)
        } else {
            store::ins(&sub)
        });

        let input = EntitlementInput {
            subscription: Some(&sub),
            social: None,
            blocked: blocked(&account),
            terminated_at: None,
            dispute_open: false,
        };
        let rights = entitlements(now, &input);
        let hash = input_hash(&input);
        let esfuerzo = serde_json::to_value(rights.esfuerzo_max)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "medium".into());
        let record = |version: u64, v: u64| EntitlementsRec {
            cuenta_id: remote.cuenta_id.clone(),
            version,
            entrada_hash: hash.clone(),
            plan_efectivo: if rights.premium { "premium" } else { "gratis" }.into(),
            esfuerzo_max: esfuerzo.clone(),
            premium_hasta_nominal: rights.premium_hasta_nominal,
            lease_hasta_max: rights.lease_hasta_max,
            bloqueos: rights.bloqueos.clone(),
            calculado_en: now,
            v,
        };
        match store::load::<EntitlementsRec>(store, &remote.cuenta_id).await? {
            None => ops.push(store::ins(&record(1, 0))),
            Some(r) if r.entrada_hash != hash => {
                ops.push(store::put(&record(r.version + 1, r.v)));
            }
            Some(_) => {}
        }

        if let Some(intento_id) = &remote.intento_id
            && let Some(mut attempt) = store::load::<PaymentAttempt>(store, intento_id).await?
            && attempt.cuenta_id == remote.cuenta_id
            && !terminal_attempt(&attempt.estado)
        {
            let paid = remote
                .facturas
                .iter()
                .rfind(|f| f.estado == InvoiceStatus::Pagada);
            let next = match (remote.estado, paid) {
                (ProviderSubStatus::IncompleteExpired, _) => Some("expirado"),
                (ProviderSubStatus::Incomplete, _) => Some("pagado_pendiente_webhook"),
                (_, Some(_)) => Some("confirmado"),
                (ProviderSubStatus::Active | ProviderSubStatus::PastDue, None) => None,
                (_, None) => Some("fallido"),
            };
            if let Some(next) = next
                && next != attempt.estado
            {
                attempt.estado = next.into();
                attempt.sub_ref = Some(remote.sub_ref.clone());
                if next == "confirmado" {
                    attempt.confirmado_en = Some(now);
                    attempt.importe_final_minor = paid.map(|f| f.total_minor);
                }
                ops.push(store::put(&attempt));
                if terminal_attempt(next) {
                    let key = payable_key(&remote.cuenta_id);
                    if store::lookup(store, &key).await?.as_deref() == Some(intento_id.as_str()) {
                        ops.push(store::release(&key));
                    }
                }
            }
        }
        ops.extend(extra);
        // Un conflicto de versión es transitorio (otra escritura convergió antes): se reintenta.
        store.transact(ops).await.map_err(ApiError::from)?;
        Ok(Converged::Applied)
    }
}
