//! Lista de revocacion FRV1 (LIC-13, RE-18): `jti` de licencias, `did` de dispositivos, `kid` de claves
//! y builds bloqueados, con `rev_epoch` monotono y `min_version`. Va firmada por una clave de servicio.

use crate::error::VerifyError;
use crate::keys::TrustStore;
use crate::time::Instant;
use crate::types::{Version, is_hex32};
use crate::wire::{self, MAGIC_REVOCATION};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RevocationList {
    pub ver: u32,
    pub iss: String,
    pub kid: String,
    /// Version de la lista; las licencias exigen `rev_epoch` >= el suyo (si el cliente tiene una lista
    /// mas vieja, debe actualizarla en linea).
    pub rev_epoch: u64,
    pub iat: Instant,
    /// Ordenadas y sin repetidos (determinismo).
    pub jtis: Vec<String>,
    pub dids: Vec<String>,
    pub kids: Vec<String>,
    pub blocked_builds: Vec<String>,
    /// Version minima del binario (`major.minor.patch`).
    pub min_version: String,
}

pub const REVOCATION_FIELDS: &[&str] = &[
    "ver",
    "iss",
    "kid",
    "rev_epoch",
    "iat",
    "jtis",
    "dids",
    "kids",
    "blocked_builds",
    "min_version",
    "crit",
];

fn sorted_unique(v: &[String]) -> bool {
    v.windows(2).all(|w| w[0] < w[1])
}

impl RevocationList {
    pub fn new(kid: &str, rev_epoch: u64, iat: Instant) -> Self {
        Self {
            ver: crate::FORMAT_VERSION,
            iss: crate::ISSUER.into(),
            kid: kid.into(),
            rev_epoch,
            iat,
            min_version: "0.0.0".into(),
            ..Default::default()
        }
    }

    /// Normaliza (ordena y quita repetidos) antes de firmar.
    pub fn normalize(&mut self) {
        for v in [
            &mut self.jtis,
            &mut self.dids,
            &mut self.kids,
            &mut self.blocked_builds,
        ] {
            v.sort();
            v.dedup();
        }
    }

    pub fn validate(&self) -> Result<(), VerifyError> {
        let bad = |m: &str| Err(VerifyError::InvalidClaims(m.into()));
        if self.ver != crate::FORMAT_VERSION
            || self.iss != crate::ISSUER
            || !wire::valid_kid(&self.kid)
        {
            return bad("ver/iss/kid");
        }
        if Version::parse(&self.min_version).is_none() {
            return bad("min_version");
        }
        if ![&self.jtis, &self.dids, &self.kids, &self.blocked_builds]
            .iter()
            .all(|v| sorted_unique(v))
        {
            return bad("listas ordenadas y sin repetidos");
        }
        if !self.dids.iter().all(|d| is_hex32(d)) {
            return bad("dids: SHA-256 hex");
        }
        Ok(())
    }

    pub fn is_jti_revoked(&self, jti: &str) -> bool {
        self.jtis.binary_search_by(|x| x.as_str().cmp(jti)).is_ok()
    }
    pub fn is_did_revoked(&self, did: &str) -> bool {
        self.dids.binary_search_by(|x| x.as_str().cmp(did)).is_ok()
    }
    pub fn is_kid_revoked(&self, kid: &str) -> bool {
        self.kids.binary_search_by(|x| x.as_str().cmp(kid)).is_ok()
    }
    pub fn is_build_blocked(&self, build: &str) -> bool {
        self.blocked_builds
            .binary_search_by(|x| x.as_str().cmp(build))
            .is_ok()
    }
}

pub fn seal_revocation(l: &RevocationList, sk: &SigningKey) -> Result<String, VerifyError> {
    l.validate()?;
    wire::seal_doc(MAGIC_REVOCATION, l, sk)
}

pub fn verify_revocation(
    token: &str,
    trust: &TrustStore,
    at: Instant,
) -> Result<RevocationList, VerifyError> {
    let map = wire::open_verified(MAGIC_REVOCATION, token, trust, at, REVOCATION_FIELDS)?;
    let l: RevocationList = wire::from_map(map)?;
    l.validate()?;
    Ok(l)
}

/// Acepta `new` solo si no retrocede (`rev_epoch` menor que el de la lista actual).
pub fn accept_update(
    current: Option<&RevocationList>,
    new: &RevocationList,
) -> Result<(), VerifyError> {
    match current {
        Some(c) if new.rev_epoch < c.rev_epoch => Err(VerifyError::InvalidClaims(format!(
            "rev_epoch {} < {} (rollback)",
            new.rev_epoch, c.rev_epoch
        ))),
        _ => Ok(()),
    }
}
