//! ENT-2 y ENT-3 con Chromium real: el HTML de una escena con cargas hostiles no ejecuta JS, no
//! cambia el DOM y no lee archivos locales:
//! `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test security_media -- --ignored`.
//!
//! Detección: la captura devuelve las métricas de todo elemento `[data-m]`. Las cargas intentan
//! añadir elementos `data-m` con id `PWNED*` (por análisis de HTML o por script) y leer
//! `file:///etc/hosts`. Cada prueba "bloqueada" tiene un control que demuestra que la misma
//! carga sí actúa cuando la defensa que se evalúa se quita.

use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{CancelToken, SceneSpec};
use ferimenty_ports::{CaptureLevel, CaptureRequest, CaptureResult, SceneCapturer};
use ferimenty_render_plan::{animate_html, motion_for_spec};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_at};
use serde_json::Value;
use std::path::Path;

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

fn html_for(spec: &SceneSpec) -> String {
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    compile_to_html_at(spec, &tokens, AssetCatalog::embedded(), (540, 960)).html
}

async fn capture(html: &str, out: &Path) -> CaptureResult {
    ChromiumCapturer::default()
        .capture(
            CaptureRequest {
                html: html.into(),
                assets_dir: std::env::temp_dir(),
                width: 540,
                height: 960,
                scale: 1,
                out_png: out.join("s.png"),
                level: CaptureLevel::Dom,
            },
            &CancelToken::new(),
        )
        .await
        .unwrap()
}

fn ids(r: &CaptureResult) -> Vec<String> {
    r.dom_metrics["elements"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| e["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Script que, si se ejecuta, deja una huella en el DOM medible por `window.__scene.metrics()`.
const MARK: &str =
    "document.body.insertAdjacentHTML('beforeend','<div data-m=\"x\" id=\"PWNED-JS\"></div>')";
/// Intenta leer un archivo local y deja constancia del resultado en el DOM.
const READ_FILE: &str = "(()=>{const s=window.__scene,r=s.ready;s.ready=r.then(()=>fetch('file:///etc/hosts')\
.then(x=>x.text()).then(()=>{document.body.insertAdjacentHTML('beforeend','<div data-m=\"x\" id=\"FILE-READ\"></div>')})\
.catch(()=>{document.body.insertAdjacentHTML('beforeend','<div data-m=\"x\" id=\"FILE-BLOCKED\"></div>')}).then(()=>true))})()";

/// Simula un fallo de escape: inyecta marcado hostil crudo antes de `</body>`.
fn raw_inject(html: &str, tail: &str) -> String {
    html.replacen("</body>", &format!("{tail}</body>"), 1)
}

fn without_csp(html: &str) -> String {
    let start = html
        .find("<meta http-equiv=\"Content-Security-Policy\"")
        .unwrap();
    let end = start + html[start..].find('>').unwrap() + 1;
    format!("{}{}", &html[..start], &html[end..])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn payloads_in_every_text_field_render_as_text_and_change_nothing() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let base = capture(&html_for(&spec()), dir.path()).await;
    let expected = ids(&base);
    assert!(!expected.is_empty());
    let payloads = [
        format!("<img src=x onerror=\"{MARK}\">"),
        format!("\"><script>{MARK}</script>"),
        format!("</svg><div data-m=\"x\" id=\"PWNED-HTML\"></div><script>{MARK}</script>"),
        "' onmouseover='alert(1)".to_string(),
        "{\\an8\\fs500}$(touch /tmp/x); rm -rf /".to_string(),
        "file:///etc/passwd javascript:alert(1)".to_string(),
    ];
    for payload in payloads {
        let mut v: Value = serde_json::to_value(spec()).unwrap();
        v["title"]["text"] = Value::String(payload.clone());
        v["title"]["accent_word"] = Value::String(payload.clone());
        v["chip"] = Value::String(payload.clone());
        let spec: SceneSpec = serde_json::from_value(v).unwrap();
        let r = capture(&html_for(&spec), dir.path()).await;
        let got = ids(&r);
        assert!(
            got.iter().all(|i| !i.starts_with("PWNED")),
            "{payload}: se inyectó DOM: {got:?}"
        );
        // Mismos elementos medidos que sin carga (el chip añade el suyo).
        for id in &expected {
            assert!(got.contains(id), "{payload}: falta {id}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn csp_blocks_raw_scripts_and_handlers_even_if_an_escape_failed() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let html = html_for(&spec());
    let attack = format!(
        "<script>{MARK}</script><img src=\"x\" onerror=\"{MARK}\"><svg onload=\"{MARK}\"></svg>"
    );
    // Control: sin la CSP la misma carga sí se ejecuta (la prueba detecta la ejecución).
    let open = capture(&raw_inject(&without_csp(&html), &attack), dir.path()).await;
    assert!(
        ids(&open).contains(&"PWNED-JS".to_string()),
        "el control no detectó la carga"
    );
    // Con la CSP de la escena nada se ejecuta y el script legítimo sigue funcionando.
    let closed = capture(&raw_inject(&html, &attack), dir.path()).await;
    let got = ids(&closed);
    assert!(
        !got.contains(&"PWNED-JS".to_string()),
        "la CSP no bloqueó la carga: {got:?}"
    );
    assert_eq!(closed.dom_metrics["ready"], true);
    assert!(!got.is_empty(), "el script de métricas debe seguir activo");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn local_files_are_unreachable_even_when_script_runs() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let html = html_for(&spec());
    let attack = format!("<script>{READ_FILE}</script>");
    // Sin CSP el script corre: el navegador (ya sin --allow-file-access-from-files) niega la lectura.
    let r = capture(&raw_inject(&without_csp(&html), &attack), dir.path()).await;
    let got = ids(&r);
    assert!(
        got.contains(&"FILE-BLOCKED".to_string()),
        "el script no corrió: {got:?}"
    );
    assert!(
        !got.contains(&"FILE-READ".to_string()),
        "se leyó un archivo local"
    );
    // Con CSP ni siquiera corre.
    let r = capture(&raw_inject(&html, &attack), dir.path()).await;
    let got = ids(&r);
    assert!(!got.contains(&"FILE-READ".to_string()) && !got.contains(&"FILE-BLOCKED".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn the_animated_engine_keeps_its_runtime_and_blocks_foreign_scripts() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let spec = spec();
    let html = animate_html(&html_for(&spec), &motion_for_spec(&spec, 1.0, None));
    // El runtime autorizado por hash se ejecuta: deja `window.__anim` y `__setTime`.
    let probe = "<script>1</script>";
    let ok = capture(&raw_inject(&html, probe), dir.path()).await;
    assert_eq!(ok.dom_metrics["ready"], true);
    let attack = format!("<script>{MARK}</script><img src=\"x\" onerror=\"{MARK}\">");
    let r = capture(&raw_inject(&html, &attack), dir.path()).await;
    assert!(!ids(&r).contains(&"PWNED-JS".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn control_the_removed_flag_would_have_exposed_local_files() {
    if !enabled() {
        return;
    }
    // Sensibilidad de la prueba anterior: con la bandera que se quitó, el mismo script SÍ lee.
    let dir = tempfile::tempdir().unwrap();
    let html = raw_inject(
        &without_csp(&html_for(&spec())),
        &format!("<script>{READ_FILE}</script>"),
    );
    let cap = ChromiumCapturer::new(ferimenty_adapter_capture_chromium::ChromiumConfig {
        extra_args: vec!["--allow-file-access-from-files".into()],
        ..Default::default()
    });
    let r = cap
        .capture(
            CaptureRequest {
                html,
                assets_dir: std::env::temp_dir(),
                width: 540,
                height: 960,
                scale: 1,
                out_png: dir.path().join("s.png"),
                level: CaptureLevel::Dom,
            },
            &CancelToken::new(),
        )
        .await
        .unwrap();
    assert!(
        ids(&r).contains(&"FILE-READ".to_string()),
        "sin la defensa el archivo local debería leerse: {:?}",
        ids(&r)
    );
}
