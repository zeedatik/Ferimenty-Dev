//! Configuración del adaptador. Los secretos nunca aparecen en `Debug` ni en errores.

use std::time::Duration;

/// Versión de la API de Stripe fijada: la forma de los objetos que leemos no cambia con la cuenta.
pub const API_VERSION: &str = "2024-06-20";

/// Tolerancia de la marca de tiempo de la firma del webhook (H-01).
pub const SIGNATURE_TOLERANCE_SECS: i64 = 300;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error("STRIPE_SECRET_KEY debe ser una llave de prueba (sk_test_ o rk_test_)")]
    NotTestKey,
    #[error("falta el campo de configuración `{0}`")]
    Missing(&'static str),
}

#[derive(Clone)]
pub struct StripeConfig {
    secret_key: String,
    webhook_secret: String,
    pub price_mensual_usd: String,
    pub price_anual_usd: String,
    /// Plantilla con `{intento}`, p. ej. `https://ferimenty.com/cuenta/suscripcion/estado?intento={intento}`.
    pub success_url: String,
    pub cancel_url: String,
    pub portal_return_url: String,
    pub api_base: String,
    pub ca_cert: Option<std::path::PathBuf>,
    pub timeout: Duration,
}

impl std::fmt::Debug for StripeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StripeConfig")
            .field("secret_key", &"<redactada>")
            .field("webhook_secret", &"<redactado>")
            .field("price_mensual_usd", &self.price_mensual_usd)
            .field("price_anual_usd", &self.price_anual_usd)
            .field("api_base", &self.api_base)
            .finish_non_exhaustive()
    }
}

impl StripeConfig {
    /// Rechaza cualquier llave que no sea de prueba (esta feature es solo modo test).
    pub fn new(
        secret_key: impl Into<String>,
        webhook_secret: impl Into<String>,
        price_mensual_usd: impl Into<String>,
        price_anual_usd: impl Into<String>,
    ) -> Result<Self, ConfigError> {
        let secret_key = secret_key.into();
        if !(secret_key.starts_with("sk_test_") || secret_key.starts_with("rk_test_")) {
            return Err(ConfigError::NotTestKey);
        }
        let webhook_secret = webhook_secret.into();
        if webhook_secret.is_empty() {
            return Err(ConfigError::Missing("webhook_secret"));
        }
        let price_mensual_usd = price_mensual_usd.into();
        let price_anual_usd = price_anual_usd.into();
        if price_mensual_usd.is_empty() {
            return Err(ConfigError::Missing("price_mensual_usd"));
        }
        if price_anual_usd.is_empty() {
            return Err(ConfigError::Missing("price_anual_usd"));
        }
        Ok(Self {
            secret_key,
            webhook_secret,
            price_mensual_usd,
            price_anual_usd,
            success_url: "https://ferimenty.com/cuenta/suscripcion/estado?intento={intento}".into(),
            cancel_url: "https://ferimenty.com/cuenta/suscripcion/?cancelado={intento}".into(),
            portal_return_url: "https://ferimenty.com/cuenta/suscripcion/".into(),
            api_base: "https://api.stripe.com".into(),
            ca_cert: None,
            timeout: Duration::from_secs(30),
        })
    }

    pub(crate) fn secret_key(&self) -> &str {
        &self.secret_key
    }

    pub(crate) fn webhook_secret(&self) -> &str {
        &self.webhook_secret
    }
}
