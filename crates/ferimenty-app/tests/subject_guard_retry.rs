//! Petición S1 de B3: un hallazgo bloqueante de la guardia del sujeto provoca UN reintento del
//! autor con la razón exacta; si no mejora, el marcador honesto y su `resolution` quedan guardados.
//! El LLM es el simulado: siempre propone la misma escena con una persona para el nautilo.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{BeatType, PipelineState, ResolvedBy, SceneAuthoring, Stage};
use ferimenty_ports::{ChatRequest, LlmRole, ProjectRepository, ProjectService, Thinking};
use ferimenty_testkit::{FakeLlm, Reply};
use serde_json::Value;

/// Dirección del director para b01 con el sujeto narrado («nautilo»): el fake estándar no lo nombra.
fn octopus_direction() -> String {
    let mut v: Value = serde_json::from_str(&FakeLlm::valid_content(&ChatRequest {
        role: LlmRole::SceneDirector,
        system: String::new(),
        user: "beat_id: b01\nnarración: \"Un nautilo azul toca el piano en el teatro.\"".into(),
        json_schema: None,
        temperature: 0.0,
        max_tokens: 100,
        thinking: Thinking::Off,
        stream_to: None,
    }))
    .unwrap();
    v["visual_action"]["subject"] = "nautilo".into();
    v["visual_action"]["must_show"] = serde_json::json!(["nautilo"]);
    v.to_string()
}

/// Corre las escenas de un proyecto con un nautilo en b01 y devuelve (llamadas de b01 al autor o corrector, proyecto).
async fn run(guard: bool) -> (Vec<(LlmRole, String)>, ferimenty_domain::Project) {
    // Guion, crítico, memoria y segmentador válidos; luego el director de b01 con el nautilo.
    let mut replies = vec![Reply::Valid; 4];
    replies.push(Reply::Text(octopus_direction()));
    let h = harness(Opts {
        llm: FakeLlm::scripted(replies),
        subject_guard: guard,
        ..Opts::default()
    });
    let mut request = create_req(3);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let mut project = h.app.get(&id).await.unwrap();
    project.beats[0].texto_narracion = "Un nautilo azul toca el piano en el teatro.".into();
    project.beats[0].concepto = "nautilo".into();
    // Un plano de gancho (`title`) usa una infografía, que la guardia respeta por diseño.
    project.beats[0].tipo = BeatType::Solo;
    project.beats[0].personajes_presentes.clear();
    h.repo.save(&project, project.version).await.unwrap();
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let calls = h.llm_unloads.0.inner.calls()[before..]
        .iter()
        .filter(|c| c.user.contains("beat_id: b01"))
        .filter(|c| matches!(c.role, LlmRole::SceneAuthor | LlmRole::SceneFixer))
        .map(|c| (c.role, c.user.clone()))
        .collect();
    (calls, h.app.get(&id).await.unwrap())
}

#[tokio::test]
async fn a_blocking_finding_retries_once_and_then_keeps_the_marker() {
    let (without, _) = run(false).await;
    let (with, project) = run(true).await;

    assert_eq!(
        with.len(),
        without.len() + 1,
        "exactamente un reintento extra del autor: {} frente a {}",
        with.len(),
        without.len()
    );
    let retry = with
        .iter()
        .find(|(_, user)| user.contains("HALLAZGOS") && user.contains("CANDIDATO ACTUAL"))
        .expect("el reintento lleva el candidato y los hallazgos");
    assert_eq!(retry.0, LlmRole::SceneFixer);
    assert!(
        retry.1.contains("empty_frame") || retry.1.contains("subject_missing"),
        "{}",
        retry.1
    );
    assert!(
        retry.1.contains("nautilo"),
        "la razón nombra al sujeto: {}",
        retry.1
    );

    let scene = project.beats[0].escena.as_ref().unwrap();
    let resolution = scene
        .spec
        .resolution
        .as_ref()
        .expect("resolución persistida");
    assert_eq!(resolution.resolved_by, ResolvedBy::Placeholder);
    assert_eq!(resolution.placeholder.as_ref().unwrap().subject, "nautilo");
    assert!(scene.spec.cast.is_empty() && scene.spec.props.is_empty());
    assert!(scene.png.is_some(), "el marcador se captura");
}

#[tokio::test]
async fn without_the_guard_nothing_is_retried_or_marked() {
    let (calls, project) = run(false).await;
    assert!(
        calls
            .iter()
            .all(|(_, user)| !user.contains("subject_missing") && !user.contains("empty_frame")),
        "sin guardia no hay hallazgos bloqueantes en los mensajes"
    );
    let scene = project.beats[0].escena.as_ref().unwrap();
    assert!(scene.spec.resolution.is_none());
}
