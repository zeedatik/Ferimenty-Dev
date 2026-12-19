//! Cobro por transferencia directa con activación manual (docs/contratos/COBRO-TRANSFERENCIA-MANUAL.md).
//!
//! La cuenta recibe un código corto `FER-XXXXXX` que va en el concepto junto con su correo. Quien
//! administra confirma el ingreso y el derecho se concede por el MISMO camino que un pago de pasarela
//! (`converge_remote`), con un solo periodo y sin renovación automática. Todo queda en auditoría.

use crate::auth::SessionCtx;
use crate::billing::{
    OFFERS, blocked, currency_name, invalid_offer, payable_key, plan_name, terminal_attempt,
    terminal_subscription,
};
use crate::dto::CheckoutSolicitud;
use crate::error::{ApiError, Code};
use crate::install::acceptance_rows;
use crate::ports::{
    InvoiceStatus, PlanKind, ProviderInvoice, ProviderSubStatus, ProviderSubscription,
};
use crate::records::{Account, PaymentAttempt, Subscription};
use crate::service::Cloud;
use crate::store;
use crate::time::rfc3339;
use crate::util::{is_hex, random_hex};
use serde::Serialize;
use serde_json::json;

/// Nombre con el que se guarda la suscripción concedida por transferencia.
pub const PROVIDER: &str = "transferencia";
/// Vida de un intento sin pago: 7 días.
const TRANSFER_TTL_SECS: i64 = 7 * 86_400;
const MONTH_SECS: i64 = 30 * 86_400;
const YEAR_SECS: i64 = 365 * 86_400;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TransferenciaRespuesta {
    pub intento_id: String,
    pub codigo: String,
    /// Texto exacto del concepto: el código y el correo de la cuenta.
    pub concepto: String,
    pub importe_visible_minor: i64,
    pub moneda: String,
    pub expira_en: String,
}

/// Cuerpo de «confirmar transferencia»: el importe que llegó, en centavos.
#[derive(Debug, Clone, serde::Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TransferenciaConfirmacion {
    pub importe_recibido_minor: i64,
}

fn code_key(code: &str) -> String {
    format!("transferencia_codigo:{code}")
}

/// Una suscripción por transferencia cuyo último periodo pagado ya terminó deja de bloquear un pago nuevo.
pub(crate) fn lapsed(sub: &Subscription, now: i64) -> bool {
    sub.proveedor == PROVIDER
        && sub
            .facturas
            .iter()
            .rfind(|f| f.estado == InvoiceStatus::Pagada)
            .is_none_or(|f| f.periodo_fin <= now)
}

/// Solo el código de la forma `FER-` + 6 caracteres hexadecimales en mayúsculas.
fn valid_code(code: &str) -> bool {
    code.strip_prefix("FER-").is_some_and(|rest| {
        rest.len() == 6
            && rest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    })
}

impl Cloud {
    /// Crea el intento pendiente y devuelve el código y el concepto. Mismas reglas que Checkout:
    /// oferta del servidor, aceptaciones de pago, cuenta activa y ninguna suscripción vigente.
    pub async fn transfer_create(
        &self,
        session: &SessionCtx,
        body: CheckoutSolicitud,
    ) -> Result<TransferenciaRespuesta, ApiError> {
        if !self.cfg.transfer_enabled {
            return Err(ApiError::new(Code::NoEncontrado));
        }
        self.hit_subject(
            "transferencia_crear",
            &session.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let offer = OFFERS
            .iter()
            .find(|o| o.id == body.oferta_id)
            .ok_or_else(invalid_offer)?;
        if plan_name(offer.plan) != body.plan
            || currency_name(offer.moneda) != body.moneda
            || offer.importe_minor != body.importe_visible_minor
        {
            return Err(invalid_offer());
        }
        let docs = self.legal.require("pago", &body.aceptaciones)?;
        let store = self.store.as_ref();
        let cuenta_id = session.cuenta_id.clone();
        let account = store::load::<Account>(store, &cuenta_id)
            .await?
            .ok_or_else(|| ApiError::new(Code::NoAutenticado))?;
        if account.estado != "activa" {
            return Err(ApiError::new(Code::Prohibido));
        }
        if self.has_domain_premium(&account) {
            return Err(ApiError::new(Code::SuscripcionActiva));
        }
        let now = self.clock.now();
        if let Some(sub) = store::load::<Subscription>(store, &cuenta_id).await?
            && !terminal_subscription(&sub.estado_proveedor)
            && !lapsed(&sub, now)
        {
            return Err(ApiError::new(Code::SuscripcionActiva));
        }
        let intento_id = random_hex(self.rng.as_ref(), 16);
        let codigo = format!("FER-{}", random_hex(self.rng.as_ref(), 3).to_uppercase());
        let key = payable_key(&cuenta_id);
        let mut ops = Vec::new();
        match store::lookup(store, &key).await? {
            None => ops.push(store::reserve(&key, &intento_id)),
            Some(previous) => {
                let stale = match store::load::<PaymentAttempt>(store, &previous).await? {
                    None => None,
                    Some(p) if !terminal_attempt(&p.estado) && p.expira_en > now => {
                        return Err(ApiError::new(Code::IntentoEnCurso));
                    }
                    Some(p) => Some(p),
                };
                if let Some(mut p) = stale {
                    if !terminal_attempt(&p.estado) {
                        p.estado = "expirado".into();
                    }
                    ops.push(store::put(&p));
                }
                ops.push(store::retarget(&key, &intento_id));
            }
        }
        ops.push(store::reserve(&code_key(&codigo), &intento_id));
        let attempt = PaymentAttempt {
            intento_id: intento_id.clone(),
            cuenta_id: cuenta_id.clone(),
            estado: "creado".into(),
            plan: offer.plan,
            moneda: Some(offer.moneda),
            oferta_id: Some(offer.id.into()),
            importe_visible_minor: Some(offer.importe_minor),
            checkout_session_id: Some(codigo.clone()),
            sub_ref: None,
            origen: PROVIDER.into(),
            creado_en: now,
            expira_en: now + TRANSFER_TTL_SECS,
            confirmado_en: None,
            importe_final_minor: None,
            purgar_en: None,
            v: 0,
        };
        ops.push(store::ins(&attempt));
        let ctx = json!({"intento_id": intento_id, "oferta_id": offer.id, "metodo": PROVIDER});
        for row in
            acceptance_rows(self, "cuenta", &cuenta_id, "pago", &docs, Some(ctx), now).await?
        {
            ops.push(store::ins(&row));
        }
        match store.transact(ops).await {
            Ok(()) => {}
            Err(e) if e.is_duplicate() || e.is_conflict() => {
                return Err(ApiError::new(Code::IntentoEnCurso));
            }
            Err(e) => return Err(e.into()),
        }
        self.audit("transferencia_creada", &cuenta_id, &[("codigo", &codigo)])
            .await;
        Ok(TransferenciaRespuesta {
            intento_id,
            concepto: format!("{codigo} {}", account.correo),
            codigo,
            importe_visible_minor: offer.importe_minor,
            moneda: currency_name(offer.moneda).into(),
            expira_en: rfc3339(attempt.expira_en),
        })
    }

    async fn transfer_attempt(&self, codigo: &str) -> Result<PaymentAttempt, ApiError> {
        if !valid_code(codigo) {
            return Err(ApiError::new(Code::NoEncontrado));
        }
        let store = self.store.as_ref();
        let id = store::lookup(store, &code_key(codigo))
            .await?
            .ok_or_else(|| ApiError::new(Code::NoEncontrado))?;
        store::load::<PaymentAttempt>(store, &id)
            .await?
            .filter(|a| a.origen == PROVIDER && is_hex(&a.intento_id, 32))
            .ok_or_else(|| ApiError::new(Code::NoEncontrado))
    }

    /// Confirma que el dinero llegó. Solo administradores. Idempotente: repetirla no concede otro periodo.
    /// Una transferencia tardía (el intento ya expiró) se activa igual, con la marca `tarde` en la auditoría.
    pub async fn admin_transfer_confirm(
        &self,
        admin: &SessionCtx,
        codigo: &str,
        importe_recibido_minor: i64,
    ) -> Result<(), ApiError> {
        self.transfer_authorize(admin).await?;
        let attempt = self.transfer_attempt(codigo).await?;
        match attempt.estado.as_str() {
            "confirmado" => return Ok(()),
            "cancelado" | "fallido" => return Err(ApiError::new(Code::IntentoEnCurso)),
            _ => {}
        }
        let expected = attempt.importe_visible_minor.unwrap_or(0);
        if importe_recibido_minor != expected {
            return Err(ApiError::validation());
        }
        let now = self.clock.now();
        let late = attempt.estado == "expirado" || attempt.expira_en <= now;
        let period = if attempt.plan == PlanKind::Anual {
            YEAR_SECS
        } else {
            MONTH_SECS
        };
        let account = store::load::<Account>(self.store.as_ref(), &attempt.cuenta_id)
            .await?
            .ok_or_else(|| ApiError::new(Code::NoEncontrado))?;
        if blocked(&account) {
            return Err(ApiError::new(Code::Prohibido));
        }
        // Un intento expirado ya no es «pagable»: se reabre para que la convergencia lo confirme.
        let mut reopened = attempt.clone();
        if reopened.estado == "expirado" {
            reopened.estado = "creado".into();
            self.store
                .transact(vec![store::put(&reopened)])
                .await
                .map_err(ApiError::from)?;
        }
        let remote = ProviderSubscription {
            sub_ref: format!("transferencia:{}", attempt.intento_id),
            customer_ref: attempt.cuenta_id.clone(),
            estado: ProviderSubStatus::Active,
            plan: attempt.plan,
            moneda: attempt.moneda.unwrap_or(crate::ports::Currency::USD),
            cancel_at_period_end: true,
            facturas: vec![ProviderInvoice {
                invoice_ref: codigo.into(),
                estado: InvoiceStatus::Pagada,
                total_minor: importe_recibido_minor,
                periodo_inicio: now,
                periodo_fin: now + period,
            }],
            intento_id: Some(attempt.intento_id.clone()),
            cuenta_id: attempt.cuenta_id.clone(),
        };
        self.converge_remote(PROVIDER, remote, Vec::new()).await?;
        self.audit(
            "transferencia_confirmada",
            &attempt.cuenta_id,
            &[
                ("codigo", codigo),
                ("admin", &admin.cuenta_id),
                ("importe_minor", &importe_recibido_minor.to_string()),
                ("tarde", if late { "si" } else { "no" }),
            ],
        )
        .await;
        Ok(())
    }

    /// Rechaza un intento pendiente (el dinero no llegó o no corresponde). Solo administradores.
    pub async fn admin_transfer_reject(
        &self,
        admin: &SessionCtx,
        codigo: &str,
    ) -> Result<(), ApiError> {
        self.transfer_authorize(admin).await?;
        let mut attempt = self.transfer_attempt(codigo).await?;
        if terminal_attempt(&attempt.estado) {
            return Ok(());
        }
        attempt.estado = "cancelado".into();
        let key = payable_key(&attempt.cuenta_id);
        let mut ops = vec![store::put(&attempt)];
        if store::lookup(self.store.as_ref(), &key).await?.as_deref()
            == Some(attempt.intento_id.as_str())
        {
            ops.push(store::release(&key));
        }
        self.store.transact(ops).await.map_err(ApiError::from)?;
        self.audit(
            "transferencia_rechazada",
            &attempt.cuenta_id,
            &[("codigo", codigo), ("admin", &admin.cuenta_id)],
        )
        .await;
        Ok(())
    }

    async fn transfer_authorize(&self, s: &SessionCtx) -> Result<(), ApiError> {
        if s.rol != "admin" {
            return Err(ApiError::new(Code::Prohibido));
        }
        self.hit_subject(
            "admin_transferencias",
            &s.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await
    }
}
