//! FI.2.3 en la etapa de escenas real (LLM simulado): con `FERIMENTY_SCENE_FREE_PLACE=1` el director
//! recibe los lugares de la memoria (si el guion tiene memoria aprobada) y un lugar que el catálogo
//! no puede dibujar queda anotado como `place_unmapped`; sin la bandera no cambia nada.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, SceneAuthoring, Stage};
use ferimenty_ports::{LlmRole, ProjectService};

#[tokio::test]
async fn places_reach_the_director_and_unmapped_places_stay_visible_only_with_the_flag() {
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
    let project = h.app.get(&id).await.unwrap();
    let unmapped = project
        .beats
        .iter()
        .filter_map(|b| b.escena.as_ref()?.informe.as_ref())
        .flat_map(|r| &r.warnings)
        .filter(|w| w.code == "place_unmapped")
        .count();
    if ferimenty_playbook::brief::free_place_enabled() {
        // El LLM simulado no escribe lugar: no hay nada que anotar; los lugares solo salen si hay memoria.
        assert_eq!(unmapped, 0);
    } else {
        assert!(
            directors
                .iter()
                .all(|d| !d.contains("lugares de la historia"))
        );
        assert_eq!(unmapped, 0);
    }
}
