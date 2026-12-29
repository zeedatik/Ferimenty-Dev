//! Reproduce el mismo paisaje en el reparto local y en un SVG transparente de prueba.
use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{ArtBackdrop, CancelToken, GroundContact, SceneArt, SceneSpec};
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_with_title, sanitize_art};

#[tokio::test]
#[ignore = "requiere Chromium y la escena P01 del banco de difusión"]
async fn shared_landscape() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("pruebas/integracion-local/png");
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene: SceneSpec = serde_json::from_slice(
        &std::fs::read(root.join("pruebas/difusion-local/final/specs/P01.json")).unwrap(),
    )
    .unwrap();
    let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
    let (width, height) = scene.aspect.size();
    let browser = ChromiumCapturer::default();
    for id in ["ines", "externa", "vector"] {
        if id == "externa" {
            let clean = sanitize_art(
                include_str!("../../../bench/fidelidad/integracion/zorro.svg"),
                (width, height),
            )
            .unwrap();
            scene.art = Some(SceneArt {
                viewbox: clean.viewbox,
                svg: clean.svg,
                motion: None,
            });
            scene.bg.assistance = Some(ArtBackdrop {
                place: "bosque".into(),
                contacts: vec![GroundContact {
                    x: 50,
                    y: 80,
                    width: 26,
                }],
            });
        }
        if id == "vector" {
            scene.bg.local_png = None;
        }
        let page = compile_to_html_with_title(
            &scene,
            &tokens,
            AssetCatalog::embedded(),
            (width, height),
            id == "ines",
        );
        assert_eq!(page.html.matches(r#"data-light="contact""#).count(), 1);
        assert_eq!(page.html.contains("data-local-background"), id != "vector");
        let cap = browser
            .capture(
                CaptureRequest {
                    html: page.html,
                    assets_dir: dir.clone(),
                    width,
                    height,
                    scale: 1,
                    out_png: dir.join(format!("{id}.png")),
                    level: CaptureLevel::DomAndPixels,
                },
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(cap.dom_metrics["ready"], true);
        assert!(
            !cap.issues
                .iter()
                .any(|i| matches!(i.code.as_str(), "blank_image" | "clipped_edges"))
        );
        println!("{id} {} {:?}", cap.sha256, cap.issues);
    }
}

#[tokio::test]
#[ignore = "requiere Chromium"]
async fn wardrobe_samples() {
    use ferimenty_domain::{FacialHair::*, Garment::*, SkinTone::*};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("pruebas/personajes-biblioteca/png");
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene: SceneSpec = serde_json::from_slice(
        &std::fs::read(root.join("bench/fidelidad/iluminacion/P01.json")).unwrap(),
    )
    .unwrap();
    let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
    let (width, height) = scene.aspect.size();
    let browser = ChromiumCapturer::default();
    for (garment, skin, facial_hair, expression) in [
        (Coat, Brown, None, "joy"),
        (Dress, Dark, None, "calm"),
        (Hoodie, Light, None, "scared"),
        (Shirt, Medium, Some(Mustache), "doubt"),
        (Sweater, Brown, Some(Beard), "determined"),
    ] {
        let actor = &mut scene.cast[0];
        let look = actor.look.as_mut().unwrap();
        look.garment = Some(garment);
        look.skin = Some(skin);
        look.facial_hair = facial_hair;
        actor.expression = expression.into();
        actor.outfit = (garment == Coat).then(|| "gafas".into());
        let page = compile_to_html_with_title(
            &scene,
            &tokens,
            AssetCatalog::embedded(),
            (width, height),
            false,
        );
        let cap = browser
            .capture(
                CaptureRequest {
                    html: page.html,
                    assets_dir: dir.clone(),
                    width,
                    height,
                    scale: 1,
                    out_png: dir.join(format!("{expression}.png")),
                    level: CaptureLevel::DomAndPixels,
                },
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(cap.dom_metrics["ready"], true);
        println!("{garment:?} {expression} {} {:?}", cap.sha256, cap.issues);
        assert!(
            !cap.issues
                .iter()
                .any(|i| matches!(i.code.as_str(), "blank_image" | "clipped_edges"))
        );
    }
}

#[tokio::test]
#[ignore = "requiere Chromium"]
async fn interaction_samples() {
    use ferimenty_domain::{Garment, PropRef, Staging::*, StyleConfig};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../pruebas/poses-interaccion/png");
    std::fs::create_dir_all(&dir).unwrap();
    let browser = ChromiumCapturer::default();
    for (name, stage) in [
        ("saludo", None),
        ("mirada", Some(Facing)),
        ("dialogo", Some(Conversation)),
        ("abrazo", Some(Embrace)),
        ("entrega", Some(Handoff)),
        ("mostrar", Some(Presenting)),
    ] {
        let solo = stage.is_none() || stage == Some(Presenting);
        let mut scene: SceneSpec = serde_json::from_str(if solo {
            include_str!("../../../bench/fidelidad/iluminacion/P01.json")
        } else {
            include_str!("../../../bench/fidelidad/iluminacion/P02.json")
        })
        .unwrap();
        scene.composition.as_mut().unwrap().staging = stage;
        scene.motion = None;
        scene.title.text = "EL ENCUENTRO".into();
        for (i, actor) in scene.cast.iter_mut().enumerate() {
            actor.look.as_mut().unwrap().garment = Some(if i == 0 {
                Garment::Coat
            } else {
                Garment::Shirt
            });
            actor.expression = "happy".into();
            if stage.is_some() {
                actor.pose = "front".into();
            }
        }
        if matches!(stage, Some(Handoff | Presenting)) {
            scene.props.push(PropRef {
                id: "ic-mail".into(),
                slot: "below-right".into(),
                tint: None,
                count: None,
                size: None,
                faces: None,
            });
        }
        let report =
            ferimenty_scene::validate_spec(&serde_json::json!(scene), &StyleConfig::default());
        assert!(report.ok, "{name} {:?}", report.errors);
        let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
        let (width, height) = scene.aspect.size();
        let page = compile_to_html_with_title(
            &scene,
            &tokens,
            AssetCatalog::embedded(),
            (width, height),
            false,
        );
        let cap = browser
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
        println!("{name} {} {:?}", cap.sha256, cap.issues);
        assert_eq!(cap.dom_metrics["ready"], true);
        assert!(
            !cap.issues
                .iter()
                .any(|i| matches!(i.code.as_str(), "blank_image" | "clipped_edges"))
        );
    }
}
