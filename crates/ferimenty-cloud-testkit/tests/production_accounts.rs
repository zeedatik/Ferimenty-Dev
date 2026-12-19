use ferimenty_cloud_core::dto::{AceptacionEnvio, LoginPaso1, LoginPaso2, WebRegistro};
use ferimenty_cloud_core::error::Code;
use ferimenty_cloud_core::ports::{Currency, InvoiceStatus, MailKind, PlanKind};
use ferimenty_cloud_core::records::{Account, InvoiceRec, Subscription};
use ferimenty_cloud_core::store;
use ferimenty_cloud_testkit::fixture::{Fixture, NOW};
use std::net::Ipv4Addr;

#[tokio::test]
async fn verified_domain_access_and_exact_admin_share_the_normal_login() {
    let fixture = Fixture::new(|cfg| {
        cfg.production_accounts = true;
        cfg.admin_email = Some("owner@zeedatik.com".into());
    });
    let cloud = &fixture.cloud;
    let addresses = [
        ("Owner@ZeedaTik.com", "owner", "admin", true),
        ("worker@ferimenty.com", "worker", "usuario", true),
        ("team@zeedatik.com", "team", "usuario", true),
        ("owner+alias@zeedatik.com", "alias", "usuario", true),
        ("owner@zeedatik.com.example.net", "other", "usuario", false),
    ];
    let mut admin = None;
    for (offset, (email, username, role, permanent)) in addresses.into_iter().enumerate() {
        let net = cloud.net_id(Ipv4Addr::new(10, 0, offset as u8, 1).into(), NOW);
        cloud
            .web_registro(
                &net,
                WebRegistro {
                    correo: email.into(),
                    usuario: username.into(),
                    contrasena: "la clave de pruebas 392".into(),
                    aceptaciones: cloud
                        .legal()
                        .vigentes("registro", Some("es"))
                        .into_iter()
                        .filter(|doc| doc.modo == "aceptacion")
                        .map(|doc| AceptacionEnvio {
                            documento_codigo: doc.documento_codigo,
                            version: doc.version,
                            idioma: doc.idioma,
                            sha256: doc.sha256,
                        })
                        .collect(),
                    captcha_token: None,
                },
            )
            .await
            .unwrap();
        let challenge = cloud
            .web_login1(
                &net,
                LoginPaso1 {
                    correo: email.into(),
                    contrasena: "la clave de pruebas 392".into(),
                    captcha_token: None,
                },
            )
            .await
            .unwrap();
        assert!(cloud.authenticate_session(None).await.is_err());
        let code = fixture
            .mail
            .take()
            .into_iter()
            .find(|mail| mail.kind == MailKind::LoginCode)
            .unwrap()
            .vars["codigo"]
            .clone();
        let (sid, session) = cloud
            .web_login2(
                &net,
                LoginPaso2 {
                    desafio_id: challenge.desafio_id,
                    codigo: code,
                },
            )
            .await
            .unwrap();
        assert_eq!(session.rol.as_deref(), Some(role));
        let session = cloud.authenticate_session(Some(&sid)).await.unwrap();
        let access = cloud.my_subscription(&session).await.unwrap().derechos;
        assert_eq!(access.premium_permanente, permanent);
        assert_eq!(
            access.plan_efectivo,
            if permanent { "premium" } else { "gratis" }
        );
        assert!(access.premium_hasta_nominal.is_none());
        assert!(!access.puede_invitar_premium);
        if role == "admin" {
            admin = Some(session);
        } else {
            assert_eq!(
                cloud
                    .admin_users(&session, None, None)
                    .await
                    .err()
                    .unwrap()
                    .code,
                Code::Prohibido
            );
        }
    }
    let admin = admin.unwrap();
    let metrics = cloud.admin_metrics(&admin).await.unwrap();
    assert_eq!(metrics.premium_dominio, 4);
    assert_eq!(metrics.premium_pagado, 0);

    let rows = cloud
        .admin_users(&admin, None, Some("worker"))
        .await
        .unwrap()
        .usuarios;
    assert_eq!(rows[0].acceso, "dominio");
    assert!(!rows[0].es_admin);

    let paid = cloud
        .admin_users(&admin, None, Some("other"))
        .await
        .unwrap()
        .usuarios
        .remove(0);
    let subscription = Subscription {
        cuenta_id: paid.id,
        proveedor: "stripe".into(),
        sub_ref: "sub_test".into(),
        customer_ref: "customer_test".into(),
        estado_proveedor: "active".into(),
        plan: PlanKind::Mensual,
        moneda: Currency::USD,
        cancel_at_period_end: false,
        facturas: vec![InvoiceRec {
            invoice_ref: "inv_test".into(),
            estado: InvoiceStatus::Pagada,
            total_minor: 199,
            periodo_inicio: NOW - 60,
            periodo_fin: NOW + 86_400,
        }],
        sincronizado_en: NOW,
        v: 0,
    };
    cloud
        .store()
        .transact(vec![store::ins(&subscription)])
        .await
        .unwrap();
    let metrics = cloud.admin_metrics(&admin).await.unwrap();
    assert_eq!(metrics.premium_pagado, 1);
    assert_eq!(metrics.premium_dominio, 4);
    assert_eq!(
        cloud
            .admin_users(&admin, None, Some("other"))
            .await
            .unwrap()
            .usuarios[0]
            .acceso,
        "pago"
    );

    // Un rol antiguo en el registro no concede privilegios con la configuración de producción.
    let mut candidate = store::load::<Account>(cloud.store().as_ref(), &rows[0].id)
        .await
        .unwrap()
        .unwrap();
    candidate.rol = "admin".into();
    cloud
        .store()
        .transact(vec![store::put(&candidate)])
        .await
        .unwrap();
    let user = cloud
        .admin_users(&admin, None, Some("worker"))
        .await
        .unwrap()
        .usuarios
        .remove(0);
    assert!(!user.es_admin);
}
