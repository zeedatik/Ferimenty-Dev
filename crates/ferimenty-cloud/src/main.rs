//! Servidor Cloud (solo desarrollo). Variables de entorno: ver `Settings::from_env`.

use ferimenty_cloud::Settings;
use ferimenty_cloud::dev::{
    DevCaptcha, DisabledPayments, FileMailer, OsRandom, SystemClock, dev_keys,
};
use ferimenty_cloud_adapter_http::router_with_billing;
use ferimenty_cloud_adapter_mongo::MongoStore;
use ferimenty_cloud_adapter_stripe::{StripePayments, StripeWebhookVerifier};
use ferimenty_cloud_core::Cloud;
use ferimenty_cloud_core::config::CloudConfig;
use ferimenty_cloud_core::legal::LegalCatalog;
use ferimenty_cloud_core::ports::{Clock, PaymentProvider};
use ferimenty_cloud_core::service::Deps;
use ferimenty_cloud_core::subscriptions::WebhookVerifier;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

/// Cada cuánto se barren los eventos pendientes (barrido mínimo, no el trabajador completo de H-01).
const SWEEP_EVERY: Duration = Duration::from_secs(30);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let settings = Settings::from_env(|name| std::env::var(name).ok())?;
    tracing::info!(?settings, "iniciando ferimenty-cloud (solo desarrollo)");

    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let store = MongoStore::connect(&settings.mongo_uri, &settings.mongo_db).await?;
    let keys = dev_keys(&settings.master_secret, clock.now())?;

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

    let cfg = CloudConfig {
        site_origin: settings.site_origin.clone(),
        api_host: settings.api_host.clone(),
        ..CloudConfig::default()
    };
    let cloud = Cloud::new(Deps {
        store: Arc::new(store),
        clock,
        rng: Arc::new(OsRandom),
        mailer: Arc::new(FileMailer::new(settings.dev_mail_file.clone())),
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
            tokio::time::sleep(SWEEP_EVERY).await;
        }
    });

    let app = router_with_billing(cloud, Arc::new(DevCaptcha), verifier);
    let listener = tokio::net::TcpListener::bind(settings.bind).await?;
    tracing::info!(bind = %settings.bind, "escuchando");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}
