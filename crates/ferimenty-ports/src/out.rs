//! Puertos salientes (docs/14 §3.5). Se usan como `Arc<dyn X>`.

use async_trait::async_trait;
use ferimenty_domain::{
    AlignedWord, BackendInfo, CancelToken, ConsentRecord, FerimentyError, Job, JobId, MediaInfo,
    NewEvent, ProgressEvent, Project, ProjectId, ProjectSummary, RenderFile, RenderPlan,
    ValidationIssue, VoiceEngineStatus, VoiceInfo, VoiceRef, VoiceSampleInfo,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

// ---------- LLM ----------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum LlmRole {
    ScriptWriter,
    Critic,
    Segmenter,
    SceneAuthor,
    SceneFixer,
    /// Etapa 1 de la autoría en dos etapas (contrato v7): mismo modelo y mismo contexto que `SceneAuthor`.
    SceneDirector,
    /// Genera el dibujo de un elemento fuera del catálogo.
    SceneIllustrator,
    /// Extractor de memoria del guion (contrato v8): lee el texto fijo y entrega la ficha de continuidad.
    /// Usa el modelo instruct (`planner_model`).
    MemoryExtractor,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LlmDiagnostics {
    pub endpoint: String,
    pub connected: bool,
    pub models: Vec<LlmModelStatus>,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LlmModelStatus {
    pub role: String,
    pub name: String,
    pub installed: bool,
    pub required: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Thinking {
    Off,
    Budget { max_tokens: u32 },
}

#[derive(Clone)]
pub struct ChatRequest {
    /// Permite al `FakeLlm` responder por rol.
    pub role: LlmRole,
    pub system: String,
    pub user: String,
    /// Salida estructurada (Ollama `format`).
    pub json_schema: Option<serde_json::Value>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub thinking: Thinking,
    /// Para progreso en vivo (tok/s).
    pub stream_to: Option<Arc<dyn TokenSink>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ChatResponse {
    pub content: String,
    pub thinking: Option<String>,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub truncated: bool,
    /// El razonamiento se cortó por presupuesto (budget forcing) (contrato v2).
    #[serde(default)]
    pub thinking_truncated: bool,
    /// Tokens de razonamiento consumidos, si el backend los informa (contrato v2).
    #[serde(default)]
    pub thinking_tokens: Option<u32>,
}

#[async_trait]
pub trait LlmBackend: Send + Sync {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError>;
    /// Ollama: `keep_alive: 0`.
    async fn unload(&self) -> Result<(), FerimentyError>;
    /// Comprueba que el backend está libre antes de usar un turno compartido.
    async fn ensure_idle(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
    /// Vectores de embedding de textos cortos (contrato v13: búsqueda de símbolos). Una lista vacía
    /// significa «no disponible» y quien llama usa el respaldo léxico determinista; nunca es un error
    /// del flujo. El adaptador de Ollama descarga el modelo de embeddings al terminar (`keep_alive: 0`).
    async fn embed(
        &self,
        _texts: &[String],
        _cancel: &CancelToken,
    ) -> Result<Vec<Vec<f32>>, FerimentyError> {
        Ok(Vec::new())
    }
    /// Conectividad y catálogo de modelos. Ausente en adaptadores sin diagnóstico.
    async fn diagnostics(&self) -> Option<LlmDiagnostics> {
        None
    }
    /// `{adapter, model, license}`.
    fn describe(&self) -> BackendInfo;
}

// ---------- Voz y tiempos ----------

#[derive(Clone, PartialEq, Debug)]
pub struct SpeechRequest {
    pub text: String,
    pub voice: VoiceRef,
    pub language: String,
    /// Ya resuelta por `app`.
    pub out_wav: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SpeechResult {
    pub duration_s: f32,
    pub sample_rate: u32,
}

/// Alta de una voz replicada desde una muestra (contrato v14). La muestra ya viene validada y
/// normalizada (WAV mono) por `app`; el motor la guarda junto con el registro del consentimiento.
#[derive(Clone, PartialEq, Debug)]
pub struct CloneVoiceRequest {
    /// `clon-<12 hex>` derivado de la huella de la muestra normalizada.
    pub id: String,
    pub name: String,
    pub language: String,
    pub sample_wav: PathBuf,
    pub duration_s: f32,
    /// Transcripción opcional de la muestra (mejora la réplica).
    pub ref_text: Option<String>,
    pub consent: ConsentRecord,
}

#[async_trait]
pub trait SpeechSynthesizer: Send + Sync {
    /// Texto vacío -> silencio de 1.5 s.
    async fn synthesize(
        &self,
        req: SpeechRequest,
        cancel: &CancelToken,
    ) -> Result<SpeechResult, FerimentyError>;
    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError>;
    /// Entra en `audio_input_hash`.
    fn version(&self) -> String;
    /// `true` si el motor sabe replicar una voz desde una muestra y está listo para hacerlo.
    fn supports_cloning(&self) -> bool {
        false
    }
    /// Guarda una voz replicada (muestra + registro) y la devuelve con `tipo = "sample"`.
    async fn clone_voice(&self, _req: CloneVoiceRequest) -> Result<VoiceInfo, FerimentyError> {
        Err(FerimentyError::External {
            service: "tts".into(),
            message: "este motor de voz no replica voces".into(),
            retryable: false,
        })
    }
    /// Borra la muestra y todo lo derivado de una voz replicada («olvidar esta voz»).
    async fn delete_voice(&self, id: &str) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound(format!("voz {id}")))
    }
    /// Descarga el modelo de la memoria (turno pesado): el siguiente recurso no coincide con él.
    async fn unload(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
    /// Estado de la descarga y del servicio del motor.
    async fn engine_status(&self) -> VoiceEngineStatus {
        VoiceEngineStatus::not_applicable("local")
    }
    /// Inicia en segundo plano la descarga del modelo (idempotente). El progreso sale por
    /// [`engine_status`](Self::engine_status).
    async fn install_engine(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
    /// Cancela una descarga en curso (lo descargado se conserva para reanudar).
    async fn cancel_install(&self) {}
    /// Borra los pesos descargados.
    async fn remove_engine(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
}

#[async_trait]
pub trait SubtitleAligner: Send + Sync {
    async fn align(
        &self,
        wav: &Path,
        text: &str,
        language: &str,
        duration_s: f32,
    ) -> Result<Vec<AlignedWord>, FerimentyError>;
}

// ---------- Escenas y video ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureLevel {
    Dom,
    DomAndPixels,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CaptureRequest {
    pub html: String,
    pub assets_dir: PathBuf,
    pub width: u32,
    pub height: u32,
    /// 1 | 2
    pub scale: u32,
    pub out_png: PathBuf,
    pub level: CaptureLevel,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CaptureResult {
    pub dom_metrics: serde_json::Value,
    pub pixel_metrics: serde_json::Value,
    pub issues: Vec<ValidationIssue>,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

/// Observaciones cerradas. Una respuesta dudosa nunca equivale a una ausencia.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Yes,
    No,
    Unclear,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualObservations {
    pub glasses: Visibility,
    pub raised_hand: Visibility,
    pub cut_off_head: Visibility,
    pub floating: Visibility,
}

#[async_trait]
pub trait VisionReviewer: Send + Sync {
    fn model(&self) -> &'static str;
    async fn inspect(
        &self,
        png: &Path,
        cancel: &CancelToken,
    ) -> Result<VisualObservations, FerimentyError>;
}

/// Difusión local opcional. Devuelve un PNG estático en base64, sin prefijo de URI.
#[async_trait]
pub trait LocalIllustrator: Send + Sync {
    /// ¿Está el motor preparado ahora mismo? Se consulta en cada uso: se puede instalar con la app abierta.
    fn ready(&self) -> bool {
        true
    }
    async fn backdrop(
        &self,
        prompt: &str,
        seed: u32,
        aspect: ferimenty_domain::Aspect,
        cancel: &CancelToken,
    ) -> Result<String, FerimentyError>;
}

#[async_trait]
pub trait SceneCapturer: Send + Sync {
    async fn capture(
        &self,
        req: CaptureRequest,
        cancel: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError>;
    fn version(&self) -> String;
}

/// Captura de una escena como secuencia de fotogramas (motor `animated_html`, contrato v11).
#[derive(Clone, PartialEq, Debug)]
pub struct MotionRequest {
    /// JSON declarativo para el motor externo. Sustituye al HTML durante el ensamble.
    pub scene_3d: Option<String>,
    /// HTML con el runtime de movimiento (`window.__setTime(t)` y `window.__anim.ready`).
    pub html: String,
    pub assets_dir: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Fotogramas a capturar: el fotograma `i` se fija en `t = i / fps`.
    pub frames: u32,
    /// Directorio de salida; escribe `f00001.jpg`, `f00002.jpg`... (1 a `frames`).
    pub out_dir: PathBuf,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MotionResult {
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    /// Fotogramas con contenido distinto (0 si la escena no se mueve).
    pub distinct_frames: u32,
    /// SHA-256 del primer fotograma.
    pub first_sha256: String,
}

/// Salida RGB24 (8 bits, sin cabecera) de un productor en marcha.
#[async_trait]
pub trait RawFrames: Send {
    /// Siguiente trozo; 0 = fin de la salida.
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, FerimentyError>;
    /// Tras el fin de la salida: espera al productor y falla si terminó mal.
    async fn finish(&mut self) -> Result<(), FerimentyError>;
    /// Lo detiene y espera a que muera.
    async fn abort(&mut self);
}

pub struct RawClip {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub stream: Box<dyn RawFrames>,
}

/// Fotogramas por tubería, pedidos por índice de clip y solo si la caché no lo tiene.
#[async_trait]
pub trait FrameSource: Send + Sync {
    /// `None`: ese clip no usa esta vía.
    async fn open(&self, index: usize) -> Result<Option<RawClip>, FerimentyError>;
}

/// Puntos locales del SVG, medidos en píxeles del lienzo después de aplicar la jerarquía.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContactProbe {
    pub source: String,
    pub target: String,
    pub source_xy: [f64; 2],
    pub target_xy: [f64; 2],
    pub interval: [f64; 2],
    pub max_px: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActorProbe {
    pub root: String,
    pub identity: String,
    pub parts: Vec<String>,
    #[serde(default)]
    pub reflection: bool,
}

pub struct PreviewOptions {
    /// Renderiza también la base sin ajustes faciales ni paralaje y oculta rótulos en ambos pases.
    pub compare_detail: bool,
    pub times: Vec<f64>,
    pub max_px: u32,
    pub contacts: Vec<ContactProbe>,
    pub actors: Vec<ActorProbe>,
}

pub struct MotionPreviewRequest {
    pub actors: Vec<ActorProbe>,
    pub html: String,
    pub assets_dir: PathBuf,
    pub size: (u32, u32),
    pub fps: u32,
    pub frames: u32,
    pub samples: Vec<u32>,
    pub max_px: u32,
    pub contacts: Vec<ContactProbe>,
}

pub struct MotionPreview {
    pub frames: Vec<Vec<u8>>,
    pub report: serde_json::Value,
}

#[async_trait]
pub trait MotionCapturer: Send + Sync {
    fn auto_3d(&self) -> bool {
        false
    }
    fn supports_3d(&self) -> bool {
        false
    }
    /// El motor 3D entrega RGB24 por tubería y la configuración lo permite.
    async fn reads_rgb24(&self) -> bool {
        false
    }
    /// Arranca el motor para `req.scene_3d`; no usa `out_dir`.
    async fn open_rgb24(&self, _req: MotionRequest) -> Result<Box<dyn RawFrames>, FerimentyError> {
        Err(FerimentyError::ToolMissing(
            "motor 3D con salida RGB".into(),
        ))
    }
    /// Solo el segundo fotograma RGB24 de la secuencia de tres del editor.
    /// None conserva la lectura completa en adaptadores o motores anteriores.
    async fn open_poster_rgb24(
        &self,
        _req: &MotionRequest,
    ) -> Result<Option<Box<dyn RawFrames>>, FerimentyError> {
        Ok(None)
    }
    /// Hoja de revisión (JPEG) y avisos de un modelo o escenario propio.
    async fn sheet_3d(&self, _request: &str) -> Result<(Vec<u8>, Vec<String>), FerimentyError> {
        Err(FerimentyError::ToolMissing("motor 3D con hojas de revisión".into()))
    }
    /// Valida un documento 3D con el propio motor, sin renderizar.
    async fn check_scene_3d(&self, _data: &str) -> Result<(), FerimentyError> {
        Err(FerimentyError::ToolMissing(
            "este equipo no tiene el motor 3D".into(),
        ))
    }
    /// Una sola sesión de navegador por llamada. Cancelable entre fotogramas; el progreso
    /// notifica `(fotograma, total)`.
    async fn capture_frames(
        &self,
        req: MotionRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<MotionResult, FerimentyError>;
    async fn preview_motion(
        &self,
        _req: MotionPreviewRequest,
    ) -> Result<MotionPreview, FerimentyError> {
        Err(FerimentyError::Internal(
            "capturador sin vista previa temporal".into(),
        ))
    }
    /// Identity of the 3D renderer used by both preview and clip caches.
    fn engine_3d_version(&self) -> String {
        self.motion_version()
    }
    fn motion_version(&self) -> String;
}

#[derive(Clone, PartialEq, Debug)]
pub struct AssembleRequest {
    /// De `render-plan`; rutas absolutas ya resueltas.
    pub plan: RenderPlan,
    pub out_mp4: PathBuf,
}

#[derive(Clone, PartialEq, Debug)]
pub struct AssembleResult {
    pub duration_s: f32,
    pub parts: Vec<PathBuf>,
    /// `audio_present`, `words_in_subtitles_pct`, `black_frames`.
    pub report: serde_json::Value,
}

#[async_trait]
pub trait VideoAssembler: Send + Sync {
    async fn assemble(
        &self,
        req: AssembleRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError>;
    async fn silence(&self, out_wav: &Path, seconds: f32) -> Result<(), FerimentyError>;
    /// `true` si admite `assemble_raw`.
    fn accepts_raw_frames(&self) -> bool {
        false
    }
    /// Encode only one approved raw clip into the regular assembly cache.
    /// Never publish a movie or run the final pass.
    async fn cache_raw_clip(
        &self,
        _req: &AssembleRequest,
        _source: &dyn FrameSource,
        _progress: &dyn ProgressSink,
        _cancel: &CancelToken,
    ) -> Result<bool, FerimentyError> {
        Ok(false)
    }
    /// Como `assemble`, pidiendo a `source` los fotogramas de los clips que no estén en caché.
    async fn assemble_raw(
        &self,
        _req: AssembleRequest,
        _source: &dyn FrameSource,
        _progress: &dyn ProgressSink,
        _cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        Err(FerimentyError::Internal(
            "el ensamblador no admite fotogramas por tubería".into(),
        ))
    }
    /// `true` si el clip `index` del plan ya está en la caché de clips y no hace falta aportar sus
    /// fotogramas (contrato v11). Los ensambladores sin caché devuelven `false`.
    async fn clip_is_cached(&self, _req: &AssembleRequest, _index: usize) -> bool {
        false
    }
    /// ffprobe.
    async fn probe(&self, media: &Path) -> Result<MediaInfo, FerimentyError>;
    /// Decodifica el archivo completo sin guardarlo y devuelve sus fotogramas de video: falla si está dañado o
    /// cortado. Los ensambladores sin decodificador no comprueban nada (0).
    async fn verify_media(
        &self,
        _media: &Path,
        _cancel: &CancelToken,
    ) -> Result<u64, FerimentyError> {
        Ok(0)
    }
    /// Escribe en `out` un tramo de audio como PCM float32 estéreo de 48 kHz sin cabecera. `tempo` acelera sin
    /// cambiar el tono.
    async fn decode_audio(
        &self,
        _media: &Path,
        _from_s: f64,
        _seconds: f64,
        _tempo: f64,
        _out: &Path,
        _cancel: &CancelToken,
    ) -> Result<(), FerimentyError> {
        Err(FerimentyError::ToolMissing("ffmpeg".into()))
    }
    /// Decodifica una muestra de voz subida por el usuario y la normaliza a WAV mono de 24 kHz
    /// (contrato v14). `kind_format` es el demuxer detectado por contenido: se fuerza para que
    /// FFmpeg no auto-detecte otro. Rechaza (`Validation`) lo malformado, sin audio, con vídeo,
    /// silencioso o fuera de `min_s..=max_s`; recorta a `keep_s`. Sin shell.
    async fn normalize_voice_sample(
        &self,
        _input: &Path,
        _kind_format: &str,
        _out_wav: &Path,
        _min_s: f32,
        _max_s: f32,
        _keep_s: f32,
    ) -> Result<VoiceSampleInfo, FerimentyError> {
        Err(FerimentyError::ToolMissing("ffmpeg".into()))
    }
}

// ---------- Persistencia ----------

#[async_trait]
pub trait ProjectRepository: Send + Sync {
    async fn create(&self, p: &Project) -> Result<(), FerimentyError>;
    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError>;
    /// Orden `actualizado_en` desc.
    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError>;
    /// `Conflict` si `expected_version` no coincide; devuelve la nueva versión.
    async fn save(&self, p: &Project, expected_version: u64) -> Result<u64, FerimentyError>;
    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError>;
}

#[async_trait]
pub trait ArtifactStore: Send + Sync {
    /// Rechaza ".." y absolutas (`PathDenied`); crea carpetas.
    async fn resolve(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError>;
    /// Escritura atómica (tmp + rename); devuelve el sha256 hex.
    async fn put_bytes(
        &self,
        id: &ProjectId,
        rel: &str,
        bytes: &[u8],
    ) -> Result<String, FerimentyError>;
    async fn exists(&self, id: &ProjectId, rel: &str) -> bool;
    /// Borra un archivo del proyecto (no falla si ya no existe). Los almacenes que no guardan archivos propios
    /// pueden dejar el comportamiento por omisión.
    async fn remove_file(&self, _id: &ProjectId, _rel: &str) -> Result<(), FerimentyError> {
        Ok(())
    }
    async fn remove_project(&self, id: &ProjectId) -> Result<(), FerimentyError>;
    /// mtime desc.
    async fn list_renders(&self, id: &ProjectId) -> Result<Vec<RenderFile>, FerimentyError>;
}

/// El equipo y los servidores de modelos que hay en esta máquina («Conexiones locales»). Solo lectura: no carga
/// modelos ni guarda nada. Lo implementa la raíz de composición, que sí conoce los adaptadores.
#[async_trait]
pub trait LocalEnvironment: Send + Sync {
    /// Resumen del equipo (CPU, memoria, tarjetas) y el modelo recomendado, listo para la pantalla.
    async fn hardware(&self) -> Result<serde_json::Value, FerimentyError>;
    /// Servidores con la API de OpenAI que responden en esta máquina y sus modelos.
    async fn probe_servers(&self) -> serde_json::Value;
    /// Abre una carpeta en el explorador del sistema (Finder, Explorador de archivos). La crea si falta.
    /// `false` si este equipo no puede abrirla (servidor sin pantalla).
    async fn reveal_folder(&self, _path: &std::path::Path) -> bool {
        false
    }
}

/// Primer arranque: documentos aceptados, modelo local opcional y conexión de la IA de pago. Lo implementa la
/// raíz de composición (conoce Ollama, el disco y `connect`); el adaptador HTTP solo traduce.
#[async_trait]
pub trait FirstRun: Send + Sync {
    /// Estado del contrato (docs/contratos/PRIMER-ARRANQUE.md) sin el campo `voz`. `voice_state` es el `estado`
    /// del motor de voz y entra en `completo`.
    async fn status(&self, voice_state: &str) -> serde_json::Value;
    /// Guarda la aceptación; `Validation` si `version` no es la vigente.
    async fn accept_terms(&self, version: &str) -> Result<(), FerimentyError>;
    /// Empieza a descargar el modelo recomendado (segundo plano). Falla si falta espacio o ya hay una descarga.
    async fn install_local_model(&self) -> Result<(), FerimentyError>;
    async fn cancel_local_model(&self);
    async fn skip_local_model(&self) -> Result<(), FerimentyError>;
    /// Descarga el modelo de visión de la revisión local (opcional, no entra en `completo`).
    async fn install_vision_model(&self) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("modelo de visión".into()))
    }
    async fn cancel_vision_model(&self) {}
    /// Instala la difusión local de fondos (opcional, solo Mac con Apple Silicon, no entra en `completo`).
    async fn install_diffusion(&self) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("difusión local".into()))
    }
    async fn cancel_diffusion(&self) {}
    async fn skip_diffusion(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
    async fn skip_vision_model(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
    /// `client`: `auto`, `estado`, `codex`, `claude-code`, `claude-desktop`, `opencode` u `openclaw`.
    async fn connect_ai(
        &self,
        client: &str,
        replace: bool,
    ) -> Result<serde_json::Value, FerimentyError>;
    /// Modelo local que la persona eligió entre los que ya tiene (Ollama, LM Studio, llama.cpp…); `null` si usa
    /// el de Ferimenty. Se aplica al volver a abrir la app.
    async fn local_model_choice(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
    async fn set_local_model_choice(
        &self,
        _adapter: &str,
        _base_url: &str,
        _model: &str,
    ) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("modelo local".into()))
    }
    fn ui_language(&self) -> &'static str {
        "es"
    }
    fn set_ui_language(&self, _language: &str) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("preferencia de idioma".into()))
    }
    async fn clear_local_model_choice(&self) -> Result<(), FerimentyError> {
        Ok(())
    }
}

/// Cuenta de la persona (DD-1, DD-13): invitado o vinculada por la web con un código de dispositivo. La app nunca
/// pide contraseña ni procesa pagos. Lo implementa `ferimenty-account`; el adaptador HTTP solo traduce.
#[async_trait]
pub trait Account: Send + Sync {
    /// `GET /api/cuenta`.
    async fn status(&self) -> serde_json::Value;
    /// ¿Ya decidió la persona entre vincular y seguir sin cuenta? Entra en `GET /api/arranque`.
    fn decided(&self) -> bool;
    /// Empieza el vínculo por código de dispositivo (y el sondeo en segundo plano). Error claro sin conexión.
    async fn start_link(&self) -> Result<serde_json::Value, FerimentyError>;
    /// Estado del vínculo en curso; `NotFound` si nunca se inició.
    async fn link_status(&self) -> Result<serde_json::Value, FerimentyError>;
    async fn continue_without_account(&self) -> Result<serde_json::Value, FerimentyError>;
    async fn sign_out(&self) -> Result<serde_json::Value, FerimentyError>;
    /// `dest`: `cuenta` o `planes`. Solo abre URLs del origen configurado.
    async fn open_web(&self, dest: &str) -> Result<serde_json::Value, FerimentyError>;
}

/// Cuota de videos nuevos del plan. La consulta `App` al empezar un video (`run_all`, ensamblado).
#[async_trait]
pub trait VideoQuota: Send + Sync {
    /// Reserva un video para el proyecto (idempotente por proyecto). `QuotaExceeded` si no quedan. Sin licencia
    /// firmada vigente no aplica límites y devuelve `Ok`.
    async fn reserve_video(&self, project: &ProjectId) -> Result<(), FerimentyError>;
    async fn quota_status(&self) -> serde_json::Value;

    /// Cupo de videos con escenas 3D, adicional al de videos. A diferencia de este, se aplica aunque no haya
    /// licencia: gratis 1 por día UTC, premium sin tope. Sin implementación el 3D queda negado.
    async fn quota_3d(&self, _project: Option<&ProjectId>) -> Quota3d {
        Quota3d::default()
    }
    /// Reserva el video 3D del proyecto antes de renderizar (atómica entre procesos; el mismo proyecto no
    /// cuenta dos veces). `QuotaExceeded` si no queda cupo.
    async fn reserve_3d(&self, _project: &ProjectId) -> Result<(), FerimentyError> {
        Err(FerimentyError::Unavailable(
            "Las escenas 3D no están disponibles en esta instalación.".into(),
        ))
    }
    /// Cierra la reserva: `produced` la consume; si no, se devuelve (salvo que el proyecto ya tuviera un
    /// video 3D terminado).
    async fn finish_3d(&self, _project: &ProjectId, _produced: bool) {}
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Quota3d {
    /// Este proyecto (o uno nuevo) puede producir ahora un video con 3D.
    pub allowed: bool,
    /// Videos 3D gratis contados hoy (UTC).
    pub used: u32,
    /// `None` = sin tope (premium con licencia firmada).
    pub limit: Option<u32>,
    /// RFC 3339 de la próxima medianoche UTC; vacío si el 3D no está disponible.
    pub resets_at: String,
}

#[async_trait]
pub trait JobRepository: Send + Sync {
    async fn upsert(&self, j: &Job) -> Result<(), FerimentyError>;
    async fn get(&self, id: &JobId) -> Result<Job, FerimentyError>;
    async fn list_by_project(&self, id: &ProjectId, limit: u32)
    -> Result<Vec<Job>, FerimentyError>;
    async fn mark_interrupted_on_boot(&self) -> Result<u32, FerimentyError>;
}

#[async_trait]
pub trait EventStore: Send + Sync {
    /// Devuelve el `seq` asignado (monótono por proyecto).
    async fn append(&self, e: NewEvent) -> Result<u64, FerimentyError>;
    async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
        limit: u32,
    ) -> Result<Vec<ProgressEvent>, FerimentyError>;
    async fn last_seq(&self, id: &ProjectId) -> u64;
}

// ---------- Recursos ----------

/// Se libera al caer. El adaptador de la puerta decide qué hacer (p. ej. `unload()` del LLM).
pub struct GateGuard {
    pub tag: String,
    release: Option<Box<dyn FnOnce() + Send + Sync>>,
}

impl GateGuard {
    pub fn new(tag: impl Into<String>, release: impl FnOnce() + Send + Sync + 'static) -> Self {
        Self {
            tag: tag.into(),
            release: Some(Box::new(release)),
        }
    }
}

impl Drop for GateGuard {
    fn drop(&mut self) {
        if let Some(f) = self.release.take() {
            f();
        }
    }
}

#[async_trait]
pub trait ResourceGate: Send + Sync {
    /// El turno de LLM o captura excluye a otros procesos cooperantes.
    fn shares_host_turn(&self) -> bool {
        false
    }
    /// `ResourceBusy` si no hay hueco.
    async fn try_acquire(&self, tag: &str) -> Result<GateGuard, FerimentyError>;
}

pub trait ProgressSink: Send + Sync {
    fn emit(&self, step: u32, total: u32, message: &str);
}

pub trait TokenSink: Send + Sync {
    fn on_tokens(&self, delta: &str, total_out: u32);
}
