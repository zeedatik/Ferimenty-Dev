//! Claves del servicio: la raiz NUNCA esta aqui (solo su clave publica); el servicio guarda la clave
//! de firma activa y el conjunto FKS1 ya firmado por la raiz fuera de linea (Q12, P-8).

use crate::time::Instant;
use ed25519_dalek::{SigningKey, VerifyingKey};
use ferimenty_licensing::VerifyError;
use ferimenty_licensing::keys::{KeyStatus, TrustStore, open_keyset};

#[derive(Clone)]
pub struct ServiceKeys {
    pub root_pk: VerifyingKey,
    pub kid: String,
    signing: SigningKey,
    pub fks1: String,
    pub keyset_serial: u64,
    pub trust: TrustStore,
    /// Secreto maestro del servidor para HMAC de IP, codigos y CSRF (de entorno/archivo montado).
    pub master_secret: Vec<u8>,
}

impl std::fmt::Debug for ServiceKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ServiceKeys(kid={}, serial={})",
            self.kid, self.keyset_serial
        )
    }
}

impl ServiceKeys {
    /// Valida que `fks1` verifique con la raiz y que `kid` este `active` con la clave publica de `signing`.
    pub fn new(
        root_pk: VerifyingKey,
        kid: &str,
        signing: SigningKey,
        fks1: &str,
        master_secret: Vec<u8>,
        now: Instant,
    ) -> Result<Self, VerifyError> {
        if master_secret.len() < 32 {
            return Err(VerifyError::InvalidClaims(
                "secreto maestro < 32 bytes".into(),
            ));
        }
        let doc = open_keyset(fks1, &root_pk, now)?;
        let mut trust = TrustStore::new();
        trust.insert(
            ferimenty_licensing::keys::ROOT_KID,
            root_pk,
            KeyStatus::Active,
        );
        trust.apply_keyset(fks1, &root_pk, now)?;
        let entry = trust
            .get(kid)
            .ok_or_else(|| VerifyError::UnknownKey(kid.into()))?;
        if entry.status != KeyStatus::Active || entry.key != signing.verifying_key() {
            return Err(VerifyError::InvalidClaims(
                "la clave de firma no es la activa del conjunto FKS1".into(),
            ));
        }
        Ok(Self {
            root_pk,
            kid: kid.to_string(),
            signing,
            fks1: fks1.to_string(),
            keyset_serial: doc.serial,
            trust,
            master_secret,
        })
    }

    pub fn signing(&self) -> &SigningKey {
        &self.signing
    }

    /// Subclave derivada por proposito (HMAC de IP, codigos, CSRF...). Separacion de dominio.
    pub fn derive(&self, purpose: &str) -> [u8; 32] {
        crate::util::hmac_sha256(
            &self.master_secret,
            &[b"ferimenty/derive/v1/", purpose.as_bytes()],
        )
    }
}
