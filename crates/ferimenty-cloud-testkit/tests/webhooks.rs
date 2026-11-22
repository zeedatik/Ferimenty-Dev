use async_trait::async_trait;
use ferimenty_cloud_core::records::WebhookEvent;
use ferimenty_cloud_core::store::{self, DocStore};
use ferimenty_cloud_core::subscriptions::{
    Provider, VerificationError, VerifiedEvent, WebhookVerifier,
};
use ferimenty_cloud_core::util::sha256_hex;
use ferimenty_cloud_testkit::fixture::Fixture;
use std::collections::BTreeMap;

struct Verifier(Provider);

#[async_trait]
impl WebhookVerifier for Verifier {
    fn provider(&self) -> Provider {
        self.0
    }

    async fn verify(
        &self,
        headers: &BTreeMap<String, String>,
        raw: &[u8],
    ) -> Result<VerifiedEvent, VerificationError> {
        match headers.get("signature-test").map(String::as_str) {
            Some("error") => return Err(VerificationError::Unavailable),
            Some("valid") if raw == b"evento local" => {}
            _ => return Err(VerificationError::Invalid),
        }
        Ok(VerifiedEvent {
            event_id: "event_test_1".into(),
            kind: "tipo.irrelevante".into(),
            object_kind: "subscription".into(),
            object_ref: "sub_1".into(),
            economic_key: "sub_1:invoice_1".into(),
        })
    }
}

fn headers(value: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("signature-test".into(), value.into())])
}

#[tokio::test]
async fn verified_delivery_is_idempotent_by_provider_before_acknowledgement() {
    let f = Fixture::new(|_| {});
    let body = b"evento local";
    for provider in [Provider::Stripe, Provider::Stripe, Provider::PayPal] {
        f.cloud
            .receive_webhook(&Verifier(provider), &headers("valid"), body)
            .await
            .unwrap();
    }
    for provider in ["stripe", "paypal"] {
        let row =
            store::load::<WebhookEvent>(f.store.as_ref(), &format!("{provider}:event_test_1"))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(row.estado, "pendiente");
        assert_eq!(row.v, 1);
        assert_eq!(row.payload_hash, sha256_hex(body));
        assert!(row.efectos.is_empty());
    }
    for untouched in ["suscripciones", "derechos", "intentos_pago"] {
        assert!(
            f.store
                .find(untouched, &[], None, 10)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test]
async fn invalid_or_unavailable_verification_persists_nothing() {
    let f = Fixture::new(|_| {});
    for (signature, status) in [("invalid", 400), ("error", 503)] {
        let response = f
            .cloud
            .receive_webhook(
                &Verifier(Provider::PayPal),
                &headers(signature),
                b"evento local",
            )
            .await
            .unwrap_err();
        assert_eq!(response.status, status);
    }
    assert!(
        f.store
            .find("eventos_webhook", &[], None, 10)
            .await
            .unwrap()
            .is_empty()
    );
}
