//! Verificación de `Stripe-Signature` y normalización mínima del evento (H-01).

use crate::config::{SIGNATURE_TOLERANCE_SECS, StripeConfig};
use async_trait::async_trait;
use ferimenty_cloud_core::ports::Clock;
use ferimenty_cloud_core::subscriptions::{
    Provider, VerificationError, VerifiedEvent, WebhookVerifier,
};
use ferimenty_cloud_core::util::{ct_eq, hmac_hex};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Tipos de evento que cambian el estado de cobro. El resto se persiste igual y se descarta al aplicar.
pub const RELEVANT_EVENTS: &[&str] = &[
    "checkout.session.completed",
    "customer.subscription.created",
    "customer.subscription.updated",
    "customer.subscription.deleted",
    "invoice.paid",
    "invoice.payment_failed",
];

pub fn is_relevant(kind: &str) -> bool {
    RELEVANT_EVENTS.contains(&kind)
}

pub struct StripeWebhookVerifier {
    secret: String,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for StripeWebhookVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StripeWebhookVerifier(<secreto redactado>)")
    }
}

impl StripeWebhookVerifier {
    pub fn new(config: &StripeConfig, clock: Arc<dyn Clock>) -> Self {
        Self {
            secret: config.webhook_secret().to_string(),
            clock,
        }
    }
}

/// `t=...,v1=...,v1=...` → (t, [v1...]). `None` si falta `t` o no hay `v1`.
fn parse_header(value: &str) -> Option<(i64, Vec<&str>)> {
    let mut t = None;
    let mut sigs = Vec::new();
    for part in value.split(',') {
        let (k, v) = part.trim().split_once('=')?;
        match k {
            "t" => t = v.parse::<i64>().ok(),
            "v1" => sigs.push(v),
            _ => {}
        }
    }
    (!sigs.is_empty()).then_some((t?, sigs))
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    cur.as_str()
}

/// Normaliza el sobre del evento. Solo se toman identificadores para enrutar; el estado se relee.
fn normalize(body: &Value) -> Option<VerifiedEvent> {
    let event_id = str_at(body, &["id"])?.to_string();
    let kind = str_at(body, &["type"])?.to_string();
    let object = body.get("data")?.get("object")?;
    let object_id = str_at(object, &["id"])?;
    let subscription = match kind.as_str() {
        "customer.subscription.created"
        | "customer.subscription.updated"
        | "customer.subscription.deleted" => Some(object_id),
        "checkout.session.completed" | "invoice.paid" | "invoice.payment_failed" => {
            object.get("subscription").and_then(Value::as_str)
        }
        _ => None,
    };
    let (object_kind, object_ref, economic_key) = match (kind.as_str(), subscription) {
        ("checkout.session.completed", Some(s)) => (
            "subscription",
            s.to_string(),
            format!("stripe:checkout:{object_id}:completed"),
        ),
        ("invoice.paid", Some(s)) => (
            "subscription",
            s.to_string(),
            format!("stripe:invoice:{object_id}:paid"),
        ),
        ("invoice.payment_failed", Some(s)) => (
            "subscription",
            s.to_string(),
            format!("stripe:invoice:{object_id}:payment_failed"),
        ),
        (_, Some(s)) => (
            "subscription",
            s.to_string(),
            format!("stripe:subscription:{s}:{event_id}"),
        ),
        // Evento irrelevante o sin suscripción (p. ej. pago único): se guarda y se descarta.
        _ => (
            "other",
            object_id.to_string(),
            format!("stripe:other:{event_id}"),
        ),
    };
    Some(VerifiedEvent {
        event_id,
        kind,
        object_kind: object_kind.into(),
        object_ref,
        economic_key,
    })
}

#[async_trait]
impl WebhookVerifier for StripeWebhookVerifier {
    fn provider(&self) -> Provider {
        Provider::Stripe
    }

    /// Las cabeceras llegan con nombres en minúsculas (`stripe-signature`).
    async fn verify(
        &self,
        headers: &BTreeMap<String, String>,
        raw: &[u8],
    ) -> Result<VerifiedEvent, VerificationError> {
        if self.secret.is_empty() {
            return Err(VerificationError::Unavailable);
        }
        let header = headers
            .get("stripe-signature")
            .ok_or(VerificationError::Invalid)?;
        let (t, signatures) = parse_header(header).ok_or(VerificationError::Invalid)?;
        if (self.clock.now() - t).abs() > SIGNATURE_TOLERANCE_SECS {
            return Err(VerificationError::Invalid);
        }
        let expected = hmac_hex(
            self.secret.as_bytes(),
            &[t.to_string().as_bytes(), b".", raw],
        );
        // Se recorren todas las firmas v1 (rotación de secretos) sin cortar en la primera coincidencia.
        let valid = signatures
            .iter()
            .fold(false, |ok, s| ct_eq(expected.as_bytes(), s.as_bytes()) | ok);
        if !valid {
            return Err(VerificationError::Invalid);
        }
        let body: Value = serde_json::from_slice(raw).map_err(|_| VerificationError::Invalid)?;
        normalize(&body).ok_or(VerificationError::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_needs_timestamp_and_signature() {
        assert_eq!(
            parse_header("t=5,v1=ab,v1=cd,v0=zz"),
            Some((5, vec!["ab", "cd"]))
        );
        assert_eq!(parse_header("v1=ab"), None);
        assert_eq!(parse_header("t=5"), None);
        assert_eq!(parse_header("t=x,v1=ab"), None);
    }

    #[test]
    fn only_documented_events_are_relevant() {
        assert!(is_relevant("invoice.paid"));
        assert!(!is_relevant("charge.refunded"));
    }
}
