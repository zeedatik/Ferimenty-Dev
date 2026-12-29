use super::{AiSettings, Beat, Character, ProjectId, Script};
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

impl Project {
    pub fn planned_image_count(&self) -> usize {
        self.beats
            .iter()
            .map(|beat| 1 + usize::from(beat.visual_split.is_some()))
            .sum()
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ProjectSettings {
    pub estilo: StyleConfig,
    /// Cantidad de PNG. Con `densidad` en `cantidad` es EXACTA; en `ritmo` y `automatico` es el valor
    /// resuelto o el tope (contrato v15). Sin `densidad` (proyectos v4 a v14) es el máximo heredado.
    /// Predeterminado: 20 (3..=200).
    pub nodos_objetivo: u32,
    /// Modo de densidad de escenas (contrato v15). Falta en proyectos v4 a v14: conservan su
    /// `nodos_objetivo` como máximo con la tolerancia de dos beats de antes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub densidad: Option<SceneDensity>,
    /// def. 8.0 (0..=10)
    pub umbral_aprobacion_guion: f32,
    /// def. 5 (1..=15)
    pub max_iteraciones_guion: u32,
    /// Modo del LLM interno al escribir y evaluar el guion.
    #[serde(default)]
    pub modo_guion: ScriptMode,
    /// Esfuerzo del guion (contrato v8). Falta en proyectos v4 a v7: se deriva de `modo_guion`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub esfuerzo: Option<ScriptEffort>,
    /// Profundidad narrativa. Los proyectos anteriores conservan su pauta de longitud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profundidad_historia: Option<StoryDepth>,
    /// Cuánto detalla el video una obra o hecho que ya existe (cuántos hechos importantes cubre y con qué peso).
    /// Falta en los proyectos anteriores y en los temas inventados.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detalle_obra: Option<WorkDetail>,
    /// Techo visual de lo que dibuja una IA externa. Falta en los proyectos anteriores: `standard`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calidad_visual: Option<VisualTier>,
    /// Cómo se autoran las escenas con el LLM interno. Los proyectos guardados antes del contrato v7
    /// carecen del campo y conservan `single`.
    #[serde(default = "legacy_scene_authoring")]
    pub scene_authoring: SceneAuthoring,
    /// Motor de render del video (contrato v11). Los proyectos anteriores carecen del campo y
    /// conservan `static_png`.
    #[serde(default)]
    pub render_engine: RenderEngine,
    /// Modo de IA y vínculo con una IA externa (plan de modos de IA). No se serializa con sus valores
    /// por defecto: los proyectos anteriores se guardan y se hashean igual.
    #[serde(default, skip_serializing_if = "AiSettings::is_default")]
    pub ia: AiSettings,
    /// Formato de voz del guion: un narrador (que también cuenta lo que dicen los personajes) o voces
    /// distintas por personaje. Falta en los proyectos anteriores, que conservan lo que su guion traiga.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modo_voz: Option<VoiceMode>,
    /// Slugs del catálogo.
    pub tonos_guion: Vec<String>,
    pub restricciones_guion_catalogo: Vec<String>,
    /// Texto libre.
    pub restricciones_guion: String,
    /// def. true
    #[serde(default = "subtitles_default")]
    pub incluir_subtitulos: bool,
    /// def. 1
    pub partes_video: u32,
    pub voz: VoiceRef,
    pub idioma: String,
    pub modo_imagen: ImageMode,
    /// Revisa con un modelo de visión local (Ollama) cada captura de las escenas automáticas.
    /// Solo emite advertencias. Falta en los proyectos anteriores: apagado.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vision_local: bool,
    /// Genera con difusión local (Stable Diffusion, solo macOS con Apple Silicon) el paisaje de fondo
    /// de las escenas automáticas. Falta en los proyectos anteriores: apagado.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub difusion_local: bool,
    /// Idiomas en los que se quiere también este video (`es`, `en`). Al terminar de ensamblarlo, si el proyecto
    /// usa solo la IA local, la app crea cada versión sola; con IA de pago la crea la IA con
    /// `create_language_variant`. Una versión nunca pide más versiones. Falta en los proyectos anteriores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub idiomas_extra: Vec<String>,
    /// Velocidad elegida sobre el ritmo base (1 = «Normal»). Falta en los proyectos anteriores, que
    /// conservan el ritmo original. Solo afecta al ensamblado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ritmo_video: Option<f32>,
    /// Animación elegida por la persona: 2D o 3D. Falta en los proyectos anteriores, que se ensamblan
    /// como siempre (3D solo si hay escenas 3D entregadas). El motor de render sigue siendo `animated_html`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animacion: Option<Animation>,
}

/// Animación del video: capas planas o el motor 3D (que dirige la IA de pago).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Animation {
    #[serde(rename = "2d")]
    Flat,
    #[serde(rename = "3d")]
    ThreeD,
}

/// Cómo se decide cuántas imágenes tiene el video (contrato v15).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(tag = "modo", rename_all = "snake_case")]
pub enum SceneDensity {
    /// Exactamente `nodos_objetivo` escenas.
    Cantidad,
    /// Una imagen cada `segundos` s: N = round(duración / segundos), con mínimo y tope.
    Ritmo { segundos: f32 },
    /// El segmentador elige dentro de un rango según la riqueza visual de la historia.
    Automatico,
}

/// Desarrollo de la narración dentro de la duración seleccionada.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StoryDepth {
    Low,
    Medium,
    High,
}

/// Cuánto le deja la app dibujar a una IA externa. `Cinematic` abre filtros acotados (brillo, desenfoque de
/// profundidad, grano, lluvia), patrones, mezcla de capas y límites mucho mayores de tamaño y movimiento, a costa de
/// más tiempo de captura y más uso del plan de la persona.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum VisualTier {
    #[default]
    Standard,
    Cinematic,
}

impl ProjectSettings {
    /// Aceleración real del video final respecto al audio grabado.
    pub fn video_pace(&self) -> f32 {
        crate::logic::timeline::video_pace(self.ritmo_video)
    }

    /// ¿El proyecto tiene el nivel cinematográfico?
    pub fn cinematic(&self) -> bool {
        self.calidad_visual == Some(VisualTier::Cinematic)
    }
}

/// Cuánto se detalla una obra existente: lo esencial, la historia completa o a fondo.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum WorkDetail {
    Low,
    Medium,
    High,
}

const fn legacy_scene_authoring() -> SceneAuthoring {
    SceneAuthoring::Single
}

const fn subtitles_default() -> bool {
    true
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            estilo: StyleConfig::default(),
            nodos_objetivo: 20,
            densidad: None,
            umbral_aprobacion_guion: 8.0,
            max_iteraciones_guion: 5,
            modo_guion: ScriptMode::Fast,
            esfuerzo: Some(ScriptEffort::DEFAULT_FOR_NEW),
            profundidad_historia: None,
            detalle_obra: None,
            calidad_visual: None,
            scene_authoring: SceneAuthoring::DEFAULT_FOR_NEW,
            render_engine: RenderEngine::DEFAULT_FOR_NEW,
            ia: AiSettings::default(),
            modo_voz: Some(VoiceMode::DEFAULT_FOR_NEW),
            tonos_guion: Vec::new(),
            restricciones_guion_catalogo: Vec::new(),
            restricciones_guion: String::new(),
            incluir_subtitulos: subtitles_default(),
            partes_video: 1,
            voz: VoiceRef::Builtin("default".into()),
            idioma: "es".into(),
            modo_imagen: ImageMode::Spec,
            vision_local: false,
            difusion_local: false,
            idiomas_extra: Vec::new(),
            ritmo_video: Some(1.0),
            animacion: None,
        }
    }
}

/// Cómo suena el guion. `Narrator`: una sola voz en off, como quien cuenta un cuento o presenta un producto;
/// si hay personajes que hablan, el narrador cuenta lo que dicen. `Characters`: cada personaje con su propia
/// voz, con marcas `[voz femenina: NOMBRE]` en el guion.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceMode {
    #[serde(rename = "narrador")]
    Narrator,
    #[serde(rename = "personajes")]
    Characters,
}

impl VoiceMode {
    /// Formato de los proyectos nuevos: un narrador.
    pub const DEFAULT_FOR_NEW: Self = Self::Narrator;
}

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ScriptMode {
    #[default]
    Fast,
    Thinking,
}

/// Esfuerzo del guion (contrato v8): solo cambia modelos, detalle del prompt, rondas del crítico y
/// extracción de memoria del guion; las escenas se generan igual.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ScriptEffort {
    #[default]
    Low,
    Medium,
    High,
}

impl ScriptEffort {
    /// Esfuerzo de los proyectos nuevos (decisión del dueño, 2026-11-19).
    pub const DEFAULT_FOR_NEW: Self = Self::Low;
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// Mapeo desde el modo heredado: `fast` es bajo y `thinking` es medio.
    pub const fn from_mode(mode: ScriptMode) -> Self {
        match mode {
            ScriptMode::Fast => Self::Low,
            ScriptMode::Thinking => Self::Medium,
        }
    }

    /// Valor de `modo_guion` que se escribe junto al esfuerzo para que un binario anterior lo lea.
    pub const fn legacy_mode(self) -> ScriptMode {
        match self {
            Self::Low => ScriptMode::Fast,
            Self::Medium | Self::High => ScriptMode::Thinking,
        }
    }
}

impl ProjectSettings {
    /// Esfuerzo efectivo: el explícito o, en proyectos v4 a v7, el derivado de `modo_guion`.
    pub fn effective_effort(&self) -> ScriptEffort {
        self.esfuerzo
            .unwrap_or_else(|| ScriptEffort::from_mode(self.modo_guion))
    }

    /// Mantiene `modo_guion` coherente con `esfuerzo` (gana el esfuerzo). Devuelve `true` si había
    /// un `modo_guion` incompatible que se ha ignorado.
    pub fn sync_legacy_mode(&mut self) -> bool {
        let Some(effort) = self.esfuerzo else {
            return false;
        };
        let ignored = self.modo_guion != effort.legacy_mode();
        self.modo_guion = effort.legacy_mode();
        ignored
    }
}

/// Motor de render del clip de cada escena (contrato v11). `static_png`: un PNG por escena que FFmpeg
/// anima con zoom y desplazamiento. `animated_html`: la misma escena se captura como secuencia de
/// fotogramas con una línea de tiempo determinista (entrada, énfasis del héroe y cámara).
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum RenderEngine {
    #[default]
    StaticPng,
    AnimatedHtml,
}

impl RenderEngine {
    pub const DEFAULT_FOR_NEW: Self = Self::StaticPng;
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StaticPng => "static_png",
            Self::AnimatedHtml => "animated_html",
        }
    }
}

/// `single`: una llamada por escena (dirección breve + spec). `two_stage`: el LLM detalla la
/// dirección y después genera solo la spec, ambas desde el `SceneBrief` (contrato v7).
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SceneAuthoring {
    #[default]
    Single,
    TwoStage,
}

impl SceneAuthoring {
    /// Modo de los proyectos nuevos: dos etapas siempre (decisión del dueño, 2026-11-19). `single` queda
    /// como compatibilidad técnica (proyectos v6, fakes, diagnóstico).
    pub const DEFAULT_FOR_NEW: Self = Self::TwoStage;
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aspect {
    #[serde(rename = "9:16")]
    Vertical,
    #[serde(rename = "16:9")]
    Horizontal,
    #[serde(rename = "1:1")]
    Square,
    #[serde(rename = "4:5")]
    Portrait,
}

impl Aspect {
    pub const ALL: [Self; 4] = [
        Self::Vertical,
        Self::Horizontal,
        Self::Square,
        Self::Portrait,
    ];

    pub const fn ratio(self) -> &'static str {
        match self {
            Self::Vertical => "9:16",
            Self::Horizontal => "16:9",
            Self::Square => "1:1",
            Self::Portrait => "4:5",
        }
    }

    /// Tamaño del lienzo en píxeles (ancho, alto).
    pub const fn size(self) -> (u32, u32) {
        match self {
            Aspect::Vertical => (1080, 1920),
            Aspect::Horizontal => (1920, 1080),
            Aspect::Square => (1080, 1080),
            Aspect::Portrait => (1080, 1350),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct FrameSize {
    pub ancho: u32,
    pub alto: u32,
}

impl FrameSize {
    pub const MIN: u32 = 256;
    pub const MAX: u32 = 3840;

    pub const fn size(self) -> (u32, u32) {
        (self.ancho, self.alto)
    }

    pub fn fits(self, aspect: Aspect) -> bool {
        let (aspect_width, aspect_height) = aspect.size();
        [self.ancho, self.alto]
            .into_iter()
            .all(|side| (Self::MIN..=Self::MAX).contains(&side) && side.is_multiple_of(2))
            && self.ancho * aspect_height == self.alto * aspect_width
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StyleConfig {
    /// "simple-eficaz"
    pub preset: String,
    pub aspecto: Aspect,
    /// Token del preset.
    pub acento: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolucion: Option<FrameSize>,
}

impl StyleConfig {
    pub fn size(&self) -> (u32, u32) {
        self.resolucion
            .map_or_else(|| self.aspecto.size(), FrameSize::size)
    }
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            preset: "simple-eficaz".into(),
            aspecto: Aspect::Vertical,
            acento: None,
            resolucion: None,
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
