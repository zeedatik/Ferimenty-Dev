//! `Cloud`: composicion de los casos de uso. Cada modulo anade `impl Cloud` con sus operaciones.

use crate::config::CloudConfig;
use crate::keys::ServiceKeys;
use crate::legal::LegalCatalog;
use crate::ports::{Argon2Params, Clock, Mailer, PaymentProvider, Random};
use crate::store::DocStore;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD as B64;
use std::sync::Arc;

pub struct Deps {
    pub store: Arc<dyn DocStore>,
    pub clock: Arc<dyn Clock>,
    pub rng: Arc<dyn Random>,
    pub mailer: Arc<dyn Mailer>,
    pub payments: Arc<dyn PaymentProvider>,
    pub keys: ServiceKeys,
    pub cfg: CloudConfig,
    pub legal: LegalCatalog,
}

/// Los casos de uso de la nube. Barato de clonar.
#[derive(Clone)]
pub struct Cloud {
    inner: Arc<Inner>,
}

pub struct Inner {
    pub(crate) store: Arc<dyn DocStore>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) rng: Arc<dyn Random>,
    pub(crate) mailer: Arc<dyn Mailer>,
    pub(crate) payments: Arc<dyn PaymentProvider>,
    pub(crate) keys: ServiceKeys,
    pub(crate) cfg: CloudConfig,
    pub(crate) legal: LegalCatalog,
    pub(crate) hasher: PasswordHasher,
}

impl std::ops::Deref for Cloud {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.inner
    }
}

impl Cloud {
    pub fn new(d: Deps) -> Self {
        let hasher = PasswordHasher::new(d.cfg.argon2, d.rng.clone());
        Self {
            inner: Arc::new(Inner {
                store: d.store,
                clock: d.clock,
                rng: d.rng,
                mailer: d.mailer,
                payments: d.payments,
                keys: d.keys,
                cfg: d.cfg,
                legal: d.legal,
                hasher,
            }),
        }
    }

    pub fn config(&self) -> &CloudConfig {
        &self.cfg
    }
    pub fn now(&self) -> i64 {
        self.clock.now()
    }
    pub fn keys(&self) -> &ServiceKeys {
        &self.keys
    }
    pub fn store(&self) -> &Arc<dyn DocStore> {
        &self.store
    }
    pub fn rng(&self) -> &Arc<dyn Random> {
        &self.rng
    }
    pub fn payments(&self) -> &Arc<dyn PaymentProvider> {
        &self.payments
    }
    pub fn legal(&self) -> &LegalCatalog {
        &self.legal
    }
}

// ---------------------------------------------------------------- Argon2id (AUT-01)

pub struct PasswordHasher {
    params: Argon2Params,
    rng: Arc<dyn Random>,
    /// Hash ficticio con los mismos parametros: el login de una cuenta inexistente cuesta lo mismo (AUT-06).
    dummy: String,
}

impl PasswordHasher {
    pub fn new(params: Argon2Params, rng: Arc<dyn Random>) -> Self {
        let mut salt = [0u8; 16];
        rng.fill(&mut salt);
        let dummy = Self::phc(params, &salt, b"ferimenty-dummy-password");
        Self { params, rng, dummy }
    }

    fn argon(params: Argon2Params) -> Argon2<'static> {
        let p = Params::new(params.m_kib, params.t, params.p, Some(32))
            .expect("parametros Argon2 validos");
        Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
    }

    fn raw(params: Argon2Params, salt: &[u8], pw: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        Self::argon(params)
            .hash_password_into(pw, salt, &mut out)
            .expect("Argon2 con parametros validos");
        out
    }

    fn phc(params: Argon2Params, salt: &[u8], pw: &[u8]) -> String {
        let out = Self::raw(params, salt, pw);
        format!(
            "$argon2id$v=19$m={},t={},p={}${}${}",
            params.m_kib,
            params.t,
            params.p,
            B64.encode(salt),
            B64.encode(out)
        )
    }

    fn parse(phc: &str) -> Option<(Argon2Params, Vec<u8>, Vec<u8>)> {
        let mut it = phc.split('$');
        if !it.next()?.is_empty() || it.next()? != "argon2id" || it.next()? != "v=19" {
            return None;
        }
        let mut m = None;
        let mut t = None;
        let mut p = None;
        for kv in it.next()?.split(',') {
            let (k, v) = kv.split_once('=')?;
            let v: u32 = v.parse().ok()?;
            match k {
                "m" => m = Some(v),
                "t" => t = Some(v),
                "p" => p = Some(v),
                _ => return None,
            }
        }
        let salt = B64.decode(it.next()?).ok()?;
        let hash = B64.decode(it.next()?).ok()?;
        if it.next().is_some() {
            return None;
        }
        Some((
            Argon2Params {
                m_kib: m?,
                t: t?,
                p: p?,
            },
            salt,
            hash,
        ))
    }

    pub async fn hash(&self, pw: &str) -> String {
        let mut salt = [0u8; 16];
        self.rng.fill(&mut salt);
        let (params, pw) = (self.params, pw.as_bytes().to_vec());
        tokio::task::spawn_blocking(move || Self::phc(params, &salt, &pw))
            .await
            .expect("hilo de hash")
    }

    /// Verifica contra `phc` o, si es `None`, contra el hash ficticio (mismo costo); devuelve `false` en ese caso.
    pub async fn verify(&self, pw: &str, phc: Option<&str>) -> bool {
        let real = phc.is_some();
        let target = phc.unwrap_or(&self.dummy).to_string();
        let pw = pw.as_bytes().to_vec();
        let ok = tokio::task::spawn_blocking(move || {
            let Some((params, salt, hash)) = Self::parse(&target) else {
                return false;
            };
            let out = Self::raw(params, &salt, &pw);
            crate::util::ct_eq(&out, &hash)
        })
        .await
        .unwrap_or(false);
        real && ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;
    impl Random for Fixed {
        fn fill(&self, buf: &mut [u8]) {
            for (i, b) in buf.iter_mut().enumerate() {
                *b = (i * 7 + 3) as u8;
            }
        }
    }

    #[tokio::test]
    async fn argon2_roundtrip_phc_and_dummy() {
        let h = PasswordHasher::new(Argon2Params::TEST, Arc::new(Fixed));
        let phc = h.hash("correct horse battery").await;
        assert!(phc.starts_with("$argon2id$v=19$m=64,t=1,p=1$"));
        assert!(h.verify("correct horse battery", Some(&phc)).await);
        assert!(!h.verify("otra cosa", Some(&phc)).await);
        assert!(
            !h.verify("correct horse battery", None).await,
            "el hash ficticio nunca valida"
        );
    }
}
