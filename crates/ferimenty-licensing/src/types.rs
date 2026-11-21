//! Tipos compartidos de derechos y peticiones.

use serde::{Deserialize, Serialize};

/// Plan de la licencia (`plan`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan {
    Gratis,
    Premium,
}

/// Tipo de sujeto (`sub_tipo`, DD-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubjectKind {
    Instalacion,
    Cuenta,
}

/// Esfuerzo de generacion. El orden `Low < Medium < High` es significativo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
}

impl Effort {
    /// Coste en medios creditos web (Q-07): bajo 1, medio 1.5, alto 2.
    pub const fn credit_cost_half(self) -> u32 {
        match self {
            Effort::Low => 2,
            Effort::Medium => 3,
            Effort::High => 4,
        }
    }
}

/// Canal por el que se pide el video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Local,
    Mcp,
    Web,
}

/// Tipo de ticket (`tipo`): video nuevo o regeneracion hija de un ticket de video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TicketKind {
    Video,
    Regen,
}

/// Version de binario `major.minor.patch` (comparable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Interpreta `1.2.3` (exactamente tres componentes numericos sin signo).
    pub fn parse(s: &str) -> Option<Version> {
        let mut it = s.split('.');
        let a = it.next()?.parse().ok()?;
        let b = it.next()?.parse().ok()?;
        let c = it.next()?.parse().ok()?;
        if it.next().is_some() {
            return None;
        }
        Some(Version(a, b, c))
    }
}

/// `true` si `s` son 64 caracteres hexadecimales en minuscula (huella SHA-256).
pub fn is_hex32(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// De donde sale la unidad que reserva un ticket (docs/20 H-04: «fuente, periodo y cantidad original»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReserveSource {
    /// Uno de los 4 videos del dia UTC (gratis).
    Dia,
    /// Un `videos_extra` de una concesion (gratis, tras agotar el dia).
    Extra,
    /// Medios creditos web (solo premium en web).
    Credito,
    /// Regeneracion gratis (cuenta contra 6 por video y 20 por dia).
    Regen,
    /// Premium local/MCP: no descuenta nada (DD-12); solo ledger y telemetria.
    Libre,
}
