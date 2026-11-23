use ferimenty_cloud_adapter_stripe::{StripeConfig, StripeWebhookVerifier};
use ferimenty_cloud_core::subscriptions::{VerificationError, WebhookVerifier};
use ferimenty_cloud_core::util::hmac_hex;
use ferimenty_cloud_testkit::TestClock;
use std::collections::BTreeMap;
use std::sync::Arc;

const NOW: i64 = 1_795_176_000;
const SECRET: &str = "whsec_test_secret";

fn verifier() -> StripeWebhookVerifier {
    let config = StripeConfig::new("sk_test_x", SECRET, "price_m", "price_a").unwrap();
    StripeWebhookVerifier::new(&config, Arc::new(TestClock::new(NOW)))
}

fn sign(secret: &str, t: i64, body: &[u8]) -> String {
    hmac_hex(secret.as_bytes(), &[t.to_string().as_bytes(), b".", body])
}

fn headers(value: String) -> BTreeMap<String, String> {
    BTreeMap::from([("stripe-signature".to_string(), value)])
}

fn signed(body: &[u8]) -> BTreeMap<String, String> {
    headers(format!("t={NOW},v1={}", sign(SECRET, NOW, body)))
}

fn event(kind: &str, object: serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "id": "evt_1", "type": kind, "data": {"object": object}
    }))
    .unwrap()
}

#[tokio::test]
async fn a_valid_signature_yields_the_normalized_event() {
    let body = event(
        "invoice.paid",
        serde_json::json!({"id": "in_9", "subscription": "sub_7"}),
    );
    let e = verifier().verify(&signed(&body), &body).await.unwrap();
    assert_eq!(e.event_id, "evt_1");
    assert_eq!(e.kind, "invoice.paid");
    assert_eq!(
        (e.object_kind.as_str(), e.object_ref.as_str()),
        ("subscription", "sub_7")
    );
    assert_eq!(e.economic_key, "stripe:invoice:in_9:paid");
}

#[tokio::test]
async fn checkout_and_subscription_events_route_to_the_subscription() {
    let body = event(
        "checkout.session.completed",
        serde_json::json!({"id": "cs_1", "subscription": "sub_7"}),
    );
    let e = verifier().verify(&signed(&body), &body).await.unwrap();
    assert_eq!(e.object_ref, "sub_7");
    assert_eq!(e.economic_key, "stripe:checkout:cs_1:completed");

    let body = event(
        "customer.subscription.updated",
        serde_json::json!({"id": "sub_7"}),
    );
    let e = verifier().verify(&signed(&body), &body).await.unwrap();
    assert_eq!(e.object_ref, "sub_7");
    // Eventos de la misma suscripción NO colapsan: la clave incluye el id del evento.
    assert_eq!(e.economic_key, "stripe:subscription:sub_7:evt_1");
}

#[tokio::test]
async fn irrelevant_events_are_normalized_as_other() {
    let body = event("charge.refunded", serde_json::json!({"id": "ch_1"}));
    let e = verifier().verify(&signed(&body), &body).await.unwrap();
    assert_eq!(
        (e.object_kind.as_str(), e.object_ref.as_str()),
        ("other", "ch_1")
    );
}

#[tokio::test]
async fn tampered_body_wrong_secret_and_missing_header_are_invalid() {
    let body = event(
        "invoice.paid",
        serde_json::json!({"id": "in_9", "subscription": "sub_7"}),
    );
    let v = verifier();
    let mut tampered = body.clone();
    tampered.push(b' ');
    assert_eq!(
        v.verify(&signed(&body), &tampered).await.unwrap_err(),
        VerificationError::Invalid
    );
    let other = headers(format!("t={NOW},v1={}", sign("whsec_otro", NOW, &body)));
    assert_eq!(
        v.verify(&other, &body).await.unwrap_err(),
        VerificationError::Invalid
    );
    assert_eq!(
        v.verify(&BTreeMap::new(), &body).await.unwrap_err(),
        VerificationError::Invalid
    );
    assert_eq!(
        v.verify(&headers("basura".into()), &body)
            .await
            .unwrap_err(),
        VerificationError::Invalid
    );
}

#[tokio::test]
async fn timestamps_outside_the_tolerance_are_invalid() {
    let body = event(
        "invoice.paid",
        serde_json::json!({"id": "in_9", "subscription": "sub_7"}),
    );
    let v = verifier();
    for t in [NOW - 301, NOW + 301] {
        let h = headers(format!("t={t},v1={}", sign(SECRET, t, &body)));
        assert_eq!(
            v.verify(&h, &body).await.unwrap_err(),
            VerificationError::Invalid,
            "t={t}"
        );
    }
    for t in [NOW - 300, NOW + 300] {
        let h = headers(format!("t={t},v1={}", sign(SECRET, t, &body)));
        assert!(v.verify(&h, &body).await.is_ok(), "t={t}");
    }
}

#[tokio::test]
async fn any_v1_signature_may_match_during_secret_rotation() {
    let body = event(
        "invoice.paid",
        serde_json::json!({"id": "in_9", "subscription": "sub_7"}),
    );
    let h = headers(format!(
        "t={NOW},v1={},v1={}",
        sign("whsec_viejo", NOW, &body),
        sign(SECRET, NOW, &body)
    ));
    assert!(verifier().verify(&h, &body).await.is_ok());
}

#[tokio::test]
async fn a_signed_body_that_is_not_an_event_is_invalid() {
    let body = b"no es json".to_vec();
    assert_eq!(
        verifier().verify(&signed(&body), &body).await.unwrap_err(),
        VerificationError::Invalid
    );
}
