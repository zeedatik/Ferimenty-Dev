use ferimenty_cloud_adapter_stripe::{StripeConfig, StripePayments};
use ferimenty_cloud_core::ports::{
    CheckoutRequest, Currency, InvoiceStatus, PaymentProvider, PlanKind, ProviderSubStatus,
};
use ferimenty_cloud_testkit::TestClock;
use serde_json::json;
use std::sync::Arc;
use wiremock::matchers::{body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const NOW: i64 = 1_795_176_000;

fn payments(server: &MockServer) -> StripePayments {
    let mut config =
        StripeConfig::new("sk_test_SECRETO", "whsec_x", "price_mensual", "price_anual").unwrap();
    config.api_base = server.uri();
    StripePayments::new(config, Arc::new(TestClock::new(NOW))).unwrap()
}

fn request(plan: PlanKind, moneda: Currency) -> CheckoutRequest {
    CheckoutRequest {
        intento_id: "a".repeat(32),
        cuenta_id: "cuenta-1".into(),
        plan,
        moneda,
        oferta_id: "premium-mensual-usd-v1".into(),
        importe_visible_minor: 199,
        idempotency_key: format!("intento:{}", "a".repeat(32)),
    }
}

#[tokio::test]
async fn checkout_sends_the_price_metadata_and_idempotency_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/checkout/sessions"))
        .and(header("authorization", "Bearer sk_test_SECRETO"))
        .and(header("stripe-version", "2024-06-20"))
        .and(header("idempotency-key", format!("intento:{}", "a".repeat(32)).as_str()))
        .and(body_string_contains("mode=subscription"))
        .and(body_string_contains("line_items%5B0%5D%5Bprice%5D=price_anual"))
        .and(body_string_contains(format!("metadata%5Bintento_id%5D={}", "a".repeat(32))))
        .and(body_string_contains("subscription_data%5Bmetadata%5D%5Bcuenta_id%5D=cuenta-1"))
        .and(body_string_contains(format!("expires_at={}", NOW + 3600)))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"id": "cs_test_1", "url": "https://checkout.stripe.com/c/pay/cs_test_1", "expires_at": NOW + 3600}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let session = payments(&server)
        .create_checkout(request(PlanKind::Anual, Currency::USD))
        .await
        .unwrap();
    assert_eq!(session.session_id, "cs_test_1");
    assert_eq!(session.url, "https://checkout.stripe.com/c/pay/cs_test_1");
    assert_eq!(session.expira_en, NOW + 3600);
}

#[tokio::test]
async fn checkout_rejects_non_usd_without_calling_stripe() {
    let server = MockServer::start().await;
    let err = payments(&server)
        .create_checkout(request(PlanKind::Mensual, Currency::MXN))
        .await
        .unwrap_err();
    assert!(err.0.contains("USD"), "{err}");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn stripe_errors_never_leak_the_key_or_the_request() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(402).set_body_json(
            json!({"error": {"type": "card_error", "code": "card_declined", "message": "Bearer sk_test_SECRETO rechazada"}}),
        ))
        .mount(&server)
        .await;
    let err = payments(&server)
        .create_checkout(request(PlanKind::Mensual, Currency::USD))
        .await
        .unwrap_err();
    assert!(
        err.0.contains("402") && err.0.contains("card_declined"),
        "{err}"
    );
    assert!(
        !err.0.contains("SECRETO") && !err.0.contains("cuenta-1"),
        "{err}"
    );
}

fn subscription_json(price: &str) -> serde_json::Value {
    json!({
        "id": "sub_1", "customer": "cus_1", "status": "active", "currency": "usd",
        "cancel_at_period_end": true,
        "metadata": {"cuenta_id": "cuenta-1", "intento_id": "a".repeat(32)},
        "items": {"data": [{"price": {"id": price}}]}
    })
}

#[tokio::test]
async fn fetch_subscription_normalizes_state_plan_and_orders_invoices() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(subscription_json("price_mensual")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/invoices"))
        .and(query_param("subscription", "sub_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [
            {"id": "in_2", "status": "open", "total": 199, "created": 200,
             "lines": {"data": [{"period": {"start": 2000, "end": 3000}}]}},
            {"id": "in_1", "status": "paid", "total": 199, "created": 100,
             "lines": {"data": [{"period": {"start": 1000, "end": 2000}}]}},
        ]})))
        .mount(&server)
        .await;
    let sub = payments(&server)
        .fetch_subscription("sub_1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sub.estado, ProviderSubStatus::Active);
    assert_eq!(sub.plan, PlanKind::Mensual);
    assert_eq!(sub.moneda, Currency::USD);
    assert!(sub.cancel_at_period_end);
    assert_eq!(
        (sub.customer_ref.as_str(), sub.cuenta_id.as_str()),
        ("cus_1", "cuenta-1")
    );
    assert_eq!(sub.intento_id.as_deref(), Some("a".repeat(32).as_str()));
    let refs: Vec<_> = sub
        .facturas
        .iter()
        .map(|f| f.invoice_ref.as_str())
        .collect();
    assert_eq!(refs, ["in_1", "in_2"], "más antigua primero");
    assert_eq!(sub.facturas[0].estado, InvoiceStatus::Pagada);
    assert_eq!(sub.facturas[1].estado, InvoiceStatus::Abierta);
    assert_eq!(
        (sub.facturas[0].periodo_inicio, sub.facturas[0].periodo_fin),
        (1000, 2000)
    );
}

#[tokio::test]
async fn fetch_subscription_returns_none_for_resource_missing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(
            json!({"error": {"type": "invalid_request_error", "code": "resource_missing"}}),
        ))
        .mount(&server)
        .await;
    assert!(
        payments(&server)
            .fetch_subscription("sub_x")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn fetch_subscription_rejects_unknown_price_and_bad_references() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(subscription_json("price_ajeno")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/invoices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": []})))
        .mount(&server)
        .await;
    let p = payments(&server);
    assert!(
        p.fetch_subscription("sub_1")
            .await
            .unwrap_err()
            .0
            .contains("precio no configurado")
    );
    for bad in ["../x", "cus_1", "sub_1?x=1", ""] {
        assert!(p.fetch_subscription(bad).await.is_err(), "{bad}");
    }
}

#[tokio::test]
async fn portal_and_cancellation_call_the_expected_endpoints() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/billing_portal/sessions"))
        .and(body_string_contains("customer=cus_1"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"url": "https://billing.stripe.com/p/session/x"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/subscriptions/sub_1"))
        .and(body_string_contains("cancel_at_period_end=true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "sub_1"})))
        .expect(1)
        .mount(&server)
        .await;
    let p = payments(&server);
    assert_eq!(
        p.create_portal("cus_1").await.unwrap(),
        "https://billing.stripe.com/p/session/x"
    );
    p.cancel_at_period_end("sub_1").await.unwrap();
}

// ---------------------------------------------------------------- verify_offers

fn price_json(amount: i64, interval: &str) -> serde_json::Value {
    json!({"active": true, "currency": "usd", "unit_amount": amount,
           "recurring": {"interval": interval, "interval_count": 1}})
}

async fn mount_price(server: &MockServer, id: &str, body: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path(format!("/v1/prices/{id}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn offers_that_match_the_stripe_prices_are_accepted() {
    let server = MockServer::start().await;
    mount_price(&server, "price_mensual", price_json(199, "month")).await;
    mount_price(&server, "price_anual", price_json(1499, "year")).await;
    payments(&server).verify_offers().await.unwrap();
}

#[tokio::test]
async fn a_price_that_differs_from_its_offer_is_rejected() {
    for (monthly, annual, expected) in [
        (
            price_json(299, "month"),
            price_json(1499, "year"),
            "mensual",
        ),
        (price_json(199, "month"), price_json(1499, "month"), "anual"),
        (
            json!({"active": false, "currency": "usd", "unit_amount": 199, "recurring": {"interval": "month", "interval_count": 1}}),
            price_json(1499, "year"),
            "mensual",
        ),
        (
            json!({"active": true, "currency": "mxn", "unit_amount": 199, "recurring": {"interval": "month", "interval_count": 1}}),
            price_json(1499, "year"),
            "mensual",
        ),
        (
            json!({"active": true, "currency": "usd", "unit_amount": 199, "recurring": {"interval": "month", "interval_count": 3}}),
            price_json(1499, "year"),
            "mensual",
        ),
    ] {
        let server = MockServer::start().await;
        mount_price(&server, "price_mensual", monthly).await;
        mount_price(&server, "price_anual", annual).await;
        let err = payments(&server).verify_offers().await.unwrap_err();
        assert!(
            err.0.contains(expected) && err.0.contains("no coincide"),
            "{err}"
        );
    }
}

#[tokio::test]
async fn a_missing_price_is_reported_without_leaking_the_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(
            json!({"error": {"type": "invalid_request_error", "code": "resource_missing"}}),
        ))
        .mount(&server)
        .await;
    let err = payments(&server).verify_offers().await.unwrap_err();
    assert!(err.0.contains("no existe"), "{err}");
    assert!(!err.0.contains("SECRETO"), "{err}");
}
