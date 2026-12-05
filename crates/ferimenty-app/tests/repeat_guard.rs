//! B4 en la etapa de imágenes (LLM y capturador simulados): con la bandera de repetición encendida la
//! spec candidata se compara con los cuatro planos anteriores (un único reintento del autor) y la
//! captura con sus PNG (una única recaptura). Apagada, nada cambia.
//!
//! El capturador simulado dibuja siempre casi lo mismo (un píxel cambia con el HTML), así que toda
//! captura es «casi idéntica» a la anterior: es el caso de PNG repetido de la aceptación de B.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, Project, SceneAuthoring, Stage};
use ferimenty_ports::{LlmRole, ProjectService};
use std::sync::atomic::Ordering;

struct Run {
    project: Project,
    captures: usize,
    /// Mensajes de usuario de las llamadas de escena que traen `repetition_blocked`.
    retries: Vec<String>,
}

async fn run(repeat_guard: bool) -> Run {
    let h = harness(Opts {
        repeat_guard,
        ..Opts::default()
    });
    let mut request = create_req(6);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let calls_before = h.llm_unloads.0.inner.call_count();
    let captures_before = h.alive.captures.load(Ordering::SeqCst);
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let retries = h.llm_unloads.0.inner.calls()[calls_before..]
        .iter()
        .filter(|c| matches!(c.role, LlmRole::SceneAuthor | LlmRole::SceneFixer))
        .filter(|c| c.user.contains("repetition_blocked"))
        .map(|c| c.user.clone())
        .collect();
    Run {
        project: h.app.get(&id).await.unwrap(),
        captures: h.alive.captures.load(Ordering::SeqCst) - captures_before,
        retries,
    }
}

fn png_warnings(project: &Project) -> usize {
    project
        .beats
        .iter()
        .filter_map(|b| b.escena.as_ref()?.informe.as_ref())
        .flat_map(|r| &r.warnings)
        .filter(|w| w.code == "repetition_blocked" && w.path == "/png")
        .count()
}

#[tokio::test]
async fn flag_off_keeps_the_usual_path() {
    let off = run(false).await;
    assert!(off.retries.is_empty());
    assert_eq!(png_warnings(&off.project), 0);
    for b in &off.project.beats {
        let warnings = &b
            .escena
            .as_ref()
            .unwrap()
            .informe
            .as_ref()
            .unwrap()
            .warnings;
        assert!(warnings.iter().all(|w| w.code != "repeat_reframed"));
    }
}

#[tokio::test]
async fn a_repeated_capture_is_recaptured_once_and_the_warning_survives() {
    let off = run(false).await;
    let on = run(true).await;
    let scenes = on.project.beats.len();
    // La primera escena no tiene anterior; cada una de las demás se recaptura como mucho UNA vez.
    assert!(
        on.captures > off.captures && on.captures <= off.captures + (scenes - 1),
        "capturas con guardia {} frente a {} sin ella ({} escenas)",
        on.captures,
        off.captures,
        scenes
    );
    // El capturador simulado repite siempre: con una sola recaptura el duplicado persiste y se avisa.
    assert!(png_warnings(&on.project) >= 1);
    // Las escenas conservan su arte y sus hechos: la spec final sigue válida y con PNG.
    for b in &on.project.beats {
        let scene = b.escena.as_ref().unwrap();
        assert!(scene.png.is_some(), "{}", b.id);
        assert!(!scene.spec.title.text.is_empty());
    }
}

#[tokio::test]
async fn a_repeating_candidate_gets_at_most_one_targeted_authoring_retry_per_scene() {
    let on = run(true).await;
    assert!(
        !on.retries.is_empty(),
        "el LLM simulado repite plantillas: debe haber reintentos"
    );
    let per_scene = |id: &str| {
        on.retries
            .iter()
            .filter(|m| m.contains(&format!("beat_id: {id}")))
            .count()
    };
    for beat in &on.project.beats {
        assert!(
            per_scene(beat.id.as_str()) <= 1,
            "{}: más de un reintento",
            beat.id
        );
    }
    for message in &on.retries {
        assert!(message.contains("CANDIDATO ACTUAL"), "{message}");
    }
}
