//! Cliente de cuenta y licencia de la app (DD-1, DD-12, DD-13).
//!
//! - [`identity`]: `install_id` aleatorio y clave Ed25519 del dispositivo en `<data_dir>/cuenta/` (0600).
//! - [`cloud`]: cliente HTTPS de Ferimenty Cloud con prueba de posesión y verificación de cada respuesta firmada.
//! - [`quota`]: cuota local de videos sobre `ferimenty-licensing::quota`.
//! - [`service`]: estado, vínculo por código de dispositivo, renovación y cierre de sesión. Implementa los
//!   puertos `Account` y `VideoQuota` de `ferimenty-ports`.
//!
//! La app funciona sin Cloud: sin llaves de confianza, sin red o con el interruptor de desarrollo apagado no se
//! aplica ningún límite que dependa del servidor. La app nunca pide contraseña ni procesa pagos (DD-13).

pub mod cloud;
pub mod files;
pub mod identity;
pub mod quota;
pub mod service;
pub mod state;

pub use service::{
    AccountHandle, AccountService, AccountSettings, BUILT_IN_ROOT_KEY, BrowserOpener,
    DEFAULT_ORIGIN,
};

/// Reloj a partir de una función que devuelve segundos Unix (útil en pruebas y en composiciones sin `chrono`).
pub struct FnClock(pub std::sync::Arc<dyn Fn() -> i64 + Send + Sync>);

impl ferimenty_domain::Clock for FnClock {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp((self.0)(), 0).unwrap_or_default()
    }
}
