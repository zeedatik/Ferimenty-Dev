//! Errores de decodificacion y verificacion de documentos firmados.

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VerifyError {
    #[error("documento malformado: {0}")]
    Malformed(String),
    #[error("version de formato no soportada: {0}")]
    UnsupportedVersion(u64),
    #[error("campo critico desconocido: {0}")]
    UnknownCriticalField(String),
    #[error("la carga no esta en forma canonica")]
    NonCanonical,
    #[error("kid desconocido: {0}")]
    UnknownKey(String),
    #[error("la clave {0} esta revocada")]
    KeyRevoked(String),
    #[error("la clave {0} esta en retiro y su plazo de verificacion vencio")]
    KeyRetired(String),
    #[error("firma invalida")]
    BadSignature,
    #[error("claims invalidos: {0}")]
    InvalidClaims(String),
}
