use ferimenty_ports::SceneEditService;
mod common;
use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{Aspect, BeatType, CancelToken, FerimentyError, PipelineState, Stage};
use ferimenty_ports::{LocalIllustrator, ProjectRepository, ProjectService};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Illustrator {
    calls: AtomicUsize,
    data: &'static str,
}

#[async_trait::async_trait]
impl LocalIllustrator for Illustrator {
    async fn backdrop(
        &self,
        prompt: &str,
        _seed: u32,
        _aspect: Aspect,
        _cancel: &CancelToken,
    ) -> Result<String, FerimentyError> {
        assert!(prompt.contains("forest") && !prompt.contains("Inés"));
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.data.into())
    }
}

#[tokio::test]
async fn reuse_success_and_failure_for_the_same_place() {
    for data in [
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
        "invalid",
    ] {
        let engine = Arc::new(Illustrator {
            calls: AtomicUsize::new(0),
            data,
        });
        let h = harness(Opts {
            illustrator: Some(engine.clone()),
            ..Opts::default()
        });
        let mut request = create_req(3);
        request.ajustes.difusion_local = true;
        let id = h.app.create(request).await.unwrap().id;
        advance_to(&h.app, &id, PipelineState::AudioListo).await;
        let mut project = h.app.get(&id).await.unwrap();
        for beat in &mut project.beats {
            beat.tipo = BeatType::Solo;
            beat.texto_narracion = "Inés camina por el bosque.".into();
        }
        h.repo.save(&project, project.version).await.unwrap();
        run_stage_ok(&h.app, &id, Stage::Scenes).await;
        assert_eq!(engine.calls.load(Ordering::SeqCst), 1);
        let project = h.app.get(&id).await.unwrap();
        let mut checked = 0;
        for scene in project.beats.iter().filter_map(|b| b.escena.as_ref()) {
            if scene.spec.bg.scene.as_deref() != Some("bosque") {
                continue;
            }
            assert_eq!(
                scene.spec.bg.local_png.as_deref(),
                (data != "invalid").then_some(data)
            );
            assert_eq!(
                scene
                    .informe
                    .as_ref()
                    .unwrap()
                    .warnings
                    .iter()
                    .any(|i| i.code == "diffusion_unavailable"),
                data == "invalid"
            );
            checked += 1;
        }
        assert!(checked >= 2);
        if data != "invalid" {
            let beat = &project.beats[0];
            let mut spec = serde_json::json!(beat.escena.as_ref().unwrap().spec);
            spec["title"]["text"] = serde_json::json!("EL PASEO");
            spec["bg"].as_object_mut().unwrap().remove("local_png");
            let job = h
                .app
                .regenerate_scene(&id, &beat.id, ferimenty_ports::RegenMode::ApplySpec(spec))
                .await
                .unwrap();
            assert_eq!(
                h.app.wait_job(&job).await.unwrap().status,
                ferimenty_domain::JobStatus::Succeeded
            );
            let edited = h
                .app
                .get_scene(&id, &beat.id)
                .await
                .unwrap()
                .escena
                .unwrap();
            assert_eq!(edited.spec.bg.local_png.as_deref(), Some(data));
            assert_eq!(engine.calls.load(Ordering::SeqCst), 1);
        }
    }
}

#[tokio::test]
async fn the_project_decides_whether_diffusion_runs() {
    let engine = Arc::new(Illustrator {
        calls: AtomicUsize::new(0),
        data: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
    });
    let h = harness(Opts {
        illustrator: Some(engine.clone()),
        ..Opts::default()
    });
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let mut project = h.app.get(&id).await.unwrap();
    for beat in &mut project.beats {
        beat.tipo = BeatType::Solo;
        beat.texto_narracion = "Inés camina por el bosque.".into();
    }
    h.repo.save(&project, project.version).await.unwrap();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
}
