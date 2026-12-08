//! Transferencia directa con activación manual: código y concepto, confirmación solo por
//! administradores, idempotencia, rechazo, transferencia tardía y vencimiento sin renovación.

use ferimenty_cloud_core::auth::SessionCtx;
use ferimenty_cloud_core::billing::OFFERS;
use ferimenty_cloud_core::dto::{AceptacionEnvio, CheckoutSolicitud};
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::records::{Account, AuditRec, PaymentAttempt};
use ferimenty_cloud_core::store::{self, DocStore};
use ferimenty_cloud_testkit::fixture::{FakePayments, Fixture, NOW};
use std::sync::Arc;

const MONTH: i64 = 30 * 86_400;

fn setup() -> (Fixture, Arc<FakePayments>) {
    let payments = Arc::new(FakePayments::default());
    (Fixture::with_payments(payments.clone(), |_| {}), payments)
}

async fn account(f: &Fixture, id: &str, rol: &str) -> SessionCtx {
    let acc = Account {
        id: id.into(),
        usuario: format!("user-{id}"),
        correo: format!("{id}@example.test"),
        estado: "activa".into(),
        rol: rol.into(),
        creado_en: NOW,
        correo_verificado_en: Some(NOW),
        riesgo: false,
        v: 0,
    };
    f.store.transact(vec![store::ins(&acc)]).await.unwrap();
    SessionCtx {
        cuenta_id: id.into(),
        usuario: acc.usuario,
        rol: rol.into(),
        sid_hash: "sid".into(),
        expira_en: NOW + 100_000_000,
    }
}

fn body(f: &Fixture) -> CheckoutSolicitud {
    let o = &OFFERS[0];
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
        plan: "mensual".into(),
        moneda: "USD".into(),
        oferta_id: o.id.into(),
        idioma: "es".into(),
        aceptaciones,
        importe_visible_minor: o.importe_minor,
    }
}

async fn audit_events(f: &Fixture) -> Vec<AuditRec> {
    store::find::<AuditRec>(f.store.as_ref(), &[], None, 100)
        .await
        .unwrap()
}

#[tokio::test]
async fn creating_gives_a_code_and_a_concept_with_the_email() {
    let (f, payments) = setup();
    let user = account(&f, "u1", "usuario").await;
    let r = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    assert!(
        r.codigo.starts_with("FER-") && r.codigo.len() == 10,
        "{}",
        r.codigo
    );
    assert_eq!(r.concepto, format!("{} u1@example.test", r.codigo));
    assert_eq!(
        (r.importe_visible_minor, r.moneda.as_str()),
        (OFFERS[0].importe_minor, "USD")
    );
    let attempt = store::load::<PaymentAttempt>(f.store.as_ref(), &r.intento_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (attempt.estado.as_str(), attempt.origen.as_str()),
        ("creado", "transferencia")
    );
    assert!(payments.checkouts().is_empty(), "no se toca la pasarela");
    // Un segundo intento mientras el primero vive no se permite.
    let again = f.cloud.transfer_create(&user, body(&f)).await.unwrap_err();
    assert_eq!(again.code, Code::IntentoEnCurso);
}

#[tokio::test]
async fn only_an_admin_can_confirm_or_reject() {
    let (f, _) = setup();
    let user = account(&f, "u1", "usuario").await;
    let r = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    for result in [
        f.cloud.admin_transfer_confirm(&user, &r.codigo, 199).await,
        f.cloud.admin_transfer_reject(&user, &r.codigo).await,
    ] {
        assert_eq!(result.unwrap_err().code, Code::Prohibido);
    }
    let mine = f.cloud.my_subscription(&user).await.unwrap();
    assert_eq!(mine.derechos.plan_efectivo, "gratis");
}

#[tokio::test]
async fn confirming_grants_premium_once_and_leaves_an_audit_trail() {
    let (f, payments) = setup();
    let user = account(&f, "u1", "usuario").await;
    let admin = account(&f, "root", "admin").await;
    let r = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    f.cloud
        .admin_transfer_confirm(&admin, &r.codigo, 199)
        .await
        .unwrap();
    let mine = f.cloud.my_subscription(&user).await.unwrap();
    assert_eq!(mine.derechos.plan_efectivo, "premium");
    assert!(mine.cancel_at_period_end, "sin renovación automática");
    let version = mine.derechos.version;
    // Repetir la confirmación no concede otro periodo ni sube la versión de los derechos.
    f.cloud
        .admin_transfer_confirm(&admin, &r.codigo, 199)
        .await
        .unwrap();
    assert_eq!(
        f.cloud
            .my_subscription(&user)
            .await
            .unwrap()
            .derechos
            .version,
        version
    );
    let attempt = store::load::<PaymentAttempt>(f.store.as_ref(), &r.intento_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(attempt.estado, "confirmado");
    let events = audit_events(&f).await;
    let confirmed: Vec<_> = events
        .iter()
        .filter(|e| e.evento == "transferencia_confirmada")
        .collect();
    assert_eq!(confirmed.len(), 1);
    assert_eq!(confirmed[0].detalle["admin"], "root");
    assert_eq!(confirmed[0].detalle["importe_minor"], "199");
    assert!(
        events
            .iter()
            .all(|e| e.detalle.values().all(|v| !v.contains('@'))),
        "la auditoría no lleva correos"
    );
    // Cancelar o abrir el portal no llega a la pasarela: la transferencia vence sola.
    f.cloud.cancel_subscription(&user).await.unwrap();
    assert!(f.cloud.create_portal(&user).await.is_err());
    assert!(payments.cancelled().is_empty() && payments.portals().is_empty());
}

#[tokio::test]
async fn a_wrong_amount_or_an_unknown_code_changes_nothing() {
    let (f, _) = setup();
    let user = account(&f, "u1", "usuario").await;
    let admin = account(&f, "root", "admin").await;
    let r = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    assert_eq!(
        f.cloud
            .admin_transfer_confirm(&admin, &r.codigo, 100)
            .await
            .unwrap_err()
            .code,
        Code::Validacion
    );
    for bad in ["FER-000000", "FER-zz", "x", "FER-1234567", "FER-ABCDEG"] {
        assert_eq!(
            f.cloud
                .admin_transfer_confirm(&admin, bad, 199)
                .await
                .unwrap_err()
                .code,
            Code::NoEncontrado,
            "{bad}"
        );
    }
    assert_eq!(
        f.cloud
            .my_subscription(&user)
            .await
            .unwrap()
            .derechos
            .plan_efectivo,
        "gratis"
    );
}

#[tokio::test]
async fn rejecting_frees_the_account_for_a_new_attempt() {
    let (f, _) = setup();
    let user = account(&f, "u1", "usuario").await;
    let admin = account(&f, "root", "admin").await;
    let first = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    f.cloud
        .admin_transfer_reject(&admin, &first.codigo)
        .await
        .unwrap();
    let second = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    assert_ne!(first.codigo, second.codigo);
    // Un código rechazado ya no se puede confirmar.
    assert!(
        f.cloud
            .admin_transfer_confirm(&admin, &first.codigo, 199)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_late_transfer_is_still_activated_and_marked_as_late() {
    let (f, _) = setup();
    let user = account(&f, "u1", "usuario").await;
    let admin = account(&f, "root", "admin").await;
    let r = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    f.clock.advance(8 * 86_400);
    f.cloud
        .admin_transfer_confirm(&admin, &r.codigo, 199)
        .await
        .unwrap();
    assert_eq!(
        f.cloud
            .my_subscription(&user)
            .await
            .unwrap()
            .derechos
            .plan_efectivo,
        "premium"
    );
    let events = audit_events(&f).await;
    let confirmed = events
        .iter()
        .find(|e| e.evento == "transferencia_confirmada")
        .unwrap();
    assert_eq!(confirmed.detalle["tarde"], "si");
}

#[tokio::test]
async fn when_the_period_ends_premium_lapses_and_a_new_payment_is_allowed() {
    let (f, _) = setup();
    let user = account(&f, "u1", "usuario").await;
    let admin = account(&f, "root", "admin").await;
    let r = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    f.cloud
        .admin_transfer_confirm(&admin, &r.codigo, 199)
        .await
        .unwrap();
    // Mientras dura, otro pago se rechaza.
    assert_eq!(
        f.cloud
            .transfer_create(&user, body(&f))
            .await
            .unwrap_err()
            .code,
        Code::SuscripcionActiva
    );
    f.clock.advance(MONTH + 1);
    assert_eq!(
        f.cloud
            .my_subscription(&user)
            .await
            .unwrap()
            .derechos
            .plan_efectivo,
        "gratis"
    );
    let renewed = f.cloud.transfer_create(&user, body(&f)).await.unwrap();
    assert_ne!(renewed.codigo, r.codigo);
}
