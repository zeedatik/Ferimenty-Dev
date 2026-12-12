//! Cliente HTTP de Ferimenty Cloud. Solo HTTPS (http únicamente hacia loopback), sin redirecciones, con
//! prueba de posesión del dispositivo en cada petición firmada y verificación de la firma de cada respuesta
//! con las llaves de confianza. Nunca imprime secretos.

use crate::files::new_operation_id;
use crate::identity::Identity;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::Signature;
use ferimenty_licensing::keys::TrustStore;
use ferimenty_licensing::possession::{http_destination, sign_possession};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum CloudError {
    /// Sin red, DNS, tiempo agotado o servidor caído: la app sigue en modo sin conexión.
    Offline(String),
    /// La respuesta no trae una firma válida de una llave de confianza.
    Unverified(String),
    /// Respuesta de error del servicio (`problem+json`) con su `code` estable.
    Problem {
        status: u16,
        code: String,
    },
    Malformed(String),
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Offline(m) => write!(f, "sin conexión: {m}"),
            Self::Unverified(m) => write!(f, "respuesta no verificable: {m}"),
            Self::Problem { status, code } => write!(f, "el servicio respondió {status} ({code})"),
            Self::Malformed(m) => write!(f, "respuesta inesperada: {m}"),
        }
    }
}

impl CloudError {
    /// `true` si el fallo es de conectividad o de confianza (no una decisión del servicio).
    pub fn is_unreachable(&self) -> bool {
        matches!(self, Self::Offline(_) | Self::Unverified(_))
    }

    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Problem { code, .. } => Some(code),
            _ => None,
        }
    }
}

/// Respuesta firmada y verificada.
#[derive(Debug)]
pub struct Verified {
    pub body: Value,
    /// `hora_servidor` (segundos Unix) si la respuesta la trae.
    pub server_time: Option<i64>,
}

pub struct CloudClient {
    http: reqwest::Client,
    origin: String,
    host: String,
}

/// Normaliza el origen: `https://host[:puerto]` (o `http://` a loopback), sin ruta, consulta ni usuario.
/// Devuelve (origen sin barra final, nombre de host).
pub fn parse_origin(origin: &str) -> Result<(String, String), String> {
    let clean = origin.trim().trim_end_matches('/');
    if !ferimenty_config::is_secure_url(clean) {
        return Err("el origen de Cloud debe usar https:// (http solo hacia loopback)".into());
    }
    let rest = clean.split_once("://").map_or("", |(_, r)| r);
    if rest.is_empty()
        || rest
            .bytes()
            .any(|b| matches!(b, b'/' | b'?' | b'#' | b'@' | b'\\') || b <= b' ')
    {
        return Err("el origen de Cloud no debe llevar ruta, consulta ni usuario".into());
    }
    let host = rest.split(':').next().unwrap_or_default();
    http_destination(host, "/")
        .map_err(|_| "el origen de Cloud debe ser un nombre de host o una IPv4".to_string())?;
    Ok((clean.to_owned(), host.to_ascii_lowercase()))
}

impl CloudClient {
    pub fn new(origin: &str) -> Result<Self, String> {
        let (origin, host) = parse_origin(origin)?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .user_agent(concat!("Ferimenty/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("cliente HTTP: {e}"))?;
        Ok(Self { http, origin, host })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.origin)
    }

    /// GET sin firma (catálogo legal, conjunto de claves). Devuelve estado y cuerpo.
    pub async fn get_public(&self, path_and_query: &str) -> Result<(u16, Vec<u8>), CloudError> {
        let reply = self
            .http
            .get(self.url(path_and_query))
            .send()
            .await
            .map_err(|e| CloudError::Offline(e.without_url().to_string()))?;
        let status = reply.status().as_u16();
        let bytes = reply
            .bytes()
            .await
            .map_err(|e| CloudError::Offline(e.without_url().to_string()))?;
        Ok((status, bytes.to_vec()))
    }

    /// POST firmado con la clave del dispositivo. `body = None` envía cuerpo vacío. `now` es la hora estimada del
    /// servidor (la prueba vale 2 minutos). Verifica la firma de la respuesta con `trust`.
    pub async fn post_signed(
        &self,
        identity: &Identity,
        trust: &TrustStore,
        path: &str,
        body: Option<&Value>,
        bearer: Option<&str>,
        now: i64,
    ) -> Result<Verified, CloudError> {
        let bytes = match body {
            Some(v) => serde_json::to_vec(v).map_err(|e| CloudError::Malformed(e.to_string()))?,
            None => Vec::new(),
        };
        let op = new_operation_id();
        let dest =
            http_destination(&self.host, path).map_err(|e| CloudError::Malformed(e.to_string()))?;
        let proof = sign_possession(
            identity.signing(),
            "POST",
            &dest,
            &bytes,
            &op,
            now,
            now + 120,
        )
        .map_err(|e| CloudError::Malformed(e.to_string()))?;
        let mut req = self
            .http
            .post(self.url(path))
            .header("ferimenty-operation", op)
            .header("ferimenty-signature", proof);
        if body.is_some() {
            req = req.header("content-type", "application/json");
        }
        if let Some(token) = bearer {
            req = req.bearer_auth(token);
        }
        let reply = req
            .body(bytes)
            .send()
            .await
            .map_err(|e| CloudError::Offline(e.without_url().to_string()))?;
        let status = reply.status().as_u16();
        let signature = reply
            .headers()
            .get("ferimenty-response-signature")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let raw = reply
            .bytes()
            .await
            .map_err(|e| CloudError::Offline(e.without_url().to_string()))?;
        verify_response(trust, signature.as_deref(), &raw, now)?;
        let json: Value = if raw.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&raw).map_err(|e| CloudError::Malformed(e.to_string()))?
        };
        if (200..300).contains(&status) {
            let server_time = json["hora_servidor"].as_str().and_then(parse_rfc3339);
            Ok(Verified {
                body: json,
                server_time,
            })
        } else {
            Err(CloudError::Problem {
                status,
                code: json["code"].as_str().unwrap_or("desconocido").to_owned(),
            })
        }
    }
}

/// Comprueba `Ferimenty-Response-Signature: kid.base64url(firma)` sobre los bytes crudos.
pub fn verify_response(
    trust: &TrustStore,
    header: Option<&str>,
    body: &[u8],
    now: i64,
) -> Result<(), CloudError> {
    let header = header.ok_or_else(|| CloudError::Unverified("falta la firma".into()))?;
    let (kid, raw) = header
        .split_once('.')
        .ok_or_else(|| CloudError::Unverified("firma mal formada".into()))?;
    let sig = B64
        .decode(raw)
        .ok()
        .and_then(|b| Signature::from_slice(&b).ok())
        .ok_or_else(|| CloudError::Unverified("firma mal formada".into()))?;
    trust
        .verify(kid, body, &sig, now)
        .map_err(|e| CloudError::Unverified(e.to_string()))
}

pub fn parse_rfc3339(text: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|d| d.timestamp())
}

pub fn format_rfc3339(secs: i64) -> String {
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_must_be_https_or_loopback_and_bare() {
        assert_eq!(
            parse_origin("https://ferimenty.com/").unwrap(),
            ("https://ferimenty.com".into(), "ferimenty.com".into())
        );
        assert_eq!(
            parse_origin("http://127.0.0.1:8787").unwrap().1,
            "127.0.0.1"
        );
        assert!(parse_origin("http://ferimenty.com").is_err());
        assert!(parse_origin("http://evil.test").is_err());
        assert!(parse_origin("ftp://ferimenty.com").is_err());
        assert!(parse_origin("https://ferimenty.com/api").is_err());
        assert!(parse_origin("https://user@ferimenty.com").is_err());
        assert!(parse_origin("https://ferimenty.com?x=1").is_err());
        assert!(parse_origin("https://").is_err());
    }

    #[test]
    fn response_without_a_valid_signature_is_rejected() {
        let trust = TrustStore::new();
        assert!(matches!(
            verify_response(&trust, None, b"{}", 0),
            Err(CloudError::Unverified(_))
        ));
        assert!(matches!(
            verify_response(&trust, Some("kid.AAAA"), b"{}", 0),
            Err(CloudError::Unverified(_))
        ));
        assert!(matches!(
            verify_response(&trust, Some("sin-punto"), b"{}", 0),
            Err(CloudError::Unverified(_))
        ));
    }

    #[test]
    fn rfc3339_round_trip() {
        assert_eq!(parse_rfc3339("2026-11-20T12:00:00Z"), Some(1_795_176_000));
        assert_eq!(format_rfc3339(1_795_176_000), "2026-11-20T12:00:00Z");
    }
}
