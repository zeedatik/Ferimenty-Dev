use ferimenty_cloud_core::auth::SessionCtx;
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::ports::MailKind;
use ferimenty_cloud_core::records::{Account, SocialState};
use ferimenty_cloud_core::social::{SocialNetwork, SocialSubmission};
use ferimenty_cloud_core::store::{self, DocStore};
use ferimenty_cloud_testkit::fixture::{Fixture, NOW};
use ferimenty_licensing::time::SECS_PER_DAY;

async fn account(f: &Fixture, id: &str, role: &str) -> SessionCtx {
    let acc = Account {
        id: id.into(),
        usuario: id.into(),
        correo: format!("{id}@example.test"),
        estado: "activa".into(),
        rol: role.into(),
        creado_en: NOW,
        correo_verificado_en: Some(NOW),
        riesgo: false,
        v: 0,
    };
    f.store.transact(vec![store::ins(&acc)]).await.unwrap();
    SessionCtx {
        cuenta_id: acc.id,
        usuario: acc.usuario,
        rol: acc.rol,
        sid_hash: "test-sid".into(),
        expira_en: NOW + 10 * SECS_PER_DAY,
    }
}

fn submission(red: &str, usuario: &str) -> SocialSubmission {
    SocialSubmission {
        red: red.into(),
        usuario: usuario.into(),
    }
}

#[tokio::test]
async fn social_coupons_are_reviewed_delayed_and_redeemed_atomically() {
    let f = Fixture::new(|cfg| {
        cfg.social_networks = ["red-a", "red-b", "red-c"]
            .into_iter()
            .map(|id| SocialNetwork {
                id: id.into(),
                nombre: id.into(),
                url: format!("https://example.test/{id}"),
            })
            .collect();
    });
    let admin = account(&f, "reviewer", "admin").await;
    let user = account(&f, "owner", "usuario").await;
    let other = account(&f, "other", "usuario").await;
    let c = &f.cloud;
    assert!(
        c.submit_social(&user, vec![submission("no-existe", "ana")])
            .await
            .is_err()
    );
    let wallet = c
        .submit_social(
            &user,
            vec![submission("red-a", "@Ana"), submission("red-b", "ana2")],
        )
        .await
        .unwrap();
    assert!(
        wallet
            .cupones
            .iter()
            .all(|p| p.estado == SocialState::Pendiente)
    );
    let first = wallet.cupones[0].id.clone();
    assert_eq!(
        c.pending_social(&user).await.unwrap_err().code,
        Code::Prohibido
    );
    assert_eq!(
        c.review_social(&user, &first, 0, true)
            .await
            .unwrap_err()
            .code,
        Code::Prohibido
    );
    assert!(c.redeem_social(&user, vec![first.clone()]).await.is_err());

    c.submit_social(&other, vec![submission("red-a", "ana")])
        .await
        .unwrap();
    let claims = c.pending_social(&admin).await.unwrap();
    for claim in claims
        .iter()
        .filter(|claim| claim.cuenta_id == user.cuenta_id)
    {
        c.review_social(&admin, &claim.id, claim.v, true)
            .await
            .unwrap();
    }
    let duplicate = claims
        .iter()
        .find(|claim| claim.cuenta_id == other.cuenta_id)
        .unwrap();
    assert_eq!(
        c.review_social(&admin, &duplicate.id, duplicate.v, true)
            .await
            .unwrap_err()
            .code,
        Code::OperacionDistinta
    );
    assert!(c.redeem_social(&other, vec![first]).await.is_err());
    c.send_social_mail(20).await.unwrap();
    c.send_social_mail(20).await.unwrap();
    let messages = f.mail.take();
    assert_eq!(messages.len(), 2);
    assert_ne!(messages[0].idem, messages[1].idem);
    assert!(
        messages
            .iter()
            .all(|m| m.kind == MailKind::SocialCouponReady && m.to == "owner@example.test")
    );

    f.clock.advance(3 * SECS_PER_DAY);
    assert_eq!(
        c.my_subscription(&user)
            .await
            .unwrap()
            .derechos
            .plan_efectivo,
        "gratis"
    );
    let ids: Vec<_> = wallet.cupones.into_iter().map(|cup| cup.id).collect();
    let cut = c.redeem_social(&user, ids.clone()).await.unwrap();
    assert!(
        cut.cupones
            .iter()
            .all(|p| p.estado == SocialState::Canjeado)
    );
    assert_eq!(
        cut.premium_hasta,
        Some(ferimenty_cloud_core::time::rfc3339(NOW + 5 * SECS_PER_DAY))
    );
    assert_eq!(
        c.redeem_social(&user, ids).await.unwrap().premium_hasta,
        cut.premium_hasta
    );
    let rights = c.my_subscription(&user).await.unwrap().derechos;
    assert_eq!(rights.plan_efectivo, "premium");
    assert!(!rights.puede_invitar_premium);

    c.submit_social(&user, vec![submission("red-c", "ana3")])
        .await
        .unwrap();
    let claim = c
        .pending_social(&admin)
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.red == "red-c")
        .unwrap();
    c.review_social(&admin, &claim.id, claim.v, true)
        .await
        .unwrap();
    let extension = c.redeem_social(&user, vec![claim.id]).await.unwrap();
    assert_eq!(extension.premium_desde, cut.premium_desde);
    assert_eq!(
        extension.premium_hasta,
        Some(ferimenty_cloud_core::time::rfc3339(NOW + 6 * SECS_PER_DAY))
    );
    f.clock.advance(3 * SECS_PER_DAY);
    assert_eq!(
        c.my_subscription(&user)
            .await
            .unwrap()
            .derechos
            .plan_efectivo,
        "gratis"
    );
}
