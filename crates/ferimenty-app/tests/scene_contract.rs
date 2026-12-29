//! Comprobación antes de capturar, de la respuesta simulada del director a la spec final.

use async_trait::async_trait;
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::{AmbientEffect, BackendInfo, CancelToken, FerimentyError, SceneSpec, Stage};
use ferimenty_ports::*;
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, FixedClock, MemoryArtifactStore,
    MemoryRepository,
};
use serde_json::{Value, json};
use std::sync::Arc;

/// Narración y `visual_action` que propone el modelo.
type Shot = (&'static str, Value);

struct Model {
    shots: Vec<Shot>,
    title: &'static str,
    inner: FakeLlm,
}

#[async_trait]
impl LlmBackend for Model {
    async fn chat(
        &self,
        req: ChatRequest,
        c: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        let role = req.role;
        let beat = req
            .user
            .split(|c: char| !c.is_alphanumeric())
            .find_map(|w| w.strip_prefix('b').and_then(|n| n.parse::<usize>().ok()))
            .unwrap_or(1);
        let mut reply = self.inner.chat(req, c).await?;
        if matches!(role, LlmRole::SceneAuthor | LlmRole::SceneFixer)
            && let Some((_, action)) = self.shots.get(beat - 1)
        {
            let mut spec: Value = serde_json::from_str(&reply.content).unwrap();
            spec["template"] = json!("prop-focus");
            spec["cast"] = json!([]);
            spec["props"] = json!([]);
            spec["hero"] = json!("title");
            reply.content = json!({
                "direction": {"visual_action": action, "title": self.title, "cast": []},
                "spec": spec
            })
            .to_string();
        }
        Ok(reply)
    }
    async fn unload(&self) -> Result<(), FerimentyError> {
        self.inner.unload().await
    }
    fn describe(&self) -> BackendInfo {
        self.inner.describe()
    }
}

async fn stage(app: &App, id: &ferimenty_domain::ProjectId, stage: Stage) {
    let job = app.run_stage(id, stage).await.unwrap();
    let job = app.wait_job(&job).await.unwrap();
    assert_eq!(
        job.status,
        ferimenty_domain::JobStatus::Succeeded,
        "{:?}",
        job.error
    );
}

async fn specs(idea: &str, title: &'static str, shots: Vec<Shot>) -> Vec<SceneSpec> {
    project(idea, title, shots)
        .await
        .beats
        .iter()
        .map(|b| b.escena.as_ref().expect("toma sin escena").spec.clone())
        .collect()
}

async fn project(idea: &str, title: &'static str, shots: Vec<Shot>) -> ferimenty_domain::Project {
    let text: Vec<&'static str> = shots.iter().map(|s| s.0).collect();
    let clock = Arc::new(FixedClock::default());
    let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
    let app = App::new(
        AppDeps {
            llm: Arc::new(Model {
                shots,
                title,
                inner: FakeLlm::new(),
            }),
            tts: Arc::new(FakeTts::new()),
            aligner: Arc::new(FakeAligner),
            vision: None,
            illustrator: None,
            capturer: Arc::new(FakeCapturer::new()),
            motion: Arc::new(FakeCapturer::new()),
            assembler: Arc::new(FakeAssembler::new()),
            repo: repo.clone(),
            jobs: repo.clone(),
            events: repo.clone(),
            artifacts: Arc::new(MemoryArtifactStore::new()),
            clock,
            ids: Arc::new(SequentialIdGen::new("p")),
            gate: Arc::new(SemaphoreGate::new(1)),
        },
        AppConfig::default(),
    );
    let mut request = CreateProject {
        nombre: "Muestra".into(),
        prompt_inicial: idea.into(),
        duracion_objetivo_seg: 8.0,
        ajustes: Default::default(),
    };
    request.ajustes.nodos_objetivo = 4;
    request.ajustes.scene_authoring = ferimenty_domain::SceneAuthoring::Single;
    let id = app.create(request).await.unwrap().id;
    stage(&app, &id, Stage::Script).await;
    let version = app.get(&id).await.unwrap().guion.versiones[0].version;
    app.approve_script(&id, version).await.unwrap();
    stage(&app, &id, Stage::Segment).await;
    let mut p = app.get(&id).await.unwrap();
    let template = p.beats[0].clone();
    p.beats = text
        .iter()
        .enumerate()
        .map(|(i, narration)| {
            let mut beat = template.clone();
            beat.id = ferimenty_domain::BeatId::new(format!("b{:02}", i + 1));
            beat.texto_narracion = (*narration).into();
            beat.concepto = (*narration).into();
            beat.tipo = ferimenty_domain::BeatType::Prop;
            beat.personajes_presentes = Vec::new();
            beat
        })
        .collect();
    p.personajes = Vec::new();
    let script = &mut p.guion.versiones[0];
    script.texto = text.join(" ");
    script.story_memory = None;
    script.continuity = None;
    repo.save(&p, p.version).await.unwrap();
    stage(&app, &id, Stage::Voice).await;
    stage(&app, &id, Stage::Scenes).await;
    app.get(&id).await.unwrap()
}

fn drawn(spec: &SceneSpec) -> Vec<&str> {
    spec.props.iter().map(|p| p.id.as_str()).collect()
}

fn action(subject: &str, show: &[&str]) -> Value {
    json!({"subject":subject,"subject_kind":"cosa","verb":"estar","must_show":show})
}

#[tokio::test]
async fn a_subject_with_an_extra_participle_never_leaves_the_frame_empty() {
    let shot = action("tetera tendida", &["tetera tendida"]);
    let all = specs(
        "La cocina de Nora",
        "MUESTRA",
        vec![("La tetera tendida silba.", shot)],
    )
    .await;
    assert!(drawn(&all[0]).contains(&"fe-teapot"), "{:?}", all[0].props);
}

#[tokio::test]
async fn only_a_quoted_action_brings_what_the_voice_does_not_name() {
    for (cita, expected) in [("entra", true), ("rebota", false)] {
        let mut shot = action("pelota", &["canasta"]);
        shot["acciones"] = json!([{"tipo":"trasladar","que":0,"hacia":1,"cita":cita}]);
        let all = specs(
            "Un partido",
            "MUESTRA",
            vec![("La pelota entra limpia.", shot)],
        )
        .await;
        assert_eq!(
            drawn(&all[0]).contains(&"fe-basket"),
            expected,
            "{cita}: {:?}",
            all[0].props
        );
    }
}

#[tokio::test]
async fn an_action_without_a_literal_quote_is_not_saved() {
    let mut shot = action("pelota", &["canasta"]);
    shot["acciones"] = json!([{"tipo":"trasladar","que":0,"hacia":1,"cita":"rebota"}]);
    let p = project(
        "Un partido",
        "MUESTRA",
        vec![("La pelota entra limpia.", shot)],
    )
    .await;
    let scene = p.beats[0].escena.as_ref().unwrap();
    let action = scene.direction.as_ref().unwrap().visual_action.as_ref();
    assert!(action.unwrap().acciones.is_empty());
}

#[tokio::test]
async fn night_and_rain_replace_the_unknown_place() {
    let mut shot = action("farol", &["farol"]);
    shot["hora"] = json!("noche");
    shot["clima"] = json!("lluvia");
    let all = specs("Una espera", "MUESTRA", vec![("El farol espera.", shot)]).await;
    assert_eq!(all[0].bg.scene.as_deref(), Some("noche"), "{:?}", all[0].bg);
    assert!(all[0].atmosphere.contains(&AmbientEffect::Rain));
}

#[tokio::test]
async fn before_and_after_shows_both_states_in_order() {
    let mut shot = action("foco", &["foco"]);
    shot["form"] = json!("antes-despues");
    let voice = "El foco apagado quedó prendido.";
    let all = specs("Una luz", "MUESTRA", vec![(voice, shot)]).await;
    let ids = drawn(&all[0]);
    assert!(ids.contains(&"fm-foco-apagado"), "{ids:?}");
    assert!(ids.contains(&"fm-foco-prendido"), "{ids:?}");
}

#[tokio::test]
async fn after_the_opening_the_title_follows_the_voice() {
    let shots = vec![
        ("Un faro viejo alumbra.", action("faro", &["faro"])),
        ("La gaviota come pan.", action("gaviota", &["pan"])),
    ];
    let all = specs("Un faro viejo", "UN FARO VIEJO", shots).await;
    assert_ne!(all[1].title.text, "UN FARO VIEJO");
}

#[tokio::test]
async fn a_narrator_the_voice_never_names_is_not_added() {
    let shot = json!({"subject":"presentador","subject_kind":"persona","verb":"hablar","must_show":["olla"]});
    let all = specs("Una sopa", "MUESTRA", vec![("La olla hierve.", shot)]).await;
    assert!(all[0].cast.is_empty(), "{:?}", all[0].cast);
}

fn humans(spec: &SceneSpec) -> usize {
    spec.cast
        .iter()
        .filter(|m| m.look.is_none_or(|l| l.species.is_none()))
        .count()
}

/// La primera frase presenta a quien actúa sobre algo; la segunda calla su sujeto.
async fn after_acting(first: &'static str, thing: &str, second: &'static str) -> SceneSpec {
    let mut one =
        json!({"subject":"Rosa","subject_kind":"persona","verb":"mover","must_show":[thing]});
    one["acciones"] =
        json!([{"tipo":"trasladar","quien":0,"que":1,"cita":first.split(' ').nth(1)}]);
    let two = json!({"subject":"Rosa","subject_kind":"persona","verb":"estar","must_show":[]});
    specs(
        "Un día de Rosa",
        "MUESTRA",
        vec![(first, one), (second, two)],
    )
    .await
    .remove(1)
}

#[tokio::test]
async fn what_received_the_action_is_what_moves_next() {
    for (first, thing, second, prop) in [
        (
            "Rosa lanza la pelota.",
            "pelota",
            "Queda flotando.",
            "pelota",
        ),
        (
            "Rosa empuja la silla.",
            "silla",
            "Rueda sin parar.",
            "silla",
        ),
        (
            "Rosa levanta la tetera.",
            "tetera",
            "Cae de golpe.",
            "teapot",
        ),
        (
            "Rosa arroja la pelota.",
            "pelota",
            "Sale volando.",
            "pelota",
        ),
    ] {
        let spec = after_acting(first, thing, second).await;
        assert_eq!(humans(&spec), 0, "{second}: {:?}", spec.cast);
        assert!(!spec.props.is_empty(), "{second} ({prop})");
    }
}

#[tokio::test]
async fn what_someone_decides_or_a_written_subject_stays_as_said() {
    for second in ["Sonríe.", "Se va.", "Se queda mirando.", "Cae rendida."] {
        let spec = after_acting("Rosa lanza la pelota.", "pelota", second).await;
        assert_eq!(humans(&spec), 1, "{second}: {:?}", spec.cast);
    }
    let spec = after_acting("Rosa lanza la pelota.", "pelota", "Rosa flota.").await;
    assert_eq!(humans(&spec), 1, "{:?}", spec.cast);
}

#[tokio::test]
async fn an_abstract_phrase_brings_no_object() {
    for narration in [
        "Ríen al mismo tiempo.",
        "Lo hace por amor.",
        "Tiene ganas de salir.",
        "A última hora se le ocurre.",
        "Va de camino, con cuidado.",
    ] {
        let shot = json!({"subject":"Rosa","subject_kind":"persona","verb":"estar","must_show":[]});
        let all = specs("Un día de Rosa", "MUESTRA", vec![(narration, shot)]).await;
        assert!(all[0].props.is_empty(), "{narration}: {:?}", all[0].props);
    }
}
