//! `SceneBrief` (contrato v7): el contexto determinista de un momento clave. Lo compone Rust
//! (`ferimenty-playbook::brief`) con el beat, la memoria aprobada, el estilo, el tono, el lienzo y
//! el catálogo; lo leen el director de escena, el autor, HTTP y los clientes MCP.

use super::{BeatType, Emotion, Phase, StorySetting, ValidationIssue};
use serde::{Deserialize, Serialize};

/// Versión del formato del brief (sube si cambian sus campos de forma incompatible).
pub const BRIEF_VERSION: u32 = 1;

/// Plano al que sirve el brief: el beat completo o una de las dos mitades de un `visual_split`.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ShotKind {
    Single,
    Before,
    After,
}

/// De dónde salen el reparto y el lugar: memoria aprobada del guion, derivados de los
/// personajes del proyecto (proyecto antiguo, guion manual o MCP) o nada (beat sin reparto).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum MemorySource {
    Approved,
    Derived,
    None,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneBrief {
    pub brief_version: u32,
    pub beat: BriefBeat,
    pub memory_source: MemorySource,
    /// Lugar, época y fondo estables; solo con memoria aprobada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<StorySetting>,
    /// Únicamente el reparto del beat.
    pub cast: Vec<BriefCast>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offscreen_cast: Vec<String>,
    pub style: BriefStyle,
    /// Tonos de la historia (vacío si el proyecto no eligió ninguno).
    pub tone: Vec<BriefTone>,
    pub canvas: BriefCanvas,
    pub catalog: BriefCatalog,
    /// Hallazgos de un intento previo (regeneración).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<ValidationIssue>,
    /// SHA-256 del JSON canónico del brief sin este campo.
    pub hash: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BriefBeat {
    pub id: String,
    pub shot: ShotKind,
    pub narration: String,
    pub concept: String,
    #[serde(rename = "type")]
    pub kind: BeatType,
    pub phase: Phase,
    pub emotion: Emotion,
    pub est_duration: f32,
    /// Plantilla que corresponde al tipo del beat, salvo razón visible para otra.
    pub template_hint: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct BriefCast {
    pub name: String,
    pub symbol_id: String,
    pub anchor: String,
    pub accessories: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct BriefStyle {
    pub preset: String,
    /// Acento elegido por el usuario; `None` usa el del fondo.
    pub accent: Option<String>,
    pub palette: Vec<String>,
    /// Fondo que el catálogo asigna a la fase del beat.
    pub phase_background: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct BriefTone {
    pub id: String,
    /// Primera oración de la descripción del catálogo.
    pub directive: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct BriefCanvas {
    pub aspect: String,
    pub width: u32,
    pub height: u32,
    /// `vertical` (9:16, 1:1, 4:5) o `horizontal` (16:9): elige los slots de la plantilla.
    pub layout: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BriefCatalog {
    pub templates: Vec<BriefTemplate>,
    pub symbols: Vec<String>,
    pub poses: Vec<String>,
    /// Atuendos del catálogo (contrato v10); vacío en un brief anterior.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outfits: Vec<String>,
    /// Fondos ambientales del catálogo (contrato v10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<String>,
    pub expressions: Vec<String>,
    pub props: Vec<String>,
    pub marks: Vec<String>,
    pub backgrounds: Vec<String>,
    pub limits: BriefLimits,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct BriefTemplate {
    pub id: String,
    pub cast_min: usize,
    pub cast_max: usize,
    pub props_max: usize,
    pub cast_slots: Vec<String>,
    pub prop_slots: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BriefLimits {
    pub max_cast: usize,
    pub max_props: usize,
    pub max_marks: usize,
    pub title_max_words: usize,
    pub title_max_chars: usize,
    pub chip_max_chars: usize,
    /// Guía de `scale` (el validador acepta hasta 2): secundario 0.6-0.8, principal 1.0, contraste 1.2.
    pub scale_range: [f32; 2],
}

impl BriefLimits {
    pub const DEFAULT: Self = Self {
        max_cast: 3,
        max_props: 3,
        max_marks: 4,
        title_max_words: 7,
        title_max_chars: 64,
        chip_max_chars: 28,
        scale_range: [0.6, 1.2],
    };
}
