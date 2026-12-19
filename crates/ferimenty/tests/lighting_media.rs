//! Volver a iluminar tomas de Qwen manteniendo la dirección y la cámara originales.
use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{CancelToken, SceneSpec};
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_with_title};

#[tokio::test]
#[ignore = "requiere Chromium local"]
async fn render_saved_cast_with_lighting() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let input = root.join("bench/fidelidad/iluminacion");
    let dir = root.join("pruebas/iluminacion-local/png");
    std::fs::create_dir_all(&dir).unwrap();
    let browser = ChromiumCapturer::default();
    for (id, preset) in [
        ("P01", "simple-eficaz"),
        ("P02", "simple-eficaz"),
        ("P03", "simple-eficaz"),
        ("P01", "pixel-retro"),
        ("P02", "comic-warm"),
    ] {
        let mut scene: SceneSpec = serde_json::from_slice(
            &std::fs::read(input.join(format!("{id}.json")))
                .expect("Falta la toma guardada en bench/fidelidad/iluminacion"),
        )
        .unwrap();
        let tokens = StyleTokens::load(preset, None).unwrap();
        scene.style_ref = preset.into();
        scene
            .bg
            .token
            .clone_from(&tokens.scene_bg[scene.bg.scene.as_ref().unwrap()]);
        let (width, height) = scene.aspect.size();
        let page = compile_to_html_with_title(
            &scene,
            &tokens,
            AssetCatalog::embedded(),
            (width, height),
            id == "P01",
        );
        assert_eq!(
            page.html.matches(r#"data-light="contact""#).count(),
            scene.cast.len()
        );
        let result = browser
            .capture(
                CaptureRequest {
                    html: page.html,
                    assets_dir: dir.clone(),
                    width,
                    height,
                    scale: 1,
                    out_png: dir.join(format!("{id}-{preset}.png")),
                    level: CaptureLevel::DomAndPixels,
                },
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(result.dom_metrics["ready"], true);
        assert!(!result.issues.iter().any(|i| i.code == "blank_image"));
        println!("{id} {preset} {}", result.sha256);
    }
}
