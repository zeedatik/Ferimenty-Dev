//! `MetricsReport` (S0 del plan de fidelidad): el informe de métricas por plano y por corrida.
//!
//! El agente A rellena las claves de spec y de información (`owner = spec`); el agente B las de la
//! imagen (`owner = image`). Todas son opcionales: una clave sin medir se omite, nunca se inventa.
//! El esquema JSON equivalente es `bench/fidelidad/metrics-report.schema.json`; una prueba comprueba
//! que ambos nombran las mismas claves.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Versión del formato del informe.
pub const METRICS_VERSION: u32 = 1;

/// Etapas por las que viaja un hecho visual (FI.1.3), en orden.
pub const FACT_STAGES: [&str; 4] = ["concept", "direction", "spec", "image"];

/// Métricas de un plano. Las tasas van de 0.0 a 1.0.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ShotMetrics {
    // --- spec e información (agente A)
    /// El sujeto principal aparece en la spec con tamaño mínimo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_present: Option<bool>,
    /// Iconos sin relación con la narración / iconos totales.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irrelevant_icon_rate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty_frame: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing_unavailable: Option<bool>,
    /// Hay marcador honesto cuando hay hueco.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_honest: Option<bool>,
    /// Hechos que sobreviven por etapa (claves de [`FACT_STAGES`]), de 0.0 a 1.0.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fact_survival: BTreeMap<String, f32>,
    /// Algo negado en la narración que aparece igualmente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub negation_violations: Option<u32>,
    /// Color, cantidad o tamaño correctos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute_match: Option<f32>,
    /// El lugar narrado coincide con el fondo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_fidelity: Option<f32>,
    /// Tokens reales por rol (`director`, `autor`…): `[sistema, usuario, salida]`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prompt_tokens: BTreeMap<String, [u32; 3]>,
    /// Parte del contexto de secuencia que el director usó.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_utilization: Option<f32>,
    /// La salida del LLM fue válida al primer intento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_try_valid: Option<bool>,
    // --- imagen (agente B)
    /// Fracción del lienzo que ocupa el sujeto o dibujo principal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_area: Option<f32>,
    /// El sujeto narrado es una pegatina (por debajo del piso).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticker: Option<bool>,
    /// Distancia de hash perceptual con el PNG anterior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_novelty: Option<f32>,
    /// Pares casi idénticos dentro de la ventana de 5 planos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dup_in_window: Option<u32>,
    /// `sha256` de la entidad principal (misma entidad, mismo hash).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_sha256: Option<String>,
}

/// Agregados de una corrida. Mismos nombres que [`ShotMetrics`], como tasas o medias.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct RunMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_present: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticker_rate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irrelevant_icon_rate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty_frame_rate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_rate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing_unavailable_rate: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_honest: Option<f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fact_survival: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub negation_violations: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute_match: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_fidelity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dup_in_window: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_novelty_min: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_try_valid: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_utilization: Option<f32>,
    /// Media de tokens reales por rol: `[sistema, usuario, salida]`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prompt_tokens: BTreeMap<String, [u32; 3]>,
}

/// Datos de la corrida que hacen comparable una medición con otra.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct RunInfo {
    /// Conjunto de casos (`comprobacion-nueva`, `regresion`…).
    pub case_set: String,
    /// Modelo, con digest y cuantización cuando se conocen.
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_digest: Option<String>,
    /// Número de corrida (desde 1); con una sola corrida la cifra es anecdótica.
    pub run: u32,
    /// Banderas de funcionalidad activas (una sola novedad por medición).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<String>,
    /// `git rev-parse HEAD` del árbol medido.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct MetricsReport {
    pub metrics_version: u32,
    pub run: RunInfo,
    /// Métricas por plano, por `beat_id`.
    #[serde(default)]
    pub shots: BTreeMap<String, ShotMetrics>,
    #[serde(default)]
    pub totals: RunMetrics,
}
