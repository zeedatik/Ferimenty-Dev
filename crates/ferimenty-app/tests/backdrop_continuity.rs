//! El fondo a lo largo de una secuencia, por la etapa de escenas real: el modelo simulado propone un
//! fondo por plano y se comprueba lo que queda en la spec, en la dirección y en el informe.

use async_trait::async_trait;
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::{
    ActionSource, BackendInfo, CancelToken, FerimentyError, PipelineState, SceneState, Stage,
};
use ferimenty_ports::*;
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, FixedClock, MemoryArtifactStore,
    MemoryRepository,
};
use serde_json::json;
use std::sync::{Arc, Mutex};

/// Lo que propone el modelo para un plano: plantilla y fondo.
type Proposal = (&'static str, Option<&'static str>);

struct Proposer {
    inner: FakeLlm,
    shots: Mutex<Vec<Proposal>>,
    /// Con `true` no se presenta como «fake»: corre la ruta local completa.
    local: bool,
    /// Planos pedidos al autor o al corrector, en orden.
    authored: Arc<Mutex<Vec<usize>>>,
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
        if matches!(role, LlmRole::SceneAuthor | LlmRole::SceneFixer) {
            self.authored.lock().unwrap().push(beat);
        }
        if matches!(role, LlmRole::SceneAuthor | LlmRole::SceneFixer)
            && let Some(&(template, scene)) = self.shots.lock().unwrap().get(beat - 1)
        {
            let mut spec: serde_json::Value = serde_json::from_str(&reply.content).unwrap();
            spec["template"] = json!(template);
            spec["bg"]["scene"] = json!(scene);
            spec["cast"] = json!([{"id":"cuerpo","slot":"center","pose":"front",
                "expression":"neutral","scale":1.0}]);
            spec["props"] = json!([]);
            spec["hero"] = json!("cast.0");
            reply.content = json!({
                "direction": {
                    "visual_action": {"subject":"cuerpo","verb":"esperar","must_show":["cuerpo"],
                        "place": scene},
                    "title":"ESPERAR","cast":[{"who":"cuerpo","intent":"de frente","size":"large"}]
                },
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
        let mut info = self.inner.describe();
        if self.local {
            info.adapter = "guion".into();
        }
        info
    }
}

#[derive(Default)]
struct Setup {
    local: bool,
    two_stage: bool,
    repeat_guard: bool,
    /// Índice del beat que se parte en dos planos tras esta palabra.
    split: Option<(usize, usize)>,
}

struct Run {
    authored: Arc<Mutex<Vec<usize>>>,
    app: App,
    id: ferimenty_domain::ProjectId,
}

async fn stage(app: &App, id: &ferimenty_domain::ProjectId, stage: Stage) {
    let job = app.run_stage(id, stage).await.unwrap();
    let job = app.wait_job(&job).await.unwrap();
    assert_eq!(
        job.status,
        ferimenty_domain::JobStatus::Succeeded,
        "{stage:?}: {:?}",
        job.error
    );
}

/// Un video con estas narraciones y propuestas, dibujado hasta las escenas.
async fn scenes(place: &str, shots: &[(&str, Proposal)]) -> Run {
    scenes_with(place, shots, Setup::default()).await
}

async fn scenes_with(place: &str, shots: &[(&str, Proposal)], setup: Setup) -> Run {
    let authored = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(FixedClock::default());
    let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
    let app = App::new(
        AppDeps {
            llm: Arc::new(Proposer {
                inner: FakeLlm::new(),
                shots: Mutex::new(shots.iter().map(|(_, p)| *p).collect()),
                local: setup.local,
                authored: authored.clone(),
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
        AppConfig {
            repeat_guard: setup.repeat_guard,
            ..AppConfig::default()
        },
    );
    let mut request = CreateProject {
        nombre: "Fondos".into(),
        prompt_inicial: "Una historia".into(),
        duracion_objetivo_seg: 30.0,
        ajustes: Default::default(),
    };
    request.ajustes.nodos_objetivo = 4;
    request.ajustes.scene_authoring = if setup.two_stage {
        ferimenty_domain::SceneAuthoring::TwoStage
    } else {
        ferimenty_domain::SceneAuthoring::Single
    };
    let id = app.create(request).await.unwrap().id;
    stage(&app, &id, Stage::Script).await;
    let version = app.get(&id).await.unwrap().guion.versiones[0].version;
    app.approve_script(&id, version).await.unwrap();
    stage(&app, &id, Stage::Segment).await;
    stage(&app, &id, Stage::Voice).await;

    // Se sustituyen las narraciones y el lugar de la memoria por los del caso.
    let mut p = app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::AudioListo);
    let template = p.beats[0].clone();
    p.beats = shots
        .iter()
        .enumerate()
        .map(|(i, (voice, _))| {
            let mut beat = template.clone();
            beat.id = ferimenty_domain::BeatId::new(format!("b{:02}", i + 1));
            beat.texto_narracion = (*voice).into();
            beat.concepto = (*voice).into();
            beat.tipo = ferimenty_domain::BeatType::Solo;
            beat.personajes_presentes = Vec::new();
            beat
        })
        .collect();
    if let Some((index, after_word)) = setup.split {
        let beat = &mut p.beats[index];
        // Ocho segundos con una palabra cada medio: el corte deja tiempo a ambos lados.
        let audio = beat.audio.as_mut().unwrap();
        audio.palabras = beat
            .texto_narracion
            .split_whitespace()
            .enumerate()
            .map(|(i, word)| ferimenty_domain::AlignedWord {
                texto: word.into(),
                inicio_seg: i as f32 * 0.5,
                fin_seg: i as f32 * 0.5 + 0.4,
            })
            .collect();
        audio.duracion_real_seg = 8.0;
        beat.visual_split = Some(ferimenty_domain::VisualSplit {
            after_word,
            before: "antes".into(),
            after: "después".into(),
            scene_after: None,
        });
    }
    p.guion.versiones[0].story_memory = Some(
        serde_json::from_value(json!({
            "setting": {"place": place, "era":"actual", "backdrop":""},
            "cast": [], "style": {"preset":"simple-eficaz","palette":[]}
        }))
        .unwrap(),
    );
    repo.save(&p, p.version).await.unwrap();
    stage(&app, &id, Stage::Scenes).await;
    Run { authored, app, id }
}

impl Run {
    async fn states(&self) -> Vec<SceneState> {
        let p = self.app.get(&self.id).await.unwrap();
        p.beats.iter().filter_map(|b| b.escena.clone()).collect()
    }
}

/// El fondo de cada plano, comprobando que la dirección y el informe dicen lo mismo.
fn backdrops(states: &[SceneState]) -> Vec<Option<String>> {
    states
        .iter()
        .map(|state| {
            // El neutro es «sin lugar».
            let scene = state
                .spec
                .bg
                .scene
                .clone()
                .filter(|id| !id.starts_with("neutro-"));
            let notes: Vec<_> = state
                .informe
                .iter()
                .flat_map(|r| &r.warnings)
                .filter(|w| w.path == "/bg/scene" && w.code == "visual_imposed")
                .collect();
            assert!(notes.len() <= 1, "{notes:?}");
            if let Some(id) = &scene {
                assert!(notes[0].message.contains(&format!("«{id}»")), "{notes:?}");
            } else if let Some(note) = notes.first() {
                assert!(note.message.starts_with("Plano sin fondo"), "{note:?}");
            }
            if let Some(action) = state
                .direction
                .as_ref()
                .and_then(|d| d.visual_action.as_ref())
                .filter(|a| a.source == ActionSource::Model)
            {
                assert_eq!(action.place, scene, "dirección automática");
            }
            scene
        })
        .collect()
}

fn some(ids: &[&str]) -> Vec<Option<String>> {
    ids.iter()
        .map(|id| (!id.is_empty()).then(|| (*id).to_string()))
        .collect()
}

#[tokio::test]
async fn a_body_metaphor_stays_in_the_workshop_and_so_does_the_next_shot() {
    // Con dos lugares en la memoria, solo la herencia puede dar el taller.
    let run = scenes(
        "Un taller junto al parque",
        &[
            (
                "Rosa lijaba la madera en el taller.",
                ("solo-reaction", None),
            ),
            (
                "La impaciencia le hervía en las venas.",
                ("solo-reaction", Some("interior-cuerpo")),
            ),
            (
                "Nadie más entendía ese oficio.",
                ("solo-reaction", Some("biblioteca")),
            ),
        ],
    )
    .await;
    assert_eq!(
        backdrops(&run.states().await),
        some(&["taller", "taller", "taller"])
    );
}

#[tokio::test]
async fn an_anatomy_story_keeps_the_inside_of_the_body() {
    // Sin lugar en la memoria.
    let run = scenes(
        "",
        &[
            (
                "Los glóbulos blancos viajan por el torrente sanguíneo.",
                ("solo-reaction", None),
            ),
            (
                "La sangre los reparte por cada rincón.",
                ("solo-reaction", Some("interior-cuerpo")),
            ),
            ("Entonces aparece un intruso.", ("solo-reaction", None)),
        ],
    )
    .await;
    assert_eq!(
        backdrops(&run.states().await),
        some(&["interior-cuerpo"; 3])
    );
}

#[tokio::test]
async fn an_infographic_and_a_detail_do_not_cut_the_sequence_and_show_no_internal_labels() {
    let run = scenes(
        "Un rincón sin nombre",
        &[
            (
                "Nora abrió el cuaderno en la biblioteca.",
                ("solo-reaction", None),
            ),
            ("Guardó silencio un rato.", ("quote-card", None)),
            (
                "Ella quería entender el paso de los años.",
                ("title-infographic", Some("cocina")),
            ),
        ],
    )
    .await;
    let states = run.states().await;
    assert_eq!(backdrops(&states), some(&["biblioteca", "", "biblioteca"]));
    assert!(
        states[2].spec.hide_labels,
        "sin lista ni cifra no se rotula"
    );
    assert!(!states[0].spec.hide_labels);
}

#[tokio::test]
async fn a_real_move_changes_the_place_and_an_unknown_destination_drops_it() {
    let run = scenes(
        "Una biblioteca de barrio",
        &[
            ("Bruno ordenaba fichas.", ("solo-reaction", None)),
            (
                "Al caer la tarde llegó a la cafetería.",
                ("solo-reaction", Some("biblioteca")),
            ),
            (
                "Pidió algo caliente y esperó.",
                ("solo-reaction", Some("cocina")),
            ),
            (
                "Después viajó a una aldea lejana.",
                ("solo-reaction", Some("cafeteria")),
            ),
            (
                "Allí nadie lo conocía.",
                ("solo-reaction", Some("cafeteria")),
            ),
        ],
    )
    .await;
    let states = run.states().await;
    assert_eq!(
        backdrops(&states),
        some(&["", "cafeteria", "cafeteria", "", ""])
    );
    let note = &states[3].informe.as_ref().unwrap().warnings;
    assert!(
        note.iter()
            .any(|w| w.path == "/bg/scene" && w.message.contains("traslado")),
        "{note:?}"
    );
}

#[tokio::test]
async fn a_place_edited_by_the_user_is_kept_and_inherited() {
    let shots: [(&str, Proposal); 3] = [
        (
            "Celia cosía un botón en el taller.",
            ("solo-reaction", None),
        ),
        ("Levantó la vista un momento.", ("solo-reaction", None)),
        ("Siguió con su tarea.", ("solo-reaction", None)),
    ];
    let run = scenes("Su casa", &shots).await;
    let states = run.states().await;
    assert_eq!(backdrops(&states), some(&["taller"; 3]));

    let beat = |n| ferimenty_domain::BeatId::new(format!("b{n:02}"));
    let mut spec = serde_json::to_value(&states[1].spec).unwrap();
    spec["bg"]["scene"] = json!("parque");
    let job = run
        .app
        .regenerate_scene(&run.id, &beat(2), RegenMode::ApplySpec(spec))
        .await
        .unwrap();
    run.app.wait_job(&job).await.unwrap();
    let job = run
        .app
        .regenerate_scene(&run.id, &beat(3), RegenMode::Llm)
        .await
        .unwrap();
    run.app.wait_job(&job).await.unwrap();

    let after = run.states().await;
    assert_eq!(after[1].spec.bg.scene.as_deref(), Some("parque"));
    assert_eq!(after[2].spec.bg.scene.as_deref(), Some("parque"));
}

#[tokio::test]
async fn the_local_route_and_two_stages_keep_the_sequence() {
    let shots: [(&str, Proposal); 3] = [
        ("Iván barnizaba en el taller.", ("solo-reaction", None)),
        (
            "La duda le quemaba las venas.",
            ("solo-reaction", Some("interior-cuerpo")),
        ),
        ("Nadie dijo nada.", ("solo-reaction", Some("biblioteca"))),
    ];
    for (local, two_stage) in [(true, false), (false, true)] {
        let setup = Setup {
            local,
            two_stage,
            ..Setup::default()
        };
        let run = scenes_with("", &shots, setup).await;
        assert_eq!(
            backdrops(&run.states().await),
            some(&["taller"; 3]),
            "local {local}, dos etapas {two_stage}"
        );
    }
}

#[tokio::test]
async fn the_second_half_of_a_split_beat_inherits_from_the_first() {
    let setup = Setup {
        split: Some((0, 5)),
        ..Setup::default()
    };
    let run = scenes_with(
        "",
        &[(
            "Lola horneaba en la cocina. Después esperó sin decir ni una palabra más.",
            ("solo-reaction", None),
        )],
        setup,
    )
    .await;
    let p = run.app.get(&run.id).await.unwrap();
    let beat = &p.beats[0];
    let after = beat.visual_split.as_ref().unwrap().scene_after.as_ref();
    for state in [beat.escena.as_ref(), after] {
        assert_eq!(state.unwrap().spec.bg.scene.as_deref(), Some("cocina"));
    }
}

#[tokio::test]
async fn a_retried_shot_finishes_before_the_next_one_starts() {
    let same: Proposal = ("solo-reaction", None);
    let setup = Setup {
        repeat_guard: true,
        ..Setup::default()
    };
    let run = scenes_with(
        "",
        &[
            ("Teo esperaba en la cocina.", same),
            ("Teo seguía esperando.", same),
            ("Teo no se movía.", same),
        ],
        setup,
    )
    .await;
    let order = run.authored.lock().unwrap().clone();
    assert!(
        order.windows(2).any(|w| w[0] == w[1]),
        "hubo reintento: {order:?}"
    );
    assert!(order.is_sorted(), "{order:?}");
}
