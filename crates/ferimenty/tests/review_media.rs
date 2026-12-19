//! Comprueba con Chromium el gesto corregido y el caso de una figura fuera del lienzo.
use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{CancelToken, SceneSpec, StyleConfig};
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_with_title, review};

#[tokio::test]
#[ignore = "requiere Chromium local"]
async fn inspect_and_repair_the_saved_library_scene() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("pruebas/revision-local/png");
    std::fs::create_dir_all(&dir).unwrap();
    let original: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P03.json"
    ))
    .unwrap();
    let style = StyleConfig::default();
    let tokens = StyleTokens::load(&original.style_ref, None).unwrap();
    let corrected = review::corrected_gesture(
        &original,
        "En la biblioteca, Inés señala hacia arriba con expresión de sorpresa.",
        &style,
    )
    .unwrap();
    let wider = review::wider_frame(&corrected, &style).unwrap();
    let browser = ChromiumCapturer::default();
    let (width, height) = original.aspect.size();
    for (name, scene) in [
        ("original", &original),
        ("gesto", &corrected),
        ("recorte", &corrected),
        ("encuadre", &wider),
    ] {
        let mut page = compile_to_html_with_title(
            scene,
            &tokens,
            AssetCatalog::embedded(),
            (width, height),
            false,
        );
        if name == "recorte" {
            // Inyectar el fallo en el DOM final, después de la validación geométrica.
            page.html = page.html.replacen(
                r#"<g data-m="actor""#,
                r#"<g transform="translate(260 0)" data-m="actor""#,
                1,
            );
        }
        let result = browser
            .capture(
                CaptureRequest {
                    html: page.html,
                    assets_dir: dir.clone(),
                    width,
                    height,
                    scale: 1,
                    out_png: dir.join(format!("{name}.png")),
                    level: CaptureLevel::DomAndPixels,
                },
                &CancelToken::new(),
            )
            .await
            .unwrap();
        println!("{name} {} {:?}", result.dom_metrics, result.issues);
        let actors = result.dom_metrics["elements"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["kind"] == "actor")
            .count();
        assert_eq!(actors, 1);
        if name == "recorte" {
            assert!(
                result
                    .issues
                    .iter()
                    .any(|e| e.code == "clipped_edges" && e.path == "/cast/0")
            );
        } else {
            assert!(result.issues.is_empty(), "{name}: {:?}", result.issues);
        }
    }
}
