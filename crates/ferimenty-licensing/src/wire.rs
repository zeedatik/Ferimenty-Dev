//! Sobre firmado compacto: `MAGIC.kid.base64url(payload).base64url(firma)`.
//!
//! - `payload`: JSON canonico (modulo [`crate::canon`]).
//! - La firma Ed25519 cubre `"ferimenty/<MAGIC>/v1\n<kid>\n" || payload` (separacion de dominio: una
//!   firma de licencia no vale como ticket ni como lista de revocacion, y el `kid` queda ligado).
//! - base64url sin relleno, estricto (se vuelve a codificar y se compara).
//! - `kid` en la cabecera permite elegir la clave ANTES de interpretar la carga, y debe coincidir con
//!   `kid` dentro de la carga.

use crate::canon;
use crate::error::VerifyError;
use crate::keys::TrustStore;
use crate::time::Instant;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer, SigningKey};
use serde::Serialize;
use serde_json::{Map, Value};

pub const MAGIC_LICENSE: &str = "FRL1";
pub const MAGIC_TICKET: &str = "FTK1";
pub const MAGIC_ACTIVATION: &str = "FTA1";
pub const MAGIC_REVOCATION: &str = "FRV1";
pub const MAGIC_KEYSET: &str = "FKS1";
pub const MAGIC_POSSESSION: &str = "FPP1";

/// `kid` valido: 1..=64 caracteres `[a-z0-9_-]` (sin `.`: es el separador del sobre).
pub fn valid_kid(kid: &str) -> bool {
    !kid.is_empty()
        && kid.len() <= 64
        && kid
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// Mensaje exacto que firma Ed25519.
pub fn signing_message(magic: &str, kid: &str, payload: &[u8]) -> Vec<u8> {
    let mut m = format!("ferimenty/{magic}/v1\n{kid}\n").into_bytes();
    m.extend_from_slice(payload);
    m
}

/// Partes de un sobre ya separado (sin verificar la firma todavia).
#[derive(Debug, Clone)]
pub struct Parts {
    pub kid: String,
    pub payload: Vec<u8>,
    pub sig: Signature,
}

fn b64d(s: &str) -> Result<Vec<u8>, VerifyError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(s)
        .map_err(|e| VerifyError::Malformed(format!("base64: {e}")))?;
    if URL_SAFE_NO_PAD.encode(&bytes) != s {
        return Err(VerifyError::Malformed("base64 no canonico".into()));
    }
    Ok(bytes)
}

/// Separa y decodifica un sobre.
pub fn split(magic: &str, token: &str) -> Result<Parts, VerifyError> {
    let mut it = token.split('.');
    let (m, kid, p, s) = (it.next(), it.next(), it.next(), it.next());
    let (Some(m), Some(kid), Some(p), Some(s), None) = (m, kid, p, s, it.next()) else {
        return Err(VerifyError::Malformed("se esperaban 4 segmentos".into()));
    };
    if m != magic {
        return Err(VerifyError::Malformed(format!("magia {m} != {magic}")));
    }
    if !valid_kid(kid) {
        return Err(VerifyError::Malformed("kid con formato invalido".into()));
    }
    let sig: [u8; 64] = b64d(s)?
        .try_into()
        .map_err(|_| VerifyError::Malformed("firma de longitud != 64".into()))?;
    Ok(Parts {
        kid: kid.to_string(),
        payload: b64d(p)?,
        sig: Signature::from_bytes(&sig),
    })
}

/// Firma `doc` (debe llevar `kid` y cumplir las reglas del formato) y produce el sobre.
pub fn seal_doc<T: Serialize>(
    magic: &str,
    doc: &T,
    sk: &SigningKey,
) -> Result<String, VerifyError> {
    let v = serde_json::to_value(doc).map_err(|e| VerifyError::Malformed(e.to_string()))?;
    let kid = v
        .get("kid")
        .and_then(Value::as_str)
        .ok_or_else(|| VerifyError::Malformed("falta kid".into()))?
        .to_string();
    if !valid_kid(&kid) {
        return Err(VerifyError::Malformed("kid con formato invalido".into()));
    }
    let payload = canon::to_vec(&v)?;
    let sig = sk.sign(&signing_message(magic, &kid, &payload));
    Ok(format!(
        "{magic}.{kid}.{}.{}",
        URL_SAFE_NO_PAD.encode(&payload),
        URL_SAFE_NO_PAD.encode(sig.to_bytes())
    ))
}

/// Verifica firma (`verify_strict` con el conjunto de claves) y forma canonica; devuelve la carga como
/// `Value` ya validada en version y campos criticos.
pub fn open_verified(
    magic: &str,
    token: &str,
    trust: &TrustStore,
    at: Instant,
    known_fields: &[&str],
) -> Result<Map<String, Value>, VerifyError> {
    let parts = split(magic, token)?;
    trust.verify(
        &parts.kid,
        &signing_message(magic, &parts.kid, &parts.payload),
        &parts.sig,
        at,
    )?;
    let Value::Object(map) = canon::from_canonical(&parts.payload)? else {
        return Err(VerifyError::Malformed("la carga no es un objeto".into()));
    };
    check_header(&map, known_fields)?;
    if map.get("kid").and_then(Value::as_str) != Some(parts.kid.as_str()) {
        return Err(VerifyError::InvalidClaims(
            "kid de la carga != kid de la cabecera".into(),
        ));
    }
    Ok(map)
}

/// `ver == 1` y campos criticos: todo nombre en `crit` debe ser un campo conocido; los campos
/// desconocidos no listados en `crit` se ignoran (compatibilidad hacia adelante, siguen firmados).
pub fn check_header(map: &Map<String, Value>, known_fields: &[&str]) -> Result<(), VerifyError> {
    match map.get("ver").and_then(Value::as_u64) {
        Some(1) => {}
        Some(v) => return Err(VerifyError::UnsupportedVersion(v)),
        None => return Err(VerifyError::Malformed("falta ver".into())),
    }
    if let Some(crit) = map.get("crit") {
        let Value::Array(items) = crit else {
            return Err(VerifyError::Malformed("crit debe ser lista".into()));
        };
        for it in items {
            let Some(name) = it.as_str() else {
                return Err(VerifyError::Malformed("crit solo admite textos".into()));
            };
            if name != "crit" && !known_fields.contains(&name) {
                return Err(VerifyError::UnknownCriticalField(name.to_string()));
            }
        }
    }
    Ok(())
}

/// Convierte la carga verificada al tipo del formato.
pub fn from_map<T: serde::de::DeserializeOwned>(map: Map<String, Value>) -> Result<T, VerifyError> {
    serde_json::from_value(Value::Object(map))
        .map_err(|e| VerifyError::Malformed(format!("campos: {e}")))
}
