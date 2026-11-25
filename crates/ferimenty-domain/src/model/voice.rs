//! Réplica de voz desde una muestra (contrato v14): consentimiento, límites y estado del motor.
//!
//! El texto de la atestación vive aquí, **una sola vez**: el servidor lo sirve al front
//! (`GET /api/voces/atestacion`) y compara la huella que llega con la subida (VOZ-11). Una prueba
//! de la app comprueba que coincide palabra por palabra con
//! `docs/legal/politica-de-voz-clonada-y-consentimiento.md` §3.

use serde::{Deserialize, Serialize};

/// Versión vigente del texto (política de voz §3). Pendiente de revisión del abogado.
pub const ATTESTATION_VERSION: &str = "voz-atestacion-2026-11-r1";

/// Encabezado y declaraciones numeradas del texto en español, tal cual la política de voz §3.
pub const ATTESTATION_TITLE_ES: &str = "Declaro, bajo mi responsabilidad, que:";
pub const ATTESTATION_ITEMS_ES: [&str; 4] = [
    "La voz de esta grabación es mía, o su titular, mayor de edad, me ha dado autorización expresa, específica y vigente para clonarla y usarla en mis videos en Ferimenty, y puedo demostrarlo si se me pide.",
    "No es la voz de un menor, ni de una persona fallecida sin autorización de quien legalmente corresponda, ni de una figura pública ni de ninguna otra persona sin su permiso.",
    "Usaré esta voz solo en mis propios videos. No la usaré para imitar a otra persona, hacerme pasar por ella, engañar, estafar ni difamar, y no quitaré el aviso de contenido generado por IA.",
    "Entiendo que Ferimenty bloqueará la voz de inmediato si recibe una denuncia y podrá borrarla y retirar los videos asociados si la denuncia procede, que puedo presentar una contranotificación, que puedo borrarla cuando quiera, y que soy responsable ante el titular de la voz y ante terceros por el uso que haga de ella.",
];

/// Texto completo que se muestra y cuya huella se registra: encabezado y declaraciones, una por
/// línea y numeradas, sin formato.
pub fn attestation_text() -> String {
    let mut s = String::from(ATTESTATION_TITLE_ES);
    for (i, item) in ATTESTATION_ITEMS_ES.iter().enumerate() {
        s.push_str(&format!("\n{}. {item}", i + 1));
    }
    s
}

/// SHA-256 hex del texto exacto de [`attestation_text`].
pub fn attestation_sha256() -> String {
    crate::logic::hash::sha256_hex(attestation_text().as_bytes())
}

/// Límites de la subida de muestras (ENT-1).
pub const SAMPLE_MAX_UPLOAD_BYTES: u64 = 25 * 1024 * 1024;
pub const SAMPLE_MIN_SECONDS: f32 = 3.0;
pub const SAMPLE_MAX_SECONDS: f32 = 60.0;
/// Duración recomendada que se muestra al usuario.
pub const SAMPLE_RECOMMENDED_SECONDS: f32 = 30.0;
/// La muestra normalizada se recorta a este máximo (la voz no mejora con más).
pub const SAMPLE_KEEP_SECONDS: f32 = 30.0;
pub const SAMPLE_MAX_OWN_VOICES: usize = 3;
pub const SAMPLE_REF_TEXT_MAX_CHARS: usize = 600;
pub const SAMPLE_NAME_MAX_CHARS: usize = 60;

/// Registro por muestra: versión y huella del texto, idioma, fecha UTC, declaraciones marcadas y
/// huella del archivo. **Sin IP** (VOZ-01, 05 §3.10).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct ConsentRecord {
    pub atestacion_version: String,
    pub atestacion_sha256: String,
    pub idioma: String,
    pub fecha_utc: String,
    pub declaraciones: Vec<u8>,
    pub mayor_de_edad: bool,
    /// SHA-256 de la muestra normalizada (WAV mono) que se guarda.
    pub muestra_sha256: String,
}

/// Estado del motor de voz local (descarga del modelo y servicio).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct VoiceEngineStatus {
    /// `no_aplica` (motor sin descarga), `no_instalado`, `instalando`, `listo`, `error`.
    pub estado: String,
    pub motor: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub modelo: String,
    /// Texto corto de lo que hace ahora («Descargando pesos del modelo»).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fase: String,
    pub bytes_hechos: u64,
    pub bytes_total: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub archivo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mensaje: String,
    /// El motor puede replicar una voz desde una muestra.
    pub clonacion: bool,
}

impl VoiceEngineStatus {
    pub fn not_applicable(motor: impl Into<String>) -> Self {
        Self {
            estado: "no_aplica".into(),
            motor: motor.into(),
            modelo: String::new(),
            fase: String::new(),
            bytes_hechos: 0,
            bytes_total: 0,
            archivo: String::new(),
            mensaje: String::new(),
            clonacion: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attestation_is_stable_and_hashed() {
        let t = attestation_text();
        assert!(t.starts_with("Declaro, bajo mi responsabilidad, que:\n1. La voz"));
        assert_eq!(t.lines().count(), 5);
        assert_eq!(attestation_sha256().len(), 64);
        assert_eq!(attestation_sha256(), attestation_sha256());
    }
}
