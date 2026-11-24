//! Adaptador Stripe de Ferimenty Cloud: cobro por la API REST (sin SDK) y verificación de webhooks.
//!
//! Solo modo de prueba: [`StripeConfig::new`] rechaza llaves que no sean `sk_test_`/`rk_test_`.

pub mod config;
mod form;
mod payments;
pub mod webhook;

pub use config::{API_VERSION, ConfigError, SIGNATURE_TOLERANCE_SECS, StripeConfig};
pub use payments::StripePayments;
pub use webhook::{RELEVANT_EVENTS, StripeWebhookVerifier, is_relevant};
