//! X2, ingreso de webhook verificado y lectura del estado de Checkout. El ingreso no concede derechos.

use crate::auth::SessionCtx;
use crate::error::{ApiError, Code};
use crate::records::{PaymentAttempt, WebhookEvent};
use crate::service::Cloud;
use crate::store;
use crate::util::{is_hex, sha256_hex};
use async_trait::async_trait;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Stripe,
    PayPal,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Stripe => "stripe",
            Self::PayPal => "paypal",
        }
    }
}

/// Datos mínimos normalizados tras comprobar la firma; se conserva solo el hash del cuerpo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedEvent {
    pub event_id: String,
    pub kind: String,
    pub object_kind: String,
    pub object_ref: String,
    pub economic_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationError {
    Unavailable,
    Invalid,
}

/// Un adaptador por proveedor. La verificación debe abarcar el destino, credenciales y cuerpo bruto.
#[async_trait]
pub trait WebhookVerifier: Send + Sync {
    fn provider(&self) -> Provider;
    async fn verify(
        &self,
        headers: &BTreeMap<String, String>,
        raw: &[u8],
    ) -> Result<VerifiedEvent, VerificationError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EstadoSuscripcionWeb {
    pub intento_id: String,
    pub estado: String,
}

fn external_token(token: &str, limit: usize) -> bool {
    !token.is_empty()
        && token.len() <= limit
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b':'))
}

impl Cloud {
    pub async fn web_subscription_state(
        &self,
        session: &SessionCtx,
        id: &str,
    ) -> Result<EstadoSuscripcionWeb, ApiError> {
        self.hit_subject(
            "estado_pago_web",
            &session.cuenta_id,
            self.cfg.rates.web_cuenta,
        )
        .await?;
        let missing = || ApiError::new(Code::NoEncontrado);
        if !is_hex(id, 32) {
            return Err(missing());
        }
        let attempt = store::load::<PaymentAttempt>(self.store.as_ref(), id)
            .await?
            .filter(|attempt| attempt.cuenta_id == session.cuenta_id)
            .ok_or_else(missing)?;
        if !matches!(
            attempt.estado.as_str(),
            "creado"
                | "en_navegador"
                | "pagado_pendiente_webhook"
                | "confirmado"
                | "cancelado"
                | "expirado"
                | "fallido"
        ) {
            return Err(ApiError::unavailable());
        }
        Ok(EstadoSuscripcionWeb {
            estado: attempt.estado,
            intento_id: id.into(),
        })
    }

    /// Persiste el evento antes de devolver éxito y devuelve su clave (`proveedor:evento_id`), que
    /// `apply_event` usa para aplicarlo. El ingreso por sí solo no concede derechos.
    pub async fn receive_webhook(
        &self,
        verifier: &dyn WebhookVerifier,
        headers: &BTreeMap<String, String>,
        body: &[u8],
    ) -> Result<String, ApiError> {
        if body.is_empty() || body.len() > 1024 * 1024 {
            return Err(ApiError::validation());
        }
        let provider = verifier.provider();
        let event = verifier.verify(headers, body).await.map_err(|e| match e {
            VerificationError::Invalid => ApiError::new(Code::FirmaInvalida).with_status(400),
            VerificationError::Unavailable => ApiError::unavailable(),
        })?;
        if !external_token(&event.event_id, 128)
            || !external_token(&event.kind, 96)
            || !external_token(&event.object_kind, 32)
            || !external_token(&event.object_ref, 128)
            || !external_token(&event.economic_key, 200)
        {
            return Err(ApiError::validation());
        }
        if !self.store.ready().await? {
            return Err(ApiError::unavailable());
        }
        let now = self.now();
        let key = format!("{}:{}", provider.name(), event.event_id);
        let event = WebhookEvent {
            proveedor: provider.name().into(),
            evento_id: event.event_id,
            tipo: event.kind,
            objeto_tipo: event.object_kind,
            objeto_ref: event.object_ref,
            clave_economica: event.economic_key,
            recibido_en: now,
            estado: "pendiente".into(),
            intentos: 0,
            siguiente_intento_en: now,
            origen: "webhook".into(),
            payload_hash: sha256_hex(body),
            alerta_emitida: false,
            efectos: Vec::new(),
            v: 0,
        };
        match self.store.transact(vec![store::ins(&event)]).await {
            Ok(()) => Ok(key),
            Err(e) if e.is_duplicate() => Ok(key),
            Err(e) => Err(e.into()),
        }
    }
}
