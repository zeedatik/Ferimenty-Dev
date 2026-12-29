//! Round-trip de los DTOs y comprobación de que todos los puertos son object-safe.

use super::*;
use ferimenty_domain::*;
use serde::{Serialize, de::DeserializeOwned};
use std::fmt::Debug;
use std::sync::Arc;

fn rt<T: Serialize + DeserializeOwned + PartialEq + Debug>(v: &T) {
    let s = serde_json::to_string(v).unwrap();
    let back: T = serde_json::from_str(&s).unwrap();
    assert_eq!(&back, v, "{s}");
}

/// Si algún puerto dejara de ser object-safe, esto no compila.
#[allow(dead_code)]
struct ObjectSafe {
    llm: Option<Arc<dyn LlmBackend>>,
    tts: Option<Arc<dyn SpeechSynthesizer>>,
    align: Option<Arc<dyn SubtitleAligner>>,
    capture: Option<Arc<dyn SceneCapturer>>,
    video: Option<Arc<dyn VideoAssembler>>,
    projects: Option<Arc<dyn ProjectRepository>>,
    artifacts: Option<Arc<dyn ArtifactStore>>,
    jobs: Option<Arc<dyn JobRepository>>,
    events: Option<Arc<dyn EventStore>>,
    gate: Option<Arc<dyn ResourceGate>>,
    progress: Option<Arc<dyn ProgressSink>>,
    tokens: Option<Arc<dyn TokenSink>>,
    project_svc: Option<Arc<dyn ProjectService>>,
    pipeline_svc: Option<Arc<dyn PipelineService>>,
    scene_svc: Option<Arc<dyn SceneEditService>>,
    catalog_svc: Option<Arc<dyn CatalogService>>,
    event_query: Option<Arc<dyn EventQuery>>,
}

fn input() -> BeatInput {
    BeatInput {
        beat_id: Some(BeatId::new("b01")),
        texto_narracion: "Hola".into(),
        concepto: "saludo".into(),
        tipo: BeatType::Title,
        emocion: Emotion::Calm,
        fase: Phase::Gancho,
        personajes_presentes: vec![],
    }
}

#[test]
fn dto_roundtrip() {
    rt(&CreateProject {
        nombre: "n".into(),
        prompt_inicial: "p".into(),
        duracion_objetivo_seg: 60.0,
        ajustes: ProjectSettings::default(),
    });
    rt(&ProjectPatch {
        nombre: Some("x".into()),
        ..Default::default()
    });
    rt(&ScriptParagraph {
        text: "t".into(),
        emotion: Emotion::Humor,
        phase: Phase::Cierre,
        emphasis: Some(vec!["t".into()]),
    });
    rt(&ScriptSubmitReport {
        ok: true,
        script_version: 1,
        words: 3,
        est_seconds: 1.1,
        errors: vec![],
        warnings: vec![],
    });
    rt(&input());
    rt(&BeatPatch {
        concepto: Some("c".into()),
        ..Default::default()
    });
    rt(&SceneSummary {
        scene_id: "s01".into(),
        beat_id: BeatId::new("b01"),
        estado: Some(SceneStatus::Valida),
        obsoleta: false,
        spec_hash: None,
        png_hash: None,
    });
    rt(&SceneSubmitReport {
        ok: true,
        validation: ValidationReport::default(),
        spec_hash: Some("h".into()),
        auto_fixes_applied: vec![],
        png: None,
    });
    rt(&ValidateLevel::Full);
    for m in [
        RegenMode::Llm,
        RegenMode::Template,
        RegenMode::ApplySpec(serde_json::json!({"a": 1})),
    ] {
        rt(&m);
    }
    rt(&StylePresetInfo {
        id: "simple-eficaz".into(),
        nombre: "Simple y eficaz".into(),
        aspectos: vec![Aspect::Vertical],
        plantillas: vec!["duo-dialogue".into()],
    });
    rt(&TemplateInfo {
        id: "duo-dialogue".into(),
        for_types: vec![BeatType::Duo],
        slots: vec!["left".into()],
        limits: serde_json::json!({"title": 64}),
    });
    rt(&HealthReport {
        status: "ok".into(),
        version: "0.1.0".into(),
        adapters: [("llm".to_string(), "fake".to_string())].into(),
        tools: [("ffmpeg".to_string(), true)].into(),
        esfuerzos_disponibles: vec![ferimenty_domain::ScriptEffort::Low],
        vision_local_disponible: false,
        difusion_local_disponible: false,
        carpeta_entrega: None,
    });
    rt(&LlmRole::SceneFixer);
    rt(&Thinking::Budget { max_tokens: 2048 });
    rt(&Thinking::Off);
    rt(&CaptureLevel::DomAndPixels);
    rt(&ChatResponse {
        content: "x".into(),
        thinking: None,
        tokens_in: 1,
        tokens_out: 2,
        truncated: false,
        thinking_truncated: false,
        thinking_tokens: None,
    });
}

#[test]
fn gate_guard_releases_on_drop() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let flag = Arc::new(AtomicBool::new(false));
    let f2 = flag.clone();
    let g = GateGuard::new("llm", move || f2.store(true, Ordering::SeqCst));
    assert!(!flag.load(Ordering::SeqCst));
    drop(g);
    assert!(flag.load(Ordering::SeqCst));
}
