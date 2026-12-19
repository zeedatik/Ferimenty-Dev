//! Servidor Cloud. Variables de entorno: ver `Settings::from_env`.

use axum::serve::ListenerExt;
use ferimenty_cloud::Settings;
use ferimenty_cloud::dev::{
    DevCaptcha, DisabledPayments, FileMailer, OsRandom, SystemClock, dev_keys,
};
use ferimenty_cloud::production::{self, ResendMailer, Turnstile};
use ferimenty_cloud_adapter_http::{production_router, router_with_billing};
use ferimenty_cloud_adapter_mongo::MongoStore;
use ferimenty_cloud_adapter_stripe::{StripePayments, StripeWebhookVerifier};
use ferimenty_cloud_core::Cloud;
use ferimenty_cloud_core::config::CloudConfig;
use ferimenty_cloud_core::dto::Consentimiento;
use ferimenty_cloud_core::legal::LegalCatalog;
use ferimenty_cloud_core::ports::{Clock, Mailer, PaymentProvider};
use ferimenty_cloud_core::service::Deps;
use ferimenty_cloud_core::social::{MAX_NETWORKS, SocialNetwork};
use ferimenty_cloud_core::subscriptions::WebhookVerifier;
use ferimenty_cloud_core::waitlist::CaptchaVerifier;
use ferimenty_transport_tls as tls;
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

/// Cada cuánto se barren los eventos pendientes (barrido mínimo, no el trabajador completo de H-01).
const SWEEP_EVERY: Duration = Duration::from_secs(30);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let settings = Settings::from_env(|name| std::env::var(name).ok())?;
    tracing::info!(?settings, "iniciando ferimenty-cloud");

    let acceptor = tls::load(&settings.tls.cert, &settings.tls.key)?;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let mut cfg = CloudConfig {
        social_networks: social_networks()?,
        site_origin: settings.site_origin.clone(),
        api_host: settings.api_host.clone(),
        transfer_enabled: std::env::var("FERIMENTY_CLOUD_TRANSFER").is_ok_and(|v| v == "1"),
        ..CloudConfig::default()
    };
    let is_prod = settings.production.is_some();
    let (keys, mailer, captcha): (_, Arc<dyn Mailer>, Arc<dyn CaptchaVerifier>) =
        if let Some(prod) = &settings.production {
            let keys = production::service_keys(prod, settings.master_secret, clock.now())?;
            let client = production::provider_client()?;
            let site = Url::parse(&settings.site_origin)?;
            let captcha = Arc::new(Turnstile {
                client: client.clone(),
                secret: prod.turnstile_secret.clone(),
                hostname: site.host_str().ok_or("falta hostname del sitio")?.into(),
            });
            // Solo la cuenta del proceso accede al contenido pendiente de envío.
            let mail = Arc::new(ResendMailer::new(prod, client, site, clock.clone())?);
            let worker = mail.clone();
            tokio::spawn(async move { worker.run().await });
            cfg.production_accounts = true;
            cfg.admin_email = prod.admin_email.clone();
            cfg.waitlist_consent = Some(Consentimiento {
                texto_version: "w0-2026-11-borrador".into(),
                sha256: prod.waitlist_consent_sha256.clone(),
            });
            (keys, mail, captcha)
        } else {
            (
                dev_keys(&settings.master_secret, clock.now())?,
                Arc::new(FileMailer::new(settings.dev_mail_file)),
                Arc::new(DevCaptcha),
            )
        };
    let store = MongoStore::connect(&settings.mongo_uri, &settings.mongo_db)
        .await
        .map_err(|_| "falló la conexión o inicialización de MongoDB")?;

    let (payments, verifier): (Arc<dyn PaymentProvider>, Option<Arc<dyn WebhookVerifier>>) =
        match settings.stripe {
            Some(stripe) => {
                let verifier = StripeWebhookVerifier::new(&stripe.config, clock.clone());
                let payments = StripePayments::new(stripe.config, clock.clone())?;
                // El importe aceptado por la persona debe ser el que Stripe cobra.
                payments.verify_offers().await?;
                (Arc::new(payments), Some(Arc::new(verifier)))
            }
            None => {
                tracing::warn!("Stripe no configurado: los cobros quedan deshabilitados");
                (Arc::new(DisabledPayments), None)
            }
        };

    let cloud = Cloud::new(Deps {
        store: Arc::new(store),
        clock,
        rng: Arc::new(OsRandom),
        mailer,
        payments,
        keys,
        cfg,
        legal: LegalCatalog::provisional(),
    });

    // Recupera eventos que quedaron pendientes (arranque) y los barre cada tanto.
    let sweeper = cloud.clone();
    tokio::spawn(async move {
        loop {
            match sweeper.process_pending(50).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(eventos = n, "eventos pendientes procesados"),
                Err(_) => tracing::warn!("no se pudo barrer eventos pendientes"),
            }
            if sweeper.send_social_mail(50).await.is_err() {
                tracing::warn!("no se pudo barrer el correo de cupones");
            }
            tokio::time::sleep(SWEEP_EVERY).await;
        }
    });

    let app = if is_prod {
        production_router(cloud, captcha)
    } else {
        router_with_billing(cloud, captcha, verifier)
    };
    let listener = tokio::net::TcpListener::bind(settings.bind).await?;
    tracing::info!(bind = %settings.bind, "escuchando por HTTPS");
    axum::serve(
        tls::Listener::new(listener, acceptor).tap_io(|stream| {
            let _ = stream.get_ref().0.set_nodelay(true);
        }),
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! { _ = terminate.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn social_networks() -> Result<Vec<SocialNetwork>, Box<dyn std::error::Error>> {
    let raw = match std::env::var("FERIMENTY_SOCIAL_NETWORKS_JSON") {
        Ok(raw) => raw,
        Err(std::env::VarError::NotPresent) => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let networks: Vec<SocialNetwork> = serde_json::from_str(&raw)?;
    let mut ids = BTreeSet::new();
    if networks.len() > MAX_NETWORKS {
        return Err("demasiadas redes en FERIMENTY_SOCIAL_NETWORKS_JSON".into());
    }
    for net in &networks {
        let url = Url::parse(&net.url)?;
        if net.id.is_empty()
            || net.id.len() > 32
            || !net
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !ids.insert(net.id.as_str())
            || net.nombre.trim().is_empty()
            || net.nombre.chars().count() > 64
            || url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("red inválida en FERIMENTY_SOCIAL_NETWORKS_JSON".into());
        }
    }
    Ok(networks)
}
