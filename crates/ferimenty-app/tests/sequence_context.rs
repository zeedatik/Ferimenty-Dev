//! FI.2.1 en la etapa de escenas real (LLM simulado): con `FERIMENTY_SCENE_SEQUENCE_CONTEXT=1` el
//! director de cada plano lee el plano anterior ya generado; sin la bandera, el mensaje no cambia.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, SceneAuthoring, Stage};
use ferimenty_ports::{LlmRole, ProjectService};

#[tokio::test]
async fn the_director_reads_the_previous_scene_only_when_the_flag_is_on() {
    let h = harness(Opts::default());
    let mut request = create_req(4);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;

    let directors: Vec<String> = h.llm_unloads.0.inner.calls()[before..]
        .iter()
        .filter(|c| c.role == LlmRole::SceneDirector)
        .map(|c| c.user.clone())
        .collect();
    assert!(directors.len() >= 4);
    if ferimenty_playbook::sequence::enabled() {
        assert!(
            directors[0].contains("secuencia: plano 1 de 4"),
            "{}",
            directors[0]
        );
        assert!(
            !directors[0].contains("plano anterior"),
            "el primer plano no tiene anterior"
        );
        // El segundo plano ve lo que se generó del primero.
        let second = directors
            .iter()
            .find(|d| d.contains("beat_id: b02"))
            .expect("director de b02");
        assert!(second.contains("plano anterior b01"), "{second}");
        assert!(second.contains("se vio:"), "{second}");
        assert!(second.contains("idea del video:"), "{second}");
    } else {
        assert!(directors.iter().all(|d| !d.contains("secuencia:")));
    }
}
