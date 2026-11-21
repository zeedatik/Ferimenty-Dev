//! Conjunto de claves por `kid` y rotacion (docs/18 §9.3, LIC-01, LIC-14).
//!
//! Jerarquia: la llave **raiz** (kid `root`, fuera de linea) solo firma el conjunto de claves de
//! servicio (FKS1). Las claves de servicio firman licencias, tickets y listas de revocacion. El binario
//! lleva la clave publica raiz y, como arranque, un conjunto firmado. Estados:
//! - `active`: firma y verifica;
//! - `retiring`: ya no firma, verifica hasta `verify_until` (solape de 30 dias);
//! - `revoked`: nunca verifica (compromiso de clave).

use crate::error::VerifyError;
use crate::time::Instant;
use crate::wire::{self, MAGIC_KEYSET};
use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ROOT_KID: &str = "root";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStatus {
    Active,
    Retiring { verify_until: Instant },
    Revoked,
}

#[derive(Debug, Clone)]
pub struct KeyEntry {
    pub key: VerifyingKey,
    pub status: KeyStatus,
}

/// Claves de verificacion conocidas por el cliente (o el servidor).
#[derive(Debug, Clone, Default)]
pub struct TrustStore {
    keys: BTreeMap<String, KeyEntry>,
    serial: u64,
}

impl TrustStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Almacen con solo la raiz (para verificar un conjunto FKS1).
    pub fn root_only(root: VerifyingKey) -> Self {
        let mut t = Self::new();
        t.insert(ROOT_KID, root, KeyStatus::Active);
        t
    }

    pub fn insert(&mut self, kid: &str, key: VerifyingKey, status: KeyStatus) {
        self.keys.insert(kid.to_string(), KeyEntry { key, status });
    }

    pub fn get(&self, kid: &str) -> Option<&KeyEntry> {
        self.keys.get(kid)
    }

    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// `true` si `kid` esta `active` (puede firmar documentos nuevos).
    pub fn can_sign(&self, kid: &str) -> bool {
        matches!(
            self.keys.get(kid),
            Some(KeyEntry {
                status: KeyStatus::Active,
                ..
            })
        )
    }

    /// Verifica con `verify_strict` (rechaza claves de orden pequeno y firmas maleables).
    pub fn verify(
        &self,
        kid: &str,
        msg: &[u8],
        sig: &Signature,
        at: Instant,
    ) -> Result<(), VerifyError> {
        let e = self
            .keys
            .get(kid)
            .ok_or_else(|| VerifyError::UnknownKey(kid.to_string()))?;
        match e.status {
            KeyStatus::Revoked => return Err(VerifyError::KeyRevoked(kid.to_string())),
            KeyStatus::Retiring { verify_until } if at > verify_until => {
                return Err(VerifyError::KeyRetired(kid.to_string()));
            }
            _ => {}
        }
        e.key
            .verify_strict(msg, sig)
            .map_err(|_| VerifyError::BadSignature)
    }

    /// Incorpora un conjunto FKS1 firmado por la raiz. Rechaza retrocesos (`serial` menor).
    /// Las claves del conjunto sustituyen a las anteriores del mismo `kid`; `root` se conserva.
    pub fn apply_keyset(
        &mut self,
        token: &str,
        root: &VerifyingKey,
        at: Instant,
    ) -> Result<(), VerifyError> {
        let doc = open_keyset(token, root, at)?;
        if doc.serial < self.serial {
            return Err(VerifyError::InvalidClaims(format!(
                "serial {} < {} (rollback)",
                doc.serial, self.serial
            )));
        }
        for k in &doc.keys {
            // Una clave ya revocada nunca vuelve a activarse (aunque un conjunto posterior la liste).
            if matches!(
                self.keys.get(&k.kid),
                Some(KeyEntry {
                    status: KeyStatus::Revoked,
                    ..
                })
            ) && k.status != KeySetStatus::Revoked
            {
                return Err(VerifyError::InvalidClaims(format!(
                    "{} ya estaba revocada",
                    k.kid
                )));
            }
        }
        for k in doc.keys {
            let key = parse_pk(&k.pk)?;
            let status = match (k.status, k.verify_until) {
                (KeySetStatus::Active, None) => KeyStatus::Active,
                (KeySetStatus::Revoked, None) => KeyStatus::Revoked,
                (KeySetStatus::Retiring, Some(t)) => KeyStatus::Retiring { verify_until: t },
                _ => {
                    return Err(VerifyError::InvalidClaims(format!(
                        "estado/verify_until incoherentes en {}",
                        k.kid
                    )));
                }
            };
            self.insert(&k.kid, key, status);
        }
        self.serial = doc.serial;
        Ok(())
    }
}

fn parse_pk(h: &str) -> Result<VerifyingKey, VerifyError> {
    let b: [u8; 32] = hex::decode(h)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| VerifyError::Malformed("clave publica: se esperaban 32 bytes hex".into()))?;
    VerifyingKey::from_bytes(&b)
        .map_err(|_| VerifyError::Malformed("clave publica invalida".into()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeySetStatus {
    Active,
    Retiring,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyDesc {
    pub kid: String,
    /// Clave publica Ed25519, 32 bytes en hexadecimal minuscula.
    pub pk: String,
    pub status: KeySetStatus,
    /// Solo con `retiring`: ultimo instante en que aun verifica.
    pub verify_until: Option<Instant>,
}

/// Carga FKS1 (firmada por la raiz, `kid` = `root`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySetDoc {
    pub ver: u32,
    pub iss: String,
    pub kid: String,
    /// Numero de serie monotono (anti-rollback).
    pub serial: u64,
    pub iat: Instant,
    pub keys: Vec<KeyDesc>,
}

impl KeySetDoc {
    pub fn new(serial: u64, iat: Instant, keys: Vec<KeyDesc>) -> Self {
        Self {
            ver: crate::FORMAT_VERSION,
            iss: crate::ISSUER.into(),
            kid: ROOT_KID.into(),
            serial,
            iat,
            keys,
        }
    }
}

const KEYSET_FIELDS: &[&str] = &["ver", "iss", "kid", "serial", "iat", "keys", "crit"];

pub fn seal_keyset(doc: &KeySetDoc, root_sk: &SigningKey) -> Result<String, VerifyError> {
    wire::seal_doc(MAGIC_KEYSET, doc, root_sk)
}

pub fn open_keyset(
    token: &str,
    root: &VerifyingKey,
    at: Instant,
) -> Result<KeySetDoc, VerifyError> {
    let trust = TrustStore::root_only(*root);
    let map = wire::open_verified(MAGIC_KEYSET, token, &trust, at, KEYSET_FIELDS)?;
    let doc: KeySetDoc = wire::from_map(map)?;
    if doc.iss != crate::ISSUER || doc.kid != ROOT_KID {
        return Err(VerifyError::InvalidClaims(
            "iss/kid del conjunto de claves".into(),
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for k in &doc.keys {
        if !wire::valid_kid(&k.kid) || k.kid == ROOT_KID || !seen.insert(k.kid.clone()) {
            return Err(VerifyError::InvalidClaims(format!(
                "kid invalido o repetido: {}",
                k.kid
            )));
        }
    }
    Ok(doc)
}
