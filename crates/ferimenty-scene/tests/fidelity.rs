//! Atuendos y poses de acción (contrato v10, rebanada F3): validación, compilación determinista,
//! compatibilidad con specs v1 y la hoja de contacto de los 14 elementos nuevos.

use ferimenty_domain::{SceneSpec, StyleConfig};
use ferimenty_playbook::{AssetCatalog, StyleTokens};
use ferimenty_scene::{autofix, compile_to_html, spec_hash, validate_spec};
use serde_json::{Value, json};

fn style() -> StyleConfig {
    StyleConfig::default()
}

fn tokens() -> StyleTokens {
    let cfg = style();
    let mut tokens = StyleTokens::load(&cfg.preset, cfg.acento.as_deref()).unwrap();
    tokens.character_art = ferimenty_playbook::CharacterArt::Legacy;
    tokens
}

fn spec_with(pose: &str, outfit: Option<&str>, id: &str) -> Value {
    let mut member = json!({"id":id,"pose":pose,"expression":"calm","slot":"center","scale":1.0});
    if let Some(o) = outfit {
        member["outfit"] = json!(o);
    }
    json!({
        "schema_version":1,"scene_id":"s01","beat_id":"b01","est_duration":3.0,"duration":null,"aspect":"9:16",
        "template":"solo-reaction","style_ref":"simple-eficaz","phase":"mecanismo","bg":{"token":"granate","vignette":1},
        "title":{"text":"CELULAS EN GUARDIA","accent_word":null},"chip":null,"cast":[member],"props":[],"marks":[],
        "hero":"cast.0","framing":null,"camera":{"move":"none","amount":1,"anchor":"center"},
        "transition_in":{"kind":"cut"},"fragment":null,"seed":3
    })
}

fn compile(v: &Value) -> String {
    let spec: SceneSpec = serde_json::from_value(v.clone()).unwrap();
    compile_to_html(&spec, &tokens(), AssetCatalog::embedded()).html
}

#[test]
fn supported_objects_and_riders_validate_in_every_preset_and_aspect() {
    use ferimenty_domain::{Aspect, logic::catalog::CORE_STYLE_PRESETS};
    for preset in CORE_STYLE_PRESETS {
        let tokens = StyleTokens::load(preset, None).unwrap();
        for aspect in Aspect::ALL {
            let cfg = StyleConfig {
                preset: (*preset).into(),
                aspecto: aspect,
                ..style()
            };
            let mut v = spec_with("levanta-mano", None, "cuerpo");
            v["style_ref"] = json!(preset);
            v["aspect"] = json!(aspect);
            v["bg"]["token"] = json!(tokens.scene_bg["calle"]);
            v["title"]["text"] = json!("SOBRE EL BANCO");
            v["composition"] = json!({"shot":"medio","anchor":"center","staging":{"kind":"on-surface","surface":"wood"}});
            v["cast"] = json!([]);
            v["template"] = json!("prop-focus");
            v["hero"] = json!("props.0");
            v["props"] = json!([{"id":"ic-backpack","slot":"center","tint":"azul"}]);
            let check = |value: &Value, markers: &[&str]| {
                let report = validate_spec(value, &cfg);
                assert!(report.ok, "{preset} {aspect:?}: {:?}", report.errors);
                let spec = serde_json::from_value(value.clone()).unwrap();
                let html = compile_to_html(&spec, &tokens, AssetCatalog::embedded()).html;
                assert!(
                    markers.iter().all(|marker| html.contains(marker)),
                    "{markers:?}"
                );
            };
            check(
                &v,
                &[
                    "-surface-wood",
                    "-draw-ic-backpack",
                    "--prop-fill:var(--tok-azul)",
                ],
            );
            v["composition"]["staging"] = json!({"kind":"riding"});
            v["props"] =
                json!([{"id":"ic-bike","slot":"below-right"},{"id":"ic-car","slot":"above-left"}]);
            v["cast"] = json!([{"id":"cuerpo","pose":"levanta-mano","expression":"worried","slot":"center","scale":1.0,"body":"parado"}]);
            v["template"] = json!("solo-reaction");
            v["hero"] = json!("cast.0");
            check(&v, &["-rider-bike", "-street-car-profile"]);
            v["composition"]["staging"] = json!({"kind":"parked"});
            v["props"] =
                json!([{"id":"ic-bike","slot":"center"},{"id":"puerta","slot":"below-right"}]);
            v["cast"] = json!([]);
            v["template"] = json!("prop-focus");
            v["hero"] = json!("props.0");
            check(&v, &["-ground-bike", "-ground-door"]);
        }
    }
}

#[test]
fn every_new_pose_and_outfit_validates_and_compiles_deterministically() {
    let cat = AssetCatalog::embedded();
    assert!(cat.outfits.contains_key("bigote"));
    assert_eq!(cat.poses.len(), 14);
    for outfit in cat.outfits.keys() {
        let v = spec_with("front", Some(outfit), "cuerpo");
        let r = validate_spec(&v, &style());
        assert!(r.ok, "{outfit}: {:?}", r.errors);
        let html = compile(&v);
        assert!(html.contains(&format!("-o-{outfit}")), "{outfit} se dibuja");
        assert_eq!(html, compile(&v), "compilación determinista");
    }
    for pose in &cat.poses {
        let v = spec_with(pose, None, "cuerpo");
        assert!(validate_spec(&v, &style()).ok, "{pose}");
        let html = compile(&v);
        let arms = &cat.pose_defs[pose].arms;
        assert!(
            arms.is_empty() || html.contains(&format!("-{arms}\"")),
            "{pose} usa {arms}"
        );
        assert_eq!(
            spec_hash(&serde_json::from_value(v.clone()).unwrap()),
            spec_hash(&serde_json::from_value(v).unwrap())
        );
    }
    // Cada símbolo de pose y de atuendo existe y define su propio dibujo.
    for def in cat.pose_defs.values().filter(|d| !d.arms.is_empty()) {
        assert!(cat.symbol(&def.arms).is_some(), "{}", def.arms);
    }
}

#[test]
fn an_unknown_outfit_is_rejected_with_the_alternatives_and_autofix_drops_it() {
    let v = spec_with("front", Some("sombrero-de-copa"), "cuerpo");
    let r = validate_spec(&v, &style());
    assert!(!r.ok);
    let e = &r.errors[0];
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("unknown_asset", "/cast/0/outfit")
    );
    assert!(e.hint.as_deref().unwrap().contains("casco-militar"));
    let spec: SceneSpec = serde_json::from_value(v).unwrap();
    let (fixed, log) = autofix(spec, &r);
    assert!(fixed.cast[0].outfit.is_none());
    assert!(log.iter().any(|l| l.contains("atuendo `sombrero-de-copa`")));
    assert!(validate_spec(&serde_json::to_value(&fixed).unwrap(), &style()).ok);
}

#[test]
fn a_v1_spec_without_outfit_compiles_to_the_same_markup_as_before() {
    // Sin `outfit` la spec no lo serializa: un binario v9 la lee igual.
    let v = spec_with("slump", None, "defensa");
    let spec: SceneSpec = serde_json::from_value(v.clone()).unwrap();
    assert!(
        serde_json::to_value(&spec).unwrap()["cast"][0]
            .get("outfit")
            .is_none()
    );
    let html = compile(&v);
    assert!(
        html.contains("c-defensa-o"),
        "el casco propio de defensa se conserva"
    );
    // Con atuendo explícito se dibuja ese en lugar del propio.
    let html = compile(&spec_with("front", Some("gorro-militar"), "defensa"));
    assert!(!html.contains("use href=\"#s01-c-defensa-o\""));
    assert!(html.contains("o-gorro-militar"));
}

/// Hoja de contacto de atuendos (de frente, sobre `cuerpo`) y poses de acción, un `iframe`
/// por escena. Con `FERIMENTY_SHEET_OUT=ruta.html` la escribe; se captura con Chromium o Brave
/// (`--headless --screenshot`). Sin la variable solo comprueba que se arma.
#[test]
fn contact_sheet_of_outfits_and_action_poses() {
    let cat = AssetCatalog::embedded();
    let mut cells = Vec::new();
    for outfit in cat.outfits.keys() {
        cells.push((
            format!("atuendo {outfit}"),
            spec_with("front", Some(outfit), "cuerpo"),
        ));
    }
    for pose in cat
        .poses
        .iter()
        .filter(|p| !["front", "side", "peek", "jump", "slump"].contains(&p.as_str()))
    {
        cells.push((format!("pose {pose}"), spec_with(pose, None, "defensa")));
    }
    assert_eq!(cells.len(), cat.outfits.len() + cat.poses.len() - 5);
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><body style=\"margin:0;background:#222;color:#fff;font:14px sans-serif;display:grid;grid-template-columns:repeat(7,270px);gap:8px;padding:8px\">",
    );
    for (label, v) in &cells {
        let doc = compile(v).replace('&', "&amp;").replace('"', "&quot;");
        html.push_str(&format!(
            "<figure style=\"margin:0\"><div style=\"width:270px;height:480px;overflow:hidden\"><iframe srcdoc=\"{doc}\" width=\"1080\" height=\"1920\" style=\"border:0;transform:scale(.25);transform-origin:0 0\" scrolling=no></iframe></div><figcaption>{label}</figcaption></figure>"
        ));
    }
    assert!(html.len() > 50_000);
    if let Ok(path) = std::env::var("FERIMENTY_SHEET_OUT") {
        std::fs::write(path, html).unwrap();
    }
}

#[test]
fn backdrops_and_new_props_validate_and_compile_and_unknown_scenes_are_rejected() {
    let cat = AssetCatalog::embedded();
    for added in ["parque", "estacion", "cafeteria"] {
        assert!(cat.backdrops.contains_key(added));
    }
    for scene in cat.backdrops.keys() {
        let mut v = spec_with("front", None, "cuerpo");
        v["bg"]["scene"] = json!(scene);
        assert!(validate_spec(&v, &style()).ok, "{scene}");
        let html = compile(&v);
        assert!(html.contains(&format!("-bg-{scene}")), "{scene} se dibuja");
        assert_eq!(html, compile(&v));
    }
    for prop in [
        "libro",
        "moneda",
        "billete",
        "escudo",
        "puerta",
        "germen",
        "flecha-sube",
        "reloj-arena",
        "corazon",
        "compartir",
        "caja-fuerte",
        "eslabones-separados",
    ] {
        let mut v = spec_with("front", None, "cuerpo");
        v["props"] = json!([{"id": prop, "slot": "above-right"}]);
        assert!(validate_spec(&v, &style()).ok, "{prop}");
        assert!(compile(&v).contains(&format!("-p-{prop}")), "{prop}");
    }
    let mut v = spec_with("front", None, "cuerpo");
    // «playa» ya es un fondo del catálogo.
    v["bg"]["scene"] = json!("fondo-inexistente");
    let r = validate_spec(&v, &style());
    assert_eq!(r.errors[0].path, "/bg/scene");
    let spec: SceneSpec = serde_json::from_value(v).unwrap();
    let (fixed, _) = autofix(spec, &r);
    assert!(fixed.bg.scene.is_none());
}

/// Hoja de contacto de los fondos y props (`FERIMENTY_SHEET2_OUT=ruta.html`).
#[test]
fn contact_sheet_of_backdrops_and_new_props() {
    let cat = AssetCatalog::embedded();
    let mut cells = Vec::new();
    for scene in cat.backdrops.keys() {
        let mut v = spec_with("guardia", Some("casco-militar"), "defensa");
        v["bg"]["scene"] = json!(scene);
        cells.push((format!("fondo {scene}"), v));
    }
    for prop in [
        "libro",
        "moneda",
        "billete",
        "escudo",
        "puerta",
        "germen",
        "flecha-sube",
        "reloj-arena",
        "corazon",
        "compartir",
    ] {
        let mut v = spec_with("front", None, "sabio");
        v["props"] = json!([{"id": prop, "slot": "above-right"}]);
        cells.push((format!("prop {prop}"), v));
    }
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><body style=\"margin:0;background:#222;color:#fff;font:14px sans-serif;display:grid;grid-template-columns:repeat(8,270px);gap:8px;padding:8px\">",
    );
    for (label, v) in &cells {
        let doc = compile(v).replace('&', "&amp;").replace('"', "&quot;");
        html.push_str(&format!(
            "<figure style=\"margin:0\"><div style=\"width:270px;height:480px;overflow:hidden\"><iframe srcdoc=\"{doc}\" width=\"1080\" height=\"1920\" style=\"border:0;transform:scale(.25);transform-origin:0 0\" scrolling=no></iframe></div><figcaption>{label}</figcaption></figure>"
        ));
    }
    if let Ok(path) = std::env::var("FERIMENTY_SHEET2_OUT") {
        std::fs::write(path, html).unwrap();
    }
}

#[test]
fn stickman_preset_draws_line_characters_with_environment_and_props() {
    let cfg = StyleConfig {
        preset: "trazo-stickman".into(),
        ..style()
    };
    let tokens = StyleTokens::load(&cfg.preset, None).unwrap();
    let mut v = spec_with("front", None, "cuerpo");
    v["style_ref"] = json!(cfg.preset);
    v["bg"]["scene"] = json!("ciudad");
    v["props"] = json!([{"id":"ic-car","slot":"below-right"}]);
    let report = validate_spec(&v, &cfg);
    assert!(report.ok, "{:?}", report.errors);
    let spec: SceneSpec = serde_json::from_value(v).unwrap();
    let html = compile_to_html(&spec, &tokens, AssetCatalog::embedded()).html;
    for marker in ["data-stickman", "-bg-ciudad", "-p-scene-ic-car", "-f-calm"] {
        assert!(html.contains(marker), "{marker}");
    }
    assert!(!html.contains("-p-ic-car"));
    assert!(!compile(&spec_with("front", None, "cuerpo")).contains("data-stickman"));
}

#[test]
fn narrative_art_compiles_in_every_preset_and_aspect() {
    use ferimenty_domain::{Aspect, logic::catalog::CORE_STYLE_PRESETS};
    let assets = AssetCatalog::embedded();
    let mut sheet = String::from(
        r#"<!doctype html><meta charset="utf-8"><style>
body{background:#151a24;color:#fff;margin:12px;font:16px system-ui}
main{display:grid;grid-template-columns:repeat(4,270px);gap:12px}
figure{margin:0}figcaption{padding:8px 0}
div{position:relative;height:300px;overflow:hidden}
iframe{border:0;position:absolute;top:0;left:0;transform-origin:0 0}
</style><main>"#,
    );
    for preset in CORE_STYLE_PRESETS {
        let tokens = StyleTokens::load(preset, None).unwrap();
        for aspect in Aspect::ALL {
            let cfg = StyleConfig {
                preset: (*preset).into(),
                aspecto: aspect,
                ..style()
            };
            for template in ["thought-memory", "alert-scene"] {
                let mut v = spec_with("levanta-mano", None, "cuerpo");
                v["template"] = json!(template);
                v["style_ref"] = json!(preset);
                v["aspect"] = json!(aspect);
                v["title"]["text"] = json!("EL CANDADO ABIERTO");
                v["bg"] = json!({"token":tokens.scene_bg["taller"],"scene":"taller","vignette":0});
                v["props"] = json!([{"id":"ic-lock-open","slot":"below-right"}]);
                let (w, h) = aspect.size();
                let mut spec: SceneSpec = serde_json::from_value(v).unwrap();
                ferimenty_scene::composition::compose(
                    &mut spec,
                    &tokens,
                    &ferimenty_scene::composition::ComposeContext {
                        shot_hint: None,
                        previous: None,
                        emotion: None,
                        narration: "Encontró el candado abierto en el taller.",
                        form: None,
                        data_point: None,
                    },
                    w as f32,
                    h as f32,
                );
                let report = validate_spec(&json!(spec), &cfg);
                assert!(
                    report.ok,
                    "{preset} {aspect:?} {template}: {:?}",
                    report.errors
                );
                let page = compile_to_html(&spec, &tokens, assets);
                assert_eq!(page.expected_size, (w, h));
                assert!(page.html.contains("-p-scene-ic-lock-open"));
                assert!(!page.html.contains("-p-burbuja"));
                assert!(!page.html.contains(r#"fill="var(--ac)" opacity=".14""#));
                let art = match *preset {
                    "simple-eficaz" => "human",
                    "hud-dark" => "hud",
                    "flat-night" => "graphic",
                    "comic-warm" => "comic",
                    "pixel-retro" => "pixel",
                    _ => "stickman",
                };
                if art == "stickman" {
                    assert!(page.html.contains(r#"data-stickman="true""#));
                } else {
                    assert!(
                        page.html
                            .contains(&format!(r#"data-character-art="{art}""#))
                    );
                }
                if art == "pixel" {
                    assert!(page.html.contains("-bg-pixel-interior"));
                    let mut outdoors = spec.clone();
                    outdoors.bg.scene = Some("calle".into());
                    assert!(
                        compile_to_html(&outdoors, &tokens, assets)
                            .html
                            .contains("-bg-pixel-pueblo")
                    );
                }
                let scaled = (w / 2, h / 2);
                let smaller = ferimenty_scene::compile_to_html_at(&spec, &tokens, assets, scaled);
                assert_eq!(smaller.expected_size, scaled);
                assert!(smaller.html.contains("-p-scene-ic-lock-open"));
                if template == "thought-memory" {
                    let scale = (270.0 / w as f32).min(300.0 / h as f32);
                    let doc = page.html.replace('&', "&amp;").replace('"', "&quot;");
                    sheet.push_str(&format!(
                        r#"<figure><figcaption>{preset} · {}</figcaption><div><iframe title="{preset} {}" width="{w}" height="{h}" style="transform:scale({scale})" srcdoc="{doc}"></iframe></div></figure>"#,
                        aspect.ratio(),
                        aspect.ratio()
                    ));
                }
            }
        }
    }
    if let Ok(path) = std::env::var("FERIMENTY_PRESET_MATRIX_OUT") {
        std::fs::write(path, sheet + "</main>").unwrap();
    }
}

#[test]
fn objects_use_catalog_scale_and_support_across_scenes() {
    let catalog = AssetCatalog::embedded();
    for (prop, backdrop, preset, ratio) in [
        ("ic-car", Some("calle"), "trazo-stickman", 0.47),
        ("ic-bike", Some("pasillo"), "simple-eficaz", 0.60),
        ("puerta", Some("habitacion"), "trazo-stickman", 1.18),
        ("ic-armchair", None, "trazo-stickman", 0.57),
    ] {
        let mut cfg = StyleConfig {
            preset: preset.into(),
            ..style()
        };
        let tokens = StyleTokens::load(&cfg.preset, None).unwrap();
        for aspect in [
            ferimenty_domain::Aspect::Vertical,
            ferimenty_domain::Aspect::Horizontal,
        ] {
            cfg.aspecto = aspect;
            let mut v = spec_with("side", None, "cuerpo");
            v["aspect"] = json!(aspect);
            v["style_ref"] = json!(cfg.preset);
            v["cast"][0]["body"] = json!("parado");
            v["bg"]["scene"] = json!(backdrop);
            v["props"] = json!([{"id":prop,"slot":"below-left"},{"id":"interrogacion","slot":"below-right"}]);
            v["composition"] = json!({"shot":"general", "anchor":"third-right"});
            let report = validate_spec(&v, &cfg);
            assert!(report.ok, "{prop}: {:?}", report.errors);
            let spec: SceneSpec = serde_json::from_value(v).unwrap();
            let (w, h) = cfg.size();
            let tpl = catalog.template(spec.template);
            let items = ferimenty_scene::composition::place_all(
                &spec,
                tpl,
                &tokens,
                catalog,
                w as f32,
                h as f32,
                aspect == ferimenty_domain::Aspect::Vertical,
            );
            let [actor, object, support] = items.as_slice() else {
                panic!("se esperan actor, objeto y apoyo")
            };
            let head = if preset == "trazo-stickman" {
                0.24
            } else {
                ferimenty_scene::composition::HEAD_UP
            };
            let figure_height = actor.feet + head * actor.size;
            let actual = (object.up + object.down) / figure_height;
            assert!((actual - ratio).abs() < 0.05, "{prop}: {actual}");
            assert!((object.cy + object.down - actor.cy - actor.feet).abs() < 0.01);
            assert!(object.cx + object.hw < actor.cx - head * actor.size);
            if prop == "ic-bike" || prop == "ic-car" {
                assert!(support.cy + support.down < actor.cy - head * actor.size);
            }
            let html = compile_to_html(&spec, &tokens, catalog).html;
            assert!(html.contains(&catalog.grounded_props[prop].symbol));
        }
    }
}

#[test]
fn natural_backdrops_compile_behind_the_subject_in_each_format_and_style() {
    use ferimenty_domain::{Aspect, logic::catalog::CORE_STYLE_PRESETS};
    let assets = AssetCatalog::embedded();
    for preset in CORE_STYLE_PRESETS {
        let tokens = StyleTokens::load(preset, None).unwrap();
        for aspect in Aspect::ALL {
            let cfg = StyleConfig {
                preset: (*preset).into(),
                aspecto: aspect,
                ..style()
            };
            for scene in ["mar-abierto", "bajo-agua", "bosque"] {
                let mut v = spec_with("front", None, "cuerpo");
                v["style_ref"] = json!(preset);
                v["aspect"] = json!(aspect);
                v["bg"]["scene"] = json!(scene);
                v["bg"]["token"] = json!(tokens.scene_bg[scene]);
                v["title"]["text"] = json!("EL VIAJE");
                v["cast"][0]["scale"] = json!(0.7);
                let report = validate_spec(&v, &cfg);
                assert!(
                    report.ok,
                    "{preset} {aspect:?} {scene}: {:?}",
                    report.errors
                );
                let spec: SceneSpec = serde_json::from_value(v).unwrap();
                let page = compile_to_html(&spec, &tokens, assets);
                let variant = if *preset == "pixel-retro" {
                    "pixel-"
                } else {
                    ""
                };
                let key = format!("-bg-{variant}{scene}");
                let art = page.html.split_once("<svg class=\"art\"").unwrap().1;
                assert!(
                    art.split_once("/>").unwrap().0.contains(&key),
                    "{preset} {aspect:?}: {key}"
                );
                assert_eq!(page.expected_size, aspect.size());
                assert_eq!(page.html, compile_to_html(&spec, &tokens, assets).html);
            }
        }
    }
}
