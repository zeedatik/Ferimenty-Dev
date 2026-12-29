#![allow(dead_code)]
//! Arnés común: App con todos los fakes y `Memory*`; envoltorios espía para las invariantes.

use async_trait::async_trait;
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::{
    BackendInfo, CancelToken, EventKind, FerimentyError, PipelineState, ProgressEvent, ProjectId,
    Stage, VoiceInfo,
};
use ferimenty_ports::*;
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, FixedClock, MemoryArtifactStore,
    MemoryRepository,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// Estado compartido para comprobar "nunca LLM y Chromium vivos a la vez".
#[derive(Default)]
pub struct Alive {
    pub llm: AtomicBool,
    pub violations: AtomicUsize,
    pub captures: AtomicUsize,
    pub fail_unload: AtomicBool,
}

/// LLM que se considera "vivo" desde el primer `chat` hasta `unload`.
pub struct SpyLlm {
    pub inner: FakeLlm,
    pub alive: Arc<Alive>,
    pub delay: Duration,
    /// Cancela el trabajo justo después de responder a este rol (cancelación entre etapas).
    pub cancel_after: Option<LlmRole>,
}

#[async_trait]
impl LlmBackend for SpyLlm {
    async fn chat(
        &self,
        req: ChatRequest,
        c: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        self.alive.llm.store(true, Ordering::SeqCst);
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        let role = req.role;
        let reply = self.inner.chat(req, c).await;
        if self.cancel_after == Some(role) {
            c.cancel();
        }
        reply
    }
    async fn unload(&self) -> Result<(), FerimentyError> {
        if self.alive.fail_unload.load(Ordering::SeqCst) {
            return Err(FerimentyError::External {
                service: "ollama".into(),
                message: "descarga sin confirmar".into(),
                retryable: true,
            });
        }
        self.alive.llm.store(false, Ordering::SeqCst);
        self.inner.unload().await
    }
    fn describe(&self) -> BackendInfo {
        self.inner.describe()
    }
}

/// Capturador que anota una violación si el LLM sigue cargado.
pub struct SpyCapturer {
    pub inner: FakeCapturer,
    pub alive: Arc<Alive>,
}

#[async_trait]
impl SceneCapturer for SpyCapturer {
    async fn capture(
        &self,
        req: CaptureRequest,
        c: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError> {
        self.alive.captures.fetch_add(1, Ordering::SeqCst);
        if self.alive.llm.load(Ordering::SeqCst) {
            self.alive.violations.fetch_add(1, Ordering::SeqCst);
        }
        self.inner.capture(req, c).await
    }
    fn version(&self) -> String {
        self.inner.version()
    }
}

/// TTS que cancela el job tras la llamada número `cancel_at` (simula "cancelar a mitad").
pub struct HookTts {
    pub inner: FakeTts,
    pub calls: AtomicUsize,
    pub cancel_at: usize,
}

#[async_trait]
impl SpeechSynthesizer for HookTts {
    async fn synthesize(
        &self,
        req: SpeechRequest,
        c: &CancelToken,
    ) -> Result<SpeechResult, FerimentyError> {
        let r = self.inner.synthesize(req, c).await?;
        if self.calls.fetch_add(1, Ordering::SeqCst) + 1 == self.cancel_at {
            c.cancel();
        }
        Ok(r)
    }
    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        self.inner.list_voices().await
    }
    fn version(&self) -> String {
        self.inner.version()
    }
}

pub struct Harness {
    pub app: App,
    pub repo: Arc<MemoryRepository>,
    pub artifacts: Arc<MemoryArtifactStore>,
    pub gate: Arc<SemaphoreGate>,
    pub alive: Arc<Alive>,
    /// Capturador de fotogramas del motor animado (para contar secuencias).
    pub motion: Arc<FakeCapturer>,
    pub tts: Arc<dyn SpeechSynthesizer>,
    pub llm_unloads: Arc<FakeLlmHandle>,
}

/// Para leer `FakeLlm` (llamadas) desde las pruebas aunque lo envuelva `SpyLlm`.
pub struct FakeLlmHandle(pub Arc<SpyLlm>);

pub struct Opts {
    pub llm: FakeLlm,
    pub llm_delay: Duration,
    pub tts: Option<Arc<dyn SpeechSynthesizer>>,
    pub slots: usize,
    pub cancel_after: Option<LlmRole>,
    /// Sustituye el presupuesto de tiempo suave del guion.
    pub script_time_budget: Option<Duration>,
    /// Envuelve el LLM con la traza de diagnóstico (FI.1.1) en este directorio.
    pub trace_dir: Option<std::path::PathBuf>,
    /// Enciende la guardia del sujeto visible (B3) sin depender del entorno del proceso.
    pub subject_guard: bool,
    pub class_templates: bool,
    /// Enciende la guardia de repetición (B4) sin depender del entorno del proceso.
    pub repeat_guard: bool,
    /// Sustituye el capturador de escenas (pruebas con capturas controladas).
    pub capturer: Option<Arc<dyn SceneCapturer>>,
    pub vision: Option<Arc<dyn ferimenty_ports::VisionReviewer>>,
    pub illustrator: Option<Arc<dyn ferimenty_ports::LocalIllustrator>>,
    /// Carpeta de entrega de los videos terminados (`[delivery]`).
    pub delivery_dir: Option<std::path::PathBuf>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            llm: FakeLlm::new(),
            llm_delay: Duration::ZERO,
            tts: None,
            slots: 1,
            cancel_after: None,
            script_time_budget: None,
            trace_dir: None,
            subject_guard: false,
            class_templates: false,
            repeat_guard: false,
            vision: None,
            illustrator: None,
            delivery_dir: None,
            capturer: None,
        }
    }
}

pub fn harness(o: Opts) -> Harness {
    let alive = Arc::new(Alive::default());
    let clock = Arc::new(FixedClock::default());
    let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
    let artifacts = Arc::new(MemoryArtifactStore::new());
    let gate = Arc::new(SemaphoreGate::new(o.slots));
    let llm = Arc::new(SpyLlm {
        inner: o.llm,
        alive: alive.clone(),
        delay: o.llm_delay,
        cancel_after: o.cancel_after,
    });
    let tts: Arc<dyn SpeechSynthesizer> = o.tts.unwrap_or_else(|| Arc::new(FakeTts::new()));
    let motion = Arc::new(FakeCapturer::new());
    let deps = AppDeps {
        llm: match &o.trace_dir {
            Some(dir) => {
                Arc::new(ferimenty_app::llm_trace::TracingLlm::new(llm.clone(), dir, 8192).unwrap())
            }
            None => llm.clone(),
        },
        tts: tts.clone(),
        aligner: Arc::new(FakeAligner),
        vision: o.vision.clone(),
        illustrator: o.illustrator.clone(),
        capturer: o.capturer.clone().unwrap_or_else(|| {
            Arc::new(SpyCapturer {
                inner: FakeCapturer::new(),
                alive: alive.clone(),
            })
        }),
        motion: motion.clone(),
        assembler: Arc::new(FakeAssembler::new()),
        repo: repo.clone(),
        jobs: repo.clone(),
        events: repo.clone(),
        artifacts: artifacts.clone(),
        clock,
        ids: Arc::new(SequentialIdGen::new("p")),
        gate: gate.clone(),
    };
    Harness {
        app: App::new(
            deps,
            AppConfig {
                script_time_budget: o.script_time_budget,
                subject_guard: o.subject_guard,
                class_templates: o.class_templates,
                repeat_guard: o.repeat_guard,
                delivery_dir: o.delivery_dir.clone(),
                ..AppConfig::default()
            },
        ),
        repo,
        artifacts,
        gate,
        alive,
        motion,
        tts,
        llm_unloads: Arc::new(FakeLlmHandle(llm)),
    }
}

pub fn create_req(nodos: u32) -> CreateProject {
    let mut r = CreateProject {
        nombre: "Prueba".into(),
        prompt_inicial: "Una idea sobre hábitos pequeños".into(),
        duracion_objetivo_seg: 30.0,
        ajustes: Default::default(),
    };
    r.ajustes.nodos_objetivo = nodos;
    // Los casos históricos prueban el modo `single`; los de dos etapas lo piden de forma explícita.
    r.ajustes.scene_authoring = ferimenty_domain::SceneAuthoring::Single;
    r
}

/// Proyecto sin modo de densidad (como uno v4 a v14): `nodos_objetivo` es un máximo con tolerancia de 2.
pub async fn new_legacy_project(app: &App, nodos: u32) -> ProjectId {
    let id = new_project(app, nodos).await;
    let mut ajustes = app.get(&id).await.unwrap().ajustes;
    ajustes.densidad = None;
    let patch = ProjectPatch {
        ajustes: Some(ajustes),
        ..Default::default()
    };
    app.update(&id, patch, None).await.unwrap();
    id
}

pub async fn new_project(app: &App, nodos: u32) -> ProjectId {
    app.create(create_req(nodos)).await.unwrap().id
}

/// Ejecuta una etapa y espera a que termine bien.
pub async fn run_stage_ok(app: &App, id: &ProjectId, stage: Stage) {
    let job = app.run_stage(id, stage).await.unwrap();
    let j = app.wait_job(&job).await.unwrap();
    assert_eq!(
        j.status,
        ferimenty_domain::JobStatus::Succeeded,
        "{stage:?}: {:?}",
        j.error
    );
}

/// Avanza un proyecto nuevo hasta `target` etapa a etapa (aprobando a mano el guion).
pub async fn advance_to(app: &App, id: &ProjectId, target: PipelineState) {
    use PipelineState::*;
    let steps = [
        (Borrador, Stage::Script),
        (GuionAprobado, Stage::Segment),
        (Segmentado, Stage::Voice),
        (AudioListo, Stage::Scenes),
        (ImagenesListas, Stage::Assemble),
    ];
    loop {
        let p = app.get(id).await.unwrap();
        if p.estado == target {
            return;
        }
        if p.estado == GuionGenerado {
            app.approve_script(id, p.guion.versiones.last().unwrap().version)
                .await
                .unwrap();
            continue;
        }
        let (_, stage) = steps
            .iter()
            .find(|(s, _)| *s == p.estado)
            .expect("estado intermedio");
        run_stage_ok(app, id, *stage).await;
    }
}

pub async fn events(app: &App, id: &ProjectId) -> Vec<ProgressEvent> {
    app.event_bus().since(id, 0).await.unwrap()
}

/// Etiqueta compacta de un evento para comparar secuencias.
pub fn label(k: &EventKind) -> String {
    match k {
        EventKind::StageQueued { stage } => format!("queued:{stage:?}"),
        EventKind::StageStarted { stage } => format!("started:{stage:?}"),
        EventKind::Progress { stage, .. } => format!("progress:{stage:?}"),
        EventKind::Warning { stage, code, .. } => format!("warning:{stage:?}:{code}"),
        EventKind::SceneReady { beat_id, .. } => format!("scene_ready:{beat_id}"),
        EventKind::SceneFallback { beat_id, .. } => format!("scene_fallback:{beat_id}"),
        EventKind::SceneStale { beat_id } => format!("scene_stale:{beat_id}"),
        EventKind::SceneEdited { beat_id, action } => format!("scene_edited:{beat_id}:{action}"),
        EventKind::ScriptVersion { version, .. } => format!("script_version:{version}"),
        EventKind::StageCompleted { stage } => format!("completed:{stage:?}"),
        EventKind::StageFailed { stage, code, .. } => format!("failed:{stage:?}:{code}"),
        EventKind::StageCanceled { stage } => format!("canceled:{stage:?}"),
        EventKind::StateChanged { from, to } => format!("state:{from:?}->{to:?}"),
    }
}

pub fn labels(evs: &[ProgressEvent]) -> Vec<String> {
    evs.iter().map(|e| label(&e.kind)).collect()
}
