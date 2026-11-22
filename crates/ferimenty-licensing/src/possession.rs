//! Prueba de posesion del dispositivo FPP1 (docs/20 H-05): firma de la peticion con la clave Ed25519
//! del dispositivo, ligada a metodo, destino, cuerpo, identificador de operacion y vigencia.

use crate::canon;
use crate::error::VerifyError;
use crate::time::Instant;
use crate::wire::{self, MAGIC_POSSESSION};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Ventana maxima de vigencia de una prueba (`exp - iat`), segundos.
pub const MAX_PROOF_WINDOW_SECS: i64 = 240;
/// Tolerancia de reloj hacia atras (`iat` en el futuro), segundos: ±2 min (docs/18 §9.4).
pub const CLOCK_SKEW_SECS: i64 = 120;

/// Identificador de dispositivo: SHA-256 (hex) de la clave publica Ed25519.
pub fn device_id(pk: &VerifyingKey) -> String {
    hex::encode(Sha256::digest(pk.as_bytes()))
}

/// `kid` de una prueba: `dev-` + 16 primeros hex del `did`.
pub fn device_kid(did: &str) -> String {
    format!("dev-{}", &did[..16])
}

/// Construye el destino de una prueba HTTP a partir del nombre configurado y
/// del `PathAndQuery` original de la petición. El adaptador debe comprobar el
/// origen contra su configuración antes de llamar a esta función.
pub fn http_destination(trusted_host: &str, path_and_query: &str) -> Result<String, VerifyError> {
    let valid_label = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if trusted_host.len() > 253 || !trusted_host.split('.').all(valid_label) {
        return Err(VerifyError::InvalidClaims(
            "nombre de host HTTP inválido".into(),
        ));
    }
    let bad_target = || VerifyError::InvalidClaims("destino HTTP fuera de origin-form".into());
    if !path_and_query.starts_with('/') {
        return Err(bad_target());
    }
    let mut bytes = path_and_query.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            if !bytes.next().is_some_and(|x| x.is_ascii_hexdigit())
                || !bytes.next().is_some_and(|x| x.is_ascii_hexdigit())
            {
                return Err(bad_target());
            }
        } else if !b.is_ascii_alphanumeric() && !b"-._~!$&'()*+,;=:@/?".contains(&b) {
            return Err(bad_target());
        }
    }
    Ok(trusted_host.to_ascii_lowercase() + path_and_query)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PossessionProof {
    pub ver: u32,
    pub kid: String,
    pub did: String,
    pub method: String,
    pub dest: String,
    pub body_sha256: String,
    pub op_id: String,
    pub iat: Instant,
    pub exp: Instant,
}

/// Lo que el servidor espera de la peticion concreta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected<'a> {
    pub method: &'a str,
    pub dest: &'a str,
    pub body: &'a [u8],
    pub op_id: &'a str,
}

pub fn sign_possession(
    sk: &SigningKey,
    method: &str,
    dest: &str,
    body: &[u8],
    op_id: &str,
    iat: Instant,
    exp: Instant,
) -> Result<String, VerifyError> {
    let did = device_id(&sk.verifying_key());
    let p = PossessionProof {
        ver: crate::FORMAT_VERSION,
        kid: device_kid(&did),
        did,
        method: method.into(),
        dest: dest.into(),
        body_sha256: canon::sha256_hex(body),
        op_id: op_id.into(),
        iat,
        exp,
    };
    let payload = canon::to_vec(
        &serde_json::to_value(&p).map_err(|e| VerifyError::Malformed(e.to_string()))?,
    )?;
    let sig = sk.sign(&wire::signing_message(MAGIC_POSSESSION, &p.kid, &payload));
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD as B;
    Ok(format!(
        "{MAGIC_POSSESSION}.{}.{}.{}",
        p.kid,
        B.encode(&payload),
        B.encode(sig.to_bytes())
    ))
}

pub fn verify_possession(
    token: &str,
    device_pk: &VerifyingKey,
    expected: &Expected<'_>,
    now: Instant,
) -> Result<PossessionProof, VerifyError> {
    let parts = wire::split(MAGIC_POSSESSION, token)?;
    let did = device_id(device_pk);
    if parts.kid != device_kid(&did) {
        return Err(VerifyError::InvalidClaims(
            "kid no corresponde al dispositivo".into(),
        ));
    }
    device_pk
        .verify_strict(
            &wire::signing_message(MAGIC_POSSESSION, &parts.kid, &parts.payload),
            &parts.sig,
        )
        .map_err(|_| VerifyError::BadSignature)?;
    let serde_json::Value::Object(map) = canon::from_canonical(&parts.payload)? else {
        return Err(VerifyError::Malformed("la carga no es un objeto".into()));
    };
    wire::check_header(
        &map,
        &[
            "ver",
            "kid",
            "did",
            "method",
            "dest",
            "body_sha256",
            "op_id",
            "iat",
            "exp",
        ],
    )?;
    let p: PossessionProof = wire::from_map(map)?;
    let bad = |m: &str| Err(VerifyError::InvalidClaims(m.into()));
    if p.kid != parts.kid || p.did != did {
        return bad("kid/did");
    }
    if p.method != expected.method || p.dest != expected.dest || p.op_id != expected.op_id {
        return bad("metodo, destino u operacion distintos de la peticion");
    }
    if p.body_sha256 != canon::sha256_hex(expected.body) {
        return bad("el cuerpo no coincide con la prueba");
    }
    if p.exp <= p.iat || p.exp - p.iat > MAX_PROOF_WINDOW_SECS {
        return bad("ventana de vigencia invalida");
    }
    if now < p.iat - CLOCK_SKEW_SECS || now > p.exp {
        return bad("prueba fuera de vigencia");
    }
    Ok(p)
}
