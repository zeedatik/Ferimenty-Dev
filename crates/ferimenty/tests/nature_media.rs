//! Capturas de ambientes aislados en la misma toma y con la misma cámara.
use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{CancelToken, SceneSpec};
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_at};

#[tokio::test]
#[ignore = "requiere Chromium local y FERIMENTY_IT_MEDIA=1"]
async fn natural_backgrounds_render_distinct_frames() {
    if !std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../pruebas/fondos-locales/muestras");
    std::fs::create_dir_all(&dir).unwrap();
    let browser = ChromiumCapturer::default();
    let mut scene: SceneSpec = serde_json::from_str(include_str!(
        "../../ferimenty-domain/src/model/fixtures/scene_spec_duo.json"
    ))
    .unwrap();
    scene.title.text = "EL VIAJE".into();
    scene.marks.clear();
    scene.props.clear();
    let mut hashes = std::collections::HashSet::new();
    for preset in ["simple-eficaz", "pixel-retro"] {
        let tokens = StyleTokens::load(preset, None).unwrap();
        scene.style_ref = preset.into();
        for name in ["mar-abierto", "bajo-agua", "bosque"] {
            scene.bg.token.clone_from(&tokens.scene_bg[name]);
            scene.bg.scene = Some(name.into());
            let page = compile_to_html_at(&scene, &tokens, AssetCatalog::embedded(), (540, 960));
            let result = browser
                .capture(
                    CaptureRequest {
                        html: page.html,
                        assets_dir: dir.clone(),
                        width: 540,
                        height: 960,
                        scale: 1,
                        out_png: dir.join(format!("{preset}-{name}.png")),
                        level: CaptureLevel::DomAndPixels,
                    },
                    &CancelToken::new(),
                )
                .await
                .unwrap();
            assert_eq!(result.dom_metrics["ready"], true);
            assert!(!result.issues.iter().any(|i| i.code == "blank_image"));
            assert!(hashes.insert(result.sha256), "{preset} {name}");
        }
    }
}
