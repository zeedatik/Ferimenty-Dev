use ferimenty_cloud_adapter_stripe::{ConfigError, StripeConfig};

#[test]
fn live_and_unknown_keys_are_rejected() {
    for key in ["sk_live_abc", "pk_test_abc", "", "rk_live_abc"] {
        assert_eq!(
            StripeConfig::new(key, "whsec_x", "price_m", "price_a").unwrap_err(),
            ConfigError::NotTestKey,
            "{key}"
        );
    }
    assert!(StripeConfig::new("sk_test_abc", "whsec_x", "price_m", "price_a").is_ok());
    assert!(StripeConfig::new("rk_test_abc", "whsec_x", "price_m", "price_a").is_ok());
}

#[test]
fn missing_fields_are_reported() {
    assert_eq!(
        StripeConfig::new("sk_test_abc", "", "price_m", "price_a").unwrap_err(),
        ConfigError::Missing("webhook_secret")
    );
    assert_eq!(
        StripeConfig::new("sk_test_abc", "whsec_x", "", "price_a").unwrap_err(),
        ConfigError::Missing("price_mensual_usd")
    );
}

#[test]
fn debug_output_never_contains_secrets() {
    let config = StripeConfig::new(
        "sk_test_SECRETO123",
        "whsec_OCULTO456",
        "price_m",
        "price_a",
    )
    .unwrap();
    let text = format!("{config:?}");
    assert!(
        !text.contains("SECRETO123") && !text.contains("OCULTO456"),
        "{text}"
    );
}
