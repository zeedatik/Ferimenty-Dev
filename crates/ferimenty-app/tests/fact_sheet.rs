//! FI.2.2 en la etapa de escenas real (LLM simulado): con `FERIMENTY_SCENE_FACT_SHEET=1` el director
//! de cada plano lee la hoja de hechos de su narración; sin la bandera, el mensaje no cambia.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, SceneAuthoring, Stage};
use ferimenty_ports::{LlmRole, ProjectService};

#[tokio::test]
async fn the_director_reads_the_fact_sheet_only_when_the_flag_is_on() {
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
    if ferimenty_playbook::facts::enabled() {
        assert!(
            directors
                .iter()
                .any(|d| d.contains("hechos del plano (de la narración):")),
            "{}",
            directors[0]
        );
        // La hoja va antes del catálogo.
        for d in directors.iter().filter(|d| d.contains("hechos del plano")) {
            assert!(d.find("hechos del plano") < d.find("CATÁLOGO"));
        }
    } else {
        assert!(directors.iter().all(|d| !d.contains("hechos del plano")));
    }
}
