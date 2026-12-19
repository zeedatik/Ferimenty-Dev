mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{CancelToken, FerimentyError, PipelineState, Stage};
use ferimenty_ports::{
    ProjectService, SceneEditService, ValidateLevel, Visibility, VisionReviewer, VisualObservations,
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

struct Reviewer(AtomicUsize);
#[async_trait::async_trait]
impl VisionReviewer for Reviewer {
    fn model(&self) -> &'static str {
        "test"
    }
    async fn inspect(
        &self,
        png: &Path,
        _: &CancelToken,
    ) -> Result<VisualObservations, FerimentyError> {
        assert!(png.is_file());
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(VisualObservations {
            glasses: Visibility::No,
            raised_hand: Visibility::Unclear,
            cut_off_head: Visibility::Yes,
            floating: Visibility::No,
        })
    }
}

#[tokio::test]
async fn a_model_warning_does_not_replace_the_picture_or_invalidate_it() {
    let reviewer = Arc::new(Reviewer(AtomicUsize::new(0)));
    let h = harness(Opts {
        vision: Some(reviewer.clone()),
        ..Opts::default()
    });
    let mut request = create_req(5);
    request.ajustes.vision_local = true;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    assert!(reviewer.0.load(Ordering::SeqCst) > 0);
    let p = h.app.get(&id).await.unwrap();
    let beat = p
        .beats
        .iter()
        .find(|b| b.escena.as_ref().is_some_and(|s| s.spec.cast.len() == 1))
        .unwrap();
    let scene = beat.escena.as_ref().unwrap();
    assert!(scene.png.is_some());
    assert_eq!(
        scene.informe.as_ref().unwrap().metrics["vision"]["status"],
        "reviewed"
    );
    let mut spec = scene.spec.clone();
    spec.cast[0].outfit = Some("gafas".into());
    spec.cast[0].pose = "levanta-mano".into();
    let result = h
        .app
        .submit_scene_spec_with_level(
            &id,
            &beat.id,
            serde_json::json!(spec),
            ValidateLevel::Full,
            None,
        )
        .await
        .unwrap();
    assert!(result.ok && result.png.is_some(), "{:?}", result.validation);
    let warnings = result.validation.warnings;
    assert!(warnings.iter().any(|w| w.code == "vision_glasses"));
    assert!(warnings.iter().any(|w| w.code == "vision_head_crop"));
    assert!(!warnings.iter().any(|w| w.code == "vision_hand"));
    let (_, again) = h
        .app
        .capture_scene_with_report(&id, &beat.id, 1)
        .await
        .unwrap();
    assert_eq!(
        again
            .warnings
            .iter()
            .filter(|w| w.code == "vision_head_crop")
            .count(),
        1
    );
}

#[tokio::test]
async fn missing_vision_model_is_advisory() {
    struct Missing;
    #[async_trait::async_trait]
    impl VisionReviewer for Missing {
        fn model(&self) -> &'static str {
            "missing"
        }
        async fn inspect(
            &self,
            _: &Path,
            _: &CancelToken,
        ) -> Result<VisualObservations, FerimentyError> {
            Err(FerimentyError::Internal("offline".into()))
        }
    }
    let h = harness(Opts {
        vision: Some(Arc::new(Missing)),
        ..Opts::default()
    });
    let mut request = create_req(5);
    request.ajustes.vision_local = true;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let p = h.app.get(&id).await.unwrap();
    assert!(p.beats.iter().filter_map(|b| b.escena.as_ref()).any(|s| {
        s.png.is_some()
            && s.informe
                .as_ref()
                .is_some_and(|r| r.warnings.iter().any(|w| w.code == "vision_unavailable"))
    }));
}

#[tokio::test]
async fn the_project_decides_whether_vision_runs() {
    let reviewer = Arc::new(Reviewer(AtomicUsize::new(0)));
    let h = harness(Opts {
        vision: Some(reviewer.clone()),
        ..Opts::default()
    });
    let id = h.app.create(create_req(5)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    assert_eq!(reviewer.0.load(Ordering::SeqCst), 0);
}
