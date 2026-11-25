//! Motor `animated_html` con Chromium real (contrato v11):
//! `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test motion_media -- --ignored`.
//! Compila una spec real, le añade el runtime de movimiento y comprueba el seek determinista:
//! dos capturas independientes dan los mismos fotogramas y la escena se mueve de verdad.

use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{CancelToken, SceneSpec};
use ferimenty_ports::{MotionCapturer, MotionRequest, ProgressSink};
use ferimenty_render_plan::{animate_html, motion_for_spec};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_at};
use std::path::{Path, PathBuf};

struct Quiet;
impl ProgressSink for Quiet {
    fn emit(&self, _: u32, _: u32, _: &str) {}
}

fn enabled() -> bool {
    std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1")
}

fn spec() -> SceneSpec {
    let path = format!(
        "{}/../ferimenty-domain/src/model/fixtures/scene_spec_duo.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn hashes(dir: &Path, frames: u32) -> Vec<String> {
    (1..=frames)
        .map(|i| {
            let bytes = std::fs::read(dir.join(format!("f{i:05}.jpg"))).unwrap();
            ferimenty_adapter_capture_chromium::sha256_hex(&bytes)
        })
        .collect()
}

async fn capture(html: &str, dir: PathBuf, frames: u32) -> ferimenty_ports::MotionResult {
    ChromiumCapturer::default()
        .capture_frames(
            MotionRequest {
                html: html.into(),
                assets_dir: std::env::temp_dir(),
                width: 540,
                height: 960,
                fps: 30,
                frames,
                out_dir: dir,
            },
            &Quiet,
            &CancelToken::new(),
        )
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn seek_is_deterministic_and_the_scene_moves() {
    if !enabled() {
        return;
    }
    let spec = spec();
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let compiled = compile_to_html_at(&spec, &tokens, AssetCatalog::embedded(), (540, 960));
    let frames = 45;
    let html = animate_html(
        &compiled.html,
        &motion_for_spec(&spec, frames as f32 / 30.0, None),
    );
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = capture(&html, a.path().to_path_buf(), frames).await;
    let second = capture(&html, b.path().to_path_buf(), frames).await;
    assert_eq!(hashes(a.path(), frames), hashes(b.path(), frames));
    assert_eq!(first.first_sha256, second.first_sha256);
    assert!(
        first.distinct_frames >= frames / 2,
        "solo {} fotogramas distintos de {frames}",
        first.distinct_frames
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn html_without_the_runtime_is_rejected() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let err = ChromiumCapturer::default()
        .capture_frames(
            MotionRequest {
                html: "<html><body>sin runtime</body></html>".into(),
                assets_dir: std::env::temp_dir(),
                width: 270,
                height: 480,
                fps: 30,
                frames: 3,
                out_dir: dir.path().to_path_buf(),
            },
            &Quiet,
            &CancelToken::new(),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("runtime"), "{err}");
}
