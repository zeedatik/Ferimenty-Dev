//! Núcleo de la aplicación: dependencias, registro de jobs (uno por proyecto), contexto de ejecución
//! y ciclo de vida de un job (Queued -> Running -> Succeeded/Failed/Canceled).

use crate::events::EventBus;
use crate::stages;
use ferimenty_domain::logic::state;
use ferimenty_domain::{
    ActiveJob, Animation, BeatId, CancelToken, Clock, EventKind, FerimentyError, IdGen, Job,
    JobError, JobId, JobStatus, PipelineState, Project, ProjectId, Stage,
};
use ferimenty_ports::{
    ArtifactStore, EventStore, GateGuard, JobRepository, LlmBackend, MotionCapturer,
    ProjectRepository, RegenMode, ResourceGate, SceneCapturer, SpeechSynthesizer, SubtitleAligner,
    VideoAssembler,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Todo lo que `app` necesita de fuera (puertos salientes). La raíz de composición los inyecta.
#[derive(Clone)]
pub struct AppDeps {
    pub llm: Arc<dyn LlmBackend>,
    pub tts: Arc<dyn SpeechSynthesizer>,
    pub aligner: Arc<dyn SubtitleAligner>,
    pub capturer: Arc<dyn SceneCapturer>,
    pub vision: Option<Arc<dyn ferimenty_ports::VisionReviewer>>,
    pub illustrator: Option<Arc<dyn ferimenty_ports::LocalIllustrator>>,
    /// Captura de fotogramas del motor `animated_html` (contrato v11).
    pub motion: Arc<dyn MotionCapturer>,
    pub assembler: Arc<dyn VideoAssembler>,
    pub repo: Arc<dyn ProjectRepository>,
    pub jobs: Arc<dyn JobRepository>,
    pub events: Arc<dyn EventStore>,
    pub artifacts: Arc<dyn ArtifactStore>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn IdGen>,
    pub gate: Arc<dyn ResourceGate>,
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub fps: u32,
    pub brand_watermark: bool,
    /// Fotogramas máximos por clip animado; un beat más largo usa el clip estático (contrato v11).
    pub motion_max_frames: u32,
    /// Llamadas al LLM por escena (autor + correctores) antes de caer a `fallback_spec`.
    pub scene_max_attempts: u32,
    /// Llamadas al director de escena (etapa 1) antes de seguir la escena en modo `single`.
    pub scene_direction_attempts: u32,
    /// Pasada de crítica del director (una llamada LLM extra por escena: más calidad, más tiempo).
    /// Se activa con `FERIMENTY_SCENE_DIRECTION_REVIEW=1` mientras se mide su costo.
    pub scene_direction_review: bool,
    /// Guardia del sujeto visible (B3, `FERIMENTY_SCENE_SUBJECT_GUARD=1`): Rust retira lo que la
    /// narración no respalda y deja un marcador honesto si el sujeto no se puede dibujar. Con ella
    /// encendida, un hallazgo bloqueante provoca un único reintento del autor (`stages::scenes`).
    pub subject_guard: bool,
    /// Cascada determinista de B5 para las escenas automáticas.
    pub class_templates: bool,
    /// Carpeta del usuario donde se deja copia de cada video terminado (`[delivery]`). `None`: no se copia.
    pub delivery_dir: Option<std::path::PathBuf>,
    /// Fuerza la visión local en todos los proyectos (`FERIMENTY_LOCAL_VISION=1`); sin ella decide
    /// `ProjectSettings::vision_local`.
    pub local_vision_all: bool,
    /// Fuerza la difusión local en todos los proyectos (`FERIMENTY_LOCAL_DIFFUSION=1`); sin ella decide
    /// `ProjectSettings::difusion_local`.
    pub local_diffusion_all: bool,
    /// Guardia de repetición (B4, `FERIMENTY_SCENE_REPEAT_GUARD=1`): la spec candidata se compara con
    /// los cuatro planos anteriores (un único reintento del autor) y la captura con sus PNG (una
    /// única recaptura reencuadrada). Si persiste el duplicado, queda como advertencia.
    pub repeat_guard: bool,
    /// Rondas extra (captura -> corrector -> captura) por errores que solo ve el capturador.
    pub scene_capture_rounds: u32,
    /// Reintentos con feedback ante salida inválida del LLM (guion, crítico, segmentador).
    pub llm_max_retries: u32,
    /// Tope de razonamiento por petición de escritor o crítico. None si el perfil no lo ofrece.
    pub script_thinking_budget_tokens: Option<u32>,
    /// Sustituye el presupuesto de tiempo suave del guion por esfuerzo (pruebas).
    pub script_time_budget: Option<Duration>,
    pub version: String,
    /// Etiquetas para `GET /api/salud`: `align`, `assembler`, ... (por defecto genéricas).
    pub labels: BTreeMap<String, String>,
    /// `tools` de `GET /api/salud` (`ffmpeg`, `chromium`, `ollama`); lo informa la raíz de composición.
    pub tools: BTreeMap<String, bool>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            fps: 30,
            brand_watermark: false,
            motion_max_frames: 900,
            scene_max_attempts: 3,
            scene_direction_attempts: 2,
            scene_direction_review: std::env::var("FERIMENTY_SCENE_DIRECTION_REVIEW")
                .is_ok_and(|v| v == "1"),
            class_templates: std::env::var("FERIMENTY_SCENE_CLASS_TEMPLATES")
                .is_ok_and(|v| v == "1"),
            delivery_dir: None,
            local_vision_all: std::env::var("FERIMENTY_LOCAL_VISION").is_ok_and(|v| v == "1"),
            local_diffusion_all: std::env::var("FERIMENTY_LOCAL_DIFFUSION").is_ok_and(|v| v == "1"),
            subject_guard: ferimenty_scene::subject_guard::enabled(),
            repeat_guard: ferimenty_scene::continuity::repeat_guard_enabled(),
            scene_capture_rounds: 2,
            llm_max_retries: 3,
            script_thinking_budget_tokens: Some(2048),
            script_time_budget: None,
            version: env!("CARGO_PKG_VERSION").to_string(),
            labels: BTreeMap::new(),
            tools: BTreeMap::new(),
        }
    }
}

/// Job vivo de un proyecto (a lo sumo uno).
pub(crate) struct Running {
    pub active: Mutex<ActiveJob>,
    pub cancel: CancelToken,
    pub progress: Mutex<Option<(u32, u32)>>,
}

pub(crate) struct Inner {
    pub previews: crate::scene3d::cache::Previews,
    pub warm: crate::scene3d::progressive::Queue,
    pub d: AppDeps,
    pub cfg: AppConfig,
    pub bus: EventBus,
    running: Mutex<HashMap<ProjectId, Arc<Running>>>,
    /// Cuota de la cuenta (la pone la raíz de composición). Sin ella no hay límites.
    quota: std::sync::OnceLock<Arc<dyn ferimenty_ports::VideoQuota>>,
}

/// Fachada que implementa todos los traits entrantes. Barata de clonar.
#[derive(Clone)]
pub struct App {
    pub(crate) inner: Arc<Inner>,
}

/// Qué ejecuta un job.
pub(crate) enum Plan {
    Stage(Stage),
    All {
        force_approve: bool,
    },
    Export(ferimenty_ports::ExportVideos),
    Scene {
        beat: BeatId,
        mode: RegenMode,
    },
    Voice {
        beat: BeatId,
    },
    /// Vuelve a extraer la memoria enriquecida de una versión del guion (contrato v8).
    Memory {
        version: Option<u32>,
    },
    /// Rehace partes de UNA escena en orden fijo: narración (LLM), imagen y voz (contrato v9).
    Redo {
        beat: BeatId,
        rewrite_narration: bool,
        image: Option<RegenMode>,
        voice: bool,
        /// Motivo con el que se archiva la imagen anterior.
        reason: &'static str,
    },
}

/// Resultado de una etapa.
pub(crate) struct Outcome {
    pub canceled: bool,
    pub result: Value,
}

impl Outcome {
    pub fn done(result: Value) -> Self {
        Self {
            canceled: false,
            result,
        }
    }
    pub fn canceled() -> Self {
        Self {
            canceled: true,
            result: Value::Null,
        }
    }
}

impl App {
    pub fn new(deps: AppDeps, cfg: AppConfig) -> Self {
        let bus = EventBus::new(deps.events.clone(), deps.clock.clone());
        Self {
            inner: Arc::new(Inner {
                previews: Default::default(),
                warm: Default::default(),
                d: deps,
                cfg,
                bus,
                running: Mutex::new(HashMap::new()),
                quota: std::sync::OnceLock::new(),
            }),
        }
    }

    /// Conecta la cuota de videos de la cuenta. Solo la primera llamada tiene efecto.
    pub fn set_video_quota(&self, quota: Arc<dyn ferimenty_ports::VideoQuota>) {
        let _ = self.inner.quota.set(quota);
    }

    pub(crate) fn video_quota(&self) -> Option<&Arc<dyn ferimenty_ports::VideoQuota>> {
        self.inner.quota.get()
    }

    /// Arranque: los jobs que quedaron `Running`/`Queued` pasan a `Interrupted` (docs/14 §3.5).
    /// Los proyectos se reabren solos: el estado solo avanza al terminar una etapa, y lo hecho por
    /// beat (audio, escenas) ya está guardado, así que basta con volver a lanzar la etapa.
    pub async fn mark_interrupted_on_boot(&self) -> Result<u32, FerimentyError> {
        self.inner.d.jobs.mark_interrupted_on_boot().await
    }

    /// Bus de eventos (también como `EventQuery`).
    pub fn event_bus(&self) -> &EventBus {
        &self.inner.bus
    }

    /// ¿Hay una etapa corriendo en el proyecto?
    pub fn is_running(&self, id: &ProjectId) -> bool {
        self.inner.running.lock().unwrap().contains_key(id)
    }

    /// Espera a que el job termine (para CLI y pruebas); devuelve su estado final.
    pub async fn wait_job(&self, job: &JobId) -> Result<Job, FerimentyError> {
        loop {
            let j = self.inner.d.jobs.get(job).await?;
            if !matches!(j.status, JobStatus::Queued | JobStatus::Running) {
                return Ok(j);
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    pub(crate) async fn launch(&self, id: &ProjectId, plan: Plan) -> Result<JobId, FerimentyError> {
        self.launch_with(id, plan, None).await
    }

    /// `use_3d = false` es la petición explícita de ensamblar en 2D aunque haya escenas 3D guardadas.
    pub(crate) async fn launch_with(
        &self,
        id: &ProjectId,
        plan: Plan,
        use_3d: Option<bool>,
    ) -> Result<JobId, FerimentyError> {
        let inner = self.inner.clone();
        let run = Arc::new(Running {
            active: Mutex::new(ActiveJob {
                id: JobId::new(""),
                etapa: Stage::Script,
                iniciado_en: inner.d.clock.now(),
            }),
            cancel: CancelToken::new(),
            progress: Mutex::new(None),
        });
        {
            let mut r = inner.running.lock().unwrap();
            if r.contains_key(id) {
                return Err(FerimentyError::StageRunning(id.to_string()));
            }
            r.insert(id.clone(), run.clone());
        }
        let guard = RunGuard {
            inner: inner.clone(),
            id: id.clone(),
        };
        // La elección guardada en el proyecto manda salvo que quien ensambla diga otra cosa. Con 3D elegido
        // no se admite un resultado en 2D sin avisar.
        let project = inner.load(id).await?;
        let chosen = project.ajustes.animacion;
        let require_3d = match use_3d {
            Some(explicit) => explicit && chosen.is_some(),
            None => chosen == Some(Animation::ThreeD),
        };
        let use_3d = use_3d.unwrap_or(chosen != Some(Animation::Flat));
        // Un proyecto 3D se comprueba entero antes de lanzar y no pasa por el dibujo 2D.
        let first = match inner.gate_3d(&project, &plan, use_3d, require_3d).await? {
            Some(stage) => stage,
            None => inner.precheck(id, &plan).await?,
        };
        // Empieza un video nuevo: el pipeline completo o el ensamblado (el punto de entrada de MCP). La reserva
        // es idempotente por proyecto, así que repetir no gasta otra unidad.
        if matches!(plan, Plan::All { .. } | Plan::Stage(Stage::Assemble))
            && let Some(quota) = inner.quota.get()
        {
            quota.reserve_video(id).await?;
        }
        let job_id = JobId::new(inner.d.ids.new_id());
        {
            let mut a = run.active.lock().unwrap();
            a.id = job_id.clone();
            a.etapa = first;
        }
        let stage_field = match &plan {
            Plan::All { .. } => None,
            _ => Some(first),
        };
        let job = Job {
            id: job_id.clone(),
            project_id: id.clone(),
            stage: stage_field,
            status: JobStatus::Queued,
            percent: 0.0,
            message: String::new(),
            result: None,
            error: None,
            creado_en: inner.d.clock.now(),
            iniciado_en: None,
            terminado_en: None,
        };
        inner.d.jobs.upsert(&job).await?;
        inner
            .bus
            .emit(id, Some(&job_id), EventKind::StageQueued { stage: first })
            .await;
        let ctx = Ctx {
            inner: inner.clone(),
            pid: id.clone(),
            job_id: job_id.clone(),
            cancel: run.cancel.clone(),
            use_3d,
            require_3d,
            run,
            job: Mutex::new(job),
        };
        tokio::spawn(async move {
            let _guard = guard;
            ctx.mark_running().await;
            let res = stages::run_plan(&ctx, plan).await;
            ctx.finish(res).await;
        });
        Ok(job_id)
    }
}

struct RunGuard {
    inner: Arc<Inner>,
    id: ProjectId,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        self.inner.running.lock().unwrap().remove(&self.id);
    }
}

impl Inner {
    pub(crate) fn quota(&self) -> Option<&Arc<dyn ferimenty_ports::VideoQuota>> {
        self.quota.get()
    }

    /// Revisor de visión local si el equipo lo tiene y el proyecto lo pidió (o el entorno lo fuerza).
    pub(crate) fn vision_for(
        &self,
        settings: &ferimenty_domain::ProjectSettings,
    ) -> Option<&Arc<dyn ferimenty_ports::VisionReviewer>> {
        self.d
            .vision
            .as_ref()
            .filter(|_| settings.vision_local || self.cfg.local_vision_all)
    }

    /// Motor de difusión local si el equipo lo tiene y el proyecto lo pidió (o el entorno lo fuerza).
    pub(crate) fn illustrator_for(
        &self,
        settings: &ferimenty_domain::ProjectSettings,
    ) -> Option<&Arc<dyn ferimenty_ports::LocalIllustrator>> {
        self.d
            .illustrator
            .as_ref()
            .filter(|e| e.ready() && (settings.difusion_local || self.cfg.local_diffusion_all))
    }

    pub fn remove_running(&self, id: &ProjectId) {
        self.running.lock().unwrap().remove(id);
    }

    pub fn running_of(&self, id: &ProjectId) -> Option<Arc<Running>> {
        self.running.lock().unwrap().get(id).cloned()
    }

    /// `StageRunning` (409) si hay una etapa viva: las ediciones no se mezclan con un job.
    pub fn ensure_idle(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        if self.running.lock().unwrap().contains_key(id) {
            Err(FerimentyError::StageRunning(id.to_string()))
        } else {
            Ok(())
        }
    }

    pub async fn load(&self, id: &ProjectId) -> Result<Project, FerimentyError> {
        // ENT-1: un id con forma de ruta, control o bidi nunca llega al repositorio.
        valid_project_id(id)?;
        self.d.repo.get(id).await
    }

    /// Guarda con concurrencia optimista y actualiza `version` y `actualizado_en` en `p`.
    pub async fn save(&self, p: &mut Project) -> Result<(), FerimentyError> {
        p.actualizado_en = self.d.clock.now();
        p.version = self.d.repo.save(p, p.version).await?;
        Ok(())
    }

    pub async fn path(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        self.d.artifacts.resolve(id, rel).await
    }

    pub async fn gate(&self, tag: &str) -> Result<GateGuard, FerimentyError> {
        let _priority = self.warm.foreground().await;
        self.acquire_turn(tag).await
    }

    pub(crate) async fn acquire_turn(&self, tag: &str) -> Result<GateGuard, FerimentyError> {
        let turn = self.d.gate.try_acquire(tag).await?;
        if self.d.gate.shares_host_turn() && crate::gate::uses_host_turn(tag) {
            self.d.llm.ensure_idle().await?;
        }
        Ok(turn)
    }

    /// Descarga el modelo (Ollama `keep_alive: 0`) ANTES de soltar la puerta del LLM.
    pub async fn unload_llm(&self) -> Result<(), FerimentyError> {
        self.d.llm.unload().await
    }

    /// Comprobación previa de un proyecto 3D: todo lo que falta, junto. `Some` = la etapa puede empezar
    /// aunque no haya imágenes 2D (se toman del 3D dentro del trabajo).
    async fn gate_3d(
        &self,
        p: &Project,
        plan: &Plan,
        use_3d: bool,
        require_3d: bool,
    ) -> Result<Option<Stage>, FerimentyError> {
        let at = state::rank(p.estado);
        let audio = state::rank(PipelineState::AudioListo);
        // Un montaje propio trae sus fuentes: solo necesita lo que él mismo cita, en cualquier etapa.
        if matches!(plan, Plan::Stage(Stage::Assemble) | Plan::Export(_))
            || (matches!(plan, Plan::All { .. }) && at >= audio)
        {
            if matches!(plan, Plan::Export(_))
                && crate::import_svc::as_montage(self, &p.id).await.is_some()
            {
                return Ok(Some(Stage::Assemble));
            }
            if let Some(doc) = crate::montage_svc::load(self, &p.id).await? {
                let missing = crate::montage_svc::missing(self, p, &doc).await?;
                if !missing.is_empty() {
                    return Err(stages::validation(missing));
                }
                return Ok(Some(Stage::Assemble));
            }
        }
        let assembles = match plan {
            Plan::Stage(Stage::Assemble) | Plan::Export(_) => {
                at >= state::rank(PipelineState::Segmentado)
            }
            Plan::All { .. } => at >= audio,
            _ => false,
        };
        if assembles {
            // El diseño automático local (opción de desarrollo) conserva su camino con respaldo 2D.
            let automatic = p.ajustes.animacion == Some(Animation::ThreeD)
                && !crate::scene3d::applies(self, p);
            if require_3d && !automatic {
                crate::scene3d::require_ready(self, p).await?;
                return Ok((at >= audio && crate::scene3d::applies(self, p))
                    .then_some(Stage::Assemble));
            }
            if !use_3d && p.ajustes.animacion == Some(Animation::ThreeD) && at >= audio {
                crate::scene3d::require_flat(p)?;
            }
        }
        if matches!(plan, Plan::Stage(Stage::Scenes))
            && require_3d
            && p.estado == PipelineState::AudioListo
            && crate::scene3d::applies(self, p)
        {
            crate::scene3d::require_scenes(self, p).await?;
            return Ok(Some(Stage::Scenes));
        }
        Ok(None)
    }

    /// Guarda lo que produjo un trabajo sin pisar escrituras ajenas (otro proceso de Ferimenty puede tocar el
    /// proyecto mientras corre): ante CONFLICT recarga y vuelve a aplicar solo lo del trabajo.
    pub async fn save_work(
        &self,
        p: &mut Project,
        apply: impl Fn(&Project, &mut Project),
    ) -> Result<(), FerimentyError> {
        for _ in 0..4 {
            match self.save(p).await {
                Err(FerimentyError::Conflict { expected, actual }) => {
                    let mut fresh = self.load(&p.id).await?;
                    // Si cambiaron las frases mismas, los índices del trabajo ya no sirven.
                    if !fresh.beats.iter().map(|b| &b.id).eq(p.beats.iter().map(|b| &b.id)) {
                        return Err(FerimentyError::Conflict { expected, actual });
                    }
                    apply(p, &mut fresh);
                    *p = fresh;
                }
                other => return other,
            }
        }
        self.save(p).await
    }

    /// Valida que el plan puede lanzarse ahora y devuelve la primera etapa que ejecutará.
    async fn precheck(&self, id: &ProjectId, plan: &Plan) -> Result<Stage, FerimentyError> {
        let p = self.load(id).await?;
        match plan {
            Plan::Stage(s) => {
                state::ensure_can_run(&p, *s)?;
                Ok(*s)
            }
            Plan::Export(_) => {
                state::ensure_can_run(&p, Stage::Assemble)?;
                Ok(Stage::Assemble)
            }
            Plan::All { .. } => Ok(match p.estado {
                PipelineState::Borrador => Stage::Script,
                PipelineState::GuionGenerado | PipelineState::GuionAprobado => Stage::Segment,
                PipelineState::Segmentado => Stage::Voice,
                PipelineState::AudioListo => Stage::Scenes,
                _ => Stage::Assemble,
            }),
            Plan::Memory { version } => {
                if version.is_some_and(|v| !p.guion.versiones.iter().any(|x| x.version == v))
                    || p.guion.versiones.is_empty()
                {
                    return Err(FerimentyError::NotFound("versión del guion".into()));
                }
                Ok(Stage::Script)
            }
            Plan::Scene { beat, .. } | Plan::Voice { beat } | Plan::Redo { beat, .. } => {
                if !p.beats.iter().any(|b| &b.id == beat) {
                    return Err(FerimentyError::NotFound(format!("beat {beat}")));
                }
                if state::rank(p.estado) < state::rank(PipelineState::Segmentado) {
                    return Err(FerimentyError::InvalidTransition {
                        from: p.estado,
                        to: PipelineState::Segmentado,
                    });
                }
                Ok(match plan {
                    Plan::Voice { .. }
                    | Plan::Redo {
                        rewrite_narration: false,
                        image: None,
                        ..
                    } => Stage::Voice,
                    _ => Stage::Scenes,
                })
            }
        }
    }
}

/// Contexto de un job en ejecución.
pub(crate) struct Ctx {
    pub inner: Arc<Inner>,
    pub pid: ProjectId,
    pub job_id: JobId,
    pub cancel: CancelToken,
    pub use_3d: bool,
    /// El proyecto pide 3D: terminar sin ninguna escena 3D es un error, no un 2D silencioso.
    pub require_3d: bool,
    run: Arc<Running>,
    job: Mutex<Job>,
}

impl Ctx {
    pub fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn stage(&self) -> Stage {
        self.run.active.lock().unwrap().etapa
    }

    pub fn set_stage(&self, s: Stage) {
        self.run.active.lock().unwrap().etapa = s;
        *self.run.progress.lock().unwrap() = None;
    }

    pub async fn emit(&self, kind: EventKind) {
        self.inner
            .bus
            .emit(&self.pid, Some(&self.job_id), kind)
            .await;
    }

    /// `percent = 100*(step-1)/total` calculado por la etapa activa (docs/14 §3.7).
    pub async fn progress(
        &self,
        stage: Stage,
        step: u32,
        total: u32,
        message: impl Into<String>,
        beat: Option<&BeatId>,
    ) {
        let message = message.into();
        let total = total.max(1);
        let percent = 100.0 * (step.max(1) - 1) as f32 / total as f32;
        *self.run.progress.lock().unwrap() = Some((step, total));
        self.emit(EventKind::Progress {
            stage,
            step,
            total,
            percent,
            message: message.clone(),
            beat_id: beat.cloned(),
            tok_s: None,
        })
        .await;
        let snapshot = {
            let mut j = self.job.lock().unwrap();
            j.percent = percent;
            j.message = message;
            j.clone()
        };
        let _ = self.inner.d.jobs.upsert(&snapshot).await;
    }

    pub async fn warn(&self, stage: Stage, code: &str, message: impl Into<String>) {
        self.emit(EventKind::Warning {
            stage,
            code: code.into(),
            message: message.into(),
        })
        .await;
    }

    /// Cambia el estado (validando la transición) y emite `StateChanged`. No guarda.
    pub async fn change_state(
        &self,
        p: &mut Project,
        to: PipelineState,
    ) -> Result<(), FerimentyError> {
        state::validate_transition(p.estado, to)?;
        let from = p.estado;
        p.estado = to;
        if from != to {
            self.emit(EventKind::StateChanged { from, to }).await;
        }
        Ok(())
    }

    async fn mark_running(&self) {
        let snapshot = {
            let mut j = self.job.lock().unwrap();
            j.status = JobStatus::Running;
            j.iniciado_en = Some(self.inner.d.clock.now());
            j.clone()
        };
        let _ = self.inner.d.jobs.upsert(&snapshot).await;
    }

    pub(crate) async fn finish(&self, res: Result<Outcome, FerimentyError>) {
        let stage = self.stage();
        let (status, result, error) = match res {
            Ok(o) if !o.canceled => (JobStatus::Succeeded, Some(o.result), None),
            Ok(_) | Err(FerimentyError::Cancelled) => {
                self.emit(EventKind::StageCanceled { stage }).await;
                (JobStatus::Canceled, Some(json!({ "stage": stage })), None)
            }
            Err(e) => {
                self.emit(EventKind::StageFailed {
                    stage,
                    code: e.code().into(),
                    message: e.to_string(),
                })
                .await;
                (
                    JobStatus::Failed,
                    Some(json!({ "stage": stage })),
                    Some(JobError {
                        code: e.code().into(),
                        message: e.to_string(),
                    }),
                )
            }
        };
        let snapshot = {
            let mut j = self.job.lock().unwrap();
            j.status = status;
            j.result = result;
            j.error = error;
            if status == JobStatus::Succeeded {
                j.percent = 100.0;
            }
            j.terminado_en = Some(self.inner.d.clock.now());
            j.clone()
        };
        // Primero se libera el proyecto y después se publica el estado final: quien vea el job
        // terminado ya puede lanzar otra etapa sin recibir 409.
        self.inner.remove_running(&self.pid);
        if let Err(e) = self.inner.d.jobs.upsert(&snapshot).await {
            tracing::warn!(error = %e, "no se pudo guardar el estado final del job");
        }
    }
}

/// ENT-1: valida un id de proyecto recibido de fuera (HTTP, MCP o CLI).
pub(crate) fn valid_project_id(id: &ProjectId) -> Result<(), FerimentyError> {
    ferimenty_domain::logic::input::check_project_id(id.as_str())
        .map_err(|e| stages::validation(vec![e]))
}
