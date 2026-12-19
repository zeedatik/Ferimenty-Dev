//! Configuración desde variables de entorno (inyectable para pruebas). Los secretos nunca se imprimen.

use ferimenty_cloud_adapter_stripe::{ConfigError, StripeConfig};
use std::net::SocketAddr;
use std::path::PathBuf;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    Missing(&'static str),
    Invalid(&'static str),
    Refused(&'static str),
    Stripe(ConfigError),
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "falta la variable {name}"),
            Self::Invalid(name) => write!(f, "valor inválido en {name}"),
            Self::Refused(why) => f.write_str(why),
            Self::Stripe(e) => write!(f, "Stripe: {e}"),
        }
    }
}

impl std::error::Error for SettingsError {}

/// Parámetros de Stripe en modo prueba. Todo o nada: una configuración parcial es un error.
pub struct StripeSettings {
    pub config: StripeConfig,
}

pub struct TlsFiles {
    pub cert: PathBuf,
    pub key: PathBuf,
}

fn origin(value: &str) -> bool {
    Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.origin().ascii_serialization() == value
    })
}

pub struct Production {
    pub resend_key: String,
    pub admin_email: Option<String>,
    pub mail_from: String,
    pub turnstile_secret: String,
    pub root_public: String,
    pub signing_key: String,
    pub signing_kid: String,
    pub keyset: PathBuf,
    pub mail_db: PathBuf,
    pub waitlist_consent_sha256: String,
}

pub struct Settings {
    pub production: Option<Production>,
    pub bind: SocketAddr,
    pub tls: TlsFiles,
    pub mongo_uri: String,
    pub mongo_db: String,
    pub site_origin: String,
    pub api_host: String,
    pub master_secret: Vec<u8>,
    pub dev_mail_file: Option<PathBuf>,
    pub stripe: Option<StripeSettings>,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("production", &self.production.is_some())
            .field("bind", &self.bind)
            .field("mongo_db", &self.mongo_db)
            .field("site_origin", &self.site_origin)
            .field("stripe", &self.stripe.is_some())
            .finish_non_exhaustive()
    }
}

const DEFAULT_MONGO_URI: &str =
    "mongodb://127.0.0.1:27017/?replicaSet=ferimenty-local&directConnection=true";

impl Settings {
    /// `get` lee una variable de entorno (vacía = ausente).
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Self, SettingsError> {
        let var = |name: &'static str| get(name).filter(|v| !v.is_empty());
        let required = |name: &'static str| var(name).ok_or(SettingsError::Missing(name));
        let production_mode = match (
            var("FERIMENTY_CLOUD_DEV").as_deref(),
            var("FERIMENTY_CLOUD_PROD").as_deref(),
        ) {
            (Some("1"), None) => false,
            (None, Some("1")) => true,
            _ => {
                return Err(SettingsError::Refused(
                    "seleccione exactamente un modo: FERIMENTY_CLOUD_DEV=1 o FERIMENTY_CLOUD_PROD=1",
                ));
            }
        };
        let bind: SocketAddr = var("FERIMENTY_CLOUD_BIND")
            .unwrap_or_else(|| "127.0.0.1:8790".into())
            .parse()
            .map_err(|_| SettingsError::Invalid("FERIMENTY_CLOUD_BIND"))?;
        if !production_mode && !bind.ip().is_loopback() {
            return Err(SettingsError::Refused(
                "en modo desarrollo solo se atiende en loopback",
            ));
        }
        let master_secret = hex::decode(
            var("FERIMENTY_CLOUD_MASTER_SECRET")
                .ok_or(SettingsError::Missing("FERIMENTY_CLOUD_MASTER_SECRET"))?,
        )
        .map_err(|_| SettingsError::Invalid("FERIMENTY_CLOUD_MASTER_SECRET"))?;
        if master_secret.len() < 32 {
            return Err(SettingsError::Invalid("FERIMENTY_CLOUD_MASTER_SECRET"));
        }
        let site_origin =
            var("FERIMENTY_SITE_ORIGIN").unwrap_or_else(|| "https://ferimenty.com".into());
        if !origin(&site_origin) {
            return Err(SettingsError::Invalid("FERIMENTY_SITE_ORIGIN"));
        }
        let tls = TlsFiles {
            cert: var("FERIMENTY_CLOUD_TLS_CERT")
                .ok_or(SettingsError::Missing("FERIMENTY_CLOUD_TLS_CERT"))?
                .into(),
            key: var("FERIMENTY_CLOUD_TLS_KEY")
                .ok_or(SettingsError::Missing("FERIMENTY_CLOUD_TLS_KEY"))?
                .into(),
        };
        let api_host = var("FERIMENTY_API_HOST").unwrap_or_else(|| "api.ferimenty.com".into());

        let stripe_vars = [
            var("STRIPE_SECRET_KEY"),
            var("STRIPE_WEBHOOK_SECRET"),
            var("STRIPE_PRICE_MENSUAL_USD"),
            var("STRIPE_PRICE_ANUAL_USD"),
        ];
        if production_mode
            && (stripe_vars.iter().any(Option::is_some)
                || var("FERIMENTY_CLOUD_DEV_MAIL_FILE").is_some()
                || var("FERIMENTY_CLOUD_TRANSFER").is_some())
        {
            return Err(SettingsError::Refused(
                "producción no admite correo de prueba ni configuración de cobros de desarrollo",
            ));
        }
        let production = if production_mode {
            let mail_from = required("FERIMENTY_RESEND_FROM")?;
            if !ferimenty_cloud_core::auth::valid_email(&mail_from) {
                return Err(SettingsError::Invalid("FERIMENTY_RESEND_FROM"));
            }
            let waitlist_consent_sha256 = required("FERIMENTY_WAITLIST_CONSENT_SHA256")?;
            if waitlist_consent_sha256.len() != 64 || hex::decode(&waitlist_consent_sha256).is_err()
            {
                return Err(SettingsError::Invalid("FERIMENTY_WAITLIST_CONSENT_SHA256"));
            }
            let admin_email = var("FERIMENTY_ADMIN_EMAIL")
                .map(|email| ferimenty_cloud_core::auth::normalize_email(&email));
            if admin_email
                .as_ref()
                .is_some_and(|email| !ferimenty_cloud_core::auth::valid_email(email))
            {
                return Err(SettingsError::Invalid("FERIMENTY_ADMIN_EMAIL"));
            }
            Some(Production {
                admin_email,
                resend_key: required("FERIMENTY_RESEND_API_KEY")?,
                mail_from,
                turnstile_secret: required("FERIMENTY_TURNSTILE_SECRET")?,
                root_public: required("FERIMENTY_CLOUD_ROOT_PUBLIC")?,
                signing_key: required("FERIMENTY_CLOUD_SIGNING_KEY")?,
                signing_kid: required("FERIMENTY_CLOUD_SIGNING_KID")?,
                keyset: required("FERIMENTY_CLOUD_KEYSET_FILE")?.into(),
                mail_db: required("FERIMENTY_CLOUD_MAIL_DB")?.into(),
                waitlist_consent_sha256,
            })
        } else {
            None
        };
        let mongo_uri = if production_mode {
            let uri = required("FERIMENTY_MONGO_URI")?;
            if !Url::parse(&uri).is_ok_and(|url| {
                !url.username().is_empty() && url.password().is_some_and(|p| !p.is_empty())
            }) {
                return Err(SettingsError::Invalid("FERIMENTY_MONGO_URI"));
            }
            uri
        } else {
            var("FERIMENTY_MONGO_URI").unwrap_or_else(|| DEFAULT_MONGO_URI.into())
        };
        let stripe = if stripe_vars.iter().all(Option::is_none) {
            None
        } else {
            let [Some(key), Some(whsec), Some(monthly), Some(annual)] = stripe_vars else {
                return Err(SettingsError::Refused(
                    "configuración de Stripe incompleta: se requieren STRIPE_SECRET_KEY, STRIPE_WEBHOOK_SECRET, STRIPE_PRICE_MENSUAL_USD y STRIPE_PRICE_ANUAL_USD",
                ));
            };
            let mut config =
                StripeConfig::new(key, whsec, monthly, annual).map_err(SettingsError::Stripe)?;
            config.success_url =
                format!("{site_origin}/cuenta/suscripcion/estado?intento={{intento}}");
            config.cancel_url = format!("{site_origin}/cuenta/suscripcion/?cancelado={{intento}}");
            config.portal_return_url = format!("{site_origin}/cuenta/suscripcion/");
            if let Some(base) = var("STRIPE_API_BASE") {
                if !origin(&base) {
                    return Err(SettingsError::Invalid("STRIPE_API_BASE"));
                }
                config.api_base = base;
            }
            config.ca_cert = var("STRIPE_CA_CERT").map(PathBuf::from);
            Some(StripeSettings { config })
        };
        Ok(Self {
            production,
            bind,
            tls,
            mongo_uri,
            mongo_db: var("FERIMENTY_MONGO_DB").unwrap_or_else(|| "ferimenty_cloud".into()),
            site_origin,
            api_host,
            master_secret,
            dev_mail_file: var("FERIMENTY_CLOUD_DEV_MAIL_FILE").map(PathBuf::from),
            stripe,
        })
    }
}
