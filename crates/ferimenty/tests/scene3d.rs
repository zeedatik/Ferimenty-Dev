//! Escenas 3D de punta a punta con fakes y la cuenta real sin licencia: entrega, cupo, respaldo 2D y desfase.

use async_trait::async_trait;
use ferimenty_account::{AccountHandle, AccountService, AccountSettings, BrowserOpener, FnClock};
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::{
    AiMode, Animation, BeatId, CancelToken, EventKind, FerimentyError, Job, JobId, JobStatus,
    ProjectId, ProjectSettings, RenderEngine, Stage,
};
use ferimenty_ports::*;
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, FixedClock, MemoryArtifactStore,
    MemoryRepository,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const OK: u8 = 0;
const FAIL: u8 = 1;
const CANCEL: u8 = 2;
const NO_ENGINE: u8 = 3;
#[cfg(unix)]
const HANG: u8 = 4;
/// El motor tarda: para ver un trabajo en curso.
const SLOW: u8 = 5;

/// Capturador con motor 3D simulado: guarda cada documento que se le pide renderizar.
#[derive(Default)]
struct Engine {
    inner: FakeCapturer,
    mode: AtomicU8,
    rendered: Mutex<Vec<Value>>,
    /// Motor con salida `rgb24`, y las tomas pedidas por tubería.
    rgb: std::sync::atomic::AtomicBool,
    poster: std::sync::atomic::AtomicBool,
    opened: Mutex<Vec<Value>>,
    /// Escribe JPEG de verdad (motor sin RGB24 cuyos cuadros se convierten en imagen de editor).
    jpeg: std::sync::atomic::AtomicBool,
}

/// Capturador 2D que, una vez, escribe el proyecto en plena etapa, como haría otro proceso.
#[derive(Default)]
struct Intruder {
    inner: FakeCapturer,
    target: Mutex<Option<(Arc<MemoryRepository>, ProjectId)>>,
}

#[async_trait]
impl SceneCapturer for Intruder {
    async fn capture(
        &self,
        req: CaptureRequest,
        cancel: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError> {
        let target = self.target.lock().unwrap().take();
        if let Some((repo, id)) = target {
            let mut p = ProjectRepository::get(&*repo, &id).await?;
            p.nombre = "Renombrado mientras corría".into();
            repo.save(&p, p.version).await?;
        }
        self.inner.capture(req, cancel).await
    }
    fn version(&self) -> String {
        SceneCapturer::version(&self.inner)
    }
}

/// Tubería del motor simulado.
struct Pipe {
    left: usize,
    mode: u8,
}

#[async_trait]
impl RawFrames for Pipe {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, FerimentyError> {
        #[cfg(unix)]
        if self.mode == HANG {
            std::future::pending::<()>().await;
        }
        let n = buf.len().min(self.left);
        buf[..n].fill(0);
        self.left -= n;
        Ok(n)
    }
    async fn finish(&mut self) -> Result<(), FerimentyError> {
        if self.mode == FAIL {
            return Err(FerimentyError::Internal("el motor falló".into()));
        }
        Ok(())
    }
    async fn abort(&mut self) {}
}

impl Engine {
    fn take(&self) -> Vec<Value> {
        std::mem::take(&mut *self.rendered.lock().unwrap())
    }
}

#[async_trait]
impl MotionCapturer for Engine {
    fn supports_3d(&self) -> bool {
        self.mode.load(Ordering::SeqCst) != NO_ENGINE
    }
    async fn check_scene_3d(&self, data: &str) -> Result<(), FerimentyError> {
        if data.contains("RECHAZADA") {
            return Err(FerimentyError::External {
                service: "ferimenty-3d".into(),
                message: "documento imposible".into(),
                retryable: false,
            });
        }
        Ok(())
    }
    async fn reads_rgb24(&self) -> bool {
        self.rgb.load(Ordering::SeqCst)
    }
    async fn open_poster_rgb24(
        &self,
        req: &MotionRequest,
    ) -> Result<Option<Box<dyn RawFrames>>, FerimentyError> {
        if !self.poster.load(Ordering::SeqCst) {
            return Ok(None);
        }
        assert_eq!(req.frames, 3);
        Ok(Some(Box::new(Pipe {
            left: (req.width * req.height * 3) as usize,
            mode: self.mode.load(Ordering::SeqCst),
        })))
    }
    async fn open_rgb24(&self, req: MotionRequest) -> Result<Box<dyn RawFrames>, FerimentyError> {
        self.opened
            .lock()
            .unwrap()
            .push(serde_json::from_str(req.scene_3d.as_deref().unwrap()).unwrap());
        let mode = self.mode.load(Ordering::SeqCst);
        let bytes = (req.width * req.height * 3 * req.frames) as usize;
        Ok(Box::new(Pipe {
            left: if mode == FAIL { bytes / 2 } else { bytes },
            mode,
        }))
    }
    async fn capture_frames(
        &self,
        mut req: MotionRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<MotionResult, FerimentyError> {
        if let Some(data) = req.scene_3d.take() {
            match self.mode.load(Ordering::SeqCst) {
                FAIL => return Err(FerimentyError::Internal("el motor falló".into())),
                CANCEL => {
                    cancel.cancel();
                    return Err(FerimentyError::Cancelled);
                }
                SLOW => tokio::time::sleep(std::time::Duration::from_millis(400)).await,
                _ => {}
            }
            self.rendered
                .lock()
                .unwrap()
                .push(serde_json::from_str(&data).unwrap());
            // The fake capture emits distinct frames only with its animation marker.
            req.html = if data.contains("\"performance\"") {
                format!("{data} __setTime")
            } else {
                data
            };
        }
        let (dir, count) = (req.out_dir.clone(), req.frames);
        let result = self.inner.capture_frames(req, progress, cancel).await?;
        if self.jpeg.load(Ordering::SeqCst) {
            for n in 1..=count {
                image::RgbImage::from_pixel(32, 56, image::Rgb([(n % 200) as u8, 90, 140]))
                    .save(dir.join(format!("f{n:05}.jpg")))
                    .unwrap();
            }
        }
        Ok(result)
    }
    async fn sheet_3d(&self, _request: &str) -> Result<(Vec<u8>, Vec<String>), FerimentyError> {
        Ok((b"hoja".to_vec(), vec!["cara tapada".into()]))
    }
    fn motion_version(&self) -> String {
        "test-3d".into()
    }
}

struct NoBrowser;
#[async_trait]
impl BrowserOpener for NoBrowser {
    async fn open(&self, _: &str) -> bool {
        false
    }
}

struct Studio {
    app: App,
    engine: Arc<Engine>,
    repo: Arc<MemoryRepository>,
    artifacts: Arc<MemoryArtifactStore>,
    intruder: Arc<Intruder>,
    account: Option<AccountHandle>,
    /// Hora de la cuenta: el cupo gratis es de un video al día.
    now: Arc<std::sync::atomic::AtomicI64>,
    gate: Arc<SemaphoreGate>,
    /// Si el turno estaba libre justo antes de abrir cada toma por tubería.
    free: Arc<Mutex<Vec<bool>>>,
    _data: tempfile::TempDir,
}

fn studio(with_quota: bool) -> Studio {
    studio_on(
        with_quota,
        Arc::new(FakeAssembler::new()),
        Arc::new(SemaphoreGate::new(1)),
    )
}

fn studio_on(
    with_quota: bool,
    assembler: Arc<dyn VideoAssembler>,
    gate: Arc<SemaphoreGate>,
) -> Studio {
    let data = tempfile::tempdir().unwrap();
    let clock = Arc::new(FixedClock::default());
    let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
    let artifacts = Arc::new(MemoryArtifactStore::new());
    let engine = Arc::new(Engine::default());
    let intruder = Arc::new(Intruder::default());
    let app = App::new(
        AppDeps {
            llm: Arc::new(FakeLlm::new()),
            tts: Arc::new(FakeTts::new()),
            aligner: Arc::new(FakeAligner),
            capturer: intruder.clone(),
            vision: None,
            illustrator: None,
            motion: engine.clone(),
            assembler,
            repo: repo.clone(),
            jobs: repo.clone(),
            events: repo.clone(),
            artifacts: artifacts.clone(),
            clock,
            ids: Arc::new(SequentialIdGen::new("p")),
            gate: gate.clone(),
        },
        AppConfig::default(),
    );
    let now = Arc::new(std::sync::atomic::AtomicI64::new(1_795_176_000));
    let time = now.clone();
    let account = with_quota.then(|| {
        let service = AccountService::new(
            AccountSettings {
                origin: "https://ferimenty.com".into(),
                enabled: false,
                trust: Default::default(),
                root: None,
                keys_ready: false,
                build_id: "test".into(),
                auto_poll: false,
            },
            data.path(),
            Arc::new(FnClock(Arc::new(move || time.load(Ordering::SeqCst)))),
            Arc::new(NoBrowser),
            Arc::new(|| false),
        )
        .unwrap();
        AccountHandle(service)
    });
    if let Some(a) = &account {
        app.set_video_quota(Arc::new(a.clone()));
    }
    Studio {
        app,
        engine,
        repo,
        artifacts,
        intruder,
        account,
        now,
        gate,
        free: Arc::default(),
        _data: data,
    }
}

impl Studio {
    async fn finish(&self, job: Result<JobId, FerimentyError>) -> Job {
        self.app.wait_job(&job.unwrap()).await.unwrap()
    }
    async fn stage(&self, id: &ProjectId, stage: Stage) {
        let job = self.finish(self.app.run_stage(id, stage).await).await;
        assert_eq!(
            job.status,
            JobStatus::Succeeded,
            "{stage:?} {:?}",
            job.error
        );
    }
    async fn assemble(&self, id: &ProjectId) -> Job {
        self.finish(self.app.run_stage(id, Stage::Assemble).await)
            .await
    }
    /// Proyecto animado de dos personajes, con voz y escenas 2D.
    async fn project(&self, engine: RenderEngine) -> ProjectId {
        self.project_sized(engine, None).await
    }
    async fn project_sized(&self, engine: RenderEngine, size: Option<(u32, u32)>) -> ProjectId {
        let mut req = CreateProject {
            nombre: "Prueba".into(),
            prompt_inicial: "Una idea sobre hábitos pequeños".into(),
            duracion_objetivo_seg: 30.0,
            ajustes: Default::default(),
        };
        req.ajustes.nodos_objetivo = 8;
        req.ajustes.scene_authoring = ferimenty_domain::SceneAuthoring::Single;
        req.ajustes.render_engine = engine;
        req.ajustes.estilo.resolucion =
            size.map(|(ancho, alto)| ferimenty_domain::FrameSize { ancho, alto });
        let id = self.app.create(req).await.unwrap().id;
        self.stage(&id, Stage::Script).await;
        let script = self.app.get(&id).await.unwrap().guion;
        self.app
            .approve_script(&id, script.versiones.last().unwrap().version)
            .await
            .unwrap();
        for stage in [Stage::Segment, Stage::Voice, Stage::Scenes] {
            self.stage(&id, stage).await;
        }
        let mut p = self.app.get(&id).await.unwrap();
        p.personajes = serde_json::from_value(json!([
            {"nombre":"max","descripcion":"robot","symbol_id":"a"},
            {"nombre":"lia","descripcion":"gata","symbol_id":"b"}
        ]))
        .unwrap();
        self.repo.save(&p, p.version).await.unwrap();
        id
    }
    async fn used(&self) -> u32 {
        self.account.as_ref().unwrap().quota_3d(None).await.used
    }
    async fn first_beat(&self, id: &ProjectId) -> BeatId {
        self.app.get(id).await.unwrap().beats[0].id.clone()
    }
    async fn warnings(&self, id: &ProjectId) -> Vec<String> {
        self.app
            .event_bus()
            .since(id, 0)
            .await
            .unwrap()
            .into_iter()
            .filter_map(|e| match e.kind {
                EventKind::Warning { code, .. } => Some(code),
                _ => None,
            })
            .collect()
    }
    async fn renders(&self, id: &ProjectId) -> usize {
        self.artifacts.list_renders(id).await.unwrap().len()
    }
}

fn design() -> Value {
    let studio: Value = serde_json::from_str(include_str!(
        "../../../tools/ferimenty-3d/examples/studio.json"
    ))
    .unwrap();
    studio["design"].clone()
}

fn garden() -> Value {
    json!({"v":2,"nodes":[{"id":"a","shape":"ball","color":"#ff8800","size":[1,1,1]}],"shots":[{}]})
}

fn code(e: FerimentyError) -> String {
    match e {
        FerimentyError::Validation(r) => r.errors[0].code.clone(),
        other => other.to_string(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_free_3d_video_a_day_counted_on_assembly() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let b = s.project(RenderEngine::AnimatedHtml).await;
    for dry_run in [true, false] {
        let report = s
            .app
            .submit_story_3d(&a, Some(design()), None, dry_run)
            .await
            .unwrap();
        assert_eq!(report["ok"], true);
    }
    let beat = s.first_beat(&a).await;
    // Restos de vistas previas: se borran los viejos propios, nada más.
    #[cfg(unix)]
    let leftovers = {
        let root = s.artifacts.resolve(&a, "work/preview3d").await.unwrap();
        let dirs = [
            ("vieja", "f00001.jpg"),
            ("ajena", "nota.txt"),
            ("reciente", "f00001.jpg"),
        ];
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        for (name, file) in dirs {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(file), b"x").unwrap();
            if name != "reciente" {
                std::fs::File::open(&dir)
                    .unwrap()
                    .set_modified(old)
                    .unwrap();
            }
        }
        root
    };
    let preview = s.app.preview_scene_3d(&a, &beat, 320).await.unwrap();
    assert_eq!(preview.frames.len(), 3);
    #[cfg(unix)]
    {
        assert!(!leftovers.join("vieja").exists());
        assert!(leftovers.join("ajena").exists() && leftovers.join("reciente").exists());
    }
    assert_eq!(s.used().await, 0, "entregar y previsualizar no consumen");
    s.engine.take();

    let job = s.assemble(&a).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let rendered = s.engine.take();
    let beats = s.app.get(&a).await.unwrap().beats.len();
    assert_eq!(rendered.len(), beats);
    for (i, doc) in rendered.iter().enumerate() {
        assert_eq!((&doc["v"], &doc["shot"]), (&json!(3), &json!(i)));
        assert_eq!(doc["design"], design());
        assert_eq!(doc["cast"], json!(["max", "lia"]));
    }
    assert_eq!(s.used().await, 1);
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.used().await, 1, "el mismo proyecto no cuenta doble");

    // Cupo agotado: la entrega se guarda con aviso; el ensamblado se detiene antes de renderizar.
    let report = s
        .app
        .submit_story_3d(&b, Some(design()), None, false)
        .await
        .unwrap();
    assert!(
        report["warnings"].to_string().contains("ya se usó"),
        "{report}"
    );
    s.engine.take();
    let captured = s.engine.inner.motion_calls();
    let job = s.assemble(&b).await;
    assert_eq!(job.status, JobStatus::Failed);
    let error = format!("{:?}", job.error);
    assert!(
        error.contains("video 3D gratis") && error.contains("use_3d=false"),
        "{error}"
    );
    assert_eq!(s.engine.inner.motion_calls(), captured);
    assert_eq!(s.renders(&b).await, 0);

    let job = s.finish(s.app.assemble_2d(&b).await).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    assert!(s.engine.take().is_empty());
    assert_eq!(s.renders(&b).await, 1);
    assert_eq!(s.app.scenes_3d(&b).await.unwrap().len(), beats);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hand_copied_file_is_subject_to_the_same_quota() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let b = s.project(RenderEngine::AnimatedHtml).await;
    for id in [&a, &b] {
        let beat = s.first_beat(id).await;
        s.artifacts
            .put_bytes(
                id,
                &format!("assets/3d/{beat}.json"),
                garden().to_string().as_bytes(),
            )
            .await
            .unwrap();
    }
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.assemble(&b).await.status, JobStatus::Failed);
    assert_eq!(s.used().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_2d_video_never_touches_the_3d_quota() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.used().await, 0);
    assert!(s.engine.take().is_empty());
    assert!(!s.warnings(&a).await.iter().any(|c| c.starts_with("3d_")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_and_cancelled_renders_give_the_slot_back() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&a).await;
    s.app
        .submit_scene_3d(&a, &beat, Some(garden()), None, false)
        .await
        .unwrap();
    s.engine.mode.store(FAIL, Ordering::SeqCst);
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.used().await, 0, "sin ningún clip 3D no hay video 3D");
    s.engine.mode.store(CANCEL, Ordering::SeqCst);
    assert_eq!(s.assemble(&a).await.status, JobStatus::Canceled);
    assert_eq!(s.used().await, 0);
    s.engine.mode.store(OK, Ordering::SeqCst);
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.used().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stale_deliveries_are_reported_and_never_used() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&a).await;
    s.app
        .submit_story_3d(&a, Some(design()), None, false)
        .await
        .unwrap();
    s.app
        .submit_scene_3d(&a, &beat, Some(garden()), None, false)
        .await
        .unwrap();
    let text = format!(
        "{} Y algo más.",
        s.app.get(&a).await.unwrap().beats[0].texto_narracion
    );
    let outcome = s
        .app
        .edit_narration(
            &a,
            &beat,
            NarrationEdit {
                texto: text,
                regenerar_voz: true,
                regenerar_imagen: true,
            },
        )
        .await
        .unwrap();
    s.finish(Ok(outcome.job_id.unwrap())).await;
    let marks = s.app.scenes_3d(&a).await.unwrap();
    assert!(marks.values().all(|m| m["stale"] == true), "{marks:?}");
    assert_eq!(
        code(s.app.preview_scene_3d(&a, &beat, 320).await.err().unwrap()),
        "3d_no_scene"
    );
    s.engine.take();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert!(s.engine.take().is_empty());
    assert_eq!(s.used().await, 0);
    assert!(s.warnings(&a).await.contains(&"3d_stale".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deliveries_are_validated_and_changes_require_reassembly() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&a).await;
    let scene = |doc: Value| s.app.submit_scene_3d(&a, &beat, Some(doc), None, false);
    assert_eq!(code(scene(json!({"v":3})).await.unwrap_err()), "3d_invalid");
    let mut bad = garden();
    bad["nodes"][0]["id"] = json!("RECHAZADA");
    assert_eq!(code(scene(bad).await.unwrap_err()), "3d_invalid");
    let mut big = garden();
    big["nodes"][0]["id"] = json!("x".repeat(2 * 1024 * 1024));
    assert_eq!(code(scene(big.clone()).await.unwrap_err()), "3d_too_large");
    assert_eq!(
        code(
            s.app
                .submit_story_3d(&a, Some(big), None, false)
                .await
                .unwrap_err()
        ),
        "3d_too_large"
    );
    assert_eq!(
        code(
            s.app
                .submit_story_3d(&a, Some(json!({})), None, false)
                .await
                .unwrap_err()
        ),
        "3d_invalid"
    );
    for path in ["../../x", "/etc/passwd", "b01/../../x"] {
        let result = s
            .app
            .submit_scene_3d(&a, &BeatId::new(path), Some(garden()), None, false)
            .await;
        assert!(matches!(result, Err(FerimentyError::NotFound(_))), "{path}");
    }
    assert!(matches!(
        s.app
            .submit_scene_3d(&a, &beat, Some(garden()), Some(9999), false)
            .await,
        Err(FerimentyError::Conflict { .. })
    ));
    assert!(s.app.scenes_3d(&a).await.unwrap().is_empty());

    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    let report = scene(garden()).await.unwrap();
    assert_eq!(report["reassemble_needed"], true);
    let status = s.app.status(&a).await.unwrap();
    assert!(
        status
            .etapas
            .iter()
            .any(|e| e.etapa == Stage::Assemble && e.obsoleta)
    );
    s.engine.take();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.engine.take()[0]["nodes"][0]["color"], "#ff8800");
    let mut other = garden();
    other["nodes"][0]["color"] = json!("#112233");
    scene(other).await.unwrap();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.engine.take()[0]["nodes"][0]["color"], "#112233");
    s.app
        .submit_scene_3d(&a, &beat, None, None, false)
        .await
        .unwrap();
    assert!(s.app.scenes_3d(&a).await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_engine_quota_or_animation_there_is_no_3d_and_nothing_is_lost() {
    let s = studio(false);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&a).await;
    assert_eq!(
        s.app.scene3d_availability().await["reason"],
        "sin_cuota_configurada"
    );
    let submit = || {
        s.app
            .submit_scene_3d(&a, &beat, Some(garden()), None, false)
    };
    assert_eq!(code(submit().await.unwrap_err()), "3d_unavailable");
    s.artifacts
        .put_bytes(
            &a,
            &format!("assets/3d/{beat}.json"),
            garden().to_string().as_bytes(),
        )
        .await
        .unwrap();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert!(s.engine.take().is_empty(), "sin puerto de cuota no hay 3D");
    assert!(s.warnings(&a).await.contains(&"3d_unavailable".to_string()));

    let s = studio(true);
    let still = s.project(RenderEngine::StaticPng).await;
    let beat = s.first_beat(&still).await;
    let result = s
        .app
        .submit_scene_3d(&still, &beat, Some(garden()), None, false)
        .await;
    assert_eq!(code(result.unwrap_err()), "3d_needs_animated");
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&a).await;
    s.app
        .submit_scene_3d(&a, &beat, Some(garden()), None, false)
        .await
        .unwrap();
    s.engine.mode.store(NO_ENGINE, Ordering::SeqCst);
    assert_eq!(s.app.scene3d_availability().await["reason"], "sin_motor");
    let result = s
        .app
        .submit_scene_3d(&a, &beat, Some(garden()), None, false)
        .await;
    assert_eq!(code(result.unwrap_err()), "3d_engine_missing");
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert!(
        s.warnings(&a)
            .await
            .contains(&"3d_engine_missing".to_string())
    );
    assert_eq!(s.used().await, 0);
    assert_eq!(s.app.scenes_3d(&a).await.unwrap().len(), 1);
}

/// El reparto de relleno que deja `define_beats` no se dice en la narración: mandan los nombres de
/// la memoria entregada por la IA externa.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cast_named_in_the_approved_memory_drives_the_story() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let mut p = s.app.get(&a).await.unwrap();
    for (c, id) in p.personajes.iter_mut().zip(["cuerpo", "defensa"]) {
        c.nombre = id.into();
        c.symbol_id = id.into();
    }
    let version = p.guion.version_aprobada.unwrap();
    let target = p.guion.versiones.iter_mut().find(|v| v.version == version);
    target.unwrap().continuity = Some(
        serde_json::from_value(json!({
            "protagonist": {"name": "Marta"},
            "characters": [{"name": "Tomás"}],
            "meta": {"text_sha256": "x", "depth": "estandar", "extractor": "external_ai",
                     "architecture": "B", "created_at": "2026-01-01T00:00:00Z"}
        }))
        .unwrap(),
    );
    s.repo.save(&p, p.version).await.unwrap();
    s.app
        .submit_story_3d(&a, Some(design()), None, false)
        .await
        .unwrap();
    s.engine.take();
    let job = s.assemble(&a).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let shot = s.engine.take().remove(0);
    assert_eq!(shot["cast"], json!(["marta", "tomás"]));
    // La dirección genérica de la escena 2D no sustituye a la narración.
    assert!(shot.get("actions").is_none(), "{shot}");
}

/// Motor real, Chromium y ffmpeg reales; guion y voz simulados. Deja un MP4 horizontal y otro vertical en
/// `pruebas/3d-integracion/`.
/// `FERIMENTY_3D_BIN=<motor> cargo test -p ferimenty --test scene3d end_to_end -- --ignored`
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere FERIMENTY_3D_BIN, Chromium y ffmpeg"]
async fn end_to_end_real_engine_horizontal_and_vertical() {
    use ferimenty_adapter_sqlite::SqliteRepository;
    use ferimenty_domain::Aspect;

    assert!(std::env::var_os("FERIMENTY_3D_BIN").is_some());
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/3d-rgb");
    std::fs::create_dir_all(&out).unwrap();
    let lines = [
        "max saluda a lia.",
        "max entrega la pelota a lia.",
        "lia salta de alegría.",
    ];
    for (name, aspect) in [
        ("horizontal", Aspect::Horizontal),
        ("vertical", Aspect::Vertical),
    ] {
        // Una carpeta por video: cada instalación tiene su cupo gratis.
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = ferimenty::compose::load_profile("media").unwrap();
        cfg.resources.host_lock = None;
        cfg.delivery.dir = Some("off".into());
        cfg.cloud.enabled = Some(false);
        let app = ferimenty::compose::build(&cfg, Some(dir.path()))
            .unwrap()
            .app;
        let mut req = CreateProject {
            nombre: format!("3D {name}"),
            prompt_inicial: "Max y Lia juegan con una pelota".into(),
            duracion_objetivo_seg: 10.0,
            ajustes: Default::default(),
        };
        req.ajustes.nodos_objetivo = 3;
        req.ajustes.scene_authoring = ferimenty_domain::SceneAuthoring::Single;
        req.ajustes.render_engine = RenderEngine::AnimatedHtml;
        req.ajustes.estilo.aspecto = aspect;
        let id = app.create(req).await.unwrap().id;
        let done = async |job: JobId| {
            let job = app.wait_job(&job).await.unwrap();
            assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
            job
        };
        done(app.run_stage(&id, Stage::Script).await.unwrap()).await;
        let script = app.get(&id).await.unwrap().guion;
        app.approve_script(&id, script.versiones.last().unwrap().version)
            .await
            .unwrap();
        done(app.run_stage(&id, Stage::Segment).await.unwrap()).await;

        let repo = SqliteRepository::open(
            dir.path().join("ferimenty.db"),
            Arc::new(ferimenty::compose::SystemClock),
        )
        .unwrap();
        let mut p = app.get(&id).await.unwrap();
        p.personajes = serde_json::from_value(json!([
            {"nombre":"max","descripcion":"robot turquesa","symbol_id":"a"},
            {"nombre":"lia","descripcion":"gata naranja","symbol_id":"b"}
        ]))
        .unwrap();
        p.beats.truncate(lines.len());
        assert_eq!(p.beats.len(), lines.len());
        for (beat, line) in p.beats.iter_mut().zip(lines) {
            beat.texto_narracion = line.into();
            beat.personajes_presentes = vec!["max".into(), "lia".into()];
        }
        repo.save(&p, p.version).await.unwrap();
        done(app.run_stage(&id, Stage::Voice).await.unwrap()).await;
        done(app.run_stage(&id, Stage::Scenes).await.unwrap()).await;

        let mut design = design();
        design["sets"][1]["from"] = json!(2);
        let story = json!({"v":3,"cast":["max","lia"],"beats":lines});
        design["cinema"] = ferimenty_scene::compact_3d::plan(&story, &design);
        app.submit_story_3d(&id, Some(design), None, false)
            .await
            .unwrap();
        let beat = app.get(&id).await.unwrap().beats[1].id.clone();
        let preview = app.preview_scene_3d(&id, &beat, 480).await.unwrap();
        assert_eq!(preview.frames.len(), 3);
        assert_ne!(preview.frames[0], preview.frames[2]);

        let job = done(app.run_stage(&id, Stage::Assemble).await.unwrap()).await;
        let video = job.result.unwrap()["video"].as_str().unwrap().to_owned();
        let source = dir
            .path()
            .join("proyectos")
            .join(id.to_string())
            .join(video);
        let rgb = out.join(format!("{name}-rgb.mp4"));
        std::fs::copy(&source, &rgb).unwrap();
        let codes: Vec<_> = app
            .event_bus()
            .since(&id, 0)
            .await
            .unwrap()
            .into_iter()
            .filter_map(|e| match e.kind {
                EventKind::Warning { code, message, .. } => Some(format!("{code}: {message}")),
                _ => None,
            })
            .collect();
        println!("{name} avisos: {codes:?}");
        assert!(
            !codes
                .iter()
                .any(|c| c.starts_with("3d_") || c.starts_with("motion_failed"))
        );
        assert_eq!(app.scene3d_availability().await["used_today"], 1);

        // El mismo proyecto por la vía JPEG: mismos cuadros, duración y sonido.
        cfg.capture.frames_3d = Some("jpeg".into());
        let other = ferimenty::compose::build(&cfg, Some(dir.path()))
            .unwrap()
            .app;
        let job = other.run_stage(&id, Stage::Assemble).await.unwrap();
        let job = other.wait_job(&job).await.unwrap();
        assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
        let video = job.result.unwrap()["video"].as_str().unwrap().to_owned();
        let source = dir
            .path()
            .join("proyectos")
            .join(id.to_string())
            .join(video);
        // Claves distintas: tres clips por tubería y tres desde JPEG.
        let clips = dir
            .path()
            .join("proyectos")
            .join(id.to_string())
            .join("renders/.clips");
        assert_eq!(std::fs::read_dir(clips).unwrap().count(), 6, "{name}");
        let jpeg = out.join(format!("{name}-jpeg.mp4"));
        std::fs::copy(&source, &jpeg).unwrap();
        assert_eq!(
            decoded(&rgb, "0:v"),
            decoded(&jpeg, "0:v"),
            "{name}: cuadros"
        );
        let (a, b) = (decoded(&rgb, "0:a"), decoded(&jpeg, "0:a"));
        assert_eq!(a, b, "{name}: audio");
        assert_eq!(audio_md5(&rgb), audio_md5(&jpeg), "{name}: muestras");
        println!("{name}: {} cuadros", decoded(&rgb, "0:v").0);
    }
}

fn ffmpeg_stdout(file: &std::path::Path, map: &str, format: &str) -> String {
    let out = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-xerror", "-i"])
        .arg(file)
        .args(["-map", map, "-f", format, "-"])
        .output()
        .unwrap();
    assert!(
        out.status.success() && out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Cuadros (o paquetes de audio) decodificados y la marca de tiempo del último.
fn decoded(file: &std::path::Path, map: &str) -> (usize, String) {
    let text = ffmpeg_stdout(file, map, "framecrc");
    let lines: Vec<_> = text.lines().filter(|l| !l.starts_with('#')).collect();
    let last = lines.last().unwrap().split(',').nth(2).unwrap().trim();
    (lines.len(), last.to_owned())
}

fn audio_md5(file: &std::path::Path) -> String {
    ffmpeg_stdout(file, "0:a", "md5")
}

// ---------- Elección 2D / 3D guardada en el proyecto ----------

impl Studio {
    /// Cambia la elección guardada (la IA de pago es obligatoria para 3D).
    async fn choose(&self, id: &ProjectId, animation: Option<Animation>) {
        let mut p = self.app.get(id).await.unwrap();
        p.ajustes.animacion = animation;
        p.ajustes.ia.mode = AiMode::Optimizado;
        self.repo.save(&p, p.version).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_saved_before_the_choice_behaves_as_before() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    let mut p = s.app.get(&a).await.unwrap();
    p.ajustes.animacion = None;
    let saved = serde_json::to_value(&p.ajustes).unwrap();
    assert!(saved.get("animacion").is_none());
    let old: ProjectSettings = serde_json::from_value(saved).unwrap();
    assert_eq!(old.animacion, None);
    // Con 3D entregado se usa; `use_3d` expreso tampoco exige nada nuevo.
    s.app
        .submit_story_3d(&a, Some(design()), None, false)
        .await
        .unwrap();
    s.engine.take();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert!(!s.engine.take().is_empty());
    assert_eq!(s.used().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_2d_choice_spends_no_quota_and_the_explicit_argument_wins() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    s.choose(&a, Some(Animation::Flat)).await;
    s.app
        .submit_story_3d(&a, Some(design()), None, false)
        .await
        .unwrap();
    s.engine.take();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert!(s.engine.take().is_empty());
    assert_eq!(s.used().await, 0);
    let job = s.finish(s.app.assemble_3d(&a).await).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    assert!(!s.engine.take().is_empty());
    assert_eq!(s.used().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_3d_project_without_scenes_is_not_assembled_in_2d() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    s.choose(&a, Some(Animation::ThreeD)).await;
    let refused = s.app.run_stage(&a, Stage::Assemble).await.unwrap_err();
    assert_eq!(code(refused), "3d_scenes_missing");
    s.engine.mode.store(NO_ENGINE, Ordering::SeqCst);
    let refused = s.app.run_stage(&a, Stage::Assemble).await.unwrap_err();
    assert_eq!(code(refused), "3d_engine_missing");
    s.engine.mode.store(OK, Ordering::SeqCst);
    assert_eq!(
        code(s.app.run_all(&a, true).await.unwrap_err()),
        "3d_scenes_missing"
    );
    // Una escena que el motor no puede usar: se detiene en el ensamblado con el mismo aviso.
    let beat = s.first_beat(&a).await;
    let mut doc = garden();
    doc["nodes"][0]["id"] = json!("RECHAZADA");
    s.artifacts
        .put_bytes(
            &a,
            &format!("assets/3d/{beat}.json"),
            doc.to_string().as_bytes(),
        )
        .await
        .unwrap();
    let job = s.assemble(&a).await;
    assert_eq!(job.status, JobStatus::Failed, "{:?}", job.error);
    assert!(format!("{:?}", job.error).contains("ninguna escena pudo usar 3D"));
    assert_eq!(s.renders(&a).await, 0);
    assert_eq!(s.used().await, 0);
    // Con 2D expreso sí sale, sin gastar cupo.
    let job = s.finish(s.app.assemble_2d(&a).await).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    assert_eq!(s.used().await, 0);
    // Una sola escena 3D: se ensambla y avisa de las que salen en 2D.
    let beat = s.first_beat(&a).await;
    s.app
        .submit_scene_3d(&a, &beat, Some(garden()), None, false)
        .await
        .unwrap();
    s.engine.take();
    assert_eq!(s.assemble(&a).await.status, JobStatus::Succeeded);
    assert_eq!(s.engine.take().len(), 1);
    assert!(s.warnings(&a).await.contains(&"3d_partial".to_string()));
    assert_eq!(s.used().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_3d_choice_with_only_local_ai_is_rejected() {
    let s = studio(true);
    let mut request = CreateProject {
        nombre: "3D local".into(),
        prompt_inicial: "Una idea".into(),
        duracion_objetivo_seg: 30.0,
        ajustes: Default::default(),
    };
    request.ajustes.render_engine = RenderEngine::AnimatedHtml;
    request.ajustes.animacion = Some(Animation::ThreeD);
    assert_eq!(
        code(s.app.create(request.clone()).await.unwrap_err()),
        "3d_needs_paid_ai"
    );
    request.ajustes.ia.mode = AiMode::Optimizado;
    request.ajustes.render_engine = RenderEngine::StaticPng;
    assert_eq!(
        code(s.app.create(request.clone()).await.unwrap_err()),
        "3d_needs_animated"
    );
    request.ajustes.render_engine = RenderEngine::AnimatedHtml;
    request.ajustes.ia.third_party_consent = true;
    request.ajustes.ia.provider = Some("Claude".into());
    request.ajustes.ia.route = Some(ferimenty_domain::ExternalRoute::Mcp);
    let id = s.app.create(request).await.unwrap().id;
    let p = s.app.get(&id).await.unwrap();
    let mut local = p.ajustes.clone();
    local.ia.mode = AiMode::Hibrido;
    // Un cliente que no manda el campo conserva la elección, y la combinación se rechaza igual.
    local.animacion = None;
    let patch = ProjectPatch {
        ajustes: Some(local),
        ..Default::default()
    };
    assert_eq!(
        code(s.app.update(&id, patch, None).await.unwrap_err()),
        "3d_needs_paid_ai"
    );
}

/// Cliente MCP mínimo sobre un canal en memoria.
struct Mcp {
    lines: tokio::io::Lines<tokio::io::BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>>,
    out: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    next: u32,
}

impl Mcp {
    async fn start(s: &Studio) -> Self {
        use rmcp::ServiceExt;
        use tokio::io::AsyncBufReadExt;
        let server = ferimenty_adapter_mcp::McpServer::new(
            Arc::new(s.app.clone()),
            s.artifacts.clone(),
            s._data.path().to_path_buf(),
        );
        let (client, transport) = tokio::io::duplex(1 << 22);
        tokio::spawn(async move {
            let (r, w) = tokio::io::split(transport);
            if let Ok(running) = server.serve((r, w)).await {
                let _ = running.waiting().await;
            }
        });
        let (r, out) = tokio::io::split(client);
        let mut mcp = Self {
            lines: tokio::io::BufReader::new(r).lines(),
            out,
            next: 0,
        };
        mcp.request(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"prueba","version":"1"}}),
        )
        .await;
        mcp.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await;
        mcp
    }
    async fn send(&mut self, message: Value) {
        use tokio::io::AsyncWriteExt;
        self.out
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }
    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await;
        loop {
            let line = self.lines.next_line().await.unwrap().expect("servidor MCP");
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == id {
                assert!(reply.get("error").is_none(), "{reply}");
                return reply["result"].clone();
            }
        }
    }
    async fn tool(&mut self, name: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name":name,"arguments":args}))
            .await["structuredContent"]
            .clone()
    }
}

const ASKED: [&str; 8] = [
    "topic",
    "duration",
    "aspect",
    "voice",
    "style",
    "scenes",
    "subtitles",
    "ai_mode",
];

fn animation_question(options: &Value) -> Option<String> {
    options["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"] == "animation")
        .map(|q| q["ask"].as_str().unwrap().to_owned())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_2d_or_3d_question_is_required_only_when_3d_exists() {
    let s = studio(true);
    let mut mcp = Mcp::start(&s).await;
    let args = json!({"title":"Robot","target_seconds":30,"aspect":"16:9",
        "decisions":"confirmed_by_user","asked":ASKED});
    let options = mcp
        .tool("get_video_options", json!({"idea":"un robot"}))
        .await;
    let ask = animation_question(&options).unwrap_or_else(|| panic!("{options}"));
    assert!(
        ask.contains("¿Animación en 2D o en 3D?")
            && ask.contains("1 video 3D por día")
            && ask.contains("IA de pago"),
        "{ask}"
    );
    let refused = mcp.tool("create_project", args.clone()).await;
    assert!(refused.to_string().contains("animation"), "{refused}");
    s.engine.mode.store(NO_ENGINE, Ordering::SeqCst);
    let options = mcp
        .tool("get_video_options", json!({"idea":"un robot"}))
        .await;
    assert_eq!(animation_question(&options), None);
    let created = mcp.tool("create_project", args).await;
    assert!(created["project_id"].is_string(), "{created}");
    assert!(created["settings"]["animation"].is_null());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_and_mcp_save_the_same_choice() {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, header};
    use tower::ServiceExt;

    let s = studio(true);
    let app = Arc::new(s.app.clone());
    let data = s._data.path().to_path_buf();
    let state = ferimenty_adapter_http::HttpState {
        account: Arc::new(s.account.clone().unwrap()),
        projects: app.clone(),
        pipeline: app.clone(),
        scenes: app.clone(),
        catalog: app.clone(),
        events: app.clone(),
        artifacts: s.artifacts.clone(),
        environment: Arc::new(ferimenty::environment::HostEnvironment),
        illustration: app.clone(),
        first_run: Arc::new(ferimenty::arranque::FirstRunService::new(
            &data,
            Arc::new(ferimenty::arranque::RealHost {
                profile: "fake".into(),
                data_dir: data.clone(),
            }),
        )),
    };
    let router = ferimenty_adapter_http::router(state, &data);
    let call = async |method: &str, uri: String, body: String| -> Value {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "127.0.0.1:8787")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        serde_json::from_slice(&to_bytes(response.into_body(), 1 << 20).await.unwrap()).unwrap()
    };
    let ai =
        json!({"mode":"optimizado","route":"mcp","provider":"Claude","third_party_consent":true});
    let mut settings = serde_json::to_value(ProjectSettings::default()).unwrap();
    settings["render_engine"] = json!("animated_html");
    settings["animacion"] = json!("3d");
    settings["ia"] = ai;
    let body = json!({"nombre":"Web","prompt_inicial":"un robot","duracion_objetivo_seg":30,"ajustes":settings});
    let created = call("POST", "/api/proyectos".into(), body.to_string()).await;
    let web = ProjectId::new(
        created["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{created}")),
    );

    let mut mcp = Mcp::start(&s).await;
    let mut asked = ASKED.to_vec();
    asked.push("animation");
    let created = mcp
        .tool(
            "create_project",
            json!({"title":"MCP","target_seconds":30,"aspect":"16:9","ai_mode":"optimizado",
                "animation":"3d","decisions":"confirmed_by_user","asked":asked}),
        )
        .await;
    assert_eq!(created["settings"]["animation"], "3d", "{created}");
    let id = ProjectId::new(created["project_id"].as_str().unwrap());

    let (a, b) = (
        s.app.get(&web).await.unwrap(),
        s.app.get(&id).await.unwrap(),
    );
    assert_eq!(a.ajustes.animacion, Some(Animation::ThreeD));
    assert_eq!(a.ajustes.animacion, b.ajustes.animacion);
    assert_eq!(a.ajustes.render_engine, b.ajustes.render_engine);
    let status = mcp
        .tool("get_project_status", json!({"project_id":id.to_string()}))
        .await;
    assert_eq!(status["animation"], "3d", "{status}");
    assert!(status["next_steps"].to_string().contains("submit_story_3d"));

    let general = call("GET", "/api/animacion-3d".into(), String::new()).await;
    assert_eq!(general["available"], true, "{general}");
    let own = call(
        "GET",
        format!("/api/proyectos/{web}/animacion-3d"),
        String::new(),
    )
    .await;
    assert_eq!(
        (&own["scenes"], &own["ready"]),
        (&json!(0), &json!(false)),
        "{own}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn performance_review_tracks_content_and_requires_motion() {
    let s = studio(true);
    let id = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&id).await;
    let mut doc = garden();
    doc["performance"] =
        json!([{"id":"Max","model":"student","color":"#E05432","keys":[[0,0,0,0,1],[1,0,0,0,1]]}]);
    // Que nada se mueva o que el reparto quede fuera de un plano es opinión: se avisa.
    let still = s
        .app
        .submit_scene_3d(&id, &beat, Some(doc.clone()), None, true)
        .await
        .unwrap();
    assert!(still["warnings"].to_string().contains("inmóviles"), "{still}");
    let mut away = doc.clone();
    away["shots"] = json!([{"camera":{"target":[40,0,0]}}]);
    let far = s
        .app
        .submit_scene_3d(&id, &beat, Some(away), None, true)
        .await
        .unwrap();
    assert!(far["warnings"].to_string().contains("Ningún personaje"), "{far}");
    doc["performance"][0]["keys"][1][1] = json!(1);
    s.app
        .submit_scene_3d(&id, &beat, Some(doc.clone()), None, false)
        .await
        .unwrap();
    let preview = s.app.preview_scene_3d(&id, &beat, 320).await.unwrap();
    assert_eq!(preview.frames.len(), 9);
    assert!(preview.report["review_token"].is_string());
    doc["reviewed"] = preview.report["review_token"].clone();
    let mut stale = doc.clone();
    stale["performance"][0]["keys"][1][1] = json!(2);
    let error = s
        .app
        .submit_scene_3d(&id, &beat, Some(stale), None, false)
        .await
        .unwrap_err();
    assert_eq!(code(error), "3d_review_stale");
    s.app
        .submit_scene_3d(&id, &beat, Some(doc), None, false)
        .await
        .unwrap();
    assert_eq!(s.used().await, 0);
    assert_eq!(s.assemble(&id).await.status, JobStatus::Succeeded);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn block_request_supplies_model_and_respects_2d() {
    let s = studio(true);
    let mut mcp = Mcp::start(&s).await;
    let options = mcp
        .tool(
            "get_video_options",
            json!({"idea":"Haz un video estilo ROBLOX"}),
        )
        .await;
    assert_eq!(options["proposal"]["animation"], "3d");
    assert_eq!(
        options["readiness"]["three_d"]["starter"]["track"]["model"],
        "classic"
    );
    for idea in [
        "historia de Roblox",
        "en 2D estilo Roblox",
        "sin estilo Roblox",
    ] {
        let other = mcp.tool("get_video_options", json!({"idea":idea})).await;
        assert_eq!(other["proposal"]["animation"], "2d");
    }
    let mut asked = ASKED.to_vec();
    asked.push("animation");
    let created=mcp.tool("create_project", json!({"title":"MCP","target_seconds":30,"aspect":"16:9","ai_mode":"optimizado",
        "animation":"3d","style_description":"Roblox clásico","decisions":"confirmed_by_user","asked":asked})).await;
    assert_eq!(
        created["settings"]["starter"]["track"]["model"], "classic",
        "{created}"
    );
    let tasks = mcp
        .tool(
            "get_illustration_tasks",
            json!({"project_id":created["project_id"]}),
        )
        .await;
    assert!(
        tasks["direction"]
            .as_str()
            .unwrap()
            .contains("submit_scene_3d")
    );
    assert!(tasks["shots"].is_array());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn expressive_actor_uses_only_its_dialogue_in_preview() {
    let s = studio(true);
    let id = s.project(RenderEngine::AnimatedHtml).await;
    let beat = s.first_beat(&id).await;
    let mut doc = garden();
    doc["performance"] = json!([{"model":"actor","id":"Max","dialogue":true,
        "keys":[[0,0,0,0,1],[1,1,0,0,1]]},{"model":"actor","id":"Lia","keys":[[0,1,0,0,1]]}]);
    for (label, speaks) in [("Max", true), ("Narrador", false), ("Lia", false)] {
        let mut project = s.app.get(&id).await.unwrap();
        project.ajustes.modo_voz = Some(ferimenty_domain::VoiceMode::Characters);
        project.beats[0].texto_narracion = format!("{label}: Una idea sobre hábitos pequeños.");
        s.repo.save(&project, project.version).await.unwrap();
        s.app
            .submit_scene_3d(&id, &beat, Some(doc.clone()), None, false)
            .await
            .unwrap();
        s.app.preview_scene_3d(&id, &beat, 320).await.unwrap();
        let rendered = s.engine.take();
        let tracks = &rendered.last().unwrap()["performance"];
        assert_eq!(tracks[0]["speech"]["curve"].is_array(), speaks, "{label}");
        assert!(tracks[1]["speech"].is_null());
        assert_eq!(tracks[0]["face"][0]["mood"], "calm");
    }
}

// ---------- RGB por tubería (FFmpeg falso) ----------

/// Cuenta con cupo, motor con `rgb24` y el ensamblador real sobre un FFmpeg de juguete.
#[cfg(unix)]
async fn piped() -> (Studio, ProjectId, tempfile::TempDir) {
    use std::os::unix::fs::PermissionsExt;
    let bin = tempfile::tempdir().unwrap();
    let script = |name: &str, body: &str| {
        let path = bin.path().join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let ffmpeg = script(
        "ffmpeg",
        r#"for last; do :; done
case "$*" in
*-filters*) echo " .. subtitles  V->V" ;;
*pipe:0*) exec cat > "$last" ;;
*concat*) d=$(dirname "$0"); : > "$d/concat"
  while [ -e "$d/hold" ]; do sleep 0.05; done
  echo x > "$last" ;;
*blackdetect*) ;;
*) echo x > "$last" ;;
esac"#,
    );
    let ffprobe = script(
        "ffprobe",
        r#"echo '{"streams":[{"codec_type":"video","width":270,"height":480},{"codec_type":"audio"}],"format":{"duration":"30"}}'"#,
    );
    let assembler =
        ferimenty_adapter_ffmpeg::FfmpegAssembler::new(ferimenty_adapter_ffmpeg::FfmpegConfig {
            ffmpeg: Some(ffmpeg),
            ffprobe: Some(ffprobe),
        })
        .unwrap();
    let gate = Arc::new(SemaphoreGate::new(1));
    let spy = Spy {
        inner: assembler,
        gate: gate.clone(),
        free: Arc::default(),
    };
    let free = spy.free.clone();
    let mut s = studio_on(true, Arc::new(spy), gate);
    s.free = free;
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s
        .project_sized(RenderEngine::AnimatedHtml, Some((270, 480)))
        .await;
    (s, id, bin)
}

#[cfg(unix)]
impl Studio {
    fn opened(&self) -> usize {
        std::mem::take(&mut *self.engine.opened.lock().unwrap()).len()
    }
    async fn clips(&self, id: &ProjectId) -> std::collections::BTreeSet<String> {
        let dir = self.artifacts.resolve(id, "renders/.clips").await.unwrap();
        std::fs::read_dir(dir)
            .map(|d| {
                d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rgb_shots_start_the_engine_only_on_cache_misses() {
    let (s, id, _bin) = piped().await;
    s.app
        .submit_story_3d(&id, Some(design()), None, false)
        .await
        .unwrap();
    let beats = s.app.get(&id).await.unwrap().beats.len();
    let ok = |job: Job| assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    ok(s.assemble(&id).await);
    assert_eq!((s.opened(), s.engine.take().len()), (beats, 0));
    assert_eq!(s.used().await, 1);
    // Entre tomas nadie puede colarse: el turno se conserva.
    let mut held = vec![false; beats];
    held[0] = true;
    assert_eq!(std::mem::take(&mut *s.free.lock().unwrap()), held);
    // Con todo en caché no se pide: otro trabajo puede tenerlo.
    let other = s.gate.try_acquire("otro").await.unwrap();
    ok(s.assemble(&id).await);
    drop(other);
    assert_eq!((s.opened(), s.engine.take().len()), (0, 0));
    let beat = s.first_beat(&id).await;
    s.app
        .submit_scene_3d(&id, &beat, Some(garden()), None, false)
        .await
        .unwrap();
    ok(s.assemble(&id).await);
    assert_eq!((s.opened(), s.engine.take().len()), (1, 0));
    assert_eq!(s.used().await, 1);

    // Un motor anterior vuelve a JPEG, con claves distintas.
    let piped = s.clips(&id).await;
    s.engine.rgb.store(false, Ordering::SeqCst);
    ok(s.assemble(&id).await);
    assert_eq!((s.opened(), s.engine.take().len()), (0, beats));
    let all = s.clips(&id).await;
    assert_eq!(all.len(), piped.len() + beats);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_2d_project_keeps_its_clip_keys_with_an_rgb_engine() {
    let (s, id, _bin) = piped().await;
    s.choose(&id, Some(Animation::Flat)).await;
    s.engine.rgb.store(false, Ordering::SeqCst);
    assert_eq!(s.assemble(&id).await.status, JobStatus::Succeeded);
    let before = s.clips(&id).await;
    assert!(!before.is_empty());
    s.engine.rgb.store(true, Ordering::SeqCst);
    assert_eq!(s.assemble(&id).await.status, JobStatus::Succeeded);
    assert_eq!(s.clips(&id).await, before);
    assert_eq!(s.opened(), 0);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_or_cancelled_pipe_is_visible_free_and_charged_once_on_retry() {
    let (s, id, _bin) = piped().await;
    s.app
        .submit_story_3d(&id, Some(design()), None, false)
        .await
        .unwrap();
    s.engine.mode.store(FAIL, Ordering::SeqCst);
    let job = s.assemble(&id).await;
    assert_eq!(job.status, JobStatus::Failed);
    assert!(format!("{:?}", job.error).contains("el motor falló"));
    drop(
        s.gate
            .try_acquire("otro")
            .await
            .expect("libre tras el error"),
    );
    assert_eq!((s.used().await, s.renders(&id).await), (0, 0));
    assert!(s.clips(&id).await.is_empty());

    s.engine.mode.store(HANG, Ordering::SeqCst);
    s.opened();
    let job = s.app.run_stage(&id, Stage::Assemble).await.unwrap();
    while s.engine.opened.lock().unwrap().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(s.gate.try_acquire("otro").await.is_err());
    s.app.cancel_job(&job).await.unwrap();
    assert_eq!(s.finish(Ok(job)).await.status, JobStatus::Canceled);
    drop(
        s.gate
            .try_acquire("otro")
            .await
            .expect("libre tras cancelar"),
    );
    assert_eq!((s.used().await, s.renders(&id).await), (0, 0));
    assert!(s.clips(&id).await.is_empty());

    s.engine.mode.store(OK, Ordering::SeqCst);
    for _ in 0..2 {
        assert_eq!(s.assemble(&id).await.status, JobStatus::Succeeded);
        assert_eq!(s.used().await, 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_required_3d_shot_is_never_replaced_by_a_still() {
    let s = studio(true);
    let a = s.project(RenderEngine::AnimatedHtml).await;
    s.app
        .submit_story_3d(&a, Some(design()), None, false)
        .await
        .unwrap();
    s.choose(&a, Some(Animation::ThreeD)).await;
    s.engine.mode.store(FAIL, Ordering::SeqCst);
    let job = s.assemble(&a).await;
    assert_eq!(job.status, JobStatus::Failed, "{:?}", job.error);
    assert_eq!((s.used().await, s.renders(&a).await), (0, 0));
}

/// El ensamblador real, anotando si el turno está libre antes de cada toma por tubería.
#[cfg(unix)]
struct Spy {
    inner: ferimenty_adapter_ffmpeg::FfmpegAssembler,
    gate: Arc<SemaphoreGate>,
    free: Arc<Mutex<Vec<bool>>>,
}

#[cfg(unix)]
struct Watched<'a> {
    source: &'a dyn FrameSource,
    spy: &'a Spy,
}

#[cfg(unix)]
#[async_trait]
impl FrameSource for Watched<'_> {
    async fn open(&self, index: usize) -> Result<Option<RawClip>, FerimentyError> {
        let free = self.spy.gate.try_acquire("intruso").await.is_ok();
        let clip = self.source.open(index).await?;
        if clip.is_some() {
            self.spy.free.lock().unwrap().push(free);
        }
        Ok(clip)
    }
}

#[cfg(unix)]
#[async_trait]
impl VideoAssembler for Spy {
    async fn assemble(
        &self,
        req: AssembleRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        self.inner.assemble(req, progress, cancel).await
    }
    fn accepts_raw_frames(&self) -> bool {
        true
    }
    async fn cache_raw_clip(
        &self,
        req: &AssembleRequest,
        source: &dyn FrameSource,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<bool, FerimentyError> {
        self.inner
            .cache_raw_clip(req, source, progress, cancel)
            .await
    }
    async fn assemble_raw(
        &self,
        req: AssembleRequest,
        source: &dyn FrameSource,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        let source = Watched { source, spy: self };
        self.inner
            .assemble_raw(req, &source, progress, cancel)
            .await
    }
    async fn silence(&self, out: &std::path::Path, seconds: f32) -> Result<(), FerimentyError> {
        self.inner.silence(out, seconds).await
    }
    async fn clip_is_cached(&self, req: &AssembleRequest, index: usize) -> bool {
        self.inner.clip_is_cached(req, index).await
    }
    async fn probe(
        &self,
        media: &std::path::Path,
    ) -> Result<ferimenty_domain::MediaInfo, FerimentyError> {
        self.inner.probe(media).await
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_turn_is_free_during_the_final_pass() {
    let (s, id, bin) = piped().await;
    s.app
        .submit_story_3d(&id, Some(design()), None, false)
        .await
        .unwrap();
    std::fs::write(bin.path().join("hold"), b"").unwrap();
    let job = s.app.run_stage(&id, Stage::Assemble).await.unwrap();
    while !bin.path().join("concat").exists() {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let turn = s.gate.try_acquire("otro").await;
    std::fs::remove_file(bin.path().join("hold")).unwrap();
    assert!(turn.is_ok(), "el turno sigue tomado en la pasada final");
    assert_eq!(s.finish(Ok(job)).await.status, JobStatus::Succeeded);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_turn_passes_from_html_capture_to_the_piped_shot() {
    let (s, id, _bin) = piped().await;
    let beat = s.app.get(&id).await.unwrap().beats[2].id.clone();
    s.app
        .submit_scene_3d(&id, &beat, Some(garden()), None, false)
        .await
        .unwrap();
    assert_eq!(s.assemble(&id).await.status, JobStatus::Succeeded);
    assert_eq!(s.opened(), 1);
    assert_eq!(*s.free.lock().unwrap(), [false]);
    drop(s.gate.try_acquire("otro").await.expect("libre al terminar"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere FERIMENTY_3D_BIN y los documentos locales de la palanca"]
async fn real_palanca_in_isolation() {
    use ferimenty_adapter_sqlite::SqliteRepository;
    use ferimenty_domain::PipelineState;
    let out = std::path::PathBuf::from(std::env::var_os("PILOTO").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = ferimenty::compose::load_profile("media-voz").unwrap();
    cfg.resources.host_lock = None;
    cfg.delivery.dir = Some("off".into());
    cfg.cloud.enabled = Some(false);
    let app = ferimenty::compose::build(&cfg, Some(dir.path()))
        .unwrap()
        .app;
    let repo = SqliteRepository::open(
        dir.path().join("ferimenty.db"),
        Arc::new(ferimenty::compose::SystemClock),
    )
    .unwrap();
    let mut p: ferimenty_domain::Project =
        serde_json::from_slice(&std::fs::read(std::env::var_os("PALANCA_DOC").unwrap()).unwrap())
            .unwrap();
    p.beats = p.beats[15..19].to_vec();
    p.estado = PipelineState::AudioListo;
    for b in &mut p.beats {
        b.escena = None;
    }
    repo.create(&p).await.unwrap();
    let root = dir.path().join("proyectos").join(p.id.to_string());
    std::fs::create_dir_all(root.join("arte")).unwrap();
    std::fs::copy(
        std::path::PathBuf::from(std::env::var_os("PALANCA").unwrap()).join("arte/movimiento.json"),
        root.join("arte/movimiento.json"),
    )
    .unwrap();
    for b in &p.beats {
        let mut doc: Value = serde_json::from_slice(
            &std::fs::read(out.join(format!("{}.json", b.id.scene_id()))).unwrap(),
        )
        .unwrap();
        if b.id.scene_id().to_string() == "s18" {
            doc["direct"]["actions"][0]["grip"] = json!("agarró");
            doc["direct"]["actions"][0]["from"] = json!("tiró");
        }
        app.submit_scene_3d(&p.id, &b.id, Some(doc.clone()), None, false)
            .await
            .unwrap();
        let preview = app.preview_scene_3d(&p.id, &b.id, 384).await.unwrap();
        assert_eq!(preview.frames.len(), 9);
        for (i, jpg) in preview.frames.iter().enumerate() {
            std::fs::write(out.join(format!("{}-{i}.jpg", b.id)), jpg).unwrap();
        }
        doc["reviewed"] = preview.report["review_token"].clone();
        app.submit_scene_3d(&p.id, &b.id, Some(doc), None, false)
            .await
            .unwrap();
    }
    let states = app.scenes_3d(&p.id).await.unwrap();
    assert_eq!(states.len(), 4);
    assert!(
        states
            .values()
            .all(|state| state["review_current"] == true && state["motion_warning"].is_null()),
        "{states:?}"
    );
    let done = app.get(&p.id).await.unwrap();
    assert_eq!(done.estado, PipelineState::ImagenesListas);
    for b in done.beats {
        let png = b.escena.unwrap().png.unwrap();
        assert!(png.ruta.starts_with("png/shot3d-"));
        assert!(root.join(png.ruta).is_file());
    }

    if std::env::var_os("PALANCA_VIDEO").is_some() {
        std::fs::create_dir_all(root.join("audio")).unwrap();
        for beat in &p.beats {
            let file = format!("audio/{}.wav", beat.id);
            std::fs::copy(
                std::path::PathBuf::from(std::env::var_os("PALANCA").unwrap()).join(&file),
                root.join(file),
            )
            .unwrap();
        }
        let start = std::time::Instant::now();
        let job = app.run_stage(&p.id, Stage::Assemble).await.unwrap();
        let job = app.wait_job(&job).await.unwrap();
        assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
        println!("Tiempo de montaje {:?} ", start.elapsed());
        let result = job.result.unwrap();
        std::fs::copy(
            root.join(result["video"].as_str().unwrap()),
            out.join("app.mp4"),
        )
        .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn three_d_manifest_uses_real_receipts_instead_of_svg() {
    let s = studio(true);
    let id = s.project(RenderEngine::AnimatedHtml).await;
    let mut p = s.app.get(&id).await.unwrap();
    p.ajustes.animacion = Some(Animation::ThreeD);
    s.repo.save(&p, p.version).await.unwrap();
    let beat = s.first_beat(&id).await;
    let mut doc = garden();
    doc["performance"] = json!([{"id":"Max","model":"actor","keys":[[0,0,0,0,1],[1,1,0,0,1]]}]);
    s.app
        .submit_scene_3d(&id, &beat, Some(doc.clone()), None, false)
        .await
        .unwrap();
    let mut mcp = Mcp::start(&s).await;
    let preview = mcp
        .tool(
            "get_scene_preview",
            json!({"project_id":id,"scene_id":beat.scene_id()}),
        )
        .await;
    assert!(preview["review_token"].is_string(), "{preview}");
    doc["reviewed"] = preview["review_token"].clone();
    s.app
        .submit_scene_3d(&id, &beat, Some(doc), None, false)
        .await
        .unwrap();
    let audit = mcp
        .tool("list_scenes", json!({"project_id":id,"audit":true}))
        .await;
    assert_eq!(
        audit["scenes"][0]["motion_review"]["review_current"], true,
        "{audit}"
    );
    assert_eq!(
        audit["unverified_motion"].as_array().unwrap().len(),
        p.beats.len() - 1
    );
    assert_eq!(audit["scope"],"3d_review_and_staging");
    assert!(audit["scenes"][0]["validation_warnings"].is_null());
    assert_eq!(audit["visual_review_complete"], false);
}

// ---------- Flujo 3D sin respaldo 2D, en lote ----------

impl Studio {
    /// Proyecto 3D con voz y sin ninguna escena 2D.
    async fn voiced_3d(&self) -> ProjectId {
        let mut req = CreateProject {
            nombre: "3D".into(),
            prompt_inicial: "Una idea sobre hábitos pequeños".into(),
            duracion_objetivo_seg: 30.0,
            ajustes: Default::default(),
        };
        req.ajustes.nodos_objetivo = 8;
        req.ajustes.render_engine = RenderEngine::AnimatedHtml;
        let id = self.app.create(req).await.unwrap().id;
        self.stage(&id, Stage::Script).await;
        let script = self.app.get(&id).await.unwrap().guion;
        self.app
            .approve_script(&id, script.versiones.last().unwrap().version)
            .await
            .unwrap();
        self.stage(&id, Stage::Segment).await;
        self.stage(&id, Stage::Voice).await;
        self.choose(&id, Some(Animation::ThreeD)).await;
        id
    }
    async fn scene_ids(&self, id: &ProjectId) -> Vec<(BeatId, String)> {
        self.app
            .get(id)
            .await
            .unwrap()
            .beats
            .iter()
            .map(|b| (b.id.clone(), b.id.scene_id()))
            .collect()
    }
}

/// Documento con actuación (exige revisión); `step` lo hace distinto de sus vecinos.
fn acting(step: usize) -> Value {
    let mut doc = garden();
    let x = 0.4 + step as f64 * 0.07;
    doc["performance"] =
        json!([{"id":"Max","model":"student","color":"#E05432","keys":[[0,0,0,0,1],[1,x,0,0,1]]}]);
    doc
}

fn codes(e: &FerimentyError) -> Vec<String> {
    match e {
        FerimentyError::Validation(r) => r.errors.iter().map(|i| i.code.clone()).collect(),
        other => vec![other.to_string()],
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_3d_project_assembles_from_audio_without_any_2d() {
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    let last = &scenes.last().unwrap().1;
    for refused in [
        s.app.run_stage(&id, Stage::Scenes).await.unwrap_err(),
        s.app.run_stage(&id, Stage::Assemble).await.unwrap_err(),
        s.app.run_all(&id, true).await.unwrap_err(),
    ] {
        assert_eq!(codes(&refused), ["3d_scenes_missing"]);
        let text = format!("{refused:?}");
        assert!(text.contains(last) && text.contains("submit_scene_3d"), "{text}");
    }
    let p = s.app.get(&id).await.unwrap();
    assert!(p.beats.iter().all(|b| b.escena.is_none()));

    let batch = scenes.iter().map(|(b, _)| (b.clone(), garden())).collect();
    let report = s.app.submit_scenes_3d(&id, batch, None, false).await.unwrap();
    assert_eq!(report["ok"], true, "{report}");
    let p = s.app.get(&id).await.unwrap();
    assert_eq!(p.estado, ferimenty_domain::PipelineState::ImagenesListas);
    assert!(p.beats.iter().all(|b| {
        b.escena.as_ref().unwrap().png.as_ref().unwrap().ruta.starts_with("png/shot3d-")
    }));
    // La imagen tomada del 3D no sirve para salir en 2D.
    let refused = s.app.assemble_2d(&id).await.unwrap_err();
    assert_eq!(codes(&refused), ["3d_flat_needs_2d"]);
    let job = s.assemble(&id).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    assert!(!s.warnings(&id).await.contains(&"3d_partial".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn single_frame_editor_and_legacy_rgb_write_identical_pngs() {
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    let mut hashes = vec![];
    for (n, fast) in [false, true].into_iter().enumerate() {
        s.engine.poster.store(fast, Ordering::SeqCst);
        s.app.submit_scene_3d(&id, &scenes[n].0, Some(garden()), None, false).await.unwrap();
        let p = s.app.get(&id).await.unwrap();
        let png = p.beats[n].escena.as_ref().unwrap().png.as_ref().unwrap();
        hashes.push(png.sha256.clone());
    }
    assert_eq!(hashes[0], hashes[1]);
    assert_eq!(s.engine.opened.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn story_v1_and_hand_files_get_editor_images_with_or_without_rgb24() {
    let s = studio(true);
    s.engine.jpeg.store(true, Ordering::SeqCst);
    // Historia v3, motor sin RGB24.
    let story = s.voiced_3d().await;
    let mut p = s.app.get(&story).await.unwrap();
    p.personajes = serde_json::from_value(json!([
        {"nombre":"max","descripcion":"robot","symbol_id":"a"},
        {"nombre":"lia","descripcion":"gata","symbol_id":"b"}
    ]))
    .unwrap();
    s.repo.save(&p, p.version).await.unwrap();
    s.app
        .submit_story_3d(&story, Some(design()), None, false)
        .await
        .unwrap();
    let state = s.app.get(&story).await.unwrap().estado;
    assert_eq!(state, ferimenty_domain::PipelineState::ImagenesListas);
    assert_eq!(s.assemble(&story).await.status, JobStatus::Succeeded);
    // Documentos v1 copiados a mano: la imagen se crea al ensamblar, directo desde la voz.
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    for (beat, _) in s.scene_ids(&id).await {
        let mut doc = garden();
        doc["v"] = json!(1);
        s.artifacts
            .put_bytes(&id, &format!("assets/3d/{beat}.json"), doc.to_string().as_bytes())
            .await
            .unwrap();
    }
    let job = s.assemble(&id).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn assembly_lists_everything_missing_and_approval_is_by_token() {
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    assert!(scenes.len() >= 3, "{scenes:?}");
    // Una escena queda sin entregar; las demás, sin aprobar.
    let batch = scenes[1..]
        .iter()
        .enumerate()
        .map(|(n, (b, _))| (b.clone(), acting(n)))
        .collect();
    let report = s.app.submit_scenes_3d(&id, batch, None, false).await.unwrap();
    assert_eq!(report["ok"], true, "{report}");
    let refused = s.app.run_stage(&id, Stage::Assemble).await.unwrap_err();
    assert_eq!(codes(&refused), ["3d_scenes_missing", "3d_preview_required"]);
    let text = format!("{refused:?}");
    assert!(text.contains("approve_scenes_3d") && text.contains("preview_scene_3d"), "{text}");

    let (beat, scene) = scenes[1].clone();
    // Aprobar exige haber pedido la vista vigente de esa escena.
    let early = s
        .app
        .approve_scenes_3d(&id, vec![(beat.clone(), "x".into())])
        .await
        .unwrap();
    assert_eq!(early["results"][0]["errors"][0]["code"], "3d_preview_required", "{early}");
    // La forma natural pero equivocada dice exactamente qué enviar.
    let mut natural = acting(0);
    natural["reviewed"] = json!(true);
    let error = s
        .app
        .submit_scene_3d(&id, &beat, Some(natural), None, false)
        .await
        .unwrap_err();
    assert_eq!(codes(&error), ["3d_review_format"]);
    assert!(format!("{error:?}").contains(&format!("approve_scenes_3d(project_id=\\\"{id}\\\"")));

    let token = |preview: MotionPreview| preview.report["review_token"].as_str().unwrap().to_owned();
    let old = token(s.app.preview_scene_3d(&id, &beat, 128).await.unwrap());
    s.app
        .submit_scene_3d(&id, &beat, Some(acting(9)), None, false)
        .await
        .unwrap();
    let stale = s
        .app
        .approve_scenes_3d(&id, vec![(beat.clone(), old.clone())])
        .await
        .unwrap();
    assert_eq!(stale["results"][0]["errors"][0]["code"], "3d_review_stale", "{stale}");
    // El token de otra escena no sirve.
    let (other, _) = scenes[2].clone();
    let foreign = token(s.app.preview_scene_3d(&id, &other, 128).await.unwrap());
    let crossed = s
        .app
        .approve_scenes_3d(&id, vec![(beat.clone(), foreign)])
        .await
        .unwrap();
    assert_eq!(crossed["ok"], false, "{crossed}");

    s.app
        .submit_scene_3d(&id, &scenes[0].0, Some(acting(20)), None, false)
        .await
        .unwrap();
    let mut approvals = Vec::new();
    for (beat, _) in &scenes {
        approvals.push((beat.clone(), token(s.app.preview_scene_3d(&id, beat, 128).await.unwrap())));
    }
    let done = s.app.approve_scenes_3d(&id, approvals).await.unwrap();
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["ready_to_assemble"], true, "{done}");
    assert_eq!(done["state"], "IMAGENES_LISTAS", "{done}");
    assert!(s.app.scenes_3d(&id).await.unwrap()[&scene]["review_current"] == true);
    let job = s.assemble(&id).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn batches_report_every_error_keep_the_good_ones_and_preview_as_sheets() {
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    s.engine.jpeg.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    let mut mcp = Mcp::start(&s).await;
    // La segunda reutiliza a la primera del mismo lote; la tercera falla por varias cosas.
    let mut broken = acting(1);
        broken["nodes"][0]["id"] = json!("RECHAZADA");
    let second = json!({"v":2,"reuse":scenes[0].1,
        "performance":[{"id":"Max","keys":[[0,0.4,0,0,1],[1,1.4,0,0,1]]}],
        "direct":{"camera":{"from":{"zoom":1},"to":{"zoom":1.2}}}});
    let items = json!([
        {"scene_id":scenes[0].1,"document":acting(0)},
        {"scene_id":scenes[1].1,"document":second},
        {"scene_id":scenes[2].1,"document":broken},
    ]);
    let dry = mcp
        .tool("submit_scene_3d", json!({"project_id":id,"scenes":items,"dry_run":true}))
        .await;
    assert_eq!((&dry["results"][1]["ok"], &dry["failed"]), (&json!(true), &json!(1)), "{dry}");
    assert!(s.app.scenes_3d(&id).await.unwrap().is_empty());
    let sent = mcp
        .tool("submit_scene_3d", json!({"project_id":id,"scenes":items}))
        .await;
    let errors: Vec<&str> = sent["results"][2]["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["code"].as_str().unwrap())
        .collect();
    assert!(errors.contains(&"3d_invalid"), "{sent}");
    assert_eq!(s.app.scenes_3d(&id).await.unwrap().len(), 2);

    let ids = [scenes[0].1.clone(), scenes[1].1.clone(), scenes[2].1.clone()];
    let reply = mcp
        .request(
            "tools/call",
            json!({"name":"preview_scene_3d","arguments":{"project_id":id,"scene_ids":ids}}),
        )
        .await;
    let body = &reply["structuredContent"];
    let images = reply["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["type"] == "image")
        .count();
    assert_eq!(images, 2, "una hoja por escena: {body}");
    assert_eq!(body["results"][0]["preview_cache_hit"], false);
    let again = mcp.request("tools/call",
        json!({"name":"preview_scene_3d","arguments":{"project_id":id,"scene_ids":[ids[0],ids[1]]}}),
    ).await;
    for n in 0..2 {
        let result = &again["structuredContent"]["results"][n];
        assert_eq!(result["preview_cache_hit"], true);
        assert_eq!(result["review_token"], body["results"][n]["review_token"]);
    }
    let cue = &body["results"][1]["timeline"][0];
    assert!(cue["words"].is_string() && cue["frames"].is_array(), "{cue}");
    assert_eq!(body["results"][2]["errors"][0]["code"], "3d_no_scene", "{body}");
    assert!(reply.to_string().len() < 200_000);
    let approvals: Vec<Value> = (0..2)
        .map(|n| json!({"scene_id":ids[n],"review_token":body["results"][n]["review_token"]}))
        .collect();
    let lost = mcp
        .tool(
            "submit_scene_3d",
            json!({"project_id":id,"scene_id":ids[0],"review_token":approvals[0]["review_token"]}),
        )
        .await;
    assert!(lost["errors"][0]["hint"].as_str().unwrap().contains("approve_scenes_3d"), "{lost}");
    let done = mcp
        .tool("approve_scenes_3d", json!({"project_id":id,"approvals":approvals}))
        .await;
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["pending"][0]["code"], "3d_scenes_missing", "{done}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_writer_during_a_scenes_job_is_not_a_conflict() {
    // La causa real: la interfaz (otro proceso) repintaba y `GET /marcas` guardaba el proyecto.
    let s = studio(true);
    let id = s.project(RenderEngine::AnimatedHtml).await;
    let mut p = s.app.get(&id).await.unwrap();
    p.ajustes.animacion = None;
    let scene = p.beats[0].escena.as_mut().unwrap();
    scene.informe = Some(serde_json::from_value(json!({"ok":true,"errors":[],
        "warnings":[{"code":"hero_too_small","path":"/","message":"x"}],
        "metrics":null,"auto_fixes":[]})).unwrap());
    s.repo.save(&p, p.version).await.unwrap();
    let version = s.app.get(&id).await.unwrap().version;
    let marks = s.app.refresh_marks(&id).await.unwrap();
    assert!(!marks.is_empty());
    assert_eq!(s.app.get(&id).await.unwrap().version, version, "leer marcas no escribe");

    // Y cualquier otra escritura en mitad del trabajo se respeta en lugar de tumbarlo.
    s.app.reopen_from(&id, Stage::Scenes).await.unwrap();
    *s.intruder.target.lock().unwrap() = Some((s.repo.clone(), id.clone()));
    s.stage(&id, Stage::Scenes).await;
    assert!(s.intruder.target.lock().unwrap().is_none(), "la escritura ocurrió");
    let p = s.app.get(&id).await.unwrap();
    assert_eq!(p.nombre, "Renombrado mientras corría");
    assert_eq!(p.estado, ferimenty_domain::PipelineState::ImagenesListas);
    assert!(p.beats.iter().all(|b| b.escena.as_ref().unwrap().png.is_some()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn get_job_waits_until_the_job_ends() {
    let s = studio(true);
    s.engine.rgb.store(false, Ordering::SeqCst);
    let id = s.project(RenderEngine::AnimatedHtml).await;
    s.app
        .submit_scene_3d(&id, &s.first_beat(&id).await, Some(garden()), None, false)
        .await
        .unwrap();
    s.engine.mode.store(SLOW, Ordering::SeqCst);
    let mut mcp = Mcp::start(&s).await;
    let job = s.app.run_stage(&id, Stage::Assemble).await.unwrap();
    let now = mcp.tool("get_job", json!({"job_id":job})).await;
    assert!(now["status"] == "queued" || now["status"] == "running", "{now}");
    let started = std::time::Instant::now();
    let done = mcp
        .tool("get_job", json!({"job_id":job,"wait_seconds":50}))
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scenes_with_current_3d_show_no_2d_warnings() {
    let s = studio(true);
    let id = s.project(RenderEngine::AnimatedHtml).await;
    s.choose(&id, Some(Animation::ThreeD)).await;
    let mut p = s.app.get(&id).await.unwrap();
    p.beats[0].escena.as_mut().unwrap().estado = ferimenty_domain::SceneStatus::Respaldo;
    s.repo.save(&p, p.version).await.unwrap();
    s.app
        .submit_scene_3d(&id, &p.beats[0].id, Some(garden()), None, false)
        .await
        .unwrap();
    let status = s.app.status(&id).await.unwrap();
    assert_eq!((status.nodos[0].escena.as_str(), status.nodos[0].errores), ("capturada", 0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_guide_example_is_accepted_and_reviewable() {
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let mut mcp = Mcp::start(&s).await;
    let guide = mcp
        .request("resources/read", json!({"uri":"ferimenty://playbook/3d"}))
        .await["contents"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    for essential in ["Camino corto", "SEMIEJES", "brazoIzq", "swing", "reuse", "approve_scenes_3d"] {
        assert!(guide.contains(essential), "{essential}");
    }
    assert!(!guide.contains("No existe sostener"));
    assert!(guide.contains(include_str!("../../../docs/direccion-agentes-3d.md")));
    assert!(guide.contains("ferimenty://playbook/3d-v3"));
    let story = mcp.request("resources/read", json!({"uri":"ferimenty://playbook/3d-v3"})).await;
    let extra = story["contents"][0]["text"].as_str().unwrap();
    assert!(extra.contains("Esquema de design"));
    println!("Guía v2 {} bytes. Anexo v3 {} bytes.",guide.len(), extra.len());
    let example = guide
        .split("## Ejemplo mínimo completo (un documento de escena)\n```json\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```").next())
        .unwrap();
    let doc: Value = serde_json::from_str(example).unwrap();
    let beat = s.first_beat(&id).await;
    let report = s
        .app
        .submit_scene_3d(&id, &beat, Some(doc), None, false)
        .await
        .unwrap();
    assert_eq!(report["review_required"], true, "{report}");
    // El documento compilado cumple el esquema del motor.
    let stored = s.artifacts.resolve(&id, &format!("assets/3d/{beat}.json")).await.unwrap();
    let compiled: Value = serde_json::from_slice(&std::fs::read(stored).unwrap()).unwrap();
    assert!(compiled["shots"].is_array() && compiled.get("direct").is_none());
    if let Some(engine) = std::env::var_os("FERIMENTY_3D_BIN") {
        use std::io::Write;
        let mut child = std::process::Command::new(engine)
            .arg("check")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(compiled.to_string().as_bytes()).unwrap();
        assert!(child.wait().unwrap().success(), "el motor real rechaza el ejemplo");
    }
}

/// Reparto y escenario propios: se diseñan con su hoja (sin tocar el proyecto) y las escenas los citan.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn own_models_and_sets_are_designed_cited_and_only_their_scenes_go_stale() {
    let s = studio(true);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    let version = s.app.get(&id).await.unwrap().version;
    let cactus = |color: &str| {
        json!({"colors":{"c":color},"parts":[{"shape":"ball","at":[0,0.7,0],"size":[0.4,0.5,0.3],"color":"$c"}],
            "face":{"at":[0,0.8,0.31],"size":0.2},"legs":{"hip":0.3,"spread":0.15}})
    };
    let patio = json!({"sky":"#88BBEE","ground":"#668844",
        "nodes":[{"shape":"box","at":[0,0,-2],"size":[1,1,0.1],"color":"#AA5544","layer":"back"}]});
    let mut mcp = Mcp::start(&s).await;
    let reply = mcp
        .request(
            "tools/call",
            json!({"name":"design_3d","arguments":{"project_id":id,"items":[
                {"kind":"model","name":"nopal","document":cactus("#2E8B57")},
                {"kind":"set","name":"patio","document":patio}]}}),
        )
        .await;
    let body = &reply["structuredContent"];
    assert_eq!(body["ok"], true, "{body}");
    assert_eq!((&body["models"], &body["sets"]), (&json!(["nopal"]), &json!(["patio"])));
    assert_eq!(body["results"][0]["warnings"][0], "cara tapada");
    let images = reply["content"].as_array().unwrap().iter().filter(|c| c["type"] == "image").count();
    assert_eq!(images, 2);
    assert_eq!(s.app.get(&id).await.unwrap().version, version, "no toca el proyecto");

    let own = |x: f64| {
        json!({"v":2,"performance":[{"id":"Max","model":"nopal","keys":[[0,x,-1.05,0,1,0],[1,x + 0.6,-1.05,0,1,0]]}],
            "direct":{"set":"patio","camera":{"to":{"fit":["Max"]}}}})
    };
    let batch = vec![(scenes[0].0.clone(), own(-0.3)), (scenes[1].0.clone(), acting(1))];
    let report = s.app.submit_scenes_3d(&id, batch, None, false).await.unwrap();
    assert_eq!(report["ok"], true, "{report}");
    let changed = mcp
        .tool(
            "design_3d",
            json!({"project_id":id,"items":[{"kind":"model","name":"nopal","document":cactus("#C05030")}]}),
        )
        .await;
    assert_eq!(changed["ok"], true, "{changed}");
    let states = s.app.scenes_3d(&id).await.unwrap();
    assert_eq!(states[&scenes[0].1]["stale"], true, "{states:?}");
    assert_ne!(states[&scenes[1].1]["stale"], true, "{states:?}");

    // A scan sees the same current model twice, with different saved revisions.
    s.app.submit_scene_3d(&id, &scenes[1].0, Some(own(0.1)), None, false).await.unwrap();
    let states = s.app.scenes_3d(&id).await.unwrap();
    assert_eq!(states[&scenes[0].1]["stale"], true);
    assert_eq!(states[&scenes[1].1]["stale"], false);
    assert_eq!(states[&scenes[1].1]["review_current"], false);

    let status = mcp.tool("get_project_status", json!({"project_id":id})).await;
    let metrics = &status["metricas"];
    assert!(metrics["llamadas_mcp"].as_u64().unwrap() >= 2, "{status}");
    assert!(metrics["segundos_por_etapa"]["voice"].is_number(), "{status}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn previews_reuse_only_matching_frames_and_keep_review_checks() {
    let s = studio(true);
    let id = s.voiced_3d().await;
    let beat = s.first_beat(&id).await;
    s.app
        .submit_scene_3d(&id, &beat, Some(acting(0)), None, false)
        .await
        .unwrap();
    s.engine.take();
    let first = s.app.preview_scene_3d(&id, &beat, 128).await.unwrap();
    let hit = s.app.preview_scene_3d(&id, &beat, 128).await.unwrap();
    assert_eq!(first.frames, hit.frames);
    assert_eq!(hit.report["preview_cache_hit"], true);
    assert_eq!(s.engine.take().len(), 1);
    let larger = s.app.preview_scene_3d(&id, &beat, 256).await.unwrap();
    assert_eq!(larger.report["preview_cache_hit"], false);
    s.app
        .submit_scene_3d(&id, &beat, Some(acting(4)), None, false)
        .await
        .unwrap();
    let changed = s.app.preview_scene_3d(&id, &beat, 128).await.unwrap();
    assert_eq!(changed.report["preview_cache_hit"], false);
    assert_ne!(changed.report["review_token"], first.report["review_token"]);
    let token = first.report["review_token"].as_str().unwrap().to_owned();
    let stale = s
        .app
        .approve_scenes_3d(&id, vec![(beat, token)])
        .await
        .unwrap();
    assert_eq!(stale["results"][0]["errors"][0]["code"], "3d_review_stale");
    assert_eq!(stale["background_queued"], 0);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approved_background_clip_is_reused_without_early_quota_or_movie() {
    let (s, id, _bin) = piped().await;
    s.choose(&id, Some(Animation::ThreeD)).await;
    let beat = s.first_beat(&id).await;
    s.app
        .submit_scene_3d(&id, &beat, Some(acting(0)), None, false)
        .await
        .unwrap();
    let preview = s.app.preview_scene_3d(&id, &beat, 128).await.unwrap();
    let token = preview.report["review_token"].as_str().unwrap().to_owned();
    let reply = s
        .app
        .approve_scenes_3d(&id, vec![(beat.clone(), token)])
        .await
        .unwrap();
    assert_eq!(reply["background_queued"], 1, "{reply}");
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if s.clips(&id)
                .await
                .iter()
                .any(|c| c.ends_with(".mov") && !c.ends_with(".part.mov"))
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(s.used().await, 0);
    assert!(!s.artifacts.exists(&id, "renders/pending.mp4").await);
    assert_eq!(s.opened(), 1);
    let job = s.assemble(&id).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    assert_eq!(s.opened(), 0);
    assert_eq!(s.used().await, 1);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fresh_preview_preempts_a_stalled_background_clip() {
    let (s, id, _bin) = piped().await;
    s.choose(&id, Some(Animation::ThreeD)).await;
    let beat = s.first_beat(&id).await;
    s.app
        .submit_scene_3d(&id, &beat, Some(acting(0)), None, false)
        .await
        .unwrap();
    let preview = s.app.preview_scene_3d(&id, &beat, 128).await.unwrap();
    let token = preview.report["review_token"].as_str().unwrap().to_owned();
    let reply = s
        .app
        .approve_scenes_3d(&id, vec![(beat.clone(), token)])
        .await
        .unwrap();
    assert_eq!(reply["background_queued"], 1);
    s.engine.mode.store(HANG, Ordering::SeqCst);
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while s.opened() == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(15)).await;
        }
        s.engine.mode.store(OK, Ordering::SeqCst);
        let fresh = s.app.preview_scene_3d(&id, &beat, 192).await.unwrap();
        assert_eq!(fresh.report["preview_cache_hit"], false);
    })
    .await
    .unwrap();
    assert!(s.clips(&id).await.is_empty());
    assert_eq!(s.used().await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_partial_edit_preserves_source_and_rejects_stale_writes() {
    let s = studio(true);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    let (beat, scene) = &scenes[0];
    let mut mcp = Mcp::start(&s).await;
    let initial = mcp
        .tool(
            "submit_scene_3d",
            json!({"project_id":id,"scene_id":scene,"document":acting(0)}),
        )
        .await;
    let rev = initial["revision"].clone();
    assert!(rev.is_string(), "{initial}");
    let preview = s.app.preview_scene_3d(&id, beat, 128).await.unwrap();
    let token = preview.report["review_token"].as_str().unwrap().to_string();
    let approved = s
        .app
        .approve_scenes_3d(&id, vec![(beat.clone(), token.clone())])
        .await
        .unwrap();
    assert_eq!(approved["ok"], true);
    let change = json!({"op":"replace","path":"/performance/@Max/keys/1/1","value":1.25});
    let patch = json!({"base_revision":rev,"patch":[change]});
    let args = json!({"project_id":id,"scenes":[{"scene_id":scene,"document":patch}]});
    let mut dry = args.clone();
    dry["dry_run"] = json!(true);
    let checked = mcp.tool("submit_scene_3d", dry).await;
    assert_eq!(checked["ok"], true, "{checked}");
    let mut bad = args.clone();
    bad["scenes"][0]["document"]["patch"] = json!([change,{"op":"remove","path":"/missing"}]);
    let failed = mcp.tool("submit_scene_3d", bad).await;
    assert_eq!(failed["failed"], 1);
    let prior = s.app.scenes_3d(&id).await.unwrap();
    assert_eq!(prior[scene]["revision"], rev);
    assert_eq!(prior[scene]["review_current"], true);
    let edited = mcp.tool("submit_scene_3d", args.clone()).await;
    assert_eq!(edited["ok"], true, "{edited}");
    let new_rev = &edited["results"][0]["revision"];
    assert!(new_rev.is_string() && new_rev != &rev);
    let states = s.app.scenes_3d(&id).await.unwrap();
    assert_eq!(states[scene]["revision"], *new_rev);
    assert_eq!(states[scene]["review_current"], false);
    let repeat = mcp.tool("submit_scene_3d", args).await;
    assert_eq!(repeat["results"][0]["errors"][0]["code"], "3d_patch");
    let file = s
        .artifacts
        .resolve(&id, &format!("assets/3d/{beat}.authored.json"))
        .await
        .unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let mut expected = acting(0);
    expected["performance"][0]["keys"][1][1] = json!(1.25);
    assert_eq!(saved, expected);
    let updated = s.app.preview_scene_3d(&id, beat, 128).await.unwrap();
    assert_eq!(updated.report["preview_cache_hit"], false);
    assert_ne!(updated.report["review_token"], token);
}

/// Proyecto 3D con todas sus escenas entregadas y aprobadas, sin ninguna imagen 2D.
async fn approved_3d(s: &Studio) -> (ProjectId, Vec<(BeatId, String)>) {
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let scenes = s.scene_ids(&id).await;
    let batch = scenes
        .iter()
        .enumerate()
        .map(|(n, (b, _))| (b.clone(), acting(n)))
        .collect();
    let report = s.app.submit_scenes_3d(&id, batch, None, false).await.unwrap();
    assert_eq!(report["ok"], true, "{report}");
    let mut approvals = Vec::new();
    for (beat, _) in &scenes {
        let shown = s.app.preview_scene_3d(&id, beat, 128).await.unwrap();
        approvals.push((beat.clone(), shown.report["review_token"].as_str().unwrap().to_owned()));
    }
    let done = s.app.approve_scenes_3d(&id, approvals).await.unwrap();
    assert_eq!(done["ready_to_assemble"], true, "{done}");
    (id, scenes)
}

fn english(scenes: &[(BeatId, String)]) -> Vec<BeatTranslation> {
    scenes
        .iter()
        .enumerate()
        .map(|(i, (_, scene))| BeatTranslation {
            id: scene.clone(),
            narration: format!("This is the English narration of scene {} and it was written for this test.", i + 1),
            title: None,
            chip: None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_3d_video_is_translated_without_2d_images_and_keeps_its_approvals() {
    let s = studio(true);
    let (id, scenes) = approved_3d(&s).await;
    let made = s
        .app
        .create_language_variant(
            &id,
            LanguageVariantInput {
                language: "en".into(),
                translations: Some(english(&scenes)),
                montage_texts: None,
                start: false,
                lip_sync: false,
            },
        )
        .await
        .unwrap();
    let new = ProjectId::new(made["proyecto"].as_str().unwrap());
    s.stage(&new, Stage::Voice).await;
    let state = s.app.scenes_3d(&new).await.unwrap();
    for (_, scene) in &scenes {
        assert_eq!(state[scene]["review_current"], true, "{state:?}");
    }
    let job = s.assemble(&new).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    // Quien pregunta por cualquiera de las dos ve la misma familia, con el original delante.
    for asked in [&id, &new] {
        let out = s.app.outputs(asked).await.unwrap();
        assert_eq!(out["idiomas"][0]["proyecto"], json!(id), "{out}");
        assert_eq!(out["idiomas"][1]["proyecto"], json!(new), "{out}");
        assert_eq!(out["idiomas"][1]["idioma"], "en");
        assert!(out["idiomas"][1]["video"]["url"].is_string(), "{out}");
    }
    // El original no cambió.
    assert_eq!(s.renders(&id).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_translated_video_keeps_the_original_mouth_unless_lip_sync_is_asked() {
    let s = studio(true);
    s.engine.rgb.store(true, Ordering::SeqCst);
    let id = s.voiced_3d().await;
    let mut project = s.app.get(&id).await.unwrap();
    project.ajustes.modo_voz = Some(ferimenty_domain::VoiceMode::Characters);
    project.beats[0].texto_narracion = "Max: Una idea sobre hábitos pequeños.".into();
    project.beats[0].audio = None;
    project.estado = ferimenty_domain::PipelineState::Segmentado;
    s.repo.save(&project, project.version).await.unwrap();
    s.stage(&id, Stage::Voice).await;
    let scenes = s.scene_ids(&id).await;
    let talking = |n: usize| {
        let mut doc = acting(n);
        doc["performance"][0]["model"] = json!("actor");
        doc["performance"][0]["dialogue"] = json!(true);
        doc
    };
    let batch = scenes.iter().enumerate().map(|(n, (b, _))| (b.clone(), talking(n))).collect();
    let report = s.app.submit_scenes_3d(&id, batch, None, false).await.unwrap();
    assert_eq!(report["ok"], true, "{report}");
    let mut approvals = Vec::new();
    for (beat, _) in &scenes {
        let shown = s.app.preview_scene_3d(&id, beat, 128).await.unwrap();
        approvals.push((beat.clone(), shown.report["review_token"].as_str().unwrap().to_owned()));
    }
    s.app.approve_scenes_3d(&id, approvals).await.unwrap();
    let mouth = async |project: &ProjectId| {
        s.now.fetch_add(86_400, Ordering::SeqCst);
        s.engine.take();
        let job = s.assemble(project).await;
        assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
        s.engine
            .take()
            .iter()
            .map(|d| d["performance"][0]["speech"].clone())
            .find(|m| m["curve"].is_array())
    };
    let original = mouth(&id).await.expect("Max habla en el original");

    let mut texts = english(&scenes);
    texts[0].narration = format!("Max: {}", texts[0].narration);
    let ask = |lip_sync: bool| LanguageVariantInput {
        language: "en".into(),
        translations: Some(texts.clone()),
        montage_texts: None,
        start: false,
        lip_sync,
    };
    let made = s.app.create_language_variant(&id, ask(false)).await.unwrap();
    let new = ProjectId::new(made["proyecto"].as_str().unwrap());
    s.stage(&new, Stage::Voice).await;
    assert_eq!(mouth(&new).await, Some(original.clone()));
    // Pedirlo después suelta la boca del original; las escenas siguen aprobadas.
    let again = s.app.create_language_variant(&id, ask(true)).await.unwrap();
    assert_eq!(again["ya_existia"], true);
    assert!(again["labios"].is_string(), "{again}");
    let synced = mouth(&new).await.expect("la voz nueva mueve los labios");
    assert_ne!(synced, original);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_translated_montage_keeps_the_original_mouth() {
    let s = studio(true);
    let (id, scenes) = approved_3d(&s).await;
    let mut talk = garden();
    talk["performance"] = json!([{"model":"actor","id":"Max","dialogue":true,"keys":[[0,0,0,0,1],[1,1,0,0,1]]}]);
    let montage = json!({"v":1,"segments":[{"id":"uno","document":talk,"voice":"s01","voice_at":0.5,"tail":0.5}]});
    s.app.submit_montage(&id, Some(montage), None, false).await.unwrap();
    let mouth = async |project: &ProjectId| {
        s.now.fetch_add(86_400, Ordering::SeqCst);
        s.engine.take();
        let job = s.assemble(project).await;
        assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
        s.engine.take()[0]["performance"][0]["speech"].clone()
    };
    let original = mouth(&id).await;
    assert!(original["curve"].is_array(), "{original}");
    let made = s
        .app
        .create_language_variant(
            &id,
            LanguageVariantInput {
                language: "en".into(),
                translations: Some(english(&scenes)),
                montage_texts: None,
                start: false,
                lip_sync: false,
            },
        )
        .await
        .unwrap();
    let new = ProjectId::new(made["proyecto"].as_str().unwrap());
    s.stage(&new, Stage::Voice).await;
    assert_eq!(mouth(&new).await, original);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_montage_replaces_the_scene_by_scene_assembly() {
    let s = studio(true);
    let (id, _) = approved_3d(&s).await;
    let files = tempfile::tempdir().unwrap();
    let song = files.path().join("tema.wav");
    ferimenty_testkit::write_silence_wav(&song, 20.).unwrap();
    let montage = |tail: f64| {
        json!({"v":1,"media":{"tema":song},"marks":{"golpe":2.5},
            "segments":[{"id":"uno","scene":"s01","tail":tail},{"id":"baile","document":garden(),"seconds":4.0}],
            "audio":[{"id":"musica","media":"tema","until":"end","gain_db":[[0,-12],[3,-3]],"speed":[[0,1],[4,1.5]],"pitch":"follow"},
                     {"media":"tema","at":"golpe","seconds":0.5}],
            "texts":[{"text":"HOLA","at":"baile","until":"baile+1"}]})
    };
    let bad = s
        .app
        .submit_montage(&id, Some(json!({"v":1,"segments":[{"id":"x","scene":"s99"}]})), None, true)
        .await;
    assert!(bad.is_err());
    let saved = s.app.submit_montage(&id, Some(montage(0.5)), None, false).await.unwrap();
    assert_eq!(saved["ready_to_assemble"], true, "{saved}");
    s.engine.opened.lock().unwrap().clear();
    let job = s.assemble(&id).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let result = job.result.unwrap();
    assert_eq!(result["montage"], true, "{result}");
    assert_eq!(result["report"]["clips_total"], 2, "{result}");
    assert!((result["duration_s"].as_f64().unwrap() - saved["seconds"].as_f64().unwrap()).abs() < 0.05);
    assert_eq!(s.used().await, 1);
    // Cambia solo un tramo: el otro se reutiliza y el video anterior sigue ahí.
    s.app.submit_montage(&id, Some(montage(1.)), None, false).await.unwrap();
    let job = s.assemble(&id).await;
    assert_eq!(job.result.unwrap()["report"]["clips_reused"], 1);
    assert_eq!(s.renders(&id).await, 2);
    // Sin montaje vuelve lo de siempre.
    s.app.submit_montage(&id, None, None, false).await.unwrap();
    let job = s.assemble(&id).await;
    assert_eq!(job.result.unwrap()["montage"], false);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_finished_mp4_is_registered_as_a_new_version() {
    let assembler = Arc::new(FakeAssembler::new());
    let s = studio_on(true, assembler.clone(), Arc::new(SemaphoreGate::new(1)));
    let (id, scenes) = approved_3d(&s).await;
    let files = tempfile::tempdir().unwrap();
    let mp4 = |name: &str| {
        let path = files.path().join(name);
        std::fs::write(&path, name).unwrap();
        path.display().to_string()
    };
    let request = |path: String| ImportRender {
        path,
        ..Default::default()
    };
    // 64x64 no es la proporción del proyecto.
    let refused = s.app.import_render(&id, request(mp4("a.mp4"))).await.unwrap_err();
    assert_eq!(codes(&refused), ["render_size"]);
    let size = s.app.get(&id).await.unwrap().ajustes.estilo.size();
    assembler.every_video_is(ferimenty_domain::MediaInfo {
        duration_s: 12.,
        has_audio: true,
        has_video: true,
        width: Some(size.0),
        height: Some(size.1),
        video: None,
    });
    let first = s.app.import_render(&id, request(mp4("a.mp4"))).await.unwrap();
    assert_eq!(first["video"], "renders/video_v1.mp4", "{first}");
    let again = s.app.import_render(&id, request(mp4("a.mp4"))).await.unwrap();
    assert_eq!(again["already_registered"], true, "{again}");
    let second = s.app.import_render(&id, request(mp4("b.mp4"))).await.unwrap();
    assert_eq!(second["video"], "renders/video_v2.mp4");
    assert_eq!(s.renders(&id).await, 2);
    assert_eq!(s.used().await, 0, "importar no gasta cupo");
    let p = s.app.get(&id).await.unwrap();
    assert_eq!(p.estado, ferimenty_domain::PipelineState::Ensamblado);
    let status = s.app.status(&id).await.unwrap();
    let last = status.etapas.last().unwrap();
    assert_eq!(last.detalle.as_deref(), Some("video importado"));
    // Otros formatos salen del video importado, no de las escenas.
    let job = s
        .finish(
            s.app
                .export_videos(&id, serde_json::from_value(json!({"formatos":[{"aspecto":"1:1"}]})).unwrap())
                .await,
        )
        .await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    assert_eq!(job.result.unwrap()["exportaciones"][0]["clips_total"], 1);
    // En otro idioma va a su propia versión, que se crea con la traducción.
    let mut other = request(mp4("en.mp4"));
    other.language = Some("en".into());
    let missing = s.app.import_render(&id, other.clone()).await.unwrap_err();
    assert_eq!(codes(&missing), ["variant_missing"]);
    other.translations = Some(english(&scenes));
    let made = s.app.import_render(&id, other).await.unwrap();
    assert_eq!(made["variant_created"], true, "{made}");
    assert_ne!(made["project_id"], json!(id));
    let out = s.app.outputs(&id).await.unwrap();
    assert!(out["idiomas"][1]["video"].is_object(), "{out}");
    assert_eq!(s.renders(&id).await, 3, "la versión en inglés no toca el original");
}
