//! Alta, confirmación y baja de W0. El cupo se reserva en la misma transacción que confirma el correo.

use crate::auth::{normalize_email, valid_email};
use crate::dto::RegistroAnticipado;
use crate::error::{ApiError, Code};
use crate::ports::{Mail, MailKind};
use crate::ratelimit::NetId;
use crate::records::WaitlistEntry;
use crate::service::Cloud;
use crate::store::{self, Cond, Expect, Op, Record};
use crate::util::{hmac_hex, is_hex, random_token, sha256_hex};
use async_trait::async_trait;

#[async_trait]
pub trait CaptchaVerifier: Send + Sync {
    /// Valida el token del solicitante. Un fallo de proveedor se devuelve como error de servicio.
    async fn verify(&self, token: &str) -> Result<bool, ApiError>;
}

fn token_hash(token: &str) -> Result<String, ApiError> {
    if token.len() != 43
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::validation());
    }
    Ok(sha256_hex(token.as_bytes()))
}

fn slot_key(slot: u8) -> String {
    format!("waitlist:cupo:{slot}")
}

impl Cloud {
    pub async fn waitlist_signup(
        &self,
        net: &NetId,
        input: RegistroAnticipado,
        captcha: &dyn CaptchaVerifier,
    ) -> Result<(), ApiError> {
        self.hit_net("lista", net, self.cfg.rates.lista_red).await?;
        let expected = self
            .cfg
            .waitlist_consent
            .as_ref()
            .ok_or_else(ApiError::unavailable)?;
        let email = normalize_email(&input.correo);
        if !valid_email(&email)
            || !is_hex(&input.consentimiento.sha256, 64)
            || input.consentimiento.texto_version != expected.texto_version
            || input.consentimiento.sha256 != expected.sha256
            || input.captcha_token.is_empty()
            || input.captcha_token.len() > 2_048
            || !captcha.verify(&input.captcha_token).await?
        {
            return Err(ApiError::validation());
        }
        let now = self.now();
        let id = hmac_hex(&self.keys.derive("waitlist-email"), &[email.as_bytes()]);
        let previous = store::load::<WaitlistEntry>(self.store.as_ref(), &id).await?;
        if previous
            .as_ref()
            .is_some_and(|entry| entry.estado == "confirmado" || entry.expira_en > now)
        {
            return Ok(());
        }
        let confirm = random_token(self.rng.as_ref());
        let cancel = random_token(self.rng.as_ref());
        let confirm_hash = token_hash(&confirm)?;
        let expires = now + self.cfg.waitlist_confirm_ttl_secs;
        let entry = WaitlistEntry {
            correo_mac: id,
            correo: email,
            estado: "pendiente".into(),
            texto_version: expected.texto_version.clone(),
            sha256: expected.sha256.clone(),
            creado_en: now,
            expira_en: expires,
            confirmado_en: None,
            confirm_hash: Some(confirm_hash.clone()),
            baja_hash: token_hash(&cancel)?,
            cupo_n: None,
            purgar_en: Some(expires),
            v: previous.as_ref().map_or(0, Record::ver),
        };
        let write = if previous.is_some() {
            store::put(&entry)
        } else {
            store::ins(&entry)
        };
        match self.store.transact(vec![write]).await {
            Ok(()) => self.waitlist_mail(
                &entry,
                MailKind::WaitlistConfirm,
                &confirm_hash,
                &[("token", &confirm), ("baja_token", &cancel)],
            ),
            Err(e) if e.is_conflict() || e.is_duplicate() => {}
            Err(e) => return Err(e.into()),
        }
        Ok(())
    }

    pub async fn waitlist_confirm(&self, net: &NetId, token: &str) -> Result<(), ApiError> {
        self.hit_net("lista_confirmar", net, self.cfg.rates.lista_confirmar_red)
            .await?;
        let hash = token_hash(token)?;
        let Some(mut entry) = store::find_one::<WaitlistEntry>(
            self.store.as_ref(),
            &[Cond::eq("confirm_hash", hash.as_str())],
        )
        .await?
        else {
            return Err(ApiError::new(Code::Gone));
        };
        if entry.estado != "pendiente" || self.now() >= entry.expira_en {
            return Err(ApiError::new(Code::Gone));
        }
        let now = self.now();
        let cancel = random_token(self.rng.as_ref());
        entry.estado = "confirmado".into();
        entry.confirmado_en = Some(now);
        entry.confirm_hash = None;
        entry.baja_hash = token_hash(&cancel)?;
        entry.purgar_en = None;
        let cap = self.cfg.waitlist_cap.clamp(0, 50) as u8;
        for slot in 1..=cap {
            entry.cupo_n = Some(slot);
            // Primero se comprueba la versión para que un replay no pueda ocupar otro cupo.
            let ops = vec![
                store::put(&entry),
                store::reserve(&slot_key(slot), &entry.correo_mac),
            ];
            match self.store.transact(ops).await {
                Ok(()) => {
                    self.waitlist_mail(
                        &entry,
                        MailKind::WaitlistWelcome,
                        &hash,
                        &[("baja_token", &cancel)],
                    );
                    return Ok(());
                }
                Err(e) if e.is_duplicate() => continue,
                Err(e) if e.is_conflict() => return Err(ApiError::new(Code::Gone)),
                Err(e) => return Err(e.into()),
            }
        }
        Err(ApiError::new(Code::CupoLleno))
    }

    pub async fn waitlist_unsubscribe(&self, net: &NetId, token: &str) -> Result<(), ApiError> {
        self.hit_net("lista_baja", net, self.cfg.rates.lista_confirmar_red)
            .await?;
        let hash = token_hash(token)?;
        let Some(entry) =
            store::find_one::<WaitlistEntry>(self.store.as_ref(), &[Cond::eq("baja_hash", hash)])
                .await?
        else {
            return Ok(());
        };
        let mut ops = vec![Op::Delete {
            coll: WaitlistEntry::COLL,
            id: entry.id(),
            expect: Expect::Version(entry.v),
        }];
        if let Some(slot) = entry.cupo_n {
            ops.push(store::release(&slot_key(slot)));
        }
        match self.store.transact(ops).await {
            Ok(()) => Ok(()),
            // Otra petición cambió el token o ya borró la inscripción.
            Err(e) if e.is_conflict() => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    fn waitlist_mail(
        &self,
        entry: &WaitlistEntry,
        kind: MailKind,
        id: &str,
        vars: &[(&str, &str)],
    ) {
        let _ = self.mailer.enqueue(Mail {
            to: entry.correo.clone(),
            kind,
            lang: "es",
            vars: vars
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
            idem: format!("waitlist:{kind:?}:{id}"),
        });
    }
}
