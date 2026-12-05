//! B3 through the production image stage, with a scripted test provider.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, ResolvedBy, SceneAuthoring, Stage};
use ferimenty_ports::{ProjectRepository, ProjectService};

#[tokio::test]
async fn subject_guard_flag_controls_the_persisted_scene() {
    let h = harness(Opts::default());
    let mut request = create_req(8);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;

    let mut project = h.app.get(&id).await.unwrap();
    project.beats[0].texto_narracion = "Un pulpo azul toca el piano en el teatro.".into();
    project.beats[0].concepto = "pulpo".into();
    project.beats[0].personajes_presentes.clear();
    h.repo.save(&project, project.version).await.unwrap();

    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let saved = h.app.get(&id).await.unwrap();
    let scene = saved.beats[0].escena.as_ref().unwrap();
    assert!(scene.png.is_some());
    if ferimenty_scene::subject_guard::enabled() {
        let resolution = scene.spec.resolution.as_ref().unwrap();
        assert_eq!(resolution.resolved_by, ResolvedBy::Placeholder);
        assert_eq!(resolution.placeholder.as_ref().unwrap().subject, "pulpo");
        assert!(scene.spec.cast.is_empty() && scene.spec.props.is_empty());
        assert!(
            scene
                .informe
                .as_ref()
                .unwrap()
                .warnings
                .iter()
                .any(|finding| matches!(finding.code.as_str(), "empty_frame" | "subject_missing"))
        );
    } else {
        assert!(scene.spec.resolution.is_none());
    }
}
