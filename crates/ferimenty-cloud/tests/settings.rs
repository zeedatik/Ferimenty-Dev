use ferimenty_cloud::dev::dev_keys;
use ferimenty_cloud::{Settings, SettingsError};
use std::collections::HashMap;

fn env(extra: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let mut vars: HashMap<String, String> = HashMap::from([
        ("FERIMENTY_CLOUD_DEV".into(), "1".into()),
        ("FERIMENTY_CLOUD_TLS_CERT".into(), "cert.pem".into()),
        ("FERIMENTY_CLOUD_TLS_KEY".into(), "key.pem".into()),
        ("FERIMENTY_CLOUD_MASTER_SECRET".into(), "ab".repeat(32)),
    ]);
    for (k, v) in extra {
        vars.insert((*k).into(), (*v).into());
    }
    move |name| vars.get(name).cloned()
}

const STRIPE: [(&str, &str); 4] = [
    ("STRIPE_SECRET_KEY", "sk_test_SECRETO"),
    ("STRIPE_WEBHOOK_SECRET", "whsec_OCULTO"),
    ("STRIPE_PRICE_MENSUAL_USD", "price_m"),
    ("STRIPE_PRICE_ANUAL_USD", "price_a"),
];

#[test]
fn defaults_are_loopback_and_without_stripe() {
    let s = Settings::from_env(env(&[])).unwrap();
    assert!(s.bind.ip().is_loopback());
    assert!(s.stripe.is_none());
    assert_eq!(s.tls.cert.to_str(), Some("cert.pem"));
    assert_eq!(s.mongo_db, "ferimenty_cloud");
}

#[test]
fn it_refuses_to_start_outside_development_mode() {
    let get = |name: &str| (name == "FERIMENTY_CLOUD_MASTER_SECRET").then(|| "ab".repeat(32));
    assert!(matches!(
        Settings::from_env(get),
        Err(SettingsError::Refused(_))
    ));
    assert!(matches!(
        Settings::from_env(env(&[("FERIMENTY_CLOUD_DEV", "0")])),
        Err(SettingsError::Refused(_))
    ));
}

#[test]
fn it_refuses_a_public_bind_and_a_weak_secret() {
    assert!(matches!(
        Settings::from_env(env(&[("FERIMENTY_CLOUD_BIND", "0.0.0.0:8790")])),
        Err(SettingsError::Refused(_))
    ));
    assert_eq!(
        Settings::from_env(env(&[("FERIMENTY_CLOUD_MASTER_SECRET", "abcd")])).unwrap_err(),
        SettingsError::Invalid("FERIMENTY_CLOUD_MASTER_SECRET")
    );
    assert_eq!(
        Settings::from_env(env(&[("FERIMENTY_CLOUD_MASTER_SECRET", "no-es-hex")])).unwrap_err(),
        SettingsError::Invalid("FERIMENTY_CLOUD_MASTER_SECRET")
    );
}

#[test]
fn stripe_is_all_or_nothing_and_test_mode_only() {
    let s = Settings::from_env(env(&STRIPE)).unwrap();
    assert!(s.stripe.is_some());
    let partial: Vec<_> = STRIPE.iter().copied().take(3).collect();
    assert!(matches!(
        Settings::from_env(env(&partial)),
        Err(SettingsError::Refused(_))
    ));
    let mut live = STRIPE;
    live[0] = ("STRIPE_SECRET_KEY", "sk_live_abc");
    assert!(matches!(
        Settings::from_env(env(&live)),
        Err(SettingsError::Stripe(_))
    ));
}

#[test]
fn settings_debug_and_errors_never_print_secrets() {
    let s = Settings::from_env(env(&STRIPE)).unwrap();
    let text = format!("{s:?}");
    assert!(
        !text.contains("SECRETO") && !text.contains("OCULTO") && !text.contains(&"ab".repeat(32)),
        "{text}"
    );
    let mut live = STRIPE;
    live[0] = ("STRIPE_SECRET_KEY", "sk_live_MUYSECRETA");
    let err = Settings::from_env(env(&live)).unwrap_err().to_string();
    assert!(!err.contains("MUYSECRETA"), "{err}");
}

#[test]
fn dev_keys_are_deterministic_for_one_secret_and_differ_across_secrets() {
    let a = dev_keys(&[7; 32], 1_795_176_000).unwrap();
    let b = dev_keys(&[7; 32], 1_795_176_000).unwrap();
    let c = dev_keys(&[8; 32], 1_795_176_000).unwrap();
    assert_eq!(a.root_pk, b.root_pk);
    assert_ne!(a.root_pk, c.root_pk);
    assert_eq!(a.kid, "svc-dev");
}

#[test]
fn tls_is_required_even_on_loopback() {
    let without_cert = [
        ("FERIMENTY_CLOUD_TLS_CERT", ""),
        ("FERIMENTY_CLOUD_TLS_KEY", ""),
    ];
    assert_eq!(
        Settings::from_env(env(&without_cert)).unwrap_err(),
        SettingsError::Missing("FERIMENTY_CLOUD_TLS_CERT")
    );
    assert_eq!(
        Settings::from_env(env(&[("FERIMENTY_SITE_ORIGIN", "http://ferimenty.test")])).unwrap_err(),
        SettingsError::Invalid("FERIMENTY_SITE_ORIGIN")
    );
    assert_eq!(
        Settings::from_env(env(&[("FERIMENTY_SITE_ORIGIN", "http://127.0.0.1:8790")])).unwrap_err(),
        SettingsError::Invalid("FERIMENTY_SITE_ORIGIN")
    );
    let mut stripe = STRIPE.to_vec();
    stripe.push(("STRIPE_API_BASE", "http://127.0.0.1:9000"));
    assert_eq!(
        Settings::from_env(env(&stripe)).unwrap_err(),
        SettingsError::Invalid("STRIPE_API_BASE")
    );
}

#[test]
fn production_requires_real_adapters_and_authenticated_mongo() {
    let mut vars = vec![
        ("FERIMENTY_CLOUD_DEV", ""),
        ("FERIMENTY_CLOUD_PROD", "1"),
        ("FERIMENTY_CLOUD_BIND", "0.0.0.0:8443"),
        ("FERIMENTY_RESEND_FROM", "avisos@example.test"),
        ("FERIMENTY_TURNSTILE_SECRET", "captcha-fixture"),
        ("FERIMENTY_CLOUD_ROOT_PUBLIC", "public-fixture"),
        ("FERIMENTY_CLOUD_SIGNING_KEY", "private-fixture"),
        ("FERIMENTY_CLOUD_SIGNING_KID", "svc-prod-1"),
        ("FERIMENTY_CLOUD_KEYSET_FILE", "service.fks1"),
        ("FERIMENTY_CLOUD_MAIL_DB", "outbox.sqlite"),
        (
            "FERIMENTY_WAITLIST_CONSENT_SHA256",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ),
        (
            "FERIMENTY_MONGO_URI",
            "mongodb://mongo:27017/ferimenty_cloud",
        ),
    ];
    assert_eq!(
        Settings::from_env(env(&vars)).unwrap_err(),
        SettingsError::Missing("FERIMENTY_RESEND_API_KEY")
    );
    vars.push(("FERIMENTY_RESEND_API_KEY", "resend-fixture"));
    assert_eq!(
        Settings::from_env(env(&vars)).unwrap_err(),
        SettingsError::Invalid("FERIMENTY_MONGO_URI")
    );
    vars.push((
        "FERIMENTY_MONGO_URI",
        "mongodb://app:fake@mongo/ferimenty_cloud",
    ));
    let settings = Settings::from_env(env(&vars)).unwrap();
    assert!(settings.production.is_some());
    assert!(settings.dev_mail_file.is_none());
    assert!(!format!("{settings:?}").contains("fixture"));
    vars.push(("FERIMENTY_CLOUD_DEV_MAIL_FILE", "correo.jsonl"));
    assert!(matches!(
        Settings::from_env(env(&vars)),
        Err(SettingsError::Refused(_))
    ));
}
