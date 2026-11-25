//! Motor `animated_html` (contrato v11) con todos los fakes: la etapa de ensamblado captura una
//! secuencia por beat, el motor estático no captura nada y el editor por escena regenera un solo clip.

mod common;
use common::*;
use ferimenty_domain::{JobStatus, PipelineState, RenderEngine, Stage};
use ferimenty_ports::*;

async fn animated_project(h: &Harness, nodos: u32) -> ferimenty_domain::ProjectId {
    let mut req = create_req(nodos);
    req.ajustes.render_engine = RenderEngine::AnimatedHtml;
    let id = h.app.create(req).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn static_engine_never_captures_frames() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let job = h.app.run_all(&id, true).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Succeeded, "{:?}", j.error);
    assert_eq!(h.motion.motion_calls(), 0);
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.ajustes.render_engine, RenderEngine::StaticPng);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn animated_engine_captures_one_sequence_per_beat_and_assembles() {
    let h = harness(Opts::default());
    let id = animated_project(&h, 8).await;
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Ensamblado);
    assert_eq!(h.motion.motion_calls(), p.beats.len());
    let renders = h.artifacts.list_renders(&id).await.unwrap();
    assert_eq!(renders.len(), 1);
    // Los fotogramas son temporales: no quedan en el proyecto tras ensamblar.
    let leftovers = h.artifacts.resolve(&id, "work/motion").await.unwrap();
    fn files(dir: &std::path::Path) -> usize {
        std::fs::read_dir(dir).map_or(0, |entries| {
            entries
                .flatten()
                .map(|e| {
                    if e.path().is_dir() {
                        files(&e.path())
                    } else {
                        1
                    }
                })
                .sum()
        })
    }
    assert_eq!(files(&leftovers), 0, "quedaron fotogramas en {leftovers:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn legacy_settings_without_the_field_stay_static() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let mut p = h.app.get(&id).await.unwrap();
    let mut doc = serde_json::to_value(&p.ajustes).unwrap();
    doc.as_object_mut().unwrap().remove("render_engine");
    p.ajustes = serde_json::from_value(doc).unwrap();
    assert_eq!(p.ajustes.render_engine, RenderEngine::StaticPng);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn switching_the_engine_with_a_patch_takes_effect_on_the_next_assembly() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    assert_eq!(h.motion.motion_calls(), 0);
    let mut p = h.app.get(&id).await.unwrap();
    p.ajustes.render_engine = RenderEngine::AnimatedHtml;
    h.app
        .update(
            &id,
            ProjectPatch {
                ajustes: Some(p.ajustes.clone()),
                ..ProjectPatch::default()
            },
            Some(p.version),
        )
        .await
        .unwrap();
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    assert_eq!(h.motion.motion_calls(), p.beats.len());
}
