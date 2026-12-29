//! DTOs de los puertos entrantes (peticiones y respuestas de los casos de uso).

use chrono::{DateTime, Utc};
use ferimenty_domain::{
    AiMode, Aspect, Beat, BeatId, BeatType, Emotion, FrameSize, JobId, MarkReason, Phase,
    PngArtifact, ProjectSettings, SceneAuthoring, SceneBrief, SceneDirection, SceneOrigin,
    SceneSpec, SceneStatus, StyleRequest, ValidationIssue, ValidationReport,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct CreateProject {
    pub nombre: String,
    pub prompt_inicial: String,
    pub duracion_objetivo_seg: f32,
    #[serde(default)]
    pub ajustes: ProjectSettings,
}

/// Parche parcial; los campos `None` no se tocan.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ProjectPatch {
    #[serde(default)]
    pub nombre: Option<String>,
    #[serde(default)]
    pub prompt_inicial: Option<String>,
    #[serde(default)]
    pub duracion_objetivo_seg: Option<f32>,
    #[serde(default)]
    pub ajustes: Option<ProjectSettings>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScriptParagraph {
    pub text: String,
    pub emotion: Emotion,
    pub phase: Phase,
    #[serde(default)]
    pub emphasis: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScriptSubmitReport {
    pub ok: bool,
    pub script_version: u32,
    pub words: u32,
    pub est_seconds: f32,
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BeatInput {
    #[serde(default)]
    pub beat_id: Option<BeatId>,
    pub texto_narracion: String,
    pub concepto: String,
    pub tipo: BeatType,
    pub emocion: Emotion,
    pub fase: Phase,
    #[serde(default)]
    pub personajes_presentes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct BeatPatch {
    #[serde(default)]
    pub texto_narracion: Option<String>,
    #[serde(default)]
    pub concepto: Option<String>,
    #[serde(default)]
    pub tipo: Option<BeatType>,
    #[serde(default)]
    pub emocion: Option<Emotion>,
    #[serde(default)]
    pub fase: Option<Phase>,
    #[serde(default)]
    pub personajes_presentes: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneSummary {
    pub scene_id: String,
    pub beat_id: BeatId,
    pub estado: Option<SceneStatus>,
    pub obsoleta: bool,
    pub spec_hash: Option<String>,
    pub png_hash: Option<String>,
}

/// Contexto vigente de un momento clave y su dirección, como mentor para un LLM externo (v7).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneBriefView {
    pub scene_authoring: SceneAuthoring,
    pub brief: SceneBrief,
    /// Dirección persistida con la escena (etapa 1), si existe.
    pub direction: Option<SceneDirection>,
    /// La dirección se escribió con otro contexto (memoria, tono, estilo o narración cambiaron).
    pub direction_stale: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneSubmitReport {
    pub ok: bool,
    pub validation: ValidationReport,
    pub spec_hash: Option<String>,
    pub auto_fixes_applied: Vec<String>,
    pub png: Option<PngArtifact>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ValidateLevel {
    Schema,
    Full,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum RegenMode {
    Llm,
    Template,
    ApplySpec(serde_json::Value),
    /// Contrato v9: omite al director y entrega al autor esta dirección (editada por el usuario).
    ApplyDirection(Box<SceneDirection>),
}

/// Un símbolo de la biblioteca (contrato v13) tal como lo ve el editor.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct LibrarySymbolInfo {
    /// `ic-<nombre>`: el id que se usa como prop de la escena.
    pub id: String,
    /// Etiqueta en español.
    pub label: String,
    /// Puntuación de la búsqueda, 0 a 100.
    pub score: u8,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StylePresetInfo {
    pub id: String,
    pub nombre: String,
    pub aspectos: Vec<Aspect>,
    pub plantillas: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct TemplateInfo {
    pub id: String,
    pub for_types: Vec<BeatType>,
    pub slots: Vec<String>,
    pub limits: serde_json::Value,
}

/// `GET /api/salud`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct HealthReport {
    pub status: String,
    pub version: String,
    /// {llm: "ollama:qwen3...", tts: "say", ...}
    pub adapters: BTreeMap<String, String>,
    /// {ffmpeg: true, chromium: true, ollama: false}
    pub tools: BTreeMap<String, bool>,
    /// Esfuerzos del guion que el perfil puede ejecutar (`low` siempre; `medium` y `high` con modelo
    /// de razonamiento). Contrato v8; falta en respuestas anteriores.
    #[serde(default)]
    pub esfuerzos_disponibles: Vec<ferimenty_domain::ScriptEffort>,
    /// El equipo puede revisar capturas con un modelo de visión local (`vision_local`).
    #[serde(default)]
    pub vision_local_disponible: bool,
    /// El equipo tiene preparada la difusión local de fondos (`difusion_local`).
    #[serde(default)]
    pub difusion_local_disponible: bool,
    /// Carpeta donde la app deja copia de los videos terminados; falta si la entrega está apagada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carpeta_entrega: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ExportFormat {
    pub aspecto: Aspect,
    #[serde(default)]
    pub resolucion: Option<FrameSize>,
}

impl ExportFormat {
    pub fn size(self) -> (u32, u32) {
        self.resolucion
            .map_or_else(|| self.aspecto.size(), FrameSize::size)
    }
}

/// Traducción adaptada de una escena para la versión en otro idioma.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct BeatTranslation {
    /// Identificador de la escena: `s01` (el de `list_scenes`) o `b01`.
    pub id: String,
    /// Narración en el idioma nuevo, adaptada para decirse en voz alta (no literal).
    pub narration: String,
    /// Texto del rótulo que se ve en pantalla, si la escena lo muestra.
    #[serde(default)]
    pub title: Option<String>,
    /// Texto de la etiqueta (chip) de la escena, si la tiene.
    #[serde(default)]
    pub chip: Option<String>,
}

/// Pide el mismo video en otro idioma: reutiliza lo visual (imágenes 2D o escenas 3D) y el montaje, y rehace
/// guion, voz y subtítulos.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct LanguageVariantInput {
    /// `es` o `en`.
    pub language: String,
    /// Traducción hecha por quien llama (IA de pago). Sin ella la hace el modelo local.
    #[serde(default)]
    pub translations: Option<Vec<BeatTranslation>>,
    /// Textos del montaje (`captions` escritos a mano) traducidos, en el mismo orden.
    #[serde(default)]
    pub montage_texts: Option<Vec<String>>,
    /// Lanza enseguida voz, escenas y ensamblado de la versión nueva.
    #[serde(default)]
    pub start: bool,
    /// 3D: mueve los labios con la voz nueva. Sin pedirlo se conserva el movimiento del original.
    #[serde(default)]
    pub lip_sync: bool,
}

/// Propuesta de publicación de un video terminado (título, hashtags y portada). Contrato en
/// `docs/contratos/PUBLICACION.md`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PublicationInput {
    pub title: String,
    /// Hashtags del tema, sin el gancho.
    pub hashtags: Vec<String>,
    /// Hashtag de gancho viral.
    pub hook: String,
    /// Ilustración de la portada: `<svg viewBox="0 0 W H">` con la proporción del video y SIN texto (el título lo
    /// pone Ferimenty encima). Sin ella se conserva la portada anterior.
    #[serde(default)]
    pub cover_svg: Option<String>,
    /// Portada terminada: ruta absoluta de un PNG o JPG de este equipo, con la proporción del video.
    #[serde(default)]
    pub cover_path: Option<String>,
    /// La imagen de `cover_path` ya lleva el título (lo normal): no se le pone nada encima. `false` = Ferimenty
    /// compone el título sobre ella.
    #[serde(default)]
    pub cover_has_title: Option<bool>,
    /// Descripción para las redes, en el idioma de esta versión.
    #[serde(default)]
    pub description: Option<String>,
}

/// Registra como versión del proyecto un MP4 terminado con otra herramienta.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ImportRender {
    /// Ruta absoluta del MP4.
    pub path: String,
    /// Idioma del video. Si no es el del proyecto, se registra en su versión vinculada.
    #[serde(default)]
    pub language: Option<String>,
    /// Traducción por escena, para crear la versión en ese idioma si aún no existe.
    #[serde(default)]
    pub translations: Option<Vec<BeatTranslation>>,
    /// Archivos del montaje (guiones, mezclas, documentos) que se guardan junto a esta versión.
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ExportVideos {
    pub formatos: Vec<ExportFormat>,
    #[serde(default)]
    pub incluir_subtitulos: Option<bool>,
}

// ---------------------------------------------------------------- contrato v9: edición por escena

/// Una revisión archivada de la imagen de una escena (lista corta para la interfaz y MCP).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneRevisionInfo {
    pub n: u32,
    pub motivo: String,
    pub archivada_en: DateTime<Utc>,
    pub spec_hash: String,
    pub origen: SceneOrigin,
    pub titulo: String,
    pub png: Option<PngArtifact>,
}

/// Lo que generó la imagen de una escena y sus versiones anteriores (contrato v9).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScenePromptView {
    pub scene_authoring: SceneAuthoring,
    pub brief: SceneBrief,
    /// Dirección vigente (etapa 1), la que el autor recibió.
    pub direction: Option<SceneDirection>,
    pub direction_stale: bool,
    /// Prompt de la imagen (contrato v10): la línea derivada de `direction.visual_action`, editable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_prompt: Option<String>,
    pub spec: Option<SceneSpec>,
    /// Texto exacto que recibe el director (solo lectura).
    pub director_prompt: String,
    /// Texto exacto que recibe el autor con la dirección vigente, si la hay (solo lectura).
    pub author_prompt: Option<String>,
    pub png: Option<PngArtifact>,
    /// Avisos de la última validación (no bloquean la edición).
    pub warnings: Vec<ValidationIssue>,
    /// Revisiones anteriores, de la más reciente a la más antigua.
    pub revisions: Vec<SceneRevisionInfo>,
}

/// Resultado de comprobar un borrador de dirección sin guardarlo.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct DirectionCheck {
    /// Dirección normalizada (título en mayúsculas, props resueltos, `brief_hash` vigente).
    pub direction: SceneDirection,
    /// Hallazgos del validador. SIEMPRE avisos: no impiden regenerar.
    pub warnings: Vec<ValidationIssue>,
    /// Prompt de la imagen normalizado (contrato v10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_prompt: Option<String>,
    pub author_prompt: String,
}

/// Qué rehacer de una escena (acción «rehacer completa»). Orden fijo: narración, dirección e
/// imagen, voz.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct RedoScene {
    /// Reescribe la narración del beat con el LLM (opt-in).
    #[serde(default)]
    pub narracion: bool,
    #[serde(default = "yes")]
    pub imagen: bool,
    #[serde(default = "yes")]
    pub voz: bool,
}

const fn yes() -> bool {
    true
}

impl Default for RedoScene {
    fn default() -> Self {
        Self {
            narracion: false,
            imagen: true,
            voz: true,
        }
    }
}

/// Edición de la narración de una escena.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct NarrationEdit {
    pub texto: String,
    #[serde(default = "yes")]
    pub regenerar_voz: bool,
    /// Solo si el usuario lo pide: la dirección y la imagen se rehacen con la narración nueva.
    #[serde(default)]
    pub regenerar_imagen: bool,
}

/// Resultado de una edición de escena: lo guardado, el trabajo lanzado (si lo hay) y avisos.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneEditOutcome {
    pub beat: Beat,
    pub job_id: Option<JobId>,
    /// Avisos que no impidieron la edición (validadores, crítico).
    pub warnings: Vec<ValidationIssue>,
    /// Qué artefactos de esta escena quedaron obsoletos por la edición (`audio`, `png`).
    pub obsoletos: Vec<String>,
    /// El MP4 vigente ya no refleja las escenas: hay que reensamblar.
    pub reensamblar: bool,
}

/// Subida de una muestra de voz con su consentimiento (contrato v14). Se construye en HTTP o MCP
/// y `app` la valida entera: nada de lo que dice el cliente se da por bueno.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VoiceCloneUpload {
    /// Bytes del archivo tal cual llegaron (límite de tamaño ya aplicado por el adaptador).
    pub data: Vec<u8>,
    pub name: String,
    pub language: String,
    /// Transcripción opcional de lo que dice la muestra.
    pub ref_text: Option<String>,
    pub attestation_version: String,
    pub attestation_sha256: String,
    /// Números (1 a 4) de las declaraciones marcadas.
    pub declarations: Vec<u8>,
    pub adult: bool,
}

/// Texto vigente de la atestación que el front debe mostrar tal cual.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct VoiceAttestation {
    pub version: String,
    pub sha256: String,
    pub titulo: String,
    pub declaraciones: Vec<String>,
    pub texto: String,
    pub minimo_seg: f32,
    pub maximo_seg: f32,
    pub recomendado_seg: f32,
    pub tamano_maximo_bytes: u64,
    pub maximo_voces_propias: usize,
}

/// Reglas del dibujo que entrega una IA externa (lo que el saneador acepta).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct IllustrationRules {
    /// Lienzo del fragmento: se escala al hueco de la escena.
    pub viewbox: String,
    pub max_bytes: usize,
    pub max_nodes: usize,
    pub allowed_elements: Vec<String>,
    /// Los colores van como `var(--tok-NOMBRE)` con uno de estos nombres (la paleta del estilo del proyecto).
    pub palette: Vec<String>,
    pub notes: Vec<String>,
}

/// Una escena que la IA externa debe ilustrar.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct IllustrationTask {
    pub beat_id: String,
    pub scene_id: String,
    /// Posición en la línea de tiempo (desde 1).
    pub order: u32,
    /// Por qué se pide (modo híbrido); `None` en los modos donde la IA externa ilustra todo.
    pub reason: Option<MarkReason>,
    /// La marca la puso la app (`true`) o la persona (`false`).
    pub auto: Option<bool>,
    pub narration: String,
    pub concept: String,
    /// Narración de las dos escenas anteriores (la más cercana al final), para dar continuidad.
    #[serde(default)]
    pub previous: Vec<String>,
    /// Narración de la escena siguiente, para saber hacia dónde va la historia.
    #[serde(default)]
    pub next: Option<String>,
    /// Sujeto que la dirección de la escena quiere ver, si lo hay.
    pub subject: Option<String>,
    /// La escena ya tiene spec y se puede sustituir su arte (si no, hay que generar las escenas antes).
    pub ready: bool,
    /// Ruta de la imagen actual, si la hay.
    pub current_png: Option<String>,
}

/// Lo que debe ilustrar la IA externa, con el estilo propio si la persona lo dio.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct IllustrationTasks {
    pub mode: AiMode,
    pub style: Option<StyleRequest>,
    pub width: u32,
    pub height: u32,
    pub rules: IllustrationRules,
    pub tasks: Vec<IllustrationTask>,
}

/// Una imagen de un estilo guardado en la biblioteca de estilos de la persona.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct StyleLibraryImage {
    /// 32 caracteres hexadecimales (huella de la imagen).
    pub id: String,
    pub mime: String,
    pub bytes: u32,
}

/// Un estilo de dibujo que la persona dejó guardado en la app para sus proyectos con una IA de pago.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct StyleLibraryItem {
    /// 32 caracteres hexadecimales.
    pub id: String,
    pub nombre: String,
    pub descripcion: String,
    pub imagenes: Vec<StyleLibraryImage>,
}

/// Una escena del plan visual que no pasó las reglas, con el motivo.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PlanRejection {
    pub scene_id: String,
    pub errors: Vec<ferimenty_domain::ValidationIssue>,
}

/// Resultado de entregar (parte de) el plan visual: lo aceptado, lo rechazado con sus motivos, las escenas que
/// faltan por planear y los problemas del conjunto (variedad). `ready` solo cuando están todas y el conjunto pasa.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PlanReport {
    pub accepted: Vec<String>,
    pub rejected: Vec<PlanRejection>,
    pub missing: Vec<String>,
    pub problems: Vec<String>,
    pub ready: bool,
}

/// Resultado de la revisión que la IA de pago hace de SU guion con la rúbrica del crítico.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ScriptReviewReport {
    pub version: u32,
    pub score: f32,
    pub threshold: f32,
    pub approved: bool,
    pub veto: Option<String>,
    pub message: String,
}
