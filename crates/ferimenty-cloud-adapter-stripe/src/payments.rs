//! `PaymentProvider` sobre la API REST de Stripe.

use crate::config::{API_VERSION, StripeConfig};
use crate::form;
use async_trait::async_trait;
use ferimenty_cloud_core::billing::OFFERS;
use ferimenty_cloud_core::ports::{
    CheckoutRequest, CheckoutSession, Clock, Currency, InvoiceStatus, PaymentError,
    PaymentProvider, PlanKind, ProviderInvoice, ProviderSubStatus, ProviderSubscription,
};
use reqwest::{Method, StatusCode};
use serde_json::Value;
use std::sync::Arc;

/// Vida de la sesión de Checkout (Stripe exige entre 30 min y 24 h).
const CHECKOUT_TTL_SECS: i64 = 3600;

pub struct StripePayments {
    config: StripeConfig,
    http: reqwest::Client,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for StripePayments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StripePayments")
            .field("config", &self.config)
            .finish()
    }
}

fn err(msg: impl Into<String>) -> PaymentError {
    PaymentError(msg.into())
}

impl StripePayments {
    pub fn new(config: StripeConfig, clock: Arc<dyn Clock>) -> Result<Self, PaymentError> {
        let mut builder = reqwest::Client::builder()
            .timeout(config.timeout)
            .redirect(reqwest::redirect::Policy::none());
        if let Some(path) = &config.ca_cert {
            let pem = std::fs::read(path).map_err(|_| err("no se pudo leer la CA de Stripe"))?;
            let cert =
                reqwest::Certificate::from_pem(&pem).map_err(|_| err("CA de Stripe inválida"))?;
            builder = builder.tls_certs_merge([cert]);
        }
        let http = builder
            .build()
            .map_err(|_| err("no se pudo crear el cliente HTTP"))?;
        Ok(Self {
            config,
            http,
            clock,
        })
    }

    /// Llama a la API y devuelve el JSON. Los errores de Stripe se resumen sin cabeceras ni cuerpo
    /// de la petición. `Ok(None)` solo para 404 `resource_missing`.
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
        idempotency_key: Option<&str>,
    ) -> Result<Option<Value>, PaymentError> {
        let url = format!("{}{path}", self.config.api_base);
        let mut request = self
            .http
            .request(method, url)
            .bearer_auth(self.config.secret_key())
            .header("Stripe-Version", API_VERSION);
        if let Some(key) = idempotency_key {
            request = request.header("Idempotency-Key", key);
        }
        if let Some(body) = body {
            request = request
                .header("Content-Type", "application/x-www-form-urlencoded")
                .body(body);
        }
        let response = request.send().await.map_err(|e| {
            err(if e.is_timeout() {
                "stripe: tiempo de espera agotado"
            } else {
                "stripe: error de red"
            })
        })?;
        let status = response.status();
        let json: Value = response.json().await.map_err(|_| {
            err(format!(
                "stripe: respuesta ilegible (HTTP {})",
                status.as_u16()
            ))
        })?;
        if status.is_success() {
            return Ok(Some(json));
        }
        let code = json["error"]["code"].as_str().unwrap_or("");
        if status == StatusCode::NOT_FOUND && code == "resource_missing" {
            return Ok(None);
        }
        let kind = json["error"]["type"].as_str().unwrap_or("desconocido");
        Err(err(format!(
            "stripe: HTTP {} ({kind}{}{code})",
            status.as_u16(),
            if code.is_empty() { "" } else { ": " }
        )))
    }

    /// Comprueba que cada oferta publicada (`billing::OFFERS`) coincide con su precio de Stripe:
    /// importe, moneda, intervalo y que esté activo. Evita que la aceptación registrada declare un
    /// importe distinto del que Stripe cobra. Debe ejecutarse al arrancar.
    pub async fn verify_offers(&self) -> Result<(), PaymentError> {
        for offer in OFFERS {
            let (role, price_id, interval) = match offer.plan {
                PlanKind::Mensual => ("mensual", &self.config.price_mensual_usd, "month"),
                PlanKind::Anual => ("anual", &self.config.price_anual_usd, "year"),
            };
            if !price_id.starts_with("price_")
                || !price_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err(err(format!("stripe: el id del precio {role} es inválido")));
            }
            let price = self
                .call(Method::GET, &format!("/v1/prices/{price_id}"), None, None)
                .await?
                .ok_or_else(|| err(format!("stripe: el precio {role} no existe")))?;
            let currency = price["currency"].as_str().unwrap_or("");
            let mismatch = |what: &str| {
                err(format!(
                    "stripe: el precio {role} no coincide con la oferta ({what})"
                ))
            };
            if price["active"].as_bool() != Some(true) {
                return Err(mismatch("inactivo"));
            }
            if price["unit_amount"].as_i64() != Some(offer.importe_minor) {
                return Err(mismatch("importe"));
            }
            if self::currency(currency).ok() != Some(offer.moneda) {
                return Err(mismatch("moneda"));
            }
            if price["recurring"]["interval"].as_str() != Some(interval)
                || price["recurring"]["interval_count"].as_i64() != Some(1)
            {
                return Err(mismatch("intervalo"));
            }
        }
        Ok(())
    }

    fn price_for(&self, plan: PlanKind) -> &str {
        match plan {
            PlanKind::Mensual => &self.config.price_mensual_usd,
            PlanKind::Anual => &self.config.price_anual_usd,
        }
    }

    fn plan_for(&self, subscription: &Value) -> Result<PlanKind, PaymentError> {
        let item = &subscription["items"]["data"][0];
        if let Some(price) = item["price"]["id"].as_str() {
            if price == self.config.price_mensual_usd {
                return Ok(PlanKind::Mensual);
            }
            if price == self.config.price_anual_usd {
                return Ok(PlanKind::Anual);
            }
        }
        // Precio desconocido: no se adivina el plan.
        Err(err("stripe: la suscripción usa un precio no configurado"))
    }
}

fn currency(code: &str) -> Result<Currency, PaymentError> {
    match code {
        "usd" => Ok(Currency::USD),
        "mxn" => Ok(Currency::MXN),
        _ => Err(err("stripe: moneda no soportada")),
    }
}

fn sub_status(s: &str) -> Result<ProviderSubStatus, PaymentError> {
    Ok(match s {
        "incomplete" => ProviderSubStatus::Incomplete,
        "incomplete_expired" => ProviderSubStatus::IncompleteExpired,
        "active" | "trialing" => ProviderSubStatus::Active,
        "past_due" => ProviderSubStatus::PastDue,
        "unpaid" | "paused" => ProviderSubStatus::Unpaid,
        "canceled" => ProviderSubStatus::Canceled,
        _ => return Err(err("stripe: estado de suscripción desconocido")),
    })
}

fn invoice_status(s: &str) -> InvoiceStatus {
    match s {
        "paid" => InvoiceStatus::Pagada,
        "open" => InvoiceStatus::Abierta,
        "void" => InvoiceStatus::Anulada,
        "uncollectible" => InvoiceStatus::Incobrable,
        _ => InvoiceStatus::Borrador,
    }
}

fn parse_invoice(inv: &Value) -> Option<(i64, ProviderInvoice)> {
    let period = &inv["lines"]["data"][0]["period"];
    let start = period["start"]
        .as_i64()
        .or_else(|| inv["period_start"].as_i64())?;
    let end = period["end"]
        .as_i64()
        .or_else(|| inv["period_end"].as_i64())?;
    Some((
        inv["created"].as_i64().unwrap_or(0),
        ProviderInvoice {
            invoice_ref: inv["id"].as_str()?.to_string(),
            estado: invoice_status(inv["status"].as_str().unwrap_or("draft")),
            total_minor: inv["total"].as_i64()?,
            periodo_inicio: start,
            periodo_fin: end,
        },
    ))
}

#[async_trait]
impl PaymentProvider for StripePayments {
    fn name(&self) -> &'static str {
        "stripe"
    }

    async fn create_checkout(&self, req: CheckoutRequest) -> Result<CheckoutSession, PaymentError> {
        if req.moneda != Currency::USD {
            return Err(err("stripe: solo se admite USD en esta fase"));
        }
        let expires_at = (self.clock.now() + CHECKOUT_TTL_SECS).to_string();
        let success = self
            .config
            .success_url
            .replace("{intento}", &req.intento_id);
        let cancel = self.config.cancel_url.replace("{intento}", &req.intento_id);
        let body = form::encode(&[
            ("mode", "subscription"),
            ("line_items[0][price]", self.price_for(req.plan)),
            ("line_items[0][quantity]", "1"),
            ("success_url", &success),
            ("cancel_url", &cancel),
            ("client_reference_id", &req.intento_id),
            ("expires_at", &expires_at),
            ("metadata[intento_id]", &req.intento_id),
            ("metadata[cuenta_id]", &req.cuenta_id),
            ("subscription_data[metadata][intento_id]", &req.intento_id),
            ("subscription_data[metadata][cuenta_id]", &req.cuenta_id),
        ]);
        let json = self
            .call(
                Method::POST,
                "/v1/checkout/sessions",
                Some(body),
                Some(&req.idempotency_key),
            )
            .await?
            .ok_or_else(|| err("stripe: sesión de Checkout no creada"))?;
        let (Some(id), Some(url), Some(expira)) = (
            json["id"].as_str(),
            json["url"].as_str(),
            json["expires_at"].as_i64(),
        ) else {
            return Err(err("stripe: respuesta de Checkout incompleta"));
        };
        Ok(CheckoutSession {
            session_id: id.into(),
            url: url.into(),
            expira_en: expira,
        })
    }

    async fn fetch_subscription(
        &self,
        sub_ref: &str,
    ) -> Result<Option<ProviderSubscription>, PaymentError> {
        if !sub_ref.starts_with("sub_")
            || !sub_ref
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(err("stripe: referencia de suscripción inválida"));
        }
        let Some(sub) = self
            .call(
                Method::GET,
                &format!("/v1/subscriptions/{sub_ref}"),
                None,
                None,
            )
            .await?
        else {
            return Ok(None);
        };
        let invoices = self
            .call(
                Method::GET,
                &format!("/v1/invoices?subscription={sub_ref}&limit=100"),
                None,
                None,
            )
            .await?
            .ok_or_else(|| err("stripe: facturas no disponibles"))?;
        let mut facturas: Vec<(i64, ProviderInvoice)> = invoices["data"]
            .as_array()
            .map(|a| a.iter().filter_map(parse_invoice).collect())
            .unwrap_or_default();
        // Más antigua primero (contrato del puerto).
        facturas.sort_by_key(|(created, _)| *created);
        let metadata = &sub["metadata"];
        let cuenta_id = metadata["cuenta_id"]
            .as_str()
            .ok_or_else(|| err("stripe: la suscripción no lleva cuenta_id en metadata"))?;
        Ok(Some(ProviderSubscription {
            sub_ref: sub["id"].as_str().unwrap_or(sub_ref).to_string(),
            customer_ref: sub["customer"]
                .as_str()
                .ok_or_else(|| err("stripe: suscripción sin cliente"))?
                .to_string(),
            estado: sub_status(sub["status"].as_str().unwrap_or(""))?,
            plan: self.plan_for(&sub)?,
            moneda: currency(sub["currency"].as_str().unwrap_or(""))?,
            cancel_at_period_end: sub["cancel_at_period_end"].as_bool().unwrap_or(false),
            facturas: facturas.into_iter().map(|(_, i)| i).collect(),
            intento_id: metadata["intento_id"].as_str().map(String::from),
            cuenta_id: cuenta_id.to_string(),
        }))
    }

    async fn create_portal(&self, customer_ref: &str) -> Result<String, PaymentError> {
        let body = form::encode(&[
            ("customer", customer_ref),
            ("return_url", &self.config.portal_return_url),
        ]);
        let json = self
            .call(
                Method::POST,
                "/v1/billing_portal/sessions",
                Some(body),
                None,
            )
            .await?
            .ok_or_else(|| err("stripe: portal no creado"))?;
        json["url"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| err("stripe: respuesta del portal incompleta"))
    }

    async fn cancel_at_period_end(&self, sub_ref: &str) -> Result<(), PaymentError> {
        if !sub_ref.starts_with("sub_")
            || !sub_ref
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(err("stripe: referencia de suscripción inválida"));
        }
        let body = form::encode(&[("cancel_at_period_end", "true")]);
        self.call(
            Method::POST,
            &format!("/v1/subscriptions/{sub_ref}"),
            Some(body),
            Some(&format!("cancelar:{sub_ref}")),
        )
        .await?
        .map(|_| ())
        .ok_or_else(|| err("stripe: suscripción inexistente"))
    }
}
