//! Puertos entrantes / casos de uso (docs/14 §3.6). Los usan `adapter-http`, `adapter-mcp` y la CLI.
//! Las etapas largas NO bloquean: devuelven `JobId` y el progreso va por eventos.

use crate::dto::*;
use async_trait::async_trait;
use ferimenty_domain::{
    Beat, BeatId, FerimentyError, Job, JobId, PipelineState, PipelineStatus, PngArtifact,
    ProgressEvent, Project, ProjectId, ProjectSummary, ShotKind, Stage, StaleMark,
    ValidationReport, VoiceInfo,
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
    async fn get_job(&self, job: &JobId) -> Result<Job, FerimentyError>;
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
    async fn styles(&self) -> Vec<StylePresetInfo>;
    async fn tones(&self) -> BTreeMap<String, String>;
    async fn restrictions(&self) -> BTreeMap<String, String>;
    async fn templates(&self, preset: Option<&str>) -> Vec<TemplateInfo>;
    async fn voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError>;
    /// WAV con una frase fija en español para escuchar la voz `id` (cacheado). `NotFound` si la
    /// voz no está en `voices()`.
    async fn voice_preview(&self, id: &str) -> Result<Vec<u8>, FerimentyError>;
    /// `true` solo si hay un motor de clonación y el flujo con consentimiento está implementado.
    fn voice_cloning_available(&self) -> bool;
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
