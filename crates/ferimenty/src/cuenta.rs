//! Composición de la cuenta: configuración `[cloud]` + variables de entorno, navegador del sistema (`Host`) y
//! aceptación de los documentos del primer arranque. Si algo de la configuración no se puede usar, la cuenta queda
//! apagada (sin red y sin límites) y la app sigue funcionando.

use crate::arranque::{ArranqueState, Host, RealHost};
use async_trait::async_trait;
use ferimenty_account::{AccountService, AccountSettings, BrowserOpener};
use ferimenty_config::CloudConfig;
use ferimenty_domain::FerimentyError;
use std::path::Path;
use std::sync::Arc;

/// Adapta `Host::open_url` al puerto de navegador de la cuenta.
pub struct HostOpener(pub Arc<dyn Host>);

#[async_trait]
impl BrowserOpener for HostOpener {
    async fn open(&self, url: &str) -> bool {
        self.0.open_url(url).await
    }
}

pub fn build_account(
    cloud: &CloudConfig,
    data_dir: &Path,
) -> Result<Arc<AccountService>, FerimentyError> {
    let env = |k: &str| std::env::var(k).ok();
    let settings = AccountSettings::from_config(cloud, &env).unwrap_or_else(|e| {
        eprintln!("cuenta: configuración no usable ({e}); la cuenta queda apagada");
        let mut s = AccountSettings::from_config(&CloudConfig::default(), &|_| None)
            .expect("el origen por omisión es válido");
        s.enabled = false;
        s
    });
    let opener = Arc::new(HostOpener(Arc::new(RealHost {
        profile: String::new(),
        data_dir: data_dir.to_owned(),
    })));
    let terms_path = data_dir.join("arranque.json");
    let consent: Arc<dyn Fn() -> bool + Send + Sync> =
        Arc::new(move || ArranqueState::load(&terms_path).terms_accepted());
    AccountService::new(
        settings,
        data_dir,
        Arc::new(crate::SystemClock),
        opener,
        consent,
    )
    .map_err(|e| FerimentyError::Internal(format!("cuenta: {e}")))
}
