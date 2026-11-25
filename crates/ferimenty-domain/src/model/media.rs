//! Tipos de apoyo de los puertos salientes que deben vivir en el dominio (los `ports` solo
//! dependen de `domain`; ver docs/contratos/NOTAS-N0.md).

use super::{Aspect, FrameSize};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct BackendInfo {
    pub adapter: String,
    pub model: String,
    pub license: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct VoiceInfo {
    pub id: String,
    pub nombre: String,
    pub idioma: String,
    /// "builtin" (incluida) o "sample" (réplica de una muestra del usuario, contrato v13).
    pub tipo: String,
    /// "alta" (Qwen3-TTS) o "baja" (respaldo `say`/eSpeak). Ausente si el motor no la declara.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calidad: Option<String>,
    /// "f" o "m" cuando se conoce (solo para ordenar y rotular el selector).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genero: Option<String>,
    /// `true` si hace falta descargar el modelo de voz antes de poder usarla.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requiere_modelo: bool,
}

impl VoiceInfo {
    pub fn new(
        id: impl Into<String>,
        nombre: impl Into<String>,
        idioma: impl Into<String>,
        tipo: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            nombre: nombre.into(),
            idioma: idioma.into(),
            tipo: tipo.into(),
            calidad: None,
            genero: None,
            requiere_modelo: false,
        }
    }
}

/// Resultado de normalizar una muestra de voz subida (contrato v14).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct VoiceSampleInfo {
    /// Duración de la muestra ORIGINAL (la guardada se recorta).
    pub original_duration_s: f32,
    /// Duración del WAV normalizado.
    pub duration_s: f32,
    /// Volumen medio en dBFS del WAV normalizado.
    pub mean_dbfs: f32,
    pub sample_rate: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct MediaInfo {
    pub duration_s: f32,
    pub has_audio: bool,
    pub has_video: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct RenderFile {
    pub nombre: String,
    pub url: String,
    pub bytes: u64,
    pub creado_en: DateTime<Utc>,
}

/// Plan de ensamblado con rutas absolutas ya resueltas. Lo CALCULA `render-plan` (slice D)
/// y lo CONSUME `VideoAssembler`; el tipo vive aquí para que `ports` no dependa de `render-plan`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct RenderPlan {
    pub aspect: Aspect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<FrameSize>,
    pub fps: u32,
    pub clips: Vec<PlanClip>,
    /// Archivo `.ass` ya escrito (si `incluir_subtitulos`).
    pub ass_path: Option<PathBuf>,
    pub fonts_dir: Option<PathBuf>,
    /// Índices de `clips` por parte de video.
    pub parts: Vec<Vec<usize>>,
}

impl RenderPlan {
    pub fn size(&self) -> (u32, u32) {
        self.resolution
            .map_or_else(|| self.aspect.size(), FrameSize::size)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PlanClip {
    pub beat_id: String,
    pub png: PathBuf,
    pub wav: PathBuf,
    pub duration_s: f32,
    /// `camera.move` en kebab-case ("none", "push-in", ...).
    pub camera_move: String,
    pub camera_amount: u8,
    /// Transición de entrada ("cut" | "fade" | "dip" | "whip"); vacío equivale a "cut" (contrato v2).
    #[serde(default)]
    pub transition: String,
    /// `framing.focus` (0..1): punto que el zoom no debe sacar del cuadro (contrato v2).
    #[serde(default)]
    pub focus: Option<(f32, f32)>,
    /// H(png.sha256, wav.sha256, camera): clave de reutilización de clips.
    pub cache_key: String,
    /// Corte opcional a un segundo PNG dentro del mismo WAV.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<PlanShot>,
    /// Directorio con los fotogramas `f%05d.jpg` del motor animado (contrato v11). Si existe, el
    /// clip se codifica desde la secuencia y la cámara ya viene dentro de los fotogramas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames_dir: Option<PathBuf>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PlanShot {
    pub png: PathBuf,
    pub cut_frame: u32,
    pub camera_move: String,
    pub camera_amount: u8,
    pub focus: Option<(f32, f32)>,
}
