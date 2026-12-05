//! B4: la recaptura reencuadrada solo sustituye a la captura original si es válida y repite menos.
//! Un capturador controlado devuelve una recaptura ilegible (sin archivo o con un PNG corrupto) o una
//! recaptura distinta y válida con un hallazgo propio, y se comprueba qué archivo y qué hallazgos
//! quedan guardados en cada escena.

mod common;

use async_trait::async_trait;
use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{
    CancelToken, FerimentyError, PipelineState, SceneAuthoring, Stage, ValidationIssue,
};
use ferimenty_ports::{CaptureRequest, CaptureResult, ProjectService, SceneCapturer};
use ferimenty_testkit::FakeCapturer;
use image::{ImageFormat, Rgb, RgbImage};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
enum Recapture {
    /// Devuelve éxito pero no escribe ningún archivo.
    Missing,
    /// Escribe bytes que no son un PNG.
    Corrupt,
    /// Escribe un PNG válido, muy distinto, y un aviso de captura propio.
    Distinct,
}

/// Las capturas normales las hace el simulado (casi idénticas entre sí); las recapturas de B4
/// (archivo con `-` en el nombre) hacen lo que pida la prueba.
struct Controlled {
    inner: FakeCapturer,
    mode: Recapture,
    recaptures: Mutex<Vec<PathBuf>>,
    firsts: Mutex<Vec<PathBuf>>,
}

#[async_trait]
impl SceneCapturer for Controlled {
    async fn capture(
        &self,
        req: CaptureRequest,
        cancel: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError> {
        let is_recapture = req
            .out_png
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.contains('-'));
        if !is_recapture {
            self.firsts.lock().unwrap().push(req.out_png.clone());
            return self.inner.capture(req, cancel).await;
        }
        self.recaptures.lock().unwrap().push(req.out_png.clone());
        let mut result = self.inner.capture(req.clone(), cancel).await?;
        match self.mode {
            Recapture::Missing => std::fs::remove_file(&req.out_png).unwrap(),
            Recapture::Corrupt => std::fs::write(&req.out_png, b"esto no es un png").unwrap(),
            Recapture::Distinct => {
                let mut bytes = Vec::new();
                RgbImage::from_pixel(result.width, result.height, Rgb([0, 0, 0]))
                    .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
                    .unwrap();
                std::fs::write(&req.out_png, bytes).unwrap();
                result.issues = vec![ValidationIssue {
                    code: "font_missing".into(),
                    path: "/capture".into(),
                    message: "hallazgo de la recaptura".into(),
                    hint: None,
                    fix: None,
                }];
            }
        }
        Ok(result)
    }

    fn version(&self) -> String {
        self.inner.version()
    }
}

struct Outcome {
    project: ferimenty_domain::Project,
    /// Recapturas pedidas y si su archivo sigue en disco al terminar (el almacén se borra con el harness).
    recaptures: Vec<(PathBuf, bool)>,
    /// Capturas normales: su ruta, si el archivo existe y si empieza como un PNG.
    firsts: Vec<(PathBuf, bool, bool)>,
}

async fn run(mode: Recapture) -> Outcome {
    let capturer = Arc::new(Controlled {
        inner: FakeCapturer::new(),
        mode,
        recaptures: Mutex::new(Vec::new()),
        firsts: Mutex::new(Vec::new()),
    });
    let h = harness(Opts {
        repeat_guard: true,
        capturer: Some(capturer.clone()),
        ..Opts::default()
    });
    let mut request = create_req(6);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let recaptures = capturer
        .recaptures
        .lock()
        .unwrap()
        .iter()
        .map(|path| (path.clone(), path.exists()))
        .collect();
    let firsts = capturer
        .firsts
        .lock()
        .unwrap()
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path).unwrap_or_default();
            (path.clone(), path.exists(), bytes.starts_with(b"\x89PNG"))
        })
        .collect();
    Outcome {
        project: h.app.get(&id).await.unwrap(),
        recaptures,
        firsts,
    }
}

/// Por escena: la ruta de su PNG y los avisos como `código@ruta`.
fn codes(project: &ferimenty_domain::Project) -> Vec<(String, Vec<String>)> {
    project
        .beats
        .iter()
        .map(|b| {
            let scene = b.escena.as_ref().unwrap();
            (
                scene.png.as_ref().unwrap().ruta.clone(),
                scene
                    .informe
                    .as_ref()
                    .unwrap()
                    .warnings
                    .iter()
                    .map(|w| format!("{}@{}", w.code, w.path))
                    .collect(),
            )
        })
        .collect()
}

#[tokio::test]
async fn an_unreadable_recapture_keeps_the_original_file_and_scene() {
    for mode in [Recapture::Missing, Recapture::Corrupt] {
        let outcome = run(mode).await;
        assert!(
            !outcome.recaptures.is_empty(),
            "la prueba debe provocar recapturas"
        );
        for (ruta, warnings) in codes(&outcome.project) {
            let stem = std::path::Path::new(&ruta)
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap();
            assert!(
                !stem.contains('-'),
                "se conserva la captura original: {ruta}"
            );
            assert!(
                !warnings.iter().any(|c| c.starts_with("repeat_reframed")),
                "{warnings:?}"
            );
        }
        // Las capturas originales siguen en disco y son PNG; el candidato ilegible se descartó.
        assert!(
            outcome
                .firsts
                .iter()
                .all(|(_, exists, png)| *exists && *png)
        );
        assert!(outcome.recaptures.iter().all(|(_, exists)| !exists));
    }
}

#[tokio::test]
async fn a_valid_recapture_with_fewer_repeats_keeps_its_own_findings() {
    let outcome = run(Recapture::Distinct).await;
    assert!(!outcome.recaptures.is_empty());
    let mut reframed = 0;
    for (ruta, warnings) in codes(&outcome.project) {
        let stem = std::path::Path::new(&ruta)
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap();
        if stem.contains('-') {
            reframed += 1;
            assert!(
                warnings.iter().any(|c| c.starts_with("repeat_reframed@")),
                "{warnings:?}"
            );
            assert!(
                warnings.iter().any(|c| c == "font_missing@/capture"),
                "se conservan los hallazgos de la captura ganadora: {warnings:?}"
            );
            // La primera escena reencuadrada se compara con capturas originales y deja de repetir;
            // las siguientes pueden repetir a una anterior que ya es la alternativa negra.
            if reframed == 1 {
                assert!(
                    !warnings.iter().any(|c| c == "repetition_blocked@/png"),
                    "la alternativa ya no repite la captura: {warnings:?}"
                );
            }
        }
    }
    // Gana la alternativa solo si repite estrictamente menos: una negra que copia a otra negra anterior
    // puede no ganar. Cada alternativa que gana deja su archivo; la que pierde se borra.
    assert!(reframed >= 1 && reframed <= outcome.recaptures.len());
    let kept = outcome
        .recaptures
        .iter()
        .filter(|(_, exists)| *exists)
        .count();
    assert_eq!(kept, reframed);
    assert!(
        outcome
            .firsts
            .iter()
            .filter(|(_, exists, _)| !exists)
            .count()
            >= reframed
    );
}
