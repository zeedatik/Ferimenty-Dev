//! Cada ruta y cada código de error de docs/14 §3.8, con servicios simulados y `oneshot`.

use async_trait::async_trait;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use ferimenty_adapter_http::{HttpState, router};
use ferimenty_domain::*;
use ferimenty_ports::*;
use ferimenty_testkit::{FixedClock, builders};
use futures::{StreamExt, stream::BoxStream};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

/// Cuenta simulada: anota las llamadas y responde con el contrato fijo de `/api/cuenta*`.
struct MockAccount {
    calls: Mutex<Vec<String>>,
}

#[async_trait]
impl ferimenty_ports::Account for MockAccount {
    async fn status(&self) -> Value {
        json!({"estado": "sin_decidir", "decidido": false, "plan": "gratis", "correo": null,
            "cuota": {"limite": 1, "usados": 0, "restan": 1, "reinicia_en": "2026-12-12T00:00:00Z"},
            "origen": "https://ferimenty.com", "conexion": "sin_conexion", "vinculo": null})
    }
    fn decided(&self) -> bool {
        self.calls.lock().unwrap().iter().any(|c| c == "continuar")
    }
    async fn start_link(&self) -> Result<Value, FerimentyError> {
        self.calls.lock().unwrap().push("vincular".into());
        Ok(
            json!({"codigo": "ABCD-EFGH", "url": "https://ferimenty.com/activar/?codigo=ABCD-EFGH",
            "expira_en": "2026-12-11T12:10:00Z", "navegador_abierto": false}),
        )
    }
    async fn link_status(&self) -> Result<Value, FerimentyError> {
        Ok(
            json!({"estado": "pendiente", "codigo": "ABCD-EFGH", "expira_en": "2026-12-11T12:10:00Z"}),
        )
    }
    async fn continue_without_account(&self) -> Result<Value, FerimentyError> {
        self.calls.lock().unwrap().push("continuar".into());
        Ok(self.status().await)
    }
    async fn sign_out(&self) -> Result<Value, FerimentyError> {
        Ok(self.status().await)
    }
    async fn open_web(&self, dest: &str) -> Result<Value, FerimentyError> {
        if dest == "cuenta" || dest == "planes" {
            Ok(json!({"url": format!("https://ferimenty.com/{dest}/"), "navegador_abierto": false}))
        } else {
            Err(FerimentyError::Unavailable("destino".into()))
        }
    }
}

struct Mock {
    fail: Mutex<Option<FerimentyError>>,
    root: PathBuf,
    /// Proyecto con estado propio (las pruebas de las referencias de estilo lo ajustan y lo leen).
    state: Mutex<Option<Project>>,
    /// Llamadas recibidas por el primer arranque, en orden.
    first: Mutex<Vec<String>>,
}

#[async_trait]
impl ferimenty_ports::FirstRun for Mock {
    async fn status(&self, voice_state: &str) -> Value {
        let accepted = self.first.lock().unwrap().iter().any(|c| c == "terminos");
        json!({
            "version_documentos": "2026-12-10",
            "terminos": {"aceptados": accepted, "version": null, "aceptados_en": null},
            "modelo_local": {"estado": "pendiente", "modelo": "qwen3:4b", "bytes_hechos": 0,
                "bytes_total": 0, "ollama": "no_instalado", "mensaje": ""},
            "espacio_libre_bytes": 1u64,
            "completo": accepted && voice_state == "listo",
        })
    }
    async fn accept_terms(&self, version: &str) -> Result<(), FerimentyError> {
        self.check()?;
        if version != "2026-12-10" {
            return Err(FerimentyError::Validation(ValidationReport {
                ok: false,
                errors: vec![],
                warnings: vec![],
                metrics: Value::Null,
                auto_fixes: vec![],
            }));
        }
        self.first.lock().unwrap().push("terminos".into());
        Ok(())
    }
    async fn install_local_model(&self) -> Result<(), FerimentyError> {
        self.check()?;
        self.first.lock().unwrap().push("instalar".into());
        Ok(())
    }
    async fn cancel_local_model(&self) {
        self.first.lock().unwrap().push("cancelar".into());
    }
    async fn skip_local_model(&self) -> Result<(), FerimentyError> {
        self.first.lock().unwrap().push("omitir".into());
        Ok(())
    }
    async fn connect_ai(&self, client: &str, replace: bool) -> Result<Value, FerimentyError> {
        self.first
            .lock()
            .unwrap()
            .push(format!("conectar:{client}:{replace}"));
        Ok(
            json!({"resultados": [{"cliente": "Codex", "resultado": "registrado", "mensaje": "ok"}],
                  "reiniciar": ["Codex"]}),
        )
    }
}

impl Mock {
    fn check(&self) -> Result<(), FerimentyError> {
        self.fail.lock().unwrap().clone().map_or(Ok(()), Err)
    }
    fn outcome(
        &self,
        id: &ProjectId,
        job: Option<&str>,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        self.project(id)?;
        Ok(SceneEditOutcome {
            beat: beat(),
            job_id: job.map(JobId::new),
            warnings: vec![],
            obsoletos: vec!["audio".into()],
            reensamblar: true,
        })
    }
    fn project(&self, id: &ProjectId) -> Result<Project, FerimentyError> {
        self.check()?;
        if id.as_str() == "missing" {
            return Err(FerimentyError::NotFound("missing".into()));
        }
        if let Some(p) = self.state.lock().unwrap().as_ref().filter(|p| p.id == *id) {
            return Ok(p.clone());
        }
        Ok(builders::sample_project(
            id.as_str(),
            "demo",
            FixedClock::default_instant(),
        ))
    }
}

fn beat() -> Beat {
    serde_json::from_value(json!({
        "id": "b01", "texto_narracion": "hola", "concepto": "c", "tipo": "solo",
        "emocion": "neutral", "fase": "gancho", "personajes_presentes": [],
        "duracion_estimada_seg": 1.0, "audio": null, "escena": null
    }))
    .unwrap()
}

#[async_trait]
impl ProjectService for Mock {
    async fn create(&self, _: CreateProject) -> Result<ProjectSummary, FerimentyError> {
        self.check()?;
        Ok(ProjectSummary {
            id: ProjectId::new("p1"),
            nombre: "demo".into(),
            estado: PipelineState::Borrador,
            actualizado_en: FixedClock::default_instant(),
        })
    }
    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError> {
        self.check()?;
        Ok(vec![])
    }
    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError> {
        self.project(id)
    }
    async fn update(
        &self,
        id: &ProjectId,
        patch: ProjectPatch,
        expected: Option<u64>,
    ) -> Result<Project, FerimentyError> {
        let mut p = self.project(id)?;
        match expected {
            Some(e) if e != p.version => Err(FerimentyError::Conflict {
                expected: e,
                actual: p.version,
            }),
            _ => {
                let tracked = self.state.lock().unwrap().is_some();
                if let (Some(ajustes), true) = (patch.ajustes, tracked) {
                    p.ajustes = ajustes;
                    p.version += 1;
                    *self.state.lock().unwrap() = Some(p.clone());
                }
                Ok(p)
            }
        }
    }
    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        self.project(id).map(|_| ())
    }
    async fn status(&self, id: &ProjectId) -> Result<PipelineStatus, FerimentyError> {
        self.project(id)?;
        Ok(serde_json::from_str(include_str!(
            "../../ferimenty-domain/src/model/fixtures/pipeline_status.json"
        ))
        .unwrap())
    }
}

#[async_trait]
impl PipelineService for Mock {
    async fn run_stage(&self, id: &ProjectId, _: Stage) -> Result<JobId, FerimentyError> {
        self.project(id).map(|_| JobId::new("j1"))
    }
    async fn run_all(&self, id: &ProjectId, _: bool) -> Result<JobId, FerimentyError> {
        self.project(id).map(|_| JobId::new("j1"))
    }
    async fn export_videos(
        &self,
        id: &ProjectId,
        _: ferimenty_ports::ExportVideos,
    ) -> Result<JobId, FerimentyError> {
        self.project(id).map(|_| JobId::new("j1"))
    }
    async fn cancel(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        self.project(id).map(|_| ())
    }
    async fn cancel_job(&self, _: &JobId) -> Result<(), FerimentyError> {
        self.check()
    }
    async fn approve_script(
        &self,
        id: &ProjectId,
        _: u32,
    ) -> Result<PipelineState, FerimentyError> {
        self.project(id).map(|_| PipelineState::GuionAprobado)
    }
    async fn refresh_memory(
        &self,
        id: &ProjectId,
        _: Option<u32>,
    ) -> Result<JobId, FerimentyError> {
        self.project(id).map(|_| JobId::new("j1"))
    }
    async fn reopen_from(
        &self,
        id: &ProjectId,
        stage: Stage,
    ) -> Result<Vec<StaleMark>, FerimentyError> {
        self.project(id)?;
        Ok(vec![StaleMark {
            stage,
            beat_id: None,
            artifact: "audio".into(),
        }])
    }
    async fn submit_script(
        &self,
        _: &ProjectId,
        _: Vec<ScriptParagraph>,
        _: Option<u64>,
    ) -> Result<ScriptSubmitReport, FerimentyError> {
        unimplemented!()
    }
    async fn submit_beats(
        &self,
        _: &ProjectId,
        _: Vec<BeatInput>,
        _: Option<u64>,
    ) -> Result<ValidationReport, FerimentyError> {
        unimplemented!()
    }
    async fn get_job(&self, job: &JobId) -> Result<Job, FerimentyError> {
        self.check()?;
        Ok(builders::sample_job(
            job.as_str(),
            "p1",
            JobStatus::Running,
            FixedClock::default_instant(),
        ))
    }
}

fn report(ok: bool) -> ValidationReport {
    ValidationReport {
        ok,
        ..Default::default()
    }
}

#[async_trait]
impl SceneEditService for Mock {
    async fn list_scenes(&self, id: &ProjectId) -> Result<Vec<SceneSummary>, FerimentyError> {
        self.project(id).map(|_| vec![])
    }
    async fn get_scene(&self, id: &ProjectId, b: &BeatId) -> Result<Beat, FerimentyError> {
        self.project(id)?;
        if b.as_str() == "b99" {
            return Err(FerimentyError::NotFound("beat b99".into()));
        }
        Ok(beat())
    }
    async fn scene_brief(
        &self,
        id: &ProjectId,
        b: &BeatId,
        _: ShotKind,
    ) -> Result<SceneBriefView, FerimentyError> {
        self.project(id)?;
        Err(FerimentyError::NotFound(format!("brief de {b}")))
    }
    async fn scene_prompt(
        &self,
        id: &ProjectId,
        b: &BeatId,
    ) -> Result<ScenePromptView, FerimentyError> {
        self.project(id)?;
        Err(FerimentyError::NotFound(format!("prompt de {b}")))
    }
    async fn check_direction(
        &self,
        id: &ProjectId,
        _: &BeatId,
        direction: SceneDirection,
    ) -> Result<DirectionCheck, FerimentyError> {
        self.project(id)?;
        Ok(DirectionCheck {
            direction,
            warnings: vec![],
            image_prompt: None,
            author_prompt: "p".into(),
        })
    }
    async fn regenerate_image_with_direction(
        &self,
        id: &ProjectId,
        _: &BeatId,
        _: SceneDirection,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        self.outcome(id, Some("j4"))
    }
    async fn redo_scene(
        &self,
        id: &ProjectId,
        _: &BeatId,
        what: RedoScene,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        if !(what.narracion || what.imagen || what.voz) {
            return Err(FerimentyError::Validation(report(false)));
        }
        self.outcome(id, Some("j5"))
    }
    async fn edit_narration(
        &self,
        id: &ProjectId,
        _: &BeatId,
        edit: NarrationEdit,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        self.outcome(
            id,
            (edit.regenerar_voz || edit.regenerar_imagen).then_some("j6"),
        )
    }
    async fn set_scene_voice(
        &self,
        id: &ProjectId,
        _: &BeatId,
        voice_id: Option<String>,
        regenerate: bool,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        if voice_id.as_deref() == Some("nope") {
            return Err(FerimentyError::Validation(report(false)));
        }
        self.outcome(id, regenerate.then_some("j7"))
    }
    async fn revert_scene_image(
        &self,
        id: &ProjectId,
        b: &BeatId,
        revision: u32,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        if revision == 99 {
            return Err(FerimentyError::NotFound(format!("revisión de {b}")));
        }
        self.outcome(id, None)
    }
    async fn submit_scene_spec(
        &self,
        id: &ProjectId,
        _: &BeatId,
        spec: Value,
        _: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        self.project(id)?;
        if spec["bad"] == true {
            return Err(FerimentyError::Validation(report(false)));
        }
        Ok(SceneSubmitReport {
            ok: true,
            validation: report(true),
            spec_hash: Some("h".into()),
            auto_fixes_applied: vec![],
            png: None,
        })
    }
    async fn submit_scene_spec_with_level(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        spec: Value,
        level: ValidateLevel,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        let mut submitted = self
            .submit_scene_spec(id, beat, spec, expected_version)
            .await?;
        if level == ValidateLevel::Full {
            submitted.png = Some(self.capture_scene(id, beat, 1).await?);
        }
        Ok(submitted)
    }
    async fn validate_scene(
        &self,
        id: &ProjectId,
        _: &BeatId,
        _: ValidateLevel,
    ) -> Result<ValidationReport, FerimentyError> {
        self.project(id).map(|_| report(true))
    }
    async fn capture_scene(
        &self,
        id: &ProjectId,
        _: &BeatId,
        _: u32,
    ) -> Result<PngArtifact, FerimentyError> {
        self.project(id)?;
        Ok(serde_json::from_value(
            json!({"ruta":"png/s01.png","ancho":1080,"alto":1920,"sha256":"a","input_hash":"b"}),
        )
        .unwrap())
    }
    async fn capture_scene_with_report(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        scale: u32,
    ) -> Result<(PngArtifact, ValidationReport), FerimentyError> {
        Ok((self.capture_scene(id, beat, scale).await?, report(true)))
    }
    async fn regenerate_scene(
        &self,
        id: &ProjectId,
        _: &BeatId,
        _: RegenMode,
    ) -> Result<JobId, FerimentyError> {
        self.project(id).map(|_| JobId::new("j2"))
    }
    async fn regenerate_voice(&self, id: &ProjectId, _: &BeatId) -> Result<JobId, FerimentyError> {
        self.project(id).map(|_| JobId::new("j3"))
    }
    async fn edit_beat(
        &self,
        id: &ProjectId,
        _: &BeatId,
        _: BeatPatch,
    ) -> Result<Beat, FerimentyError> {
        self.project(id).map(|_| beat())
    }
    async fn add_beat(
        &self,
        id: &ProjectId,
        _: Option<BeatId>,
        _: BeatInput,
    ) -> Result<BeatId, FerimentyError> {
        self.project(id).map(|_| BeatId::new("b02"))
    }
    async fn delete_beat(&self, id: &ProjectId, _: &BeatId) -> Result<(), FerimentyError> {
        self.project(id).map(|_| ())
    }
    async fn reorder_beats(
        &self,
        id: &ProjectId,
        order: Vec<BeatId>,
    ) -> Result<(), FerimentyError> {
        self.project(id)?;
        if order.len() != 1 {
            return Err(FerimentyError::Validation(report(false)));
        }
        Ok(())
    }
}

#[async_trait]
impl CatalogService for Mock {
    async fn styles(&self) -> Vec<StylePresetInfo> {
        vec![]
    }
    async fn tones(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
    async fn restrictions(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
    async fn templates(&self, _: Option<&str>) -> Vec<TemplateInfo> {
        vec![]
    }
    async fn voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        Ok(vec![VoiceInfo::new(
            "Paulina", "Paulina", "es-MX", "builtin",
        )])
    }
    async fn voice_preview(&self, id: &str) -> Result<Vec<u8>, FerimentyError> {
        if id == "Paulina" {
            Ok(b"RIFF\x24\0\0\0WAVEfmt ".to_vec())
        } else {
            Err(FerimentyError::NotFound(format!("voz {id}")))
        }
    }
    fn voice_cloning_available(&self) -> bool {
        false
    }
    async fn health(&self) -> HealthReport {
        HealthReport {
            status: "ok".into(),
            version: "0".into(),
            adapters: BTreeMap::new(),
            tools: BTreeMap::new(),
            esfuerzos_disponibles: vec![],
            vision_local_disponible: false,
            difusion_local_disponible: false,
            carpeta_entrega: None,
        }
    }
}

fn ev(seq: u64) -> ProgressEvent {
    ProgressEvent {
        seq,
        project_id: ProjectId::new("p1"),
        ts: FixedClock::default_instant(),
        job_id: None,
        kind: EventKind::StageStarted {
            stage: Stage::Script,
        },
    }
}

#[async_trait]
impl EventQuery for Mock {
    async fn since(&self, _: &ProjectId, after: u64) -> Result<Vec<ProgressEvent>, FerimentyError> {
        self.check()?;
        Ok((1..=3).filter(|s| *s > after).map(ev).collect())
    }
    fn subscribe(&self, _: &ProjectId) -> BoxStream<'static, ProgressEvent> {
        futures::stream::empty().boxed()
    }
}

#[async_trait]
impl ArtifactStore for Mock {
    async fn resolve(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        if rel.contains("..") {
            return Err(FerimentyError::PathDenied(rel.into()));
        }
        Ok(self.root.join(id.as_str()).join(rel))
    }
    async fn put_bytes(
        &self,
        id: &ProjectId,
        rel: &str,
        bytes: &[u8],
    ) -> Result<String, FerimentyError> {
        let path = self.resolve(id, rel).await?;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
        Ok(ferimenty_domain::logic::hash::sha256_hex(bytes))
    }
    async fn remove_file(&self, id: &ProjectId, rel: &str) -> Result<(), FerimentyError> {
        let path = self.resolve(id, rel).await?;
        let _ = std::fs::remove_file(path);
        Ok(())
    }
    async fn exists(&self, _: &ProjectId, _: &str) -> bool {
        true
    }
    async fn remove_project(&self, _: &ProjectId) -> Result<(), FerimentyError> {
        Ok(())
    }
    async fn list_renders(&self, id: &ProjectId) -> Result<Vec<RenderFile>, FerimentyError> {
        self.check()?;
        Ok(vec![RenderFile {
            nombre: "video_v1.mp4".into(),
            url: format!("/media/proyectos/{id}/renders/video_v1.mp4"),
            bytes: 100,
            creado_en: FixedClock::default_instant(),
        }])
    }
}

#[async_trait]
impl ferimenty_ports::LocalEnvironment for Mock {
    async fn hardware(&self) -> Result<Value, FerimentyError> {
        self.check()?;
        Ok(
            json!({"sistema": "macos", "cpu": "Apple M2", "nucleos": 8, "ram_gib": 8.0, "ram_libre_gib": 2.0,
                  "gpus": [], "recomendacion": null}),
        )
    }
    async fn probe_servers(&self) -> Value {
        json!({"servidores": [{"nombre": "Ollama", "url": "http://127.0.0.1:11434", "modelos": ["m"]}]})
    }
}

#[async_trait]
impl ferimenty_ports::IllustrationService for Mock {
    async fn refresh_marks(
        &self,
        id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::SceneMark>, FerimentyError> {
        self.project(id)?;
        Ok(vec![ferimenty_domain::SceneMark {
            beat_id: "b01".into(),
            reason: ferimenty_domain::MarkReason::SubjectMissing,
            auto: true,
        }])
    }
    async fn set_manual_marks(
        &self,
        id: &ProjectId,
        beats: Vec<ferimenty_domain::BeatId>,
    ) -> Result<Vec<ferimenty_domain::SceneMark>, FerimentyError> {
        self.project(id)?;
        if beats.iter().any(|b| b.as_str() == "b99") {
            return Err(FerimentyError::NotFound("beat b99".into()));
        }
        Ok(beats
            .iter()
            .map(|b| ferimenty_domain::SceneMark {
                beat_id: b.as_str().into(),
                reason: ferimenty_domain::MarkReason::Manual,
                auto: false,
            })
            .collect())
    }
    async fn illustration_tasks(
        &self,
        id: &ProjectId,
    ) -> Result<ferimenty_ports::IllustrationTasks, FerimentyError> {
        self.project(id)?;
        Ok(ferimenty_ports::IllustrationTasks {
            mode: ferimenty_domain::AiMode::Hibrido,
            style: None,
            width: 1080,
            height: 1920,
            rules: ferimenty_ports::IllustrationRules {
                viewbox: "0 0 100 100".into(),
                max_bytes: 16384,
                max_nodes: 40,
                allowed_elements: vec!["path".into()],
                palette: vec!["ink".into()],
                notes: vec![],
            },
            tasks: vec![],
        })
    }
    async fn submit_illustration(
        &self,
        _: &ProjectId,
        _: &ferimenty_domain::BeatId,
        _: String,
        _: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        unimplemented!()
    }
    async fn submit_scene_art_with_background(
        &self,
        _: &ProjectId,
        _: &ferimenty_domain::BeatId,
        _: String,
        _: Option<ferimenty_domain::ArtMotion>,
        _: Option<ferimenty_domain::ArtBackdrop>,
        _: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        unimplemented!()
    }
    async fn style_reference(
        &self,
        _: &ProjectId,
        _: &str,
    ) -> Result<(String, Vec<u8>), FerimentyError> {
        unimplemented!()
    }
}

struct Fx {
    app: Router,
    mock: Arc<Mock>,
    _dir: tempfile::TempDir,
}

fn fx() -> Fx {
    let dir = tempfile::tempdir().unwrap();
    let front = dir.path().join("front");
    std::fs::create_dir_all(front.join("js")).unwrap();
    std::fs::write(front.join("index.html"), "<html>ok</html>").unwrap();
    for f in [
        "proyecto.html",
        "editor.html",
        "arranque.html",
        "configuracion.html",
    ] {
        std::fs::write(front.join(f), "x").unwrap();
    }
    std::fs::create_dir_all(front.join("legal")).unwrap();
    std::fs::write(front.join("legal/index.html"), "legal").unwrap();
    std::fs::write(front.join("legal/acuerdo-de-usuario.html"), "acuerdo").unwrap();
    std::fs::write(front.join("js/a.js"), "1").unwrap();
    let media = dir.path().join("data/p1/renders");
    std::fs::create_dir_all(&media).unwrap();
    std::fs::write(media.join("video_v1.mp4"), (0..100u8).collect::<Vec<_>>()).unwrap();
    let mock = Arc::new(Mock {
        fail: Mutex::new(None),
        root: dir.path().join("data"),
        state: Mutex::new(None),
        first: Mutex::new(Vec::new()),
    });
    let state = HttpState {
        account: Arc::new(MockAccount {
            calls: Mutex::new(Vec::new()),
        }),
        first_run: mock.clone(),
        projects: mock.clone(),
        pipeline: mock.clone(),
        scenes: mock.clone(),
        catalog: mock.clone(),
        events: mock.clone(),
        artifacts: mock.clone(),
        environment: mock.clone(),
        illustration: mock.clone(),
    };
    Fx {
        app: router(state, &front),
        mock,
        _dir: dir,
    }
}

async fn call(
    f: &Fx,
    method: Method,
    uri: &str,
    body: Option<Value>,
    hdrs: &[(&str, &str)],
) -> Response {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "127.0.0.1:8787");
    for (k, v) in hdrs {
        b = b.header(*k, *v);
    }
    let body = match body {
        Some(v) => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    f.app.clone().oneshot(b.body(body).unwrap()).await.unwrap()
}

async fn json_of(r: Response) -> Value {
    serde_json::from_slice(&to_bytes(r.into_body(), 1 << 20).await.unwrap()).unwrap()
}

#[tokio::test]
async fn every_route_answers_with_its_status() {
    let f = fx();
    let spec = json!({"a": 1});
    let cases: Vec<(Method, &str, Option<Value>, u16)> = vec![
        (Method::GET, "/api/salud", None, 200),
        (Method::GET, "/api/sistema", None, 200),
        (Method::GET, "/api/equipo", None, 200),
        (Method::GET, "/api/conexiones/sondeo", None, 200),
        (Method::GET, "/api/arranque", None, 200),
        (
            Method::POST,
            "/api/arranque/terminos",
            Some(json!({"version": "2026-12-10"})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/terminos",
            Some(json!({"version": "1999"})),
            422,
        ),
        (
            Method::POST,
            "/api/arranque/modelo-local/instalar",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/arranque/modelo-local/cancelar",
            Some(json!({})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/modelo-local/omitir",
            Some(json!({})),
            200,
        ),
        (Method::GET, "/api/proyectos/p1/variantes", None, 500),
        (
            Method::POST,
            "/api/proyectos/p1/variantes",
            Some(json!({"language": "en"})),
            500,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/variantes",
            Some(json!({"idioma": "en"})),
            422,
        ),
        (Method::GET, "/api/proyectos/p1/publicacion", None, 500),
        (Method::POST, "/api/entrega/abrir", Some(json!({})), 404),
        (
            Method::POST,
            "/api/arranque/vision-local/cancelar",
            Some(json!({})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/vision-local/omitir",
            Some(json!({})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/difusion-local/cancelar",
            Some(json!({})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/difusion-local/omitir",
            Some(json!({})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/conectar-ia",
            Some(json!({"client": "auto"})),
            200,
        ),
        (
            Method::POST,
            "/api/arranque/conectar-ia",
            Some(json!({"client": "otro"})),
            400,
        ),
        (Method::GET, "/api/presets-estilo", None, 200),
        (Method::GET, "/api/tonos-guion", None, 200),
        (Method::GET, "/api/restricciones-guion", None, 200),
        (Method::GET, "/api/voces", None, 200),
        (Method::GET, "/api/voces/Paulina/preview", None, 200),
        (Method::GET, "/api/voces/Nadie/preview", None, 404),
        (Method::GET, "/api/proyectos", None, 200),
        (
            Method::POST,
            "/api/proyectos",
            Some(json!({"nombre":"n","prompt_inicial":"p","duracion_objetivo_seg":60})),
            201,
        ),
        (Method::GET, "/api/proyectos/p1", None, 200),
        (
            Method::PATCH,
            "/api/proyectos/p1",
            Some(json!({"nombre":"x"})),
            200,
        ),
        (Method::DELETE, "/api/proyectos/p1", None, 200),
        (Method::GET, "/api/proyectos/p1/estado", None, 200),
        (
            Method::GET,
            "/api/proyectos/p1/progreso?despues=1",
            None,
            200,
        ),
        (Method::GET, "/api/proyectos/p1/renders", None, 200),
        (
            Method::POST,
            "/api/proyectos/p1/etapas/guion",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/etapas/segmentar",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/etapas/audio",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/etapas/imagenes",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/etapas/ensamblar",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/etapas/nada",
            Some(json!({})),
            404,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/correr-automatico",
            Some(json!({"force_approve":true})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/cancelar",
            Some(json!({})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/guion/aprobar",
            Some(json!({"version":1})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/reabrir",
            Some(json!({"desde":"voice"})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/reabrir",
            Some(json!({"desde":"assemble"})),
            400,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/nodos",
            Some(json!({"texto_narracion":"hola"})),
            201,
        ),
        (
            Method::PATCH,
            "/api/proyectos/p1/nodos/b01",
            Some(json!({"concepto":"z"})),
            200,
        ),
        (Method::DELETE, "/api/proyectos/p1/nodos/b01", None, 200),
        (
            Method::POST,
            "/api/proyectos/p1/nodos/reordenar",
            Some(json!({"orden":["b01"]})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/nodos/reordenar",
            Some(json!({"orden":["b01","b02"]})),
            400,
        ),
        (Method::GET, "/api/proyectos/p1/escenas", None, 200),
        (Method::GET, "/api/proyectos/p1/escenas/b01", None, 200),
        (Method::GET, "/api/proyectos/p1/escenas/b99", None, 404),
        (
            Method::GET,
            "/api/proyectos/p1/escenas/b01/brief",
            None,
            404,
        ),
        (
            Method::GET,
            "/api/proyectos/p1/escenas/b01/brief?shot=nope",
            None,
            400,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/spec",
            Some(spec.clone()),
            200,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/spec?nivel=completo",
            Some(spec),
            200,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/spec",
            Some(json!({"bad":true})),
            422,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/validar",
            Some(json!({"nivel":"esquema"})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/validar",
            Some(json!({"nivel":"?"})),
            422,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/movimiento/vista-previa",
            Some(json!({"tiempos":[2.0]})),
            400,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/movimiento/vista-previa",
            Some(json!({"tiempos":[]})),
            400,
        ),
        (
            Method::GET,
            "/api/proyectos/p1/escenas/b01/prompt",
            None,
            404,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/prompt/validar",
            Some(json!({"direction":{"action":"a","focal_point":"f","composition":"c"}})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/prompt/validar",
            Some(json!({"direction":{"action":"a"}})),
            422,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/prompt",
            Some(
                json!({"direction":{"action":"a","focal_point":"f","composition":"c","user_note":"n"}}),
            ),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/rehacer",
            Some(json!({})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/rehacer",
            Some(json!({"narracion":false,"imagen":false,"voz":false})),
            422,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/narracion",
            Some(json!({"texto":"hola","regenerar_voz":false})),
            200,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/narracion",
            Some(json!({"texto":"hola"})),
            202,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/voz",
            Some(json!({"voice_id":"default"})),
            202,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/voz",
            Some(json!({"voice_id":null,"regenerar":false})),
            200,
        ),
        (
            Method::PUT,
            "/api/proyectos/p1/escenas/b01/voz",
            Some(json!({"voice_id":"nope"})),
            422,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/imagen/revertir",
            Some(json!({"revision":1})),
            200,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/escenas/b01/imagen/revertir",
            Some(json!({"revision":99})),
            404,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/nodos/b01/regenerar-imagen",
            Some(json!({"modo":"plantilla"})),
            202,
        ),
        (
            Method::POST,
            "/api/proyectos/p1/nodos/b01/regenerar-audio",
            Some(json!({})),
            202,
        ),
        (Method::GET, "/api/trabajos/j1", None, 200),
        (Method::GET, "/api/proyectos/missing", None, 404),
        (Method::GET, "/api/nada", None, 404),
        (Method::GET, "/", None, 200),
        (Method::GET, "/proyecto.html", None, 200),
        (Method::GET, "/editor.html", None, 200),
        (Method::GET, "/arranque.html", None, 200),
        (Method::GET, "/configuracion.html", None, 200),
        (Method::GET, "/legal/", None, 200),
        (Method::GET, "/legal/acuerdo-de-usuario.html", None, 200),
        (Method::GET, "/js/a.js", None, 200),
        (Method::GET, "/js/../index.html", None, 404),
        (
            Method::GET,
            "/media/proyectos/p1/renders/video_v1.mp4",
            None,
            200,
        ),
        (
            Method::GET,
            "/media/proyectos/p1/renders/nope.mp4",
            None,
            404,
        ),
        (Method::GET, "/media/proyectos/p1/otro/x.mp4", None, 404),
        (
            Method::GET,
            "/media/proyectos/p1/renders/..%2Fx.mp4",
            None,
            403,
        ),
        (Method::GET, "/media/proyectos/p1/renders/x.exe", None, 403),
    ];
    for (m, uri, body, status) in cases {
        let r = call(&f, m.clone(), uri, body, &[]).await;
        assert_eq!(r.status().as_u16(), status, "{m} {uri}");
        if status >= 400 && uri.starts_with("/api") {
            assert_eq!(
                r.headers()[header::CONTENT_TYPE],
                "application/problem+json",
                "{uri}"
            );
        }
    }
}

#[tokio::test]
async fn domain_errors_map_to_http_codes() {
    let f = fx();
    let ok_report = report(false);
    let cases: Vec<(FerimentyError, u16, &str)> = vec![
        (FerimentyError::NotFound("x".into()), 404, "NOT_FOUND"),
        (
            FerimentyError::StageRunning("p1".into()),
            409,
            "STAGE_RUNNING",
        ),
        (
            FerimentyError::InvalidTransition {
                from: PipelineState::Borrador,
                to: PipelineState::Ensamblado,
            },
            409,
            "INVALID_TRANSITION",
        ),
        (
            FerimentyError::ResourceBusy("gpu".into()),
            409,
            "RESOURCE_BUSY",
        ),
        (
            FerimentyError::Conflict {
                expected: 1,
                actual: 2,
            },
            409,
            "CONFLICT",
        ),
        (FerimentyError::Validation(ok_report), 422, "SCHEMA_INVALID"),
        (
            FerimentyError::External {
                service: "s".into(),
                message: "m".into(),
                retryable: true,
            },
            502,
            "EXTERNAL",
        ),
        (
            FerimentyError::ToolMissing("ffmpeg".into()),
            503,
            "TOOL_MISSING",
        ),
        (FerimentyError::Internal("secreto".into()), 500, "INTERNAL"),
    ];
    for (err, status, code) in cases {
        *f.mock.fail.lock().unwrap() = Some(err);
        let r = call(
            &f,
            Method::POST,
            "/api/proyectos/p1/etapas/guion",
            Some(json!({})),
            &[],
        )
        .await;
        assert_eq!(r.status().as_u16(), status, "{code}");
        let body = json_of(r).await;
        assert_eq!(body["code"], code);
        assert!(!body["message"].to_string().contains("secreto"));
    }
}

#[tokio::test]
async fn if_match_gives_412_and_bad_values_400() {
    let f = fx();
    let patch = Some(json!({"nombre":"x"}));
    let r = call(
        &f,
        Method::PATCH,
        "/api/proyectos/p1",
        patch.clone(),
        &[("if-match", "5")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(json_of(r).await["code"], "CONFLICT");
    let r = call(
        &f,
        Method::PATCH,
        "/api/proyectos/p1",
        patch.clone(),
        &[("if-match", "1")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
    let r = call(
        &f,
        Method::PATCH,
        "/api/proyectos/p1",
        patch.clone(),
        &[("if-match", "abc")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    // Sin If-Match, un conflicto del servicio es 409.
    *f.mock.fail.lock().unwrap() = Some(FerimentyError::Conflict {
        expected: 1,
        actual: 2,
    });
    let r = call(&f, Method::PATCH, "/api/proyectos/p1", patch, &[]).await;
    assert_eq!(r.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn bad_json_is_400_wrong_shape_is_422_and_big_body_413() {
    let f = fx();
    let mut req = Request::builder()
        .method(Method::POST)
        .uri("/api/proyectos")
        .header(header::HOST, "localhost")
        .header(header::CONTENT_TYPE, "application/json");
    req = req.header("x", "y");
    let r = f
        .app
        .clone()
        .oneshot(req.body(Body::from("{")).unwrap())
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    let r = call(
        &f,
        Method::POST,
        "/api/proyectos",
        Some(json!({"nombre": 3})),
        &[],
    )
    .await;
    assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let big =
        json!({"nombre": "a".repeat(200_000), "prompt_inicial": "p", "duracion_objetivo_seg": 60});
    let r = call(&f, Method::POST, "/api/proyectos", Some(big), &[]).await;
    assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn security_headers_host_and_origin() {
    let f = fx();
    let r = call(&f, Method::GET, "/", None, &[]).await;
    let h = r.headers();
    assert!(
        h[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("script-src 'self'")
    );
    assert!(
        !h[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("unsafe-inline")
    );
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(h[header::CACHE_CONTROL], "no-store");
    let r = f
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/salud")
                .header(header::HOST, "evil.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let r = call(
        &f,
        Method::POST,
        "/api/proyectos/p1/cancelar",
        Some(json!({})),
        &[("origin", "http://evil.example")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let r = call(
        &f,
        Method::POST,
        "/api/proyectos/p1/cancelar",
        Some(json!({})),
        &[("origin", "http://127.0.0.1:8787")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
}

#[tokio::test]
async fn media_supports_range_and_errors() {
    let f = fx();
    let uri = "/media/proyectos/p1/renders/video_v1.mp4";
    let r = call(&f, Method::GET, uri, None, &[("range", "bytes=10-19")]).await;
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(r.headers()[header::CONTENT_RANGE], "bytes 10-19/100");
    assert_eq!(r.headers()[header::CONTENT_TYPE], "video/mp4");
    assert_eq!(
        to_bytes(r.into_body(), 100).await.unwrap().as_ref(),
        (10..20u8).collect::<Vec<_>>()
    );
    let r = call(&f, Method::GET, uri, None, &[("range", "bytes=-5")]).await;
    assert_eq!(r.headers()[header::CONTENT_RANGE], "bytes 95-99/100");
    let r = call(&f, Method::GET, uri, None, &[("range", "bytes=500-600")]).await;
    assert_eq!(r.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    let r = call(&f, Method::GET, uri, None, &[]).await;
    assert_eq!(r.headers()[header::ACCEPT_RANGES], "bytes");
    let rr = call(&f, Method::GET, "/api/proyectos/p1/renders", None, &[]).await;
    assert_eq!(json_of(rr).await[0]["nombre"], "video_v1.mp4");
}

#[tokio::test]
async fn sse_replays_after_last_event_id() {
    let f = fx();
    let r = call(
        &f,
        Method::GET,
        "/api/proyectos/p1/eventos",
        None,
        &[("last-event-id", "1")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
    assert!(
        r.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/event-stream")
    );
    let text = String::from_utf8(to_bytes(r.into_body(), 1 << 16).await.unwrap().to_vec()).unwrap();
    assert!(!text.contains("id: 1\n"), "{text}");
    assert!(
        text.contains("id: 2\n") && text.contains("id: 3\n"),
        "{text}"
    );
    assert!(text.contains("event: stage_started"));
    let r = call(
        &f,
        Method::GET,
        "/api/proyectos/p1/eventos",
        None,
        &[("last-event-id", "x")],
    )
    .await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    let r = call(&f, Method::GET, "/api/proyectos/missing/eventos", None, &[]).await;
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
    let r = call(
        &f,
        Method::GET,
        "/api/proyectos/p1/progreso?despues=2",
        None,
        &[],
    )
    .await;
    let b = json_of(r).await;
    assert_eq!(b["eventos"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn voice_catalog_declares_cloning_unavailable_and_preview_is_wav() {
    let f = fx();
    let list = json_of(call(&f, Method::GET, "/api/voces", None, &[]).await).await;
    assert_eq!(list["voces"][0]["id"], "Paulina");
    assert_eq!(list["clonacion"]["disponible"], false);
    assert_eq!(list["clonacion"]["estado"], "proximamente");
    let r = call(&f, Method::GET, "/api/voces/Paulina/preview", None, &[]).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()[header::CONTENT_TYPE], "audio/wav");
    assert_eq!(&to_bytes(r.into_body(), 1024).await.unwrap()[..4], b"RIFF");
    let r = call(&f, Method::GET, "/api/voces/Nadie/preview", None, &[]).await;
    assert_eq!(r.status(), 404);
    assert_eq!(
        r.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    // No hay ruta de subida: la clonación no existe hasta que haya motor y consentimiento.
    let r = call(&f, Method::POST, "/api/voces", Some(json!({})), &[]).await;
    assert_eq!(r.status(), 405);
}

#[tokio::test]
async fn first_run_merges_the_voice_state_and_forwards_each_action() {
    let f = fx();
    let v = json_of(call(&f, Method::GET, "/api/arranque", None, &[]).await).await;
    // La voz sale del catálogo (el simulado no tiene motor) y `completo` la usa.
    assert_eq!(v["voz"]["estado"], "no_aplica");
    assert_eq!(v["completo"], false);
    assert_eq!(v["version_documentos"], "2026-12-10");
    let r = call(
        &f,
        Method::POST,
        "/api/arranque/terminos",
        Some(json!({"version": "2026-12-10"})),
        &[],
    )
    .await;
    assert_eq!(r.status(), 200);
    let v = json_of(r).await;
    assert_eq!(v["terminos"]["aceptados"], true);
    assert!(v["voz"].is_object());
    let bad = call(
        &f,
        Method::POST,
        "/api/arranque/terminos",
        Some(json!({"version": "x"})),
        &[],
    )
    .await;
    assert_eq!(bad.status(), 422);
    // El cuerpo es obligatorio en términos y el cliente se valida.
    let r = call(
        &f,
        Method::POST,
        "/api/arranque/terminos",
        Some(json!({})),
        &[],
    )
    .await;
    assert!(r.status().is_client_error());
    for path in ["instalar", "cancelar", "omitir"] {
        call(
            &f,
            Method::POST,
            &format!("/api/arranque/modelo-local/{path}"),
            Some(json!({})),
            &[],
        )
        .await;
    }
    let r = call(
        &f,
        Method::POST,
        "/api/arranque/conectar-ia",
        Some(json!({})),
        &[],
    )
    .await;
    let c = json_of(r).await;
    assert_eq!(c["resultados"][0]["resultado"], "registrado");
    assert_eq!(c["reiniciar"][0], "Codex");
    let r = call(
        &f,
        Method::POST,
        "/api/arranque/conectar-ia",
        Some(json!({"client": "codex", "replace": true})),
        &[],
    )
    .await;
    assert_eq!(r.status(), StatusCode::OK);
    let log = f.mock.first.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            "terminos",
            "instalar",
            "cancelar",
            "omitir",
            "conectar:auto:false",
            "conectar:codex:true"
        ]
    );
}

#[tokio::test]
async fn hardware_and_probe_report_only_what_the_screen_needs() {
    let f = fx();
    let hw = json_of(call(&f, Method::GET, "/api/equipo", None, &[]).await).await;
    assert!(hw["sistema"].is_string() && hw["gpus"].is_array());
    // Nada de identificadores del equipo: solo CPU, memoria y tarjetas con nombre y memoria.
    for key in hw.as_object().unwrap().keys() {
        assert!(
            [
                "sistema",
                "cpu",
                "nucleos",
                "ram_gib",
                "ram_libre_gib",
                "gpus",
                "recomendacion"
            ]
            .contains(&key.as_str()),
            "{key}"
        );
    }
    let probe = json_of(call(&f, Method::GET, "/api/conexiones/sondeo", None, &[]).await).await;
    assert!(probe["servidores"].is_array());
    for server in probe["servidores"].as_array().unwrap() {
        assert!(
            server["url"]
                .as_str()
                .unwrap()
                .starts_with("http://127.0.0.1:")
        );
    }
}

// ------------------------------------------------------------------ referencias del estilo propio

fn png(extra: u8) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    b.extend(std::iter::repeat_n(extra, 64));
    b
}

async fn upload(f: &Fx, id: &str, name: &str, bytes: Vec<u8>) -> Response {
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!(
            "/api/proyectos/{id}/estilo/referencias?nombre={name}"
        ))
        .header(header::HOST, "127.0.0.1:8787")
        .body(Body::from(bytes))
        .unwrap();
    f.app.clone().oneshot(req).await.unwrap()
}

fn style_project(f: &Fx, mode: ferimenty_domain::AiMode) {
    let mut p = builders::sample_project("p1", "demo", FixedClock::default_instant());
    p.ajustes.ia.mode = mode;
    *f.mock.state.lock().unwrap() = Some(p);
}

fn references(f: &Fx) -> Vec<ferimenty_domain::StyleReference> {
    f.mock
        .state
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|p| p.ajustes.ia.style.clone())
        .map(|s| s.references)
        .unwrap_or_default()
}

#[tokio::test]
async fn style_references_accept_real_images_once_and_store_them_in_the_project() {
    let f = fx();
    style_project(&f, ferimenty_domain::AiMode::Optimizado);
    let first = upload(&f, "p1", "mi%20estilo.png", png(1)).await;
    assert_eq!(first.status(), 201);
    let body = json_of(first).await;
    assert_eq!(body["mime"], "image/png");
    assert_eq!(body["name"], "mi estilo.png");
    assert_eq!(body["id"].as_str().unwrap().len(), 32);
    // La misma imagen otra vez es la misma referencia (id = huella), no una cuarta.
    assert_eq!(upload(&f, "p1", "otra", png(1)).await.status(), 200);
    assert_eq!(references(&f).len(), 1);
    let on_disk = f._dir.path().join(format!(
        "data/p1/estilo/{}.png",
        body["id"].as_str().unwrap()
    ));
    assert!(on_disk.is_file());
    // Se sirve desde el origen del propio proyecto, con tipo de imagen y sin interpretarse.
    let served = call(
        &f,
        Method::GET,
        &format!(
            "/media/proyectos/p1/estilo/{}.png",
            body["id"].as_str().unwrap()
        ),
        None,
        &[],
    )
    .await;
    assert_eq!(served.status(), 200);
    assert_eq!(served.headers()["content-type"], "image/png");
    assert_eq!(served.headers()["x-content-type-options"], "nosniff");
    // JPEG y WebP también se aceptan, por sus primeros bytes.
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    jpeg.extend([0u8; 32]);
    assert_eq!(upload(&f, "p1", "foto", jpeg).await.status(), 201);
    let mut webp = b"RIFF\x20\x00\x00\x00WEBPVP8 ".to_vec();
    webp.extend([0u8; 32]);
    assert_eq!(upload(&f, "p1", "web", webp).await.status(), 201);
    assert_eq!(references(&f).len(), 3);
}

#[tokio::test]
async fn style_references_reject_what_is_not_a_small_png_jpeg_or_webp() {
    let f = fx();
    style_project(&f, ferimenty_domain::AiMode::Detallado);
    for (name, bytes) in [
        (
            "svg",
            b"<svg xmlns='http://www.w3.org/2000/svg'><script>1</script></svg>".to_vec(),
        ),
        ("html", b"<html><script>alert(1)</script></html>".to_vec()),
        ("png-falso", b"GIF89a....".to_vec()),
        ("vacio", Vec::new()),
        ("enorme", {
            let mut b = png(0);
            b.resize(5 * 1024 * 1024 + 1, 0);
            b
        }),
    ] {
        let r = upload(&f, "p1", name, bytes).await;
        assert!(
            r.status() == 400 || r.status() == 413,
            "{name}: {}",
            r.status()
        );
    }
    assert!(references(&f).is_empty());
    // El nombre nunca llega a la ruta: una ruta como nombre queda como texto inocuo.
    let r = upload(&f, "p1", "..%2F..%2Fsecreto", png(9)).await;
    assert_eq!(r.status(), 201);
    let reference = &references(&f)[0];
    assert!(
        !reference.name.contains('/') && !reference.name.contains(".."),
        "{}",
        reference.name
    );
}

#[tokio::test]
async fn style_references_need_a_paid_ai_mode_and_at_most_four() {
    let f = fx();
    style_project(&f, ferimenty_domain::AiMode::Hibrido);
    let r = upload(&f, "p1", "a", png(1)).await;
    assert_eq!(
        r.status(),
        422,
        "en modo híbrido no se usa un estilo de IA de pago"
    );
    assert!(references(&f).is_empty());
    assert!(
        !f._dir.path().join("data/p1/estilo").exists(),
        "una imagen rechazada no deja archivos"
    );
    style_project(&f, ferimenty_domain::AiMode::Optimizado);
    for n in 0..4 {
        assert_eq!(upload(&f, "p1", "r", png(n)).await.status(), 201);
    }
    assert_eq!(upload(&f, "p1", "quinta", png(50)).await.status(), 422);
    assert_eq!(references(&f).len(), 4);
}

#[tokio::test]
async fn removing_a_reference_deletes_the_file_and_an_empty_style_disappears() {
    let f = fx();
    style_project(&f, ferimenty_domain::AiMode::Optimizado);
    let id = json_of(upload(&f, "p1", "a", png(7)).await).await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let file = f._dir.path().join(format!("data/p1/estilo/{id}.png"));
    assert!(file.is_file());
    for bad in ["no-es-un-id", "..%2F..", "0123456789abcdef0123456789abcdeg"] {
        let r = call(
            &f,
            Method::DELETE,
            &format!("/api/proyectos/p1/estilo/referencias/{bad}"),
            None,
            &[],
        )
        .await;
        assert!(r.status().is_client_error(), "{bad}: {}", r.status());
    }
    let r = call(
        &f,
        Method::DELETE,
        &format!("/api/proyectos/p1/estilo/referencias/{id}"),
        None,
        &[],
    )
    .await;
    assert_eq!(r.status(), 200);
    assert!(!file.exists());
    let state = f.mock.state.lock().unwrap().clone().unwrap();
    assert!(
        state.ajustes.ia.style.is_none(),
        "sin descripción ni imágenes no queda un estilo vacío"
    );
    let again = call(
        &f,
        Method::DELETE,
        &format!("/api/proyectos/p1/estilo/referencias/{id}"),
        None,
        &[],
    )
    .await;
    assert_eq!(again.status(), 404);
}

// ------------------------------------------------------------------ marcas e ilustraciones

#[tokio::test]
async fn marks_and_illustration_tasks_are_served_and_validated() {
    let f = fx();
    let r = call(&f, Method::GET, "/api/proyectos/p1/marcas", None, &[]).await;
    assert_eq!(r.status(), 200);
    let body = json_of(r).await;
    assert_eq!(body["marcas"][0]["reason"], "subject_missing");
    assert_eq!(body["marcas"][0]["auto"], true);
    let put = call(
        &f,
        Method::PUT,
        "/api/proyectos/p1/marcas",
        Some(json!({"escenas": ["b02", "b03"]})),
        &[],
    )
    .await;
    assert_eq!(put.status(), 200);
    let marks = json_of(put).await["marcas"].clone();
    assert_eq!(marks.as_array().unwrap().len(), 2);
    assert!(
        marks
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["reason"] == "manual" && m["auto"] == false)
    );
    // El contrato es cerrado: un campo de más, un beat que no existe o demasiadas escenas se rechazan.
    let extra = call(
        &f,
        Method::PUT,
        "/api/proyectos/p1/marcas",
        Some(json!({"escenas": [], "otro": 1})),
        &[],
    )
    .await;
    assert!(extra.status().is_client_error(), "{}", extra.status());
    let missing = call(
        &f,
        Method::PUT,
        "/api/proyectos/p1/marcas",
        Some(json!({"escenas": ["b99"]})),
        &[],
    )
    .await;
    assert_eq!(missing.status(), 404);
    let many: Vec<String> = (0..61).map(|i| format!("b{i:02}")).collect();
    let too_many = call(
        &f,
        Method::PUT,
        "/api/proyectos/p1/marcas",
        Some(json!({"escenas": many})),
        &[],
    )
    .await;
    assert!(too_many.status().is_client_error());
    let tasks = call(
        &f,
        Method::GET,
        "/api/proyectos/p1/ilustraciones",
        None,
        &[],
    )
    .await;
    assert_eq!(tasks.status(), 200);
    let body = json_of(tasks).await;
    assert_eq!(body["mode"], "hibrido");
    assert_eq!(body["rules"]["viewbox"], "0 0 100 100");
    for path in [
        "/api/proyectos/missing/marcas",
        "/api/proyectos/missing/ilustraciones",
    ] {
        assert_eq!(
            call(&f, Method::GET, path, None, &[]).await.status(),
            404,
            "{path}"
        );
    }
}

#[tokio::test]
async fn account_routes_follow_the_fixed_contract() {
    let f = fx();
    let v = json_of(call(&f, Method::GET, "/api/cuenta", None, &[]).await).await;
    assert_eq!(v["estado"], "sin_decidir");
    assert!(v["cuota"]["reinicia_en"].is_string());
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/vincular",
        Some(json!({})),
        &[],
    )
    .await;
    assert_eq!(r.status(), 202);
    assert_eq!(json_of(r).await["codigo"], "ABCD-EFGH");
    let v = json_of(call(&f, Method::GET, "/api/cuenta/vincular", None, &[]).await).await;
    assert_eq!(v["estado"], "pendiente");
    // `arranque` informa si ya decidió y `completo` no depende de la cuenta.
    let v = json_of(call(&f, Method::GET, "/api/arranque", None, &[]).await).await;
    assert_eq!(v["cuenta"]["decidido"], false);
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/continuar-sin-cuenta",
        Some(json!({})),
        &[],
    )
    .await;
    assert_eq!(r.status(), 200);
    let v = json_of(call(&f, Method::GET, "/api/arranque", None, &[]).await).await;
    assert_eq!(v["cuenta"]["decidido"], true);
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/cerrar-sesion",
        Some(json!({})),
        &[],
    )
    .await;
    assert_eq!(r.status(), 200);
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/abrir-web",
        Some(json!({"destino": "planes"})),
        &[],
    )
    .await;
    assert_eq!(json_of(r).await["url"], "https://ferimenty.com/planes/");
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/abrir-web",
        Some(json!({"destino": "x"})),
        &[],
    )
    .await;
    assert_eq!(r.status(), 503);
    // Cuerpos con campos desconocidos y origen ajeno se rechazan como en el resto de la API.
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/vincular",
        Some(json!({"x": 1})),
        &[],
    )
    .await;
    assert!(r.status().is_client_error());
    let r = call(
        &f,
        Method::POST,
        "/api/cuenta/vincular",
        Some(json!({})),
        &[("origin", "https://evil.test")],
    )
    .await;
    assert_eq!(r.status(), 403);
}
