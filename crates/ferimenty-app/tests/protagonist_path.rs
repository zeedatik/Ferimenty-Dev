//! Quién sale en el video, de la idea y las respuestas simuladas del modelo a la spec final.

use async_trait::async_trait;
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::{
    AgeStage, BackendInfo, CancelToken, CastMember, FerimentyError, HairShape, Presentation,
    SceneSpec, ShotScale, Stage,
};
use ferimenty_ports::*;
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts, FixedClock, MemoryArtifactStore,
    MemoryRepository,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// Narración, sujeto, clase de sujeto, verbo, movimiento y lo que se ve.
type Shot = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);

struct Model {
    shots: &'static [Shot],
    memory: Option<Value>,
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
        if matches!(role, LlmRole::MemoryExtractor)
            && let Some(memory) = &self.memory
        {
            reply.content = memory.to_string();
        }
        if matches!(role, LlmRole::SceneAuthor | LlmRole::SceneFixer)
            && let Some(&(_, subject, kind, verb, movement, show)) = self.shots.get(beat - 1)
        {
            let mut spec: Value = serde_json::from_str(&reply.content).unwrap();
            spec["template"] = json!("prop-focus");
            spec["cast"] = json!([]);
            spec["props"] = json!([]);
            spec["hero"] = json!("title");
            let mut action =
                json!({"subject":subject,"subject_kind":kind,"verb":verb,"must_show":show});
            if !movement.is_empty() {
                action["movement"] = json!(movement);
            }
            reply.content = json!({
                "direction": {"visual_action": action, "title": "MUESTRA", "cast": []},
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

async fn specs(idea: &str, shots: &'static [Shot], memory: Option<Value>) -> Vec<SceneSpec> {
    run(idea, shots, memory, false).await
}

/// Con `filler`, el proyecto trae el reparto de relleno que pone la segmentación sin modelo.
async fn run(
    idea: &str,
    shots: &'static [Shot],
    memory: Option<Value>,
    filler: bool,
) -> Vec<SceneSpec> {
    build(idea, shots, memory, filler, None).await
}

/// Captura de movimiento que guarda el HTML que se iba a filmar.
#[derive(Default)]
struct Filmed {
    html: Mutex<Vec<String>>,
    inner: FakeCapturer,
}

#[async_trait]
impl MotionCapturer for Filmed {
    async fn capture_frames(
        &self,
        req: MotionRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<MotionResult, FerimentyError> {
        self.html.lock().unwrap().push(req.html.clone());
        self.inner.capture_frames(req, progress, cancel).await
    }
    fn motion_version(&self) -> String {
        self.inner.motion_version()
    }
}

/// Con `filmed`, el proyecto es animado y se ensambla.
async fn build(
    idea: &str,
    shots: &'static [Shot],
    memory: Option<Value>,
    filler: bool,
    filmed: Option<Arc<Filmed>>,
) -> Vec<SceneSpec> {
    let cast = memory.as_ref().map(|m| m["cast"].clone());
    let clock = Arc::new(FixedClock::default());
    let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
    let app = App::new(
        AppDeps {
            llm: Arc::new(Model {
                shots,
                memory,
                inner: FakeLlm::new(),
            }),
            tts: Arc::new(FakeTts::new()),
            aligner: Arc::new(FakeAligner),
            vision: None,
            illustrator: None,
            capturer: Arc::new(FakeCapturer::new()),
            motion: match &filmed {
                Some(filmed) => filmed.clone(),
                None => Arc::new(FakeCapturer::new()),
            },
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
    if filmed.is_some() {
        request.ajustes.render_engine = ferimenty_domain::RenderEngine::AnimatedHtml;
    }
    let id = app.create(request).await.unwrap().id;
    stage(&app, &id, Stage::Script).await;
    let version = app.get(&id).await.unwrap().guion.versiones[0].version;
    app.approve_script(&id, version).await.unwrap();
    stage(&app, &id, Stage::Segment).await;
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
    p.personajes = if filler {
        serde_json::from_value(json!([
            {"nombre":"cuerpo", "symbol_id":"cuerpo", "descripcion":"figura"},
            {"nombre":"defensa", "symbol_id":"defensa", "descripcion":"figura"}
        ]))
        .unwrap()
    } else {
        Vec::new()
    };
    let text: Vec<&str> = shots.iter().map(|s| s.0).collect();
    let script = &mut p.guion.versiones[0];
    script.texto = text.join(" ");
    // La extracción descarta a quien el guion del fake no nombra: el reparto del caso se pone aquí,
    // ya con las frases definitivas.
    match (&cast, script.story_memory.as_mut()) {
        (Some(cast), Some(memory)) => {
            let mut cast = cast.clone();
            for person in cast.as_array_mut().into_iter().flatten() {
                for (field, empty) in [("anchor", json!("")), ("accessories", json!([]))] {
                    if person.get(field).is_none() {
                        person[field] = empty;
                    }
                }
            }
            memory.cast = serde_json::from_value(cast).expect("reparto");
        }
        _ => script.story_memory = None,
    }
    script.continuity = None;
    repo.save(&p, p.version).await.unwrap();
    // La voz se genera con las frases definitivas.
    stage(&app, &id, Stage::Voice).await;
    stage(&app, &id, Stage::Scenes).await;
    if filmed.is_some() {
        stage(&app, &id, Stage::Assemble).await;
    }
    let p = app.get(&id).await.unwrap();
    p.beats
        .iter()
        .map(|b| b.escena.as_ref().expect("toma sin escena").spec.clone())
        .collect()
}

fn people(spec: &SceneSpec) -> Vec<&CastMember> {
    spec.cast
        .iter()
        .filter(|m| m.look.is_none_or(|l| l.species.is_none()))
        .collect()
}

#[tokio::test]
async fn a_planet_in_the_memory_cast_is_not_a_person() {
    const SHOTS: &[Shot] = &[
        (
            "La sonda cruza el suelo gris de Mercurio.",
            "sonda",
            "cosa",
            "cruzar",
            "avanzar",
            &["sonda"],
        ),
        (
            "Junta rocas pequeñas.",
            "sonda",
            "cosa",
            "juntar",
            "recoger",
            &["sonda", "rocas"],
        ),
    ];
    let memory = json!({
        "protagonist": {"name": "Mercurio", "role": "rover"},
        "cast": [{"name": "Mercurio", "symbol_id": "cuerpo"}]
    });
    let idea = "Una sonda avanza por el suelo gris de Mercurio juntando rocas";
    for spec in specs(idea, SHOTS, Some(memory)).await {
        assert!(people(&spec).is_empty(), "{:?}", spec.cast);
    }
}

#[tokio::test]
async fn who_ties_something_is_seen_even_if_the_subject_is_the_thing() {
    const SHOTS: &[Shot] = &[(
        "Ramiro amarra tres barriles a una balsa.",
        "barriles",
        "cosa",
        "amarrar",
        "",
        &["barriles", "balsa"],
    )];
    let all = specs("Unos barriles cruzan el río", SHOTS, None).await;
    assert_eq!(people(&all[0]).len(), 1, "{:?}", all[0].cast);
}

#[tokio::test]
async fn a_capital_that_opens_the_sentence_is_not_enough_for_a_figure() {
    const CASES: &[(&str, &[Shot])] = &[
        (
            "La red que conectó el planeta",
            &[(
                "Internet cambió el mundo.",
                "internet",
                "cosa",
                "cambiar",
                "",
                &["mundo"],
            )],
        ),
        (
            "Un imperio antiguo",
            &[(
                "Roma conquistó la península.",
                "Roma",
                "lugar",
                "conquistar",
                "",
                &["península"],
            )],
        ),
        (
            "Por qué giran los astros",
            &[(
                "Gravedad atrae los planetas.",
                "gravedad",
                "cosa",
                "atraer",
                "",
                &["planetas"],
            )],
        ),
        (
            "Una casa que funciona sola",
            &[(
                "Electricidad abre la puerta.",
                "puerta",
                "cosa",
                "abrir",
                "",
                &["puerta"],
            )],
        ),
    ];
    for &(idea, shots) in CASES {
        for spec in specs(idea, shots, None).await {
            assert!(people(&spec).is_empty(), "{idea}: {:?}", spec.cast);
        }
    }
}

#[tokio::test]
async fn a_name_that_handles_a_thing_has_a_figure() {
    const CASES: &[(&str, &[Shot])] = &[
        (
            "Trabajo en el huerto",
            &[(
                "Nicanor empuja la carretilla.",
                "carretilla",
                "cosa",
                "empujar",
                "",
                &["carretilla"],
            )],
        ),
        (
            "Antes de la lluvia",
            &[(
                "Petra cerró la ventana.",
                "ventana",
                "cosa",
                "cerrar",
                "",
                &["ventana"],
            )],
        ),
        (
            "El viaje empieza",
            &[(
                "Evaristo carga dos maletas.",
                "maletas",
                "cosa",
                "cargar",
                "",
                &["maletas"],
            )],
        ),
    ];
    for &(idea, shots) in CASES {
        let all = specs(idea, shots, None).await;
        assert_eq!(people(&all[0]).len(), 1, "{idea}: {:?}", all[0].cast);
    }
}

#[tokio::test]
async fn a_running_child_looks_small_and_is_seen_whole() {
    const SHOTS: &[Shot] = &[
        (
            "El niño mira el camino.",
            "niño",
            "persona",
            "mirar",
            "",
            &["niño"],
        ),
        (
            "El niño corre hasta el árbol.",
            "niño",
            "persona",
            "correr",
            "avanzar",
            &["niño", "árbol"],
        ),
    ];
    let all = specs("Un niño que corre", SHOTS, None).await;
    for spec in &all {
        let cast = people(spec);
        assert_eq!(cast.len(), 1, "{:?}", spec.cast);
        assert_eq!(cast[0].look.and_then(|l| l.age), Some(AgeStage::Child));
    }
    let shot = all[1].composition.as_ref().map(|c| c.shot);
    assert_eq!(shot, Some(ShotScale::General));
}

#[tokio::test]
async fn the_filler_cast_never_stands_in_for_things() {
    const CASES: &[(&str, &[Shot])] = &[
        (
            "La cometa que cruzó el puerto",
            &[(
                "Una cometa sube sobre el puerto.",
                "cometa",
                "cosa",
                "subir",
                "",
                &["cometa"],
            )],
        ),
        (
            "Internet cambió el mundo",
            &[(
                "Internet cambió el mundo.",
                "internet",
                "cosa",
                "cambiar",
                "",
                &["mundo"],
            )],
        ),
    ];
    for &(idea, shots) in CASES {
        for spec in run(idea, shots, None, true).await {
            assert!(people(&spec).is_empty(), "{idea}: {:?}", spec.cast);
        }
    }
}

#[tokio::test]
async fn who_acts_or_speaks_is_still_there_with_the_filler_cast() {
    const CASES: &[(&str, &[Shot])] = &[
        (
            "Una niña frente al mar",
            &[(
                "La niña mira el mar.",
                "niña",
                "persona",
                "mirar",
                "",
                &["niña", "mar"],
            )],
        ),
        (
            "Un maestro explica las mareas",
            &[(
                "El maestro explica las mareas.",
                "maestro",
                "persona",
                "explicar",
                "",
                &["maestro"],
            )],
        ),
    ];
    for &(idea, shots) in CASES {
        let all = run(idea, shots, None, true).await;
        // Un oficio con dibujo propio está en la toma con ese dibujo, el de su artículo.
        if idea.contains("maestro") {
            assert!(
                all[0].props.iter().any(|p| p.id == "fm-maestro-hombre"),
                "{idea}: {:?}",
                all[0].props
            );
        } else {
            assert_eq!(people(&all[0]).len(), 1, "{idea}: {:?}", all[0].cast);
        }
    }
}

#[tokio::test]
async fn the_mouth_follows_the_voice_only_for_who_speaks_up_to_assembly() {
    const QUIET: &[Shot] = &[(
        "La niña mira el mar.",
        "niña",
        "persona",
        "mirar",
        "",
        &["niña", "mar"],
    )];
    // Quien tiene oficio se dibuja sin boca móvil; habla una persona del reparto.
    const SPEAKS: &[Shot] = &[(
        "El vecino explica las mareas.",
        "vecino",
        "persona",
        "explicar",
        "",
        &["vecino"],
    )];
    for (idea, shots, talks) in [
        ("Una niña frente al mar", QUIET, false),
        ("Un vecino explica las mareas", SPEAKS, true),
    ] {
        let filmed = Arc::new(Filmed::default());
        let specs = build(idea, shots, None, false, Some(filmed.clone())).await;
        assert_eq!(people(&specs[0]).len(), 1, "{idea}");
        let html = filmed.html.lock().unwrap();
        assert!(!html.is_empty(), "{idea}");
        // El HTML lleva la decisión, así que la clave del clip cambia con ella.
        assert_eq!(html[0].contains("\"voice\":{"), talks, "{idea}");
    }
}

#[tokio::test]
async fn a_silent_subject_keeps_the_protagonist_of_the_story() {
    const CASES: &[(&str, &[Shot])] = &[
        (
            "La tarde de Teresa",
            &[("Mira el mar.", "mar", "cosa", "mirar", "", &["mar"])],
        ),
        (
            "Una niña que no puede dormir",
            &[(
                "Esa noche no duerme.",
                "noche",
                "cosa",
                "dormir",
                "",
                &["cama"],
            )],
        ),
        (
            "Teresa y el mar",
            &[("Teresa mira el mar.", "mar", "cosa", "mirar", "", &["mar"])],
        ),
    ];
    for &(idea, shots) in CASES {
        let all = specs(idea, shots, None).await;
        assert_eq!(people(&all[0]).len(), 1, "{idea}: {:?}", all[0].cast);
    }
    const NOBODY: &[Shot] = &[("Mira el mar.", "mar", "cosa", "mirar", "", &["mar"])];
    for spec in specs("El faro apagado", NOBODY, None).await {
        assert!(people(&spec).is_empty(), "{:?}", spec.cast);
    }
}

#[tokio::test]
async fn a_machine_story_has_nobody_even_if_the_model_calls_it_a_person() {
    const SHOTS: &[Shot] = &[
        (
            "El generador azul gira en la presa de Itaipú.",
            "generador",
            "persona",
            "girar",
            "girar",
            &["generador"],
        ),
        (
            "Sigue encendido toda la noche.",
            "generador",
            "persona",
            "seguir",
            "",
            &["generador"],
        ),
    ];
    let memory = json!({
        "protagonist": {"name": "Itaipú", "role": "generador"},
        "cast": [{"name": "Itaipú", "symbol_id": "cuerpo"}],
        "setting": {"place": "presa de Itaipú"}
    });
    let idea = "Cómo gira el generador azul de una presa";
    for spec in run(idea, SHOTS, Some(memory), true).await {
        assert!(people(&spec).is_empty(), "{:?}", spec.cast);
    }
}

#[tokio::test]
async fn the_figure_does_not_contradict_what_the_story_says() {
    const HIM: &[Shot] = &[(
        "Ramiro empuja la carretilla y él sonríe.",
        "carretilla",
        "cosa",
        "empujar",
        "",
        &["carretilla"],
    )];
    const HER: &[Shot] = &[(
        "Petra cerró la ventana y ella descansa.",
        "ventana",
        "cosa",
        "cerrar",
        "",
        &["ventana"],
    )];
    const UNSAID: &[Shot] = &[(
        "Ariel carga dos maletas.",
        "maletas",
        "cosa",
        "cargar",
        "",
        &["maletas"],
    )];
    for (idea, shots, expected) in [
        ("Trabajo en el huerto", HIM, Presentation::Masculine),
        ("Antes de la lluvia", HER, Presentation::Feminine),
        ("El viaje empieza", UNSAID, Presentation::Unspecified),
    ] {
        let all = specs(idea, shots, None).await;
        let look = people(&all[0])[0].look.expect("aspecto");
        assert_eq!(look.presentation, expected, "{idea}");
        if expected != Presentation::Feminine {
            assert!(
                matches!(
                    look.hair,
                    HairShape::Short | HairShape::Curly | HairShape::Shaved
                ),
                "{idea}: {:?}",
                look.hair
            );
        }
    }
    // Lo que la memoria describe manda, contradiga o no al nombre.
    let memory = json!({
        "protagonist": {"name": "Ramiro", "appearance": "hombre con coleta"},
        "cast": [{"name": "Ramiro", "symbol_id": "cuerpo", "anchor": "hombre con coleta"}]
    });
    let all = specs("Trabajo en el huerto", HIM, Some(memory)).await;
    let look = people(&all[0])[0].look.expect("aspecto");
    assert_eq!(look.presentation, Presentation::Masculine);
    assert_eq!(look.hair, HairShape::Tied);
}
