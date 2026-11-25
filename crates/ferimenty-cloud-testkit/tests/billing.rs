//! Casos de uso de cobro con un proveedor falso (CLOUD-C1 H-01, CT-WH-3/8/9, AC-05..AC-08).

use async_trait::async_trait;
use ferimenty_cloud_core::auth::SessionCtx;
use ferimenty_cloud_core::billing::OFFERS;
use ferimenty_cloud_core::dto::{AceptacionEnvio, CheckoutSolicitud};
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::ports::{
    Currency, InvoiceStatus, PlanKind, ProviderInvoice, ProviderSubStatus, ProviderSubscription,
};
use ferimenty_cloud_core::records::{
    Acceptance, Account, EntitlementsRec, PaymentAttempt, Subscription, WebhookEvent,
};
use ferimenty_cloud_core::store::{self, DocStore};
use ferimenty_cloud_core::subscriptions::{
    Provider, VerificationError, VerifiedEvent, WebhookVerifier,
};
use ferimenty_cloud_testkit::fixture::{FakePayments, Fixture, NOW};
use std::collections::BTreeMap;
use std::sync::Arc;

const CUENTA: &str = "cuenta-1";
const MONTH: i64 = 30 * 86_400;

fn setup() -> (Fixture, Arc<FakePayments>) {
    let payments = Arc::new(FakePayments::default());
    (Fixture::with_payments(payments.clone(), |_| {}), payments)
}

async fn account(f: &Fixture, id: &str, estado: &str) -> SessionCtx {
    let acc = Account {
        id: id.into(),
        usuario: format!("user-{id}"),
        correo: format!("{id}@example.test"),
        estado: estado.into(),
        rol: "usuario".into(),
        creado_en: NOW,
        correo_verificado_en: Some(NOW),
        riesgo: false,
        v: 0,
    };
    f.store.transact(vec![store::ins(&acc)]).await.unwrap();
    SessionCtx {
        cuenta_id: id.into(),
        usuario: acc.usuario,
        rol: "usuario".into(),
        sid_hash: "sid".into(),
        expira_en: NOW + 10_000,
    }
}

fn body(f: &Fixture, offer: usize) -> CheckoutSolicitud {
    let o = &OFFERS[offer];
    let aceptaciones = f
        .cloud
        .legal()
        .vigentes("pago", Some("es"))
        .into_iter()
        .filter(|d| d.modo == "aceptacion")
        .map(|d| AceptacionEnvio {
            documento_codigo: d.documento_codigo,
            version: d.version,
            idioma: d.idioma,
            sha256: d.sha256,
        })
        .collect();
    CheckoutSolicitud {
        intento_id: None,
        plan: if o.plan == PlanKind::Mensual {
            "mensual"
        } else {
            "anual"
        }
        .into(),
        moneda: "USD".into(),
        oferta_id: o.id.into(),
        idioma: "es".into(),
        aceptaciones,
        importe_visible_minor: o.importe_minor,
    }
}

fn remote(estado: ProviderSubStatus, paid: bool, intento: Option<&str>) -> ProviderSubscription {
    ProviderSubscription {
        sub_ref: "sub_1".into(),
        customer_ref: "cus_1".into(),
        estado,
        plan: PlanKind::Mensual,
        moneda: Currency::USD,
        cancel_at_period_end: false,
        facturas: vec![ProviderInvoice {
            invoice_ref: "in_1".into(),
            estado: if paid {
                InvoiceStatus::Pagada
            } else {
                InvoiceStatus::Abierta
            },
            total_minor: 199,
            periodo_inicio: NOW,
            periodo_fin: NOW + MONTH,
        }],
        intento_id: intento.map(String::from),
        cuenta_id: CUENTA.into(),
    }
}

struct Verifier {
    event_id: &'static str,
    object_kind: &'static str,
    object_ref: &'static str,
}

#[async_trait]
impl WebhookVerifier for Verifier {
    fn provider(&self) -> Provider {
        Provider::Stripe
    }
    async fn verify(
        &self,
        _: &BTreeMap<String, String>,
        _: &[u8],
    ) -> Result<VerifiedEvent, VerificationError> {
        Ok(VerifiedEvent {
            event_id: self.event_id.into(),
            kind: "invoice.paid".into(),
            object_kind: self.object_kind.into(),
            object_ref: self.object_ref.into(),
            economic_key: format!("stripe:invoice:in_1:{}", self.event_id),
        })
    }
}

async fn deliver(f: &Fixture, event_id: &'static str, object_kind: &'static str) -> String {
    deliver_ref(f, event_id, object_kind, "sub_1").await
}

async fn deliver_ref(
    f: &Fixture,
    event_id: &'static str,
    object_kind: &'static str,
    object_ref: &'static str,
) -> String {
    let verifier = Verifier {
        event_id,
        object_kind,
        object_ref,
    };
    f.cloud
        .receive_webhook(&verifier, &BTreeMap::new(), b"{}")
        .await
        .unwrap()
}

async fn load<R: store::Record>(f: &Fixture, id: &str) -> Option<R> {
    store::load::<R>(f.store.as_ref(), id).await.unwrap()
}

// ---------------------------------------------------------------- Checkout

#[tokio::test]
async fn checkout_reserves_one_attempt_records_acceptances_and_calls_the_provider() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    let reply = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap();
    assert_eq!(reply.proveedor, "stripe");
    assert_eq!(reply.checkout_url, "https://checkout.test/c/cs_test_1");
    let attempt = load::<PaymentAttempt>(&f, &reply.intento_id).await.unwrap();
    assert_eq!(attempt.estado, "en_navegador");
    assert_eq!(attempt.checkout_session_id.as_deref(), Some("cs_test_1"));
    assert_eq!(attempt.importe_visible_minor, Some(199));
    let sent = payments.checkouts();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].idempotency_key,
        format!("intento:{}", reply.intento_id)
    );
    assert_eq!(
        (sent[0].plan, sent[0].moneda),
        (PlanKind::Mensual, Currency::USD)
    );
    let rows = store::find::<Acceptance>(f.store.as_ref(), &[], None, 50)
        .await
        .unwrap();
    let pago: Vec<_> = rows.iter().filter(|r| r.accion == "pago").collect();
    assert_eq!(
        pago.len(),
        5,
        "una fila por documento de aceptación de pago"
    );
    assert!(
        pago.iter()
            .all(|r| r.ctx.as_ref().unwrap()["intento_id"] == reply.intento_id.as_str())
    );
    assert_eq!(
        store::lookup(f.store.as_ref(), &format!("intento_pagable:{CUENTA}"))
            .await
            .unwrap(),
        Some(reply.intento_id)
    );
}

#[tokio::test]
async fn checkout_rejects_tampered_amounts_unknown_offers_and_missing_acceptances() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    let mut cheap = body(&f, 1);
    cheap.importe_visible_minor = 1;
    assert_eq!(
        f.cloud
            .create_checkout(&session, cheap)
            .await
            .unwrap_err()
            .code,
        Code::Validacion
    );
    let mut unknown = body(&f, 0);
    unknown.oferta_id = "premium-gratis".into();
    assert_eq!(
        f.cloud
            .create_checkout(&session, unknown)
            .await
            .unwrap_err()
            .code,
        Code::Validacion
    );
    let mut mxn = body(&f, 0);
    mxn.moneda = "MXN".into();
    assert_eq!(
        f.cloud
            .create_checkout(&session, mxn)
            .await
            .unwrap_err()
            .code,
        Code::Validacion
    );
    let mut few = body(&f, 0);
    few.aceptaciones.pop();
    assert_eq!(
        f.cloud
            .create_checkout(&session, few)
            .await
            .unwrap_err()
            .code,
        Code::AceptacionesFaltantes
    );
    assert!(
        payments.checkouts().is_empty(),
        "nada de esto llega al proveedor"
    );
    assert!(
        store::find::<PaymentAttempt>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn suspended_accounts_cannot_start_a_checkout() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "suspendida").await;
    let err = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap_err();
    assert_eq!(err.code, Code::Prohibido);
    assert!(payments.checkouts().is_empty());
}

#[tokio::test]
async fn unverified_accounts_cannot_start_a_checkout() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "pendiente_verificacion").await;
    let err = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap_err();
    assert_eq!(err.code, Code::Prohibido);
    assert!(payments.checkouts().is_empty());
}

#[tokio::test]
async fn a_pending_attempt_blocks_a_second_one_until_it_expires() {
    let (f, _) = setup();
    let session = account(&f, CUENTA, "activa").await;
    let first = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap();
    let err = f
        .cloud
        .create_checkout(&session, body(&f, 1))
        .await
        .unwrap_err();
    assert_eq!(err.code, Code::IntentoEnCurso);
    f.clock.advance(3_601);
    let second = f
        .cloud
        .create_checkout(&session, body(&f, 1))
        .await
        .unwrap();
    assert_ne!(first.intento_id, second.intento_id);
    assert_eq!(
        load::<PaymentAttempt>(&f, &first.intento_id)
            .await
            .unwrap()
            .estado,
        "expirado"
    );
}

#[tokio::test]
async fn concurrent_checkouts_of_one_account_have_a_single_winner() {
    // CT-WH-8
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    let (a, b) = tokio::join!(
        f.cloud.create_checkout(&session, body(&f, 0)),
        f.cloud.create_checkout(&session, body(&f, 1)),
    );
    let outcomes = [a.map(|_| ()), b.map(|_| ())];
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    let lost = outcomes.iter().find_map(|r| r.as_ref().err()).unwrap();
    assert_eq!(lost.code, Code::IntentoEnCurso);
    assert_eq!(
        payments.checkouts().len(),
        1,
        "solo el ganador llama al proveedor"
    );
    assert_eq!(
        store::find::<PaymentAttempt>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn a_provider_failure_releases_the_reservation() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    payments.fail_checkout(true);
    let err = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap_err();
    assert_eq!(err.status, 503);
    let attempts = store::find::<PaymentAttempt>(f.store.as_ref(), &[], None, 5)
        .await
        .unwrap();
    assert_eq!(attempts[0].estado, "fallido");
    assert!(
        store::lookup(f.store.as_ref(), &format!("intento_pagable:{CUENTA}"))
            .await
            .unwrap()
            .is_none()
    );
    payments.fail_checkout(false);
    assert!(f.cloud.create_checkout(&session, body(&f, 0)).await.is_ok());
}

// ---------------------------------------------------------------- aplicar eventos

#[tokio::test]
async fn rights_are_granted_only_after_the_event_is_applied_from_a_fresh_read() {
    // AC-08: ingreso no concede; aplicar relee al proveedor.
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    let reply = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap();
    payments.set_subscription(remote(
        ProviderSubStatus::Active,
        true,
        Some(&reply.intento_id),
    ));

    let key = deliver(&f, "evt_1", "subscription").await;
    assert!(
        load::<Subscription>(&f, CUENTA).await.is_none(),
        "el ingreso no concede nada"
    );
    assert!(load::<EntitlementsRec>(&f, CUENTA).await.is_none());

    f.cloud.apply_event(&key).await.unwrap();
    let sub = load::<Subscription>(&f, CUENTA).await.unwrap();
    assert_eq!(
        (sub.estado_proveedor.as_str(), sub.sub_ref.as_str()),
        ("active", "sub_1")
    );
    let rights = load::<EntitlementsRec>(&f, CUENTA).await.unwrap();
    assert_eq!(
        (rights.version, rights.plan_efectivo.as_str()),
        (1, "premium")
    );
    assert_eq!(rights.premium_hasta_nominal, Some(NOW + MONTH));
    let attempt = load::<PaymentAttempt>(&f, &reply.intento_id).await.unwrap();
    assert_eq!(attempt.estado, "confirmado");
    assert_eq!(attempt.importe_final_minor, Some(199));
    assert!(
        store::lookup(f.store.as_ref(), &format!("intento_pagable:{CUENTA}"))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "aplicado"
    );
    let mia = f.cloud.my_subscription(&session).await.unwrap();
    assert_eq!(
        (
            mia.estado_proveedor.as_str(),
            mia.derechos.plan_efectivo.as_str()
        ),
        ("active", "premium")
    );
    assert_eq!(mia.plan.as_deref(), Some("mensual"));
}

#[tokio::test]
async fn redelivery_of_an_applied_event_has_no_second_effect() {
    // CT-WH-3
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    let key = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&key).await.unwrap();
    let before = (
        load::<Subscription>(&f, CUENTA).await.unwrap().v,
        load::<EntitlementsRec>(&f, CUENTA).await.unwrap().version,
    );
    let again = deliver(&f, "evt_1", "subscription").await;
    assert_eq!(again, key);
    f.cloud.apply_event(&again).await.unwrap();
    let after = (
        load::<Subscription>(&f, CUENTA).await.unwrap().v,
        load::<EntitlementsRec>(&f, CUENTA).await.unwrap().version,
    );
    assert_eq!(before, after);
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "aplicado"
    );
}

#[tokio::test]
async fn out_of_order_events_converge_to_the_provider_state() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    let first = deliver(&f, "evt_nuevo", "subscription").await;
    let second = deliver(&f, "evt_viejo", "subscription").await;
    // El proveedor ya cambió: se cancela al fin del periodo.
    let mut now_state = remote(ProviderSubStatus::Active, true, None);
    now_state.cancel_at_period_end = true;
    payments.set_subscription(now_state);
    // Llega primero el evento «viejo»: aun así se aplica el estado actual.
    f.cloud.apply_event(&second).await.unwrap();
    f.cloud.apply_event(&first).await.unwrap();
    let sub = load::<Subscription>(&f, CUENTA).await.unwrap();
    assert!(sub.cancel_at_period_end);
    assert_eq!(
        load::<EntitlementsRec>(&f, CUENTA).await.unwrap().version,
        1,
        "sin cambio de entrada no sube la versión"
    );
}

#[tokio::test]
async fn irrelevant_events_are_discarded_without_touching_the_provider() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.fail_fetch(true);
    let key = deliver(&f, "evt_x", "other").await;
    f.cloud.apply_event(&key).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "descartado"
    );
    assert!(load::<Subscription>(&f, CUENTA).await.is_none());
}

#[tokio::test]
async fn a_provider_outage_keeps_the_event_pending_and_process_pending_retries_it() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    payments.fail_fetch(true);
    let key = deliver(&f, "evt_1", "subscription").await;
    assert!(f.cloud.apply_event(&key).await.is_err());
    let event = load::<WebhookEvent>(&f, &key).await.unwrap();
    assert_eq!((event.estado.as_str(), event.intentos), ("pendiente", 1));
    // Aún dentro del backoff: no se reintenta.
    assert_eq!(f.cloud.process_pending(10).await.unwrap(), 0);
    payments.fail_fetch(false);
    f.clock.advance(120);
    assert_eq!(f.cloud.process_pending(10).await.unwrap(), 1);
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "aplicado"
    );
    assert!(load::<Subscription>(&f, CUENTA).await.is_some());
}

#[tokio::test]
async fn an_event_stuck_in_progress_is_reclaimed_after_its_lease() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    let key = deliver(&f, "evt_1", "subscription").await;
    // Simula un proceso que murió tras reclamar el evento.
    let mut event = load::<WebhookEvent>(&f, &key).await.unwrap();
    event.estado = "en_proceso".into();
    event.siguiente_intento_en = NOW + 60;
    f.store.transact(vec![store::put(&event)]).await.unwrap();
    f.cloud.apply_event(&key).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "en_proceso",
        "lease vigente: no se toca"
    );
    f.clock.advance(61);
    f.cloud.apply_event(&key).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "aplicado"
    );
}

#[tokio::test]
async fn a_second_live_subscription_of_the_same_account_does_not_overwrite_the_first() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    let first = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&first).await.unwrap();
    // El proveedor ahora solo conoce `sub_2` (otra suscripción vigente de la misma cuenta).
    let mut other = remote(ProviderSubStatus::Active, true, None);
    other.sub_ref = "sub_2".into();
    payments.set_subscription(other);
    let stray = deliver_ref(&f, "evt_2", "subscription", "sub_2").await;
    f.cloud.apply_event(&stray).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &stray).await.unwrap().estado,
        "descartado"
    );
    assert_eq!(
        load::<Subscription>(&f, CUENTA).await.unwrap().sub_ref,
        "sub_1"
    );
}

#[tokio::test]
async fn a_replacement_is_allowed_once_the_previous_subscription_is_terminal() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Canceled, true, None));
    let first = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&first).await.unwrap();
    let mut next = remote(ProviderSubStatus::Active, true, None);
    next.sub_ref = "sub_2".into();
    payments.set_subscription(next);
    let key = deliver_ref(&f, "evt_2", "subscription", "sub_2").await;
    f.cloud.apply_event(&key).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "aplicado"
    );
    assert_eq!(
        load::<Subscription>(&f, CUENTA).await.unwrap().sub_ref,
        "sub_2"
    );
}

#[tokio::test]
async fn an_event_for_an_unknown_subscription_fails_visibly_without_writing() {
    let (f, _) = setup();
    account(&f, CUENTA, "activa").await;
    let key = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&key).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "fallido"
    );
    assert!(load::<Subscription>(&f, CUENTA).await.is_none());
    assert!(load::<EntitlementsRec>(&f, CUENTA).await.is_none());
}

// ---------------------------------------------------------------- portal y cancelación

#[tokio::test]
async fn portal_and_cancel_need_a_subscription_and_cancel_converges_the_rights() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    assert_eq!(
        f.cloud.create_portal(&session).await.unwrap_err().code,
        Code::NoEncontrado
    );
    assert_eq!(
        f.cloud
            .cancel_subscription(&session)
            .await
            .unwrap_err()
            .code,
        Code::NoEncontrado
    );

    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    let key = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&key).await.unwrap();

    let portal = f.cloud.create_portal(&session).await.unwrap();
    assert_eq!(portal.portal_url, "https://portal.test/p/cus_1");
    let mia = f.cloud.cancel_subscription(&session).await.unwrap();
    assert!(mia.cancel_at_period_end);
    assert_eq!(payments.cancelled(), ["sub_1"]);
    assert_eq!(
        mia.derechos.version, 2,
        "cambió la entrada: sube la versión"
    );
}

#[tokio::test]
async fn a_live_subscription_blocks_a_new_checkout_even_while_it_is_ending() {
    // Regresión: permitir pagar de nuevo con `cancel_at_period_end` dejaba un cobro sin derechos,
    // porque `converge_subscription` no reemplaza una suscripción vigente.
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    let key = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&key).await.unwrap();
    let while_active = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap_err();
    assert_eq!(while_active.code, Code::SuscripcionActiva);
    f.cloud.cancel_subscription(&session).await.unwrap();
    let while_ending = f
        .cloud
        .create_checkout(&session, body(&f, 0))
        .await
        .unwrap_err();
    assert_eq!(while_ending.code, Code::SuscripcionActiva);
    assert!(
        payments.checkouts().is_empty(),
        "no se llegó a crear ninguna sesión de cobro"
    );
    assert!(
        store::find::<PaymentAttempt>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap()
            .is_empty(),
        "tampoco queda ningún intento reservado"
    );
}

#[tokio::test]
async fn a_new_checkout_is_allowed_once_the_previous_subscription_is_terminal() {
    let (f, payments) = setup();
    let session = account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Canceled, true, None));
    let key = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&key).await.unwrap();
    assert!(f.cloud.create_checkout(&session, body(&f, 0)).await.is_ok());
}

// ---------------------------------------------------------------- CT-WH-9

#[tokio::test]
async fn an_unavailable_store_rejects_the_webhook_and_a_redelivery_is_applied_later() {
    let (f, payments) = setup();
    account(&f, CUENTA, "activa").await;
    payments.set_subscription(remote(ProviderSubStatus::Active, true, None));
    f.store.set_ready(false);
    let err = f
        .cloud
        .receive_webhook(
            &Verifier {
                event_id: "evt_1",
                object_kind: "subscription",
                object_ref: "sub_1",
            },
            &BTreeMap::new(),
            b"{}",
        )
        .await
        .unwrap_err();
    assert_eq!(err.status, 503);
    assert!(
        store::find::<WebhookEvent>(f.store.as_ref(), &[], None, 5)
            .await
            .unwrap()
            .is_empty(),
        "nada persistido ni reconocido"
    );
    f.store.set_ready(true);
    let key = deliver(&f, "evt_1", "subscription").await;
    f.cloud.apply_event(&key).await.unwrap();
    assert_eq!(
        load::<WebhookEvent>(&f, &key).await.unwrap().estado,
        "aplicado"
    );
}
