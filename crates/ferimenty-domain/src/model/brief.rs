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
    /// Contexto de secuencia (plan de fidelidad S0, FI.2.1): dónde cae el plano, de qué trata el video
    /// y qué se mostró antes. Opcional y aditivo: un brief sin él conserva su `hash` de siempre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<BriefSequence>,
    /// Hoja de hechos del plano (FI.2.2): lo que la narración dice que debe verse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<FactSheet>,
    /// Lugares de la historia (FI.2.3), de la memoria enriquecida del guion: el director los lee y
    /// escribe `place` libre en lugar de limitarse a los fondos del catálogo. Vacío si no hay memoria.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<BriefPlace>,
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

/// Contexto de secuencia del brief (S0 del plan de fidelidad). Todos los campos son opcionales para
/// que los productores lo rellenen de forma incremental (FI.2.1) sin cambiar el contrato.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct BriefSequence {
    /// Posición del plano en el video.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<BriefPosition>,
    /// La idea del video resumida (≤ 200 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premise: Option<String>,
    /// Los dos planos anteriores, del más reciente al más antiguo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub previous: Vec<BriefPrevious>,
    /// Concepto del plano siguiente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// Lo usado en los últimos 3 planos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub already_shown: Option<AlreadyShown>,
}

/// Plano `index` de `total` (desde 1) y la fase del guion.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct BriefPosition {
    pub index: u32,
    pub total: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
}

/// Un plano anterior: su narración corta y lo que de verdad se mostró (tomado de su spec).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct BriefPrevious {
    pub beat_id: String,
    /// Narración recortada (≤ 120 caracteres).
    pub narration: String,
    /// Plantilla o plano (`solo-reaction`, `detalle`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Elementos clave que se vieron.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<String>,
}

/// Sujetos, lugares y objetos ya usados en la ventana reciente (para no repetirlos sin cambio).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct AlreadyShown {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<String>,
}

/// Hoja de hechos de un plano (FI.1.3 y FI.2.2). Cada hecho debe encontrarse en la narración o ser
/// derivable de ella; Rust descarta lo inventado. La comparten el brief (lo que se pide) y la
/// dirección (lo que el director declara que mostrará).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct FactSheet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<FactAttribute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Negaciones de la narración («sin llave»): lo que NO debe aparecer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<String>,
    /// Qué cambia respecto del plano anterior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<String>,
}

/// Atributo de un objeto o sujeto: color, cantidad o tamaño.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct FactAttribute {
    /// Objeto o sujeto al que pertenece.
    pub of: String,
    pub kind: FactAttributeKind,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum FactAttributeKind {
    Color,
    Count,
    Size,
    State,
}

/// Un lugar de la memoria del guion con la luz, la hora y el clima que fija su continuidad.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct BriefPlace {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub light: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time_of_day: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub weather: String,
}
