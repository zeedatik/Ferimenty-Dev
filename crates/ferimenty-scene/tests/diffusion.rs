use base64::{Engine, engine::general_purpose::STANDARD};
use ferimenty_domain::{SceneSpec, StyleConfig};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html, spec_hash, validate_spec};
use serde_json::json;

#[test]
fn only_valid_local_png_is_embedded_beneath_actors() {
    let mut scene: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P01.json"
    ))
    .unwrap();
    let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
    let render = |s: &SceneSpec| compile_to_html(s, &tokens, AssetCatalog::embedded()).html;
    let original = render(&scene);
    let hash = spec_hash(&scene);
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(8, 8)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    scene.bg.local_png = Some(STANDARD.encode(bytes.into_inner()));
    let report = validate_spec(&json!(scene), &StyleConfig::default());
    assert!(report.ok, "{:?}", report.errors);
    assert_ne!(hash, spec_hash(&scene));
    let html = render(&scene);
    assert!(html.contains("img-src data:"));
    assert!(html.find("data-local-background").unwrap() < html.find(r#"data-m="actor""#).unwrap());
    assert_eq!(html, render(&scene));
    for bad in ["x\" onload=\"alert(1)".to_string(), "A".repeat(393217)] {
        scene.bg.local_png = Some(bad);
        assert!(!validate_spec(&json!(scene), &StyleConfig::default()).ok);
        assert_eq!(render(&scene), original);
    }
}

#[test]
fn light_direction_follows_the_sky_and_contacts_require_ground() {
    let mut scene: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P01.json"
    ))
    .unwrap();
    let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
    let render = |s: &SceneSpec| compile_to_html(s, &tokens, AssetCatalog::embedded()).html;
    for left in [false, true] {
        let mut png = std::io::Cursor::new(Vec::new());
        let img = image::RgbImage::from_fn(24, 24, |x, _| {
            image::Rgb([if (x < 12) == left { 255 } else { 0 }; 3])
        });
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        scene.bg.local_png = Some(STANDARD.encode(png.into_inner()));
        let page = render(&scene);
        assert!(page.contains(if left {
            r#"transform="rotate(9)"#
        } else {
            r#"transform="rotate(-9)"#
        }));
        assert!(page.contains(r#"data-light="clearing""#));
    }
    for place in ["bajo-agua", "mar-abierto", "bosque"] {
        scene.bg.scene = Some(place.into());
        if place == "bosque" {
            scene.cast[0].pose = "jump".into();
        }
        let html = render(&scene);
        assert!(!html.contains(r#"data-light="contact""#));
        assert!(!html.contains(r#"data-light="clearing""#));
    }
}
