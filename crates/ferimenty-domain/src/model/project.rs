use super::{Beat, Character, ProjectId, Script};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Estado del pipeline: nombres EXACTOS del original.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PipelineState {
    Borrador,
    GuionGenerado,
    GuionAprobado,
    Segmentado,
    AudioListo,
    ImagenesListas,
    Ensamblado,
    Editado,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Script,
    Segment,
    Voice,
    Scenes,
    Assemble,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Project {
    pub id: ProjectId,
    pub nombre: String,
    pub prompt_inicial: String,
    /// 30..=600
    pub duracion_objetivo_seg: f32,
    pub estado: PipelineState,
    /// Concurrencia optimista; +1 por escritura.
    pub version: u64,
    pub ajustes: ProjectSettings,
    pub guion: Script,
    pub personajes: Vec<Character>,
    /// ORDEN = orden de la línea de tiempo.
    pub beats: Vec<Beat>,
    /// Contador para ids nuevos de beat.
    pub siguiente_beat: u32,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ProjectSettings {
    pub estilo: StyleConfig,
    /// def. 20 (8..=60)
    pub nodos_objetivo: u32,
    /// def. 8.0 (0..=10)
    pub umbral_aprobacion_guion: f32,
    /// def. 5 (1..=15)
    pub max_iteraciones_guion: u32,
    /// Modo del LLM interno al escribir y evaluar el guion.
    #[serde(default)]
    pub modo_guion: ScriptMode,
    /// Slugs del catálogo.
    pub tonos_guion: Vec<String>,
    pub restricciones_guion_catalogo: Vec<String>,
    /// Texto libre.
    pub restricciones_guion: String,
    /// def. true
    pub incluir_subtitulos: bool,
    /// def. 1
    pub partes_video: u32,
    pub voz: VoiceRef,
    pub idioma: String,
    pub modo_imagen: ImageMode,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            estilo: StyleConfig::default(),
            nodos_objetivo: 20,
            umbral_aprobacion_guion: 8.0,
            max_iteraciones_guion: 5,
            modo_guion: ScriptMode::Fast,
            tonos_guion: Vec::new(),
            restricciones_guion_catalogo: Vec::new(),
            restricciones_guion: String::new(),
            incluir_subtitulos: true,
            partes_video: 1,
            voz: VoiceRef::Builtin("default".into()),
            idioma: "es".into(),
            modo_imagen: ImageMode::Spec,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ScriptMode {
    #[default]
    Fast,
    Thinking,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aspect {
    #[serde(rename = "9:16")]
    Vertical,
    #[serde(rename = "16:9")]
    Horizontal,
}

impl Aspect {
    /// Tamaño del lienzo en píxeles (ancho, alto).
    pub fn size(self) -> (u32, u32) {
        match self {
            Aspect::Vertical => (1080, 1920),
            Aspect::Horizontal => (1920, 1080),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StyleConfig {
    /// "simple-eficaz"
    pub preset: String,
    pub aspecto: Aspect,
    /// Token del preset.
    pub acento: Option<String>,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            preset: "simple-eficaz".into(),
            aspecto: Aspect::Vertical,
            acento: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum VoiceRef {
    /// Nombre de voz del adaptador, p.ej. "Monica".
    Builtin(String),
    /// Ruta relativa; diferido.
    Sample(String),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ImageMode {
    Spec,
    SpecConFragmentoSvg,
    HtmlExperimental,
}
