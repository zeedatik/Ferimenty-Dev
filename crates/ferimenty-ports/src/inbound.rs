//! Puertos entrantes / casos de uso (docs/14 §3.6). Los usan `adapter-http`, `adapter-mcp` y la CLI.
//! Las etapas largas NO bloquean: devuelven `JobId` y el progreso va por eventos.

use crate::dto::*;
use async_trait::async_trait;
use ferimenty_domain::{
    Beat, BeatId, FerimentyError, Job, JobId, PipelineState, PipelineStatus, PngArtifact,
    ProgressEvent, Project, ProjectId, ProjectSummary, SceneDirection, ShotKind, Stage, StaleMark,
    ValidationReport, VoiceEngineStatus, VoiceInfo,
};
use futures_core::stream::BoxStream;
use std::collections::BTreeMap;

#[async_trait]
pub trait ProjectService: Send + Sync {
    async fn create(&self, req: CreateProject) -> Result<ProjectSummary, FerimentyError>;
    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError>;
    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError>;
    async fn update(
        &self,
        id: &ProjectId,
        patch: ProjectPatch,
        expected_version: Option<u64>,
    ) -> Result<Project, FerimentyError>;
    /// `StageRunning` si hay etapa activa.
    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError>;
    /// Estado, etapas, obsolescencia, `next_steps`, job activo.
    async fn status(&self, id: &ProjectId) -> Result<PipelineStatus, FerimentyError>;
}

#[async_trait]
pub trait PipelineService: Send + Sync {
    // Ferimenty genera con SU LLM / TTS / Chromium / ffmpeg.
    /// 409 `StageRunning`.
    async fn run_stage(&self, id: &ProjectId, stage: Stage) -> Result<JobId, FerimentyError>;
    async fn run_all(&self, id: &ProjectId, force_approve: bool) -> Result<JobId, FerimentyError>;
    /// Deriva formatos de los PNG, WAV y alineación ya creados.
    async fn export_videos(
        &self,
        id: &ProjectId,
        options: ExportVideos,
    ) -> Result<JobId, FerimentyError>;
    async fn cancel(&self, id: &ProjectId) -> Result<(), FerimentyError>;
    /// Cancela solo el trabajo indicado, incluso si el proyecto ya inició otro.
    async fn cancel_job(&self, job: &JobId) -> Result<(), FerimentyError>;
    /// Síncrono. Checkpoint humano.
    async fn approve_script(
        &self,
        id: &ProjectId,
        version: u32,
    ) -> Result<PipelineState, FerimentyError>;
    /// Vuelve a extraer la memoria enriquecida del guion (versión dada, la aprobada o la última) sin
    /// modificar el texto (contrato v8). Es un job de la etapa `script`.
    async fn refresh_memory(
        &self,
        id: &ProjectId,
        version: Option<u32>,
    ) -> Result<JobId, FerimentyError>;
    async fn reopen_from(
        &self,
        id: &ProjectId,
        stage: Stage,
    ) -> Result<Vec<StaleMark>, FerimentyError>;
    // El LLM del CLIENTE entrega contenido (modo MCP); mismo validador.
    async fn submit_script(
        &self,
        id: &ProjectId,
        paragraphs: Vec<ScriptParagraph>,
        expected_version: Option<u64>,
    ) -> Result<ScriptSubmitReport, FerimentyError>;
    async fn submit_beats(
        &self,
        id: &ProjectId,
        beats: Vec<BeatInput>,
        expected_version: Option<u64>,
    ) -> Result<ValidationReport, FerimentyError>;
    /// La IA de pago revisa SU guion con la rúbrica del crítico (siete criterios de 0 a 2, debilidades concretas):
    /// el servidor calcula el puntaje y los vetos y lo guarda como evaluación de la versión.
    async fn review_script(
        &self,
        _id: &ProjectId,
        _criteria: serde_json::Value,
        _weaknesses: Vec<String>,
        _comments: String,
    ) -> Result<ScriptReviewReport, FerimentyError> {
        Err(FerimentyError::NotFound("revisión del guion".into()))
    }
    /// La IA de pago entrega la memoria de la historia (protagonista, personajes con su aspecto real verificado,
    /// lugares, objetos que se repiten) en lugar de que un modelo pequeño la extraiga del texto.
    async fn submit_story_memory(
        &self,
        _id: &ProjectId,
        _memory: serde_json::Value,
    ) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("memoria de la historia".into()))
    }
    async fn get_job(&self, job: &JobId) -> Result<Job, FerimentyError>;
}

/// Ilustración con una IA externa (modos híbrido, optimizado y detallado): qué escenas le tocan, el estilo propio
/// y la entrega de cada dibujo, que se sanea y se vuelve a capturar. No llama a ninguna IA: la IA externa viene
/// a por las tareas (por MCP o por HTTP) y las entrega.
#[async_trait]
pub trait IllustrationService: Send + Sync {
    /// Valida el dibujo y calcula su coste sin escribir artefactos ni capturar.
    async fn inspect_art(
        &self,
        _id: &ProjectId,
        _svg: Option<String>,
        _motion: Option<ferimenty_domain::ArtMotion>,
    ) -> Result<serde_json::Value, FerimentyError> {
        Err(FerimentyError::Internal(
            "inspección de arte no disponible".into(),
        ))
    }

    async fn preview_motion(
        &self,
        _id: &ProjectId,
        _beat: &BeatId,
        _options: crate::PreviewOptions,
    ) -> Result<crate::MotionPreview, FerimentyError> {
        Err(FerimentyError::Internal(
            "vista previa temporal no disponible".into(),
        ))
    }

    /// Recalcula las marcas automáticas (motivo visible) y devuelve todas, automáticas y manuales.
    async fn refresh_marks(
        &self,
        id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::SceneMark>, FerimentyError>;
    /// Sustituye las marcas MANUALES por las escenas indicadas y devuelve todas las marcas.
    async fn set_manual_marks(
        &self,
        id: &ProjectId,
        beats: Vec<BeatId>,
    ) -> Result<Vec<ferimenty_domain::SceneMark>, FerimentyError>;
    /// Las escenas que debe ilustrar la IA externa según el modo del proyecto.
    async fn illustration_tasks(&self, id: &ProjectId)
    -> Result<IllustrationTasks, FerimentyError>;
    /// Entrega el dibujo (SVG) de una escena: se sanea, se compone como protagonista, se captura y se quita su marca.
    async fn submit_illustration(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg: String,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError>;
    /// Entrega la escena completa (SVG a lienzo entero con grupos de primer nivel que se animan): se sanea,
    /// sustituye al arte de la plantilla, se captura y se quita su marca. La escena debe tener ya su spec.
    async fn submit_scene_art(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg: String,
        motion: Option<ferimenty_domain::ArtMotion>,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        self.submit_scene_art_with_background(id, beat, svg, motion, None, expected_version)
            .await
    }
    /// Primer plano transparente con decorado del motor local si se solicita.
    async fn submit_scene_art_with_background(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg: String,
        motion: Option<ferimenty_domain::ArtMotion>,
        background: Option<ferimenty_domain::ArtBackdrop>,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError>;
    /// Plan visual: por escena, qué se debe ver, dónde, con qué plano, quién actúa y qué se mueve. Se revisa con reglas
    /// deterministas (acción con cuerpo, variedad de planos, dos piezas en movimiento, en qué se distingue de la
    /// anterior). Las escenas que pasan se guardan; `submit_scene_art` exige el plan completo y con variedad.
    async fn plan_scene_visuals(
        &self,
        _id: &ProjectId,
        _briefs: Vec<ferimenty_domain::logic::art_plan::SceneBrief>,
    ) -> Result<PlanReport, FerimentyError> {
        Err(FerimentyError::NotFound("plan visual".into()))
    }
    /// Plan de movimiento: por escena, qué se mueve, cómo y por qué según la historia, y la cámara. Se revisa contra el
    /// plan visual y la narración; con el motor animado, `submit_scene_art` exige el plan completo y que las pistas de
    /// movimiento del dibujo lo cumplan.
    async fn plan_scene_motion(
        &self,
        _id: &ProjectId,
        _briefs: Vec<ferimenty_domain::logic::motion_plan::MotionBrief>,
    ) -> Result<PlanReport, FerimentyError> {
        Err(FerimentyError::NotFound("plan de movimiento".into()))
    }
    /// El plan de movimiento guardado, en el orden del video.
    async fn scene_motion_plans(
        &self,
        _id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::logic::motion_plan::MotionBrief>, FerimentyError> {
        Ok(Vec::new())
    }
    /// La persona aprobó la muestra visual (personajes, vestuario, movimiento). Hasta entonces un tema real solo
    /// admite unas pocas escenas dibujadas y no se ensambla el video.
    async fn approve_visual_sample(&self, _id: &ProjectId) -> Result<(), FerimentyError> {
        Ok(())
    }
    /// Puerta antes de ensamblar: Err si falta la muestra aprobada.
    async fn visual_sample_gate(&self, _id: &ProjectId) -> Result<(), FerimentyError> {
        Ok(())
    }
    /// El plan visual guardado, en el orden del video.
    async fn scene_plans(
        &self,
        _id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::logic::art_plan::SceneBrief>, FerimentyError> {
        Ok(Vec::new())
    }
    /// Define (o amplía) las piezas reutilizables de un proyecto: personajes con sus expresiones, fondos, objetos. Cada
    /// escena las compone con `<use href="#pieza">` y escribe mucho menos. Devuelve los ids que quedan disponibles.
    async fn define_art_assets(
        &self,
        _id: &ProjectId,
        _svg: String,
    ) -> Result<Vec<String>, FerimentyError> {
        Err(FerimentyError::NotFound("piezas del proyecto".into()))
    }
    /// Copia piezas de la historia elegida para la continuación, incluidas sus dependencias.
    async fn import_art_assets(
        &self,
        _id: &ProjectId,
        _pieces: Vec<String>,
    ) -> Result<Vec<String>, FerimentyError> {
        Err(FerimentyError::NotFound("piezas del reparto".into()))
    }
    /// Ids de las piezas reutilizables que ya tiene el proyecto.
    async fn art_assets(&self, _id: &ProjectId) -> Result<Vec<String>, FerimentyError> {
        Ok(Vec::new())
    }
    /// Biblioteca de estilos de dibujo de la persona (global, no de un proyecto). Solo la usa una IA de pago.
    async fn style_library(&self) -> Result<Vec<StyleLibraryItem>, FerimentyError> {
        Ok(Vec::new())
    }
    /// Crea (`id` vacío) o actualiza un estilo. `Validation` si el nombre o la descripción no valen.
    async fn style_library_save(
        &self,
        _id: Option<&str>,
        _name: &str,
        _description: &str,
    ) -> Result<StyleLibraryItem, FerimentyError> {
        Err(FerimentyError::NotFound("biblioteca de estilos".into()))
    }
    /// Añade una imagen (PNG, JPEG o WebP, hasta 5 MiB) a un estilo; devuelve el estilo actualizado.
    async fn style_library_add_image(
        &self,
        _id: &str,
        _bytes: Vec<u8>,
    ) -> Result<StyleLibraryItem, FerimentyError> {
        Err(FerimentyError::NotFound("biblioteca de estilos".into()))
    }
    async fn style_library_remove_image(
        &self,
        _id: &str,
        _image_id: &str,
    ) -> Result<StyleLibraryItem, FerimentyError> {
        Err(FerimentyError::NotFound("biblioteca de estilos".into()))
    }
    async fn style_library_delete(&self, _id: &str) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("biblioteca de estilos".into()))
    }
    /// Bytes y tipo de una imagen de un estilo guardado.
    async fn style_library_image(
        &self,
        _id: &str,
        _image_id: &str,
    ) -> Result<(String, Vec<u8>), FerimentyError> {
        Err(FerimentyError::NotFound("imagen de estilo".into()))
    }
    /// Copia un estilo guardado (descripción e imágenes) a los ajustes de un proyecto.
    async fn style_library_apply(
        &self,
        _project: &ProjectId,
        _id: &str,
    ) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("biblioteca de estilos".into()))
    }
    /// Bytes y tipo de una imagen de referencia del estilo propio, para que la IA externa la vea.
    async fn style_reference(
        &self,
        id: &ProjectId,
        reference_id: &str,
    ) -> Result<(String, Vec<u8>), FerimentyError>;
}

#[async_trait]
pub trait SceneEditService: Send + Sync {
    async fn list_scenes(&self, id: &ProjectId) -> Result<Vec<SceneSummary>, FerimentyError>;
    async fn get_scene(&self, id: &ProjectId, beat: &BeatId) -> Result<Beat, FerimentyError>;
    /// `SceneBrief` vigente del beat (o de su segundo plano) más la dirección guardada.
    async fn scene_brief(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        shot: ShotKind,
    ) -> Result<SceneBriefView, FerimentyError>;
    /// Valida y aplica autofix.
    async fn submit_scene_spec(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        spec: serde_json::Value,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError>;
    /// En nivel full valida el PNG antes de guardar el documento.
    async fn submit_scene_spec_with_level(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        spec: serde_json::Value,
        level: ValidateLevel,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError>;
    async fn validate_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        level: ValidateLevel,
    ) -> Result<ValidationReport, FerimentyError>;
    async fn capture_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        scale: u32,
    ) -> Result<PngArtifact, FerimentyError>;
    async fn capture_scene_with_report(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        scale: u32,
    ) -> Result<(PngArtifact, ValidationReport), FerimentyError>;
    async fn regenerate_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        mode: RegenMode,
    ) -> Result<JobId, FerimentyError>;
    async fn regenerate_voice(
        &self,
        id: &ProjectId,
        beat: &BeatId,
    ) -> Result<JobId, FerimentyError>;
    /// Qué generó la imagen (brief, dirección, spec y prompts renderizados) y sus revisiones (v9).
    async fn scene_prompt(
        &self,
        id: &ProjectId,
        beat: &BeatId,
    ) -> Result<ScenePromptView, FerimentyError>;
    /// Normaliza y valida un borrador de dirección sin guardarlo. Los hallazgos son avisos (v9).
    async fn check_direction(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        direction: SceneDirection,
    ) -> Result<DirectionCheck, FerimentyError>;
    /// Regenera SOLO la imagen de la escena con la dirección editada (v9). Job.
    async fn regenerate_image_with_direction(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        direction: SceneDirection,
    ) -> Result<SceneEditOutcome, FerimentyError>;
    /// Rehace la escena: narración (opcional), dirección e imagen, y voz (v9). Job.
    async fn redo_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        what: RedoScene,
    ) -> Result<SceneEditOutcome, FerimentyError>;
    /// Cambia el texto narrado; invalida solo el audio salvo que se pida la imagen (v9).
    async fn edit_narration(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        edit: NarrationEdit,
    ) -> Result<SceneEditOutcome, FerimentyError>;
    /// Fija (o quita con `None`) la voz de una sola escena y, si se pide, regenera su audio (v9).
    async fn set_scene_voice(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        voice_id: Option<String>,
        regenerate: bool,
    ) -> Result<SceneEditOutcome, FerimentyError>;
    /// Restaura una revisión anterior de la imagen; la vigente queda archivada (v9). Síncrono.
    async fn revert_scene_image(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        revision: u32,
    ) -> Result<SceneEditOutcome, FerimentyError>;
    /// `texto_narracion`, `concepto`, ...
    async fn edit_beat(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        patch: BeatPatch,
    ) -> Result<Beat, FerimentyError>;
    async fn add_beat(
        &self,
        id: &ProjectId,
        after: Option<BeatId>,
        input: BeatInput,
    ) -> Result<BeatId, FerimentyError>;
    async fn delete_beat(&self, id: &ProjectId, beat: &BeatId) -> Result<(), FerimentyError>;
    /// Permutación exacta.
    async fn reorder_beats(&self, id: &ProjectId, order: Vec<BeatId>)
    -> Result<(), FerimentyError>;
}

#[async_trait]
pub trait CatalogService: Send + Sync {
    /// Marca configurada para el ensamble local, independiente de los subtítulos.
    fn brand_watermark(&self) -> Option<bool> {
        None
    }

    async fn styles(&self) -> Vec<StylePresetInfo>;
    async fn tones(&self) -> BTreeMap<String, String>;
    async fn restrictions(&self) -> BTreeMap<String, String>;
    async fn templates(&self, preset: Option<&str>) -> Vec<TemplateInfo>;
    async fn voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError>;
    /// WAV con una frase fija en español para escuchar la voz `id` (cacheado). `NotFound` si la
    /// voz no está en `voices()`.
    async fn voice_preview(&self, id: &str) -> Result<Vec<u8>, FerimentyError>;
    /// Busca símbolos de la biblioteca por palabras clave en español (contrato v13). Léxica y
    /// determinista; vacío si no hay coincidencias.
    async fn library_search(&self, _query: &str, _limit: usize) -> Vec<crate::LibrarySymbolInfo> {
        Vec::new()
    }
    /// SVG autónomo de un símbolo de la biblioteca (`ic-<nombre>`) para la vista previa; `NotFound`
    /// si no existe.
    async fn library_symbol_svg(&self, id: &str) -> Result<String, FerimentyError> {
        Err(FerimentyError::NotFound(format!("símbolo {id}")))
    }
    /// Cuota de videos del plan (`limite`, `usados`, `restan`, `reinicia_en`, `aplicada`, `plan`). `None` si esta
    /// composición no lleva cuenta (pruebas, CLI sin cuenta).
    async fn video_quota_status(&self) -> Option<serde_json::Value> {
        None
    }
    /// `true` solo si hay un motor de clonación y el flujo con consentimiento está implementado.
    fn voice_cloning_available(&self) -> bool;
    /// Texto vigente de la atestación y límites de la subida (contrato v14).
    async fn voice_attestation(&self) -> VoiceAttestation {
        let t = ferimenty_domain::attestation_text();
        VoiceAttestation {
            version: ferimenty_domain::ATTESTATION_VERSION.into(),
            sha256: ferimenty_domain::attestation_sha256(),
            titulo: ferimenty_domain::ATTESTATION_TITLE_ES.into(),
            declaraciones: ferimenty_domain::ATTESTATION_ITEMS_ES
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            texto: t,
            minimo_seg: ferimenty_domain::SAMPLE_MIN_SECONDS,
            maximo_seg: ferimenty_domain::SAMPLE_MAX_SECONDS,
            recomendado_seg: ferimenty_domain::SAMPLE_RECOMMENDED_SECONDS,
            tamano_maximo_bytes: ferimenty_domain::SAMPLE_MAX_UPLOAD_BYTES,
            maximo_voces_propias: ferimenty_domain::SAMPLE_MAX_OWN_VOICES,
        }
    }
    /// Descarga y servicio del motor de voz (contrato v14).
    async fn voice_engine_status(&self) -> VoiceEngineStatus {
        VoiceEngineStatus::not_applicable("sin motor")
    }
    /// Inicia la descarga del modelo en segundo plano; devuelve el estado inicial.
    async fn voice_engine_install(&self) -> Result<VoiceEngineStatus, FerimentyError> {
        Ok(self.voice_engine_status().await)
    }
    async fn voice_engine_cancel(&self) {}
    /// Valida y guarda una voz replicada. Con el motor sin clonación responde 404.
    async fn clone_voice(&self, _upload: VoiceCloneUpload) -> Result<VoiceInfo, FerimentyError> {
        Err(FerimentyError::NotFound("réplica de voz".into()))
    }
    /// «Olvidar esta voz»: borra muestra y derivados. Las voces incluidas no se borran.
    async fn forget_voice(&self, id: &str) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound(format!("voz {id}")))
    }
    async fn llm_diagnostics(&self) -> Option<crate::LlmDiagnostics> {
        None
    }
    async fn health(&self) -> HealthReport;
}

#[async_trait]
pub trait EventQuery: Send + Sync {
    async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
    ) -> Result<Vec<ProgressEvent>, FerimentyError>;
    fn subscribe(&self, id: &ProjectId) -> BoxStream<'static, ProgressEvent>;
}
