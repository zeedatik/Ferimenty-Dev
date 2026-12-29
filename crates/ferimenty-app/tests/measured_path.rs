//! Idea y respuestas de modelo simuladas hasta la spec final: lo que falló en mediciones reales.
use async_trait::async_trait;
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError, PropRef, SceneSpec, Stage};
use ferimenty_ports::*;
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, FixedClock, MemoryArtifactStore,
    MemoryRepository,
};
use serde_json::{Value, json};
use std::sync::Arc;

/// Narración, sujeto, verbo, movimiento propuesto, lo que se ve y si el modelo pone una figura.
type Shot = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
    bool,
);
struct Proposer {
    shots: &'static [Shot],
    inner: FakeLlm,
}

#[async_trait]
impl LlmBackend for Proposer {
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
            && let Some(&(_, subject, verb, movement, show, person)) = self.shots.get(beat - 1)
        {
            let mut spec: Value = serde_json::from_str(&reply.content).unwrap();
            spec["template"] = json!(if person {
                "solo-reaction"
            } else {
                "prop-focus"
            });
            spec["bg"]["scene"] = Value::Null;
            spec["cast"] = if person {
                json!([{"id":"sabio","slot":"center","pose":"front","expression":"neutral","scale":1.0}])
            } else {
                json!([])
            };
            spec["props"] = json!([]);
            spec["hero"] = json!(if person { "cast.0" } else { "title" });
            let mut action =
                json!({"subject":subject,"verb":verb,"must_show":show,"place":Value::Null});
            if !movement.is_empty() {
                action["movement"] = json!(movement);
            }
            reply.content = json!({
                "direction": {"visual_action": action, "title":"MUESTRA",
                    "cast": if person { json!([{"who":"sabio","intent":"de frente","size":"large"}]) } else { json!([]) }},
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

async fn scenes(idea: &str, shots: &'static [Shot]) -> Vec<(SceneSpec, Option<String>)> {
    let clock = Arc::new(FixedClock::default());
    let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
    let app = App::new(
        AppDeps {
            llm: Arc::new(Proposer {
                shots,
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
    stage(&app, &id, Stage::Voice).await;
    let mut p = app.get(&id).await.unwrap();
    let template = p.beats[0].clone();
    p.beats = shots
        .iter()
        .enumerate()
        .map(|(i, shot)| {
            let mut beat = template.clone();
            beat.id = ferimenty_domain::BeatId::new(format!("b{:02}", i + 1));
            beat.texto_narracion = shot.0.into();
            beat.concepto = shot.0.into();
            beat.tipo = ferimenty_domain::BeatType::Solo;
            beat.personajes_presentes = Vec::new();
            beat
        })
        .collect();
    p.guion.versiones[0].story_memory = None;
    repo.save(&p, p.version).await.unwrap();
    stage(&app, &id, Stage::Scenes).await;
    let p = app.get(&id).await.unwrap();
    p.beats
        .iter()
        .map(|beat| {
            let scene = beat.escena.as_ref().expect("toda toma tiene escena");
            let movement = scene
                .direction
                .as_ref()
                .and_then(|d| d.visual_action.as_ref())
                .and_then(|a| a.movement)
                .map(|m| format!("{m:?}"));
            (scene.spec.clone(), movement)
        })
        .collect()
}

fn marked<'a>(spec: &'a SceneSpec, mark: &str) -> Option<&'a PropRef> {
    spec.props.iter().find(|p| p.faces.as_deref() == Some(mark))
}

#[tokio::test]
async fn the_idea_and_the_voice_name_one_group_not_two() {
    let shots: &[Shot] = &[(
        "Dos globos azules chocan.",
        "globos",
        "chocar",
        "chocar",
        &["dos globos", "globos azules"],
        false,
    )];
    let done = scenes("Dos globos se encuentran", shots).await;
    let balloons: Vec<_> = done[0]
        .0
        .props
        .iter()
        .filter(|p| p.id == "fe-balloon")
        .collect();
    assert_eq!(balloons.len(), 1, "{:?}", done[0].0.props);
    assert_eq!(balloons[0].count, Some(2));
}

#[tokio::test]
async fn people_listening_are_their_drawing_and_the_singer_sits_on_the_rock() {
    let shots: &[Shot] = &[(
        "La sirena le canta a los marineros desde una roca.",
        "sirena",
        "cantar",
        "",
        &["sirena", "marineros", "roca"],
        true,
    )];
    let done = scenes("Un canto en altamar", shots).await;
    let spec = &done[0].0;
    assert!(spec.cast.is_empty(), "{:?}", spec.cast);
    assert_eq!(
        marked(spec, "on").map(|p| p.id.as_str()),
        Some("fm-sirena"),
        "{:?}",
        spec.props
    );
    assert_eq!(spec.bg.scene.as_deref(), Some("mar-orilla"));
}

#[tokio::test]
async fn coins_go_inside_the_chest_and_a_tied_balloon_keeps_its_rope() {
    let shots: &[Shot] = &[
        (
            "En el cofre brillan las monedas.",
            "cofre",
            "brillar",
            "",
            &["cofre", "monedas"],
            false,
        ),
        (
            "El niño amarra un globo a una silla.",
            "globo",
            "amarrar",
            "",
            &["globo", "silla"],
            true,
        ),
    ];
    let done = scenes("Un día de tesoros", shots).await;
    assert_eq!(
        marked(&done[0].0, "inside").map(|p| p.id.as_str()),
        Some("fm-monton-monedas"),
        "{:?}",
        done[0].0.props
    );
    assert_eq!(
        marked(&done[1].0, "tied").map(|p| p.id.as_str()),
        Some("fe-balloon"),
        "{:?}",
        done[1].0.props
    );
}

#[tokio::test]
async fn a_state_is_not_a_movement_and_a_road_vehicle_is_on_the_street() {
    let shots: &[Shot] = &[
        (
            "La silla quedó rota.",
            "silla",
            "romper",
            "girar",
            &["silla"],
            false,
        ),
        (
            "Un camión espera.",
            "camión",
            "esperar",
            "",
            &["camión"],
            false,
        ),
    ];
    let done = scenes("Cosas de todos los días", shots).await;
    assert_eq!(done[0].1, None);
    assert_eq!(
        done[1].0.bg.scene.as_deref(),
        Some("calle"),
        "{:?}",
        done[1].0.props
    );
}

#[tokio::test]
async fn what_shrank_starts_the_next_shot_shrunk() {
    let shots: &[Shot] = &[
        (
            "El globo se encoge.",
            "globo",
            "encoger",
            "encoger",
            &["globo"],
            false,
        ),
        (
            "El globo espera en el suelo.",
            "globo",
            "esperar",
            "",
            &["globo"],
            false,
        ),
    ];
    let done = scenes("La historia de un globo", shots).await;
    assert_eq!(
        done[1].0.settled,
        Some(ferimenty_domain::Movement::Encoger),
        "{:?}",
        done[1].0
    );
}

#[tokio::test]
async fn the_small_one_of_a_comparison_stays_readable() {
    let shots: &[Shot] = &[(
        "Un gigante no cabe en el camión.",
        "gigante",
        "caber",
        "",
        &["gigante", "camión"],
        false,
    )];
    let done = scenes("El gigante viajero", shots).await;
    let spec = &done[0].0;
    let style = ferimenty_domain::ProjectSettings::default().estilo;
    let tokens = ferimenty_scene::StyleTokens::load(&style.preset, None).unwrap();
    let catalog = ferimenty_scene::AssetCatalog::embedded();
    let size = style.size();
    let html =
        ferimenty_scene::compile_to_html_with_title(spec, &tokens, catalog, size, false).html;
    // `data-box`: x y lado ancho alto de cada pieza protagonista.
    let sides: Vec<f32> = html
        .split("data-box=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next()?.split(' ').nth(2)?.parse().ok())
        .collect();
    assert!(
        sides.iter().all(|s| *s >= 300.0),
        "{sides:?} {:?}",
        spec.props
    );
}

#[tokio::test]
async fn what_changed_size_stays_so_when_something_else_takes_over() {
    for (narration, verb, size) in [
        ("El globo se encoge.", "encoger", "small"),
        ("El globo crece.", "crecer", "big"),
    ] {
        let shots: &'static [Shot] = Box::leak(Box::new([
            (narration, "globo", verb, verb, &["globo"] as &[_], false),
            (
                "La silla cae junto al globo.",
                "silla",
                "caer",
                "caer",
                &["silla", "globo"],
                false,
            ),
        ]));
        let done = scenes("La historia de un globo", shots).await;
        let balloon = done[1].0.props.iter().find(|p| p.id == "fe-balloon");
        assert_eq!(
            balloon.and_then(|p| p.size.as_deref()),
            Some(size),
            "{:?}",
            done[1].0.props
        );
    }
}

#[tokio::test]
async fn a_brief_video_finds_a_place_as_it_left_it() {
    let shots: &[Shot] = &[
        (
            "En la playa hay una silla.",
            "silla",
            "estar",
            "",
            &["silla"],
            false,
        ),
        (
            "En la cocina hay una olla.",
            "olla",
            "estar",
            "",
            &["olla"],
            false,
        ),
        (
            "En la playa duerme un perro.",
            "perro",
            "dormir",
            "",
            &["perro"],
            false,
        ),
    ];
    let done = scenes("Un día tranquilo", shots).await;
    let chair = done[0].0.props.first().expect("silla").id.clone();
    assert!(
        done[2].0.props.iter().any(|p| p.id == chair),
        "{:?}",
        done[2].0.props
    );
    assert!(
        done[1].0.props.iter().all(|p| p.id != chair),
        "{:?}",
        done[1].0.props
    );
}
