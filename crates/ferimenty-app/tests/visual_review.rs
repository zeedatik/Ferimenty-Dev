//! Inyecta un recorte en la primera toma con reparto. La recaptura debe sustituir
//! al PNG y a su spec juntos, únicamente si se pudo medir y decodificar.
mod common;
use async_trait::async_trait;
use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{
    CancelToken, FerimentyError, PipelineState, SceneAuthoring, Stage, ValidationIssue,
};
use ferimenty_ports::{CaptureRequest, CaptureResult, ProjectService, SceneCapturer};
use ferimenty_testkit::FakeCapturer;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Clipped {
    inner: FakeCapturer,
    paths: Mutex<Vec<PathBuf>>,
    corrupt: bool,
}

#[async_trait]
impl SceneCapturer for Clipped {
    async fn capture(
        &self,
        req: CaptureRequest,
        cancel: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError> {
        let mut result = self.inner.capture(req.clone(), cancel).await?;
        let count = req.html.matches(r#"data-m="actor""#).count();
        if count == 0 {
            return Ok(result);
        }
        let mut paths = self.paths.lock().unwrap();
        if paths.is_empty() {
            paths.push(req.out_png);
            result.issues.push(ValidationIssue {
                code: "clipped_edges".into(),
                path: "/cast/0".into(),
                message: "Figura recortada".into(),
                hint: None,
                fix: None,
            });
        } else if paths.len() == 1
            && req
                .out_png
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .contains('-')
        {
            paths.push(req.out_png.clone());
            result.dom_metrics = serde_json::json!({"elements":vec![serde_json::json!({"kind":"actor","w":95,"h":220});count]});
            if self.corrupt {
                std::fs::write(req.out_png, b"not a PNG").unwrap();
            }
        }
        Ok(result)
    }
    fn version(&self) -> String {
        self.inner.version()
    }
}

#[tokio::test]
async fn only_a_readable_reframe_replaces_the_scene() {
    for corrupt in [false, true] {
        let capture = Arc::new(Clipped {
            corrupt,
            ..Default::default()
        });
        let h = harness(Opts {
            capturer: Some(capture.clone()),
            ..Opts::default()
        });
        let mut request = create_req(6);
        request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
        let id = h.app.create(request).await.unwrap().id;
        advance_to(&h.app, &id, PipelineState::AudioListo).await;
        run_stage_ok(&h.app, &id, Stage::Scenes).await;
        let project = h.app.get(&id).await.unwrap();
        let paths = capture.paths.lock().unwrap();
        assert_eq!(paths.len(), 2, "{paths:?}");
        assert_eq!(paths[1].exists(), !corrupt);
        let chosen = if corrupt { &paths[0] } else { &paths[1] };
        let scene = project
            .beats
            .iter()
            .filter_map(|b| b.escena.as_ref())
            .find(|s| {
                s.png
                    .as_ref()
                    .is_some_and(|png| chosen.ends_with(&png.ruta))
            })
            .unwrap();
        assert_eq!(
            scene
                .informe
                .as_ref()
                .unwrap()
                .auto_fixes
                .iter()
                .any(|s| s.contains("encuadre para incluir")),
            !corrupt
        );
        if !corrupt {
            let composition = scene.spec.composition.as_ref().unwrap();
            assert_eq!(composition.shot, ferimenty_domain::ShotScale::General);
            assert_eq!(composition.anchor, ferimenty_domain::Anchor::Center);
            assert!(!paths[0].exists());
        }
    }
}
