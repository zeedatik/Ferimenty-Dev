//! FI.2.4 en la etapa de escenas real (LLM simulado): con `FERIMENTY_SCENE_PROMPT_V2=1` el director
//! recibe el prompt v2 (núcleo, módulos y ejemplos); sin la bandera, el de siempre.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, SceneAuthoring, Stage};
use ferimenty_ports::{LlmRole, ProjectService};

#[tokio::test]
async fn the_director_gets_the_v2_prompt_only_with_the_flag() {
    let h = harness(Opts::default());
    let mut request = create_req(3);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let systems: Vec<String> = h.llm_unloads.0.inner.calls()[before..]
        .iter()
        .filter(|c| c.role == LlmRole::SceneDirector && c.system.contains("director de escena"))
        .map(|c| c.system.clone())
        .collect();
    assert!(!systems.is_empty());
    for system in &systems {
        if ferimenty_playbook::prompts::v2_enabled() {
            assert!(system.contains("QUÉ MOSTRAR") && system.contains("EJEMPLOS"));
            assert!(!system.contains("BLOQUE 1") && !system.contains("PIENSA COMO DIRECTOR"));
        } else {
            assert!(system.contains("BLOQUE 1") && !system.contains("QUÉ MOSTRAR"));
        }
    }
}
