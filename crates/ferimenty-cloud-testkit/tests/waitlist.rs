use async_trait::async_trait;
use ferimenty_cloud_core::ApiError;
use ferimenty_cloud_core::dto::{Consentimiento, RegistroAnticipado};
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::ports::MailKind;
use ferimenty_cloud_core::ratelimit::NetId;
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_cloud_testkit::fixture::Fixture;

struct Captcha;

#[async_trait]
impl CaptchaVerifier for Captcha {
    async fn verify(&self, token: &str) -> Result<bool, ApiError> {
        Ok(token == "test-only")
    }
}

fn consent() -> Consentimiento {
    Consentimiento {
        texto_version: "w0-1".into(),
        sha256: "b".repeat(64),
    }
}

fn signup(email: &str) -> RegistroAnticipado {
    RegistroAnticipado {
        correo: email.into(),
        consentimiento: consent(),
        captcha_token: "test-only".into(),
    }
}

#[tokio::test]
async fn confirm_reserves_the_last_slot_atomically_and_unsubscribe_releases_it() {
    let f = Fixture::new(|cfg| {
        cfg.waitlist_consent = Some(consent());
        cfg.waitlist_cap = 1;
    });
    let net = NetId("net".into());
    for email in ["uno@example.test", " UNO@example.test ", "dos@example.test"] {
        f.cloud
            .waitlist_signup(&net, signup(email), &Captcha)
            .await
            .unwrap();
    }
    let mail = f.mail.take();
    assert_eq!(mail.len(), 2);
    assert!(mail.iter().all(|m| m.kind == MailKind::WaitlistConfirm));
    let token_a = &mail[0].vars["token"];
    let token_b = &mail[1].vars["token"];
    let (first, second) = tokio::join!(
        f.cloud.waitlist_confirm(&net, token_a),
        f.cloud.waitlist_confirm(&net, token_b)
    );
    let (winner, retry, error) = if first.is_ok() {
        (token_a, token_b, second.unwrap_err())
    } else {
        (token_b, token_a, first.unwrap_err())
    };
    assert_eq!(error.code, Code::CupoLleno);
    assert_eq!(
        f.cloud
            .waitlist_confirm(&net, winner)
            .await
            .unwrap_err()
            .code,
        Code::Gone
    );
    let welcome = f.mail.take();
    assert_eq!(welcome.len(), 1);
    assert_eq!(welcome[0].kind, MailKind::WaitlistWelcome);
    let cancel = &welcome[0].vars["baja_token"];
    f.cloud.waitlist_unsubscribe(&net, cancel).await.unwrap();
    f.cloud.waitlist_unsubscribe(&net, cancel).await.unwrap();
    f.cloud.waitlist_confirm(&net, retry).await.unwrap();
}

#[tokio::test]
async fn requires_captcha_and_current_consent_and_rejects_expired_confirmation() {
    let f = Fixture::new(|cfg| cfg.waitlist_consent = Some(consent()));
    let net = NetId("net".into());
    let mut wrong = signup("uno@example.test");
    wrong.captcha_token = "invalid".into();
    assert_eq!(
        f.cloud
            .waitlist_signup(&net, wrong, &Captcha)
            .await
            .unwrap_err()
            .code,
        Code::Validacion
    );
    let mut wrong = signup("uno@example.test");
    wrong.consentimiento.texto_version = "old".into();
    assert_eq!(
        f.cloud
            .waitlist_signup(&net, wrong, &Captcha)
            .await
            .unwrap_err()
            .code,
        Code::Validacion
    );
    assert!(f.mail.take().is_empty());
    f.cloud
        .waitlist_signup(&net, signup("uno@example.test"), &Captcha)
        .await
        .unwrap();
    let token = f.mail.take().pop().unwrap().vars["token"].clone();
    f.clock.advance(f.cloud.config().waitlist_confirm_ttl_secs);
    assert_eq!(
        f.cloud
            .waitlist_confirm(&net, &token)
            .await
            .unwrap_err()
            .code,
        Code::Gone
    );
}
