//! Conformidad (suite del testkit) + captura real. Lo que lanza el navegador va con `#[ignore]` y
//! `FERIMENTY_IT_MEDIA=1`: `cargo test -p ferimenty-adapter-capture-chromium -- --ignored`.
//! Los HTML de `tests/fixtures` son specs semilla compiladas con `ferimenty-scene`
//! (`FERIMENTY_DUMP_DIR=... cargo test -p ferimenty-scene --test n2a -- --ignored dump_html`).

use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::CancelToken;
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};
use ferimenty_testkit::conformance::{block_on, capturer};

fn enabled() -> bool {
    std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1")
}

fn fixture(name: &str) -> String {
    let p = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn out_dir() -> std::path::PathBuf {
    match std::env::var("FERIMENTY_CAPTURE_OUT") {
        Ok(d) => std::path::PathBuf::from(d),
        Err(_) => std::env::temp_dir().join("ferimenty-capture-it"),
    }
}

#[test]
fn motion_cancelled_returns_cancelled() {
    block_on(capturer::motion_cancelled_returns_cancelled(
        &ChromiumCapturer::default(),
    ));
}

#[test]
fn cancelled_returns_cancelled() {
    block_on(capturer::cancelled_returns_cancelled(
        &ChromiumCapturer::default(),
    ));
}

#[test]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
fn conformance_capture_writes_png_of_requested_size() {
    if !enabled() {
        return;
    }
    block_on(capturer::capture_writes_png_of_requested_size(
        &ChromiumCapturer::default(),
    ));
}

#[test]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
fn seed_specs_capture_1080x1920_with_stable_hash() {
    if !enabled() {
        return;
    }
    let cap = ChromiumCapturer::default();
    let dir = out_dir();
    for name in [
        "v-01-title-infographic.html",
        "v-02-duo-dialogue.html",
        "v-03-alert-scene.html",
    ] {
        let mut hashes = Vec::new();
        for run in 0..2 {
            let req = CaptureRequest {
                html: fixture(name),
                assets_dir: dir.clone(),
                width: 1080,
                height: 1920,
                scale: 1,
                out_png: dir.join(format!("{}.png", name.trim_end_matches(".html"))),
                level: CaptureLevel::DomAndPixels,
            };
            let r = block_on(cap.capture(req, &CancelToken::new())).unwrap();
            assert_eq!((r.width, r.height), (1080, 1920), "{name}");
            assert_eq!(r.dom_metrics["ready"], true, "{name}: {}", r.dom_metrics);
            assert!(
                r.dom_metrics["elements"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty()),
                "{name}"
            );
            assert!(
                !r.issues.iter().any(|i| i.code == "blank_image"),
                "{name}: {:?}",
                r.issues
            );
            println!("{name} run{run} {} issues={:?}", r.sha256, r.issues);
            hashes.push(r.sha256);
        }
        assert_eq!(hashes[0], hashes[1], "hash inestable en {name}");
    }
}

#[test]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
fn horizontal_and_scale2_sizes() {
    if !enabled() {
        return;
    }
    let cap = ChromiumCapturer::default();
    let dir = out_dir();
    let mk = |w, h, scale, file: &str| CaptureRequest {
        html: fixture("h-01-title-infographic.html"),
        assets_dir: dir.clone(),
        width: w,
        height: h,
        scale,
        out_png: dir.join(file),
        level: CaptureLevel::Dom,
    };
    let r = block_on(cap.capture(mk(1920, 1080, 1, "h-01.png"), &CancelToken::new())).unwrap();
    assert_eq!((r.width, r.height), (1920, 1080));
    let r = block_on(cap.capture(mk(960, 540, 2, "h-01-2x.png"), &CancelToken::new())).unwrap();
    assert_eq!((r.width, r.height), (1920, 1080));
}
