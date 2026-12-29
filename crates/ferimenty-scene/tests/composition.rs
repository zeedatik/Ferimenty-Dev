//! Composición v12: tamaño del héroe, planos distintos, 3 personajes, plantillas de información,
//! expresiones y compatibilidad con specs sin composición.

use ferimenty_domain::{Emotion, SceneSpec, ShotScale, StyleConfig, Template};
use ferimenty_scene::composition::{
    self, ComposeContext, HERO_MIN, expression_for, parse_n_of_m, parse_steps,
};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html, spec_hash, validate_spec};
use serde_json::{Value, json};

fn base() -> Value {
    json!({
        "schema_version": 1, "scene_id": "s01", "beat_id": "b01", "est_duration": 3.0,
        "duration": null, "aspect": "9:16", "template": "solo-reaction", "style_ref": "simple-eficaz",
        "phase": "mecanismo", "bg": {"token": "granate", "vignette": 1, "scene": null},
        "title": {"text": "LAS DEFENSAS SE PREPARAN", "accent_word": null}, "chip": null,
        "cast": [{"id": "defensa", "pose": "guardia", "expression": "neutral", "slot": "center", "scale": 1.0}],
        "props": [], "marks": [], "hero": "cast.0", "framing": null,
        "camera": {"move": "none", "amount": 1, "anchor": "center"},
        "transition_in": {"kind": "cut"}, "fragment": null, "seed": 1
    })
}

fn spec(v: &Value) -> SceneSpec {
    serde_json::from_value(v.clone()).expect("spec")
}

#[test]
fn a_barrier_is_ahead_of_a_right_facing_rider() {
    let mut value = base();
    value["cast"] = json!([]);
    value["template"] = json!("prop-focus");
    value["hero"] = json!("props.0");
    value["props"] =
        json!([{"id":"ic-bike","slot":"center"}, {"id":"ic-barrier-block","slot":"above-right"}]);
    value["composition"] = json!({"shot":"general","anchor":"center","staging":{"kind":"riding"}});
    let scene = spec(&value);
    let catalog = AssetCatalog::embedded();
    let items = composition::place_all(
        &scene,
        catalog.template(scene.template),
        &st(),
        catalog,
        1080.0,
        1920.0,
        true,
    );
    let bike = items.iter().find(|i| i.idx == 0).unwrap();
    let barrier = items.iter().find(|i| i.idx == 1).unwrap();
    assert!(bike.cx < barrier.cx);
}

#[test]
fn object_only_compositions_leave_room_for_every_part() {
    let mut value = base();
    value["cast"] = json!([]);
    value["template"] = json!("prop-focus");
    value["hero"] = json!("props.0");
    value["props"] = json!([{"id":"ic-device-mobile","slot":"center"}, {"id":"ic-router","slot":"above-left"}, {"id":"ic-wifi","slot":"above-right"}]);
    value["composition"] = json!({"shot":"medio","anchor":"third-left"});
    let catalog = AssetCatalog::embedded();
    for (aspect, width, height, vertical) in [
        ("9:16", 1080., 1920., true),
        ("16:9", 1920., 1080., false),
        ("1:1", 1080., 1080., true),
    ] {
        value["aspect"] = json!(aspect);
        let scene = spec(&value);
        let items = composition::place_all(
            &scene,
            catalog.template(scene.template),
            &st(),
            catalog,
            width,
            height,
            vertical,
        );
        assert_eq!(items.len(), 3);
        for (i, a) in items.iter().enumerate() {
            for b in &items[i + 1..] {
                assert!(
                    (a.cx - b.cx).abs() > a.hw + b.hw
                        || (a.cy - b.cy).abs() > a.up.max(a.down) + b.up.max(b.down)
                );
            }
        }
    }
}

#[test]
fn a_person_looking_out_stays_inside_the_safe_area() {
    for preset in ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS {
        let mut value = base();
        value["style_ref"] = json!(preset);
        let tokens = StyleTokens::load(preset, None).unwrap();
        let bg = tokens.scene_bg["estacion"].clone();
        value["bg"] = json!({"token":bg, "vignette":0, "scene":"vagon"});
        value["composition"] =
            json!({"shot":"general","anchor":"center","staging":{"kind":"looking-out"}});
        let style = StyleConfig {
            preset: (*preset).into(),
            ..StyleConfig::default()
        };
        let report = validate_spec(&value, &style);
        assert!(report.ok, "{preset}: {:?}", report.errors);
    }
}

#[test]
fn a_dimensional_route_validates_without_flat_stair_icons() {
    let mut value = base();
    value["composition"] =
        json!({"shot":"general","anchor":"center","staging":{"kind":"steps-into-depth"}});
    let report = validate_spec(&value, &StyleConfig::default());
    assert!(report.ok, "{:?}", report.errors);
    let html = compile_to_html(&spec(&value), &st(), AssetCatalog::embedded()).html;
    assert!(html.matches(r#"fill="var(--tok-beige-d)""#).count() >= 7);
    assert!(!html.contains("p-ic-stairs"));
}

#[test]
fn a_portrait_focal_object_keeps_the_actor_and_support_visible() {
    let st = st();
    let cat = AssetCatalog::embedded();
    let mut v = base();
    v["style_ref"] = json!("trazo-stickman");
    v["props"] = json!([{"id":"corazon","slot":"above-left"},{"id":"ic-building-bridge","slot":"above-right"}]);
    v["hero"] = json!("props.1");
    let mut scene = spec(&v);
    let (w, h) = (1080.0, 1920.0);
    composition::compose(
        &mut scene,
        &st,
        &ctx("El puente está en peligro.", Some(ShotScale::Medio)),
        w,
        h,
    );
    let items = composition::place_all(&scene, cat.template(scene.template), &st, cat, w, h, true);
    let actor = items.iter().find(|i| i.is_cast).unwrap();
    let focal = items.iter().find(|i| !i.is_cast && i.idx == 1).unwrap();
    let secondary = items.iter().find(|i| !i.is_cast && i.idx == 0).unwrap();
    assert!(focal.size > actor.size && focal.size > secondary.size);
    assert!(focal.cy + focal.down < actor.cy - actor.up);
    assert!(secondary.cx + secondary.hw < focal.cx - focal.hw);
}

fn ctx<'a>(text: &'a str, hint: Option<ShotScale>) -> ComposeContext<'a> {
    ComposeContext {
        shot_hint: hint,
        previous: None,
        emotion: Some(Emotion::Tension),
        narration: text,
        form: None,
        data_point: None,
    }
}

fn st() -> StyleTokens {
    StyleTokens::load("simple-eficaz", None).expect("estilo")
}

#[test]
fn every_shot_fills_the_hero_and_scales_differ() {
    let (st, cat) = (st(), AssetCatalog::embedded());
    let mut areas = Vec::new();
    for shot in [ShotScale::General, ShotScale::Medio, ShotScale::PrimerPlano] {
        // con fondo ambiental: un personaje solo sin él no recibe plano general (contrato v13)
        let mut b = base();
        b["bg"]["scene"] = json!("ciudad");
        let mut s = spec(&b);
        composition::compose(
            &mut s,
            &st,
            &ctx("Las defensas se preparan.", Some(shot)),
            1080.0,
            1920.0,
        );
        let c = s.composition.as_ref().expect("composición");
        assert!(c.shot as u8 <= 2);
        let m = composition::analyze(&s, &st, cat, 1080.0, 1920.0);
        assert!(m.hero_h_pct >= HERO_MIN, "{shot:?}: {}", m.hero_h_pct);
        areas.push(m.hero_area_pct);
        // la spec compuesta valida y compila de forma determinista
        let v = serde_json::to_value(&s).unwrap();
        assert!(validate_spec(&v, &StyleConfig::default()).ok, "{shot:?}");
        assert_eq!(spec_hash(&s), spec_hash(&s.clone()));
    }
    assert!(
        areas[0] + 0.05 < areas[1] && areas[1] + 0.03 < areas[2],
        "{areas:?}"
    );
}

#[test]
fn bodies_expressions_and_motion_are_set() {
    let st = st();
    let mut s = spec(&base());
    let notes = composition::compose(
        &mut s,
        &st,
        &ctx("Se preparan para combatir.", None),
        1080.0,
        1920.0,
    );
    assert_eq!(s.cast[0].body.as_deref(), Some("guardia"));
    assert_eq!(s.cast[0].expression, "determined");
    assert!(s.composition.is_some() && s.motion.is_some());
    let expression_changed = |n: &ferimenty_domain::ValidationIssue| {
        n.code == "composition_imposed" && n.path == "/cast/0/expression"
    };
    assert_eq!(notes.iter().filter(|n| expression_changed(n)).count(), 1);

    let notes = composition::compose(
        &mut s,
        &st,
        &ctx("Se preparan para combatir.", None),
        1080.0,
        1920.0,
    );
    assert_eq!(s.cast[0].expression, "determined");
    assert!(!notes.iter().any(expression_changed));

    let mut neutral = spec(&base());
    let mut calm = ctx("El personaje observa.", None);
    calm.emotion = Some(Emotion::Calm);
    let notes = composition::compose(&mut neutral, &st, &calm, 1080.0, 1920.0);
    assert_eq!(neutral.cast[0].expression, "neutral");
    assert!(!notes.iter().any(expression_changed));
}

#[test]
fn three_characters_use_the_trio_template_and_all_are_placed() {
    let st = st();
    let mut v = base();
    v["cast"] = json!([
        {"id": "enemigo", "pose": "front", "expression": "angry", "slot": "center", "scale": 1.2},
        {"id": "doctor", "pose": "side", "expression": "worried", "slot": "left", "scale": 0.8},
        {"id": "sabio", "pose": "cubre-oidos", "expression": "scared", "slot": "right", "scale": 0.8}
    ]);
    let mut s = spec(&v);
    composition::compose(&mut s, &st, &ctx("Suena la campana.", None), 1080.0, 1920.0);
    assert_eq!(s.template, Template::TrioGroup);
    let vv = serde_json::to_value(&s).unwrap();
    let r = validate_spec(&vv, &StyleConfig::default());
    assert!(r.ok, "{:?}", r.errors);
    let html = compile_to_html(&s, &st, AssetCatalog::embedded()).html;
    for id in ["enemigo", "doctor", "sabio"] {
        assert!(
            html.contains(&format!("class=\"k-{id}\"")),
            "{id} no se dibuja"
        );
    }
    let hero = composition::analyze(&s, &st, AssetCatalog::embedded(), 1080.0, 1920.0);
    assert!(hero.hero_h_pct >= HERO_MIN);
}

#[test]
fn legacy_small_hero_warns_and_composition_fixes_it() {
    let st = st();
    let mut v = base();
    v["template"] = json!("title-infographic");
    v["cast"][0]["slot"] = json!("grid-1");
    v["cast"][0]["pose"] = json!("front");
    let r = validate_spec(&v, &StyleConfig::default());
    assert!(
        r.warnings.iter().any(|w| w.code == "hero_too_small"),
        "{:?}",
        r.warnings
    );
    let mut s = spec(&v);
    s.template = Template::SoloReaction;
    s.cast[0].slot = "center".into();
    composition::compose(&mut s, &st, &ctx("", None), 1080.0, 1920.0);
    let m = composition::analyze(&s, &st, AssetCatalog::embedded(), 1080.0, 1920.0);
    assert!(m.hero_h_pct >= HERO_MIN);
}

#[test]
fn variety_warning_when_the_shot_repeats() {
    let st = st();
    let mut a = spec(&base());
    composition::compose(
        &mut a,
        &st,
        &ctx("", Some(ShotScale::Medio)),
        1080.0,
        1920.0,
    );
    let mut b = a.clone();
    b.scene_id = "s02".into();
    let (_, w) = composition::check(&b, Some(&a), &st, AssetCatalog::embedded(), 1080.0, 1920.0);
    assert!(w.iter().any(|w| w.code == "composition_repeats"));
    let mut c = spec(&base());
    let mut x = ctx("", None);
    x.previous = Some(&a);
    composition::compose(&mut c, &st, &x, 1080.0, 1920.0);
    assert_ne!(
        c.composition.as_ref().unwrap().shot,
        a.composition.as_ref().unwrap().shot
    );
}

#[test]
fn n_of_m_and_steps_are_parsed() {
    assert_eq!(parse_n_of_m("9 de cada 10 doctores"), Some((9, 10)));
    assert_eq!(parse_n_of_m("3 de cada 100"), None);
    let p = parse_steps(
        "Primero detectas la señal, después avisas al equipo y por último cierras la puerta.",
    );
    let labels: Vec<_> = p.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(
        labels,
        ["DETECTAS LA SEÑAL", "AVISAS AL EQUIPO", "CIERRAS LA PUERTA"]
    );
    assert_eq!(p[2].icon.as_deref(), Some("puerta"));
}

#[test]
fn information_templates_validate_and_compile() {
    let st = st();
    let cat = AssetCatalog::embedded();
    let mut v = base();
    v["template"] = json!("data-figures");
    v["cast"] = json!([]);
    v["hero"] = json!("title");
    v["figures"] = json!({"total": 10, "highlighted": 9, "icon": "doctor"});
    let r = validate_spec(&v, &StyleConfig::default());
    assert!(r.ok, "{:?}", r.errors);
    let html = compile_to_html(&spec(&v), &st, cat).html;
    assert!(html.contains("DE CADA 10") && html.matches("class=\"k-doctor\"").count() >= 10);

    v["template"] = json!("flow-steps");
    v["figures"] = Value::Null;
    v["panels"] = json!([{"label": "UNO"}, {"label": "DOS", "icon": "lupa"}, {"label": "TRES"}]);
    assert!(validate_spec(&v, &StyleConfig::default()).ok);
    v["panels"] = json!([{"label": "UNO"}]);
    assert!(!validate_spec(&v, &StyleConfig::default()).ok);

    v["template"] = json!("compare-split");
    v["panels"] = json!([{"label": "ANTES"}, {"label": "DESPUÉS"}]);
    v["cast"] = json!([
        {"id": "cuerpo", "pose": "slump", "expression": "sad", "slot": "left", "scale": 1.0},
        {"id": "cuerpo", "pose": "jump", "expression": "joy", "slot": "right", "scale": 1.0}
    ]);
    v["hero"] = json!("cast.0");
    let r = validate_spec(&v, &StyleConfig::default());
    assert!(r.ok, "{:?}", r.errors);
    assert!(compile_to_html(&spec(&v), &st, cat).html.contains("VS"));
}

#[test]
fn expression_follows_emotion_and_narration() {
    assert_eq!(
        expression_for(
            Some(Emotion::Tension),
            "Vio que la puerta ya abría y respiró aliviada."
        ),
        Some("relieved")
    );
    assert_eq!(expression_for(None, "Sienten miedo"), Some("scared"));
    assert_eq!(
        expression_for(None, "se preparan para combatir"),
        Some("determined")
    );
    assert_eq!(expression_for(None, "¿será verdad?"), Some("doubt"));
    assert_eq!(expression_for(Some(Emotion::Humor), "un día"), Some("joy"));
    assert_eq!(expression_for(Some(Emotion::Calm), "un día"), None);
}

#[test]
fn spec_without_composition_still_compiles_without_body() {
    let st = st();
    let html = compile_to_html(&spec(&base()), &st, AssetCatalog::embedded()).html;
    assert!(!html.contains("bd-parado") && !html.contains("bd-guardia"));
}

#[test]
fn a_lone_character_gets_no_general_shot_without_a_backdrop_and_never_repeats_the_shot() {
    let st = st();
    let mut a = spec(&base());
    composition::compose(
        &mut a,
        &st,
        &ctx("", Some(ShotScale::General)),
        1080.0,
        1920.0,
    );
    assert_eq!(a.composition.as_ref().unwrap().shot, ShotScale::Medio);
    // la dirección pide el mismo plano que la escena anterior: el código lo cambia
    let mut b = spec(&base());
    let mut x = ctx("", Some(ShotScale::Medio));
    x.previous = Some(&a);
    composition::compose(&mut b, &st, &x, 1080.0, 1920.0);
    assert_ne!(b.composition.as_ref().unwrap().shot, ShotScale::Medio);
    assert!(validate_spec(&serde_json::to_value(&b).unwrap(), &StyleConfig::default()).ok);
}

#[test]
fn library_symbols_validate_compile_and_stay_inside_the_csp() {
    let mut v = base();
    v["props"] = json!([{"id": "ic-ball-football", "slot": "above-left"}, {"id": "ic-no-existe", "slot": "above-right"}]);
    let bad = validate_spec(&v, &StyleConfig::default());
    assert!(
        !bad.ok
            && bad
                .errors
                .iter()
                .any(|e| e.code == "unknown_asset" && e.path == "/props/1/id")
    );
    v["props"] = json!([{"id": "ic-ball-football", "slot": "above-left"}, {"id": "ic-microscope", "slot": "above-right"}]);
    assert!(validate_spec(&v, &StyleConfig::default()).ok);
    let s = spec(&v);
    let html = compile_to_html(&s, &st(), AssetCatalog::embedded()).html;
    assert!(html.contains("p-scene-ic-ball-football") && html.contains("p-scene-ic-microscope"));
    assert_eq!(
        html.matches("<script").count(),
        1,
        "solo el script constante del compilador"
    );
    assert!(!html.contains("javascript:") && !html.contains("onload"));
    assert_eq!(spec_hash(&s), spec_hash(&s.clone()));
}

#[test]
fn the_sequence_checker_flags_repeated_shots_streaks_and_stuck_expressions() {
    let st = st();
    let mk = |id: &str| {
        let mut s = spec(&base());
        s.scene_id = id.into();
        composition::compose(
            &mut s,
            &st,
            &ctx("", Some(ShotScale::Medio)),
            1080.0,
            1920.0,
        );
        s
    };
    let (a, b, c) = (mk("s01"), mk("s02"), mk("s03"));
    let found = ferimenty_scene::continuity::check_sequence(&[&a, &b, &c], &[]);
    let codes: Vec<&str> = found.iter().map(|f| f.code.as_str()).collect();
    assert!(
        codes.contains(&"shot_repeats")
            && codes.contains(&"template_streak")
            && codes.contains(&"expression_stuck"),
        "{codes:?}"
    );
    assert!(ferimenty_scene::continuity::check_sequence(&[&a], &[]).is_empty());
    let unknown = ferimenty_scene::continuity::check_sequence(&[&a], &["cuerpo".into()]);
    assert_eq!(unknown[0].code, "character_unknown");
}

#[test]
fn editorial_title_can_be_hidden_without_removing_the_drawing() {
    let spec = spec(&base());
    let styles = st();
    let catalog = AssetCatalog::embedded();
    let with_title = compile_to_html(&spec, &styles, catalog).html;
    let without_title = ferimenty_scene::compile_to_html_with_title(
        &spec,
        &styles,
        catalog,
        spec.aspect.size(),
        false,
    )
    .html;
    assert!(with_title.contains(r#"data-m="title""#));
    assert!(!without_title.contains(r#"data-m="title""#));
    assert!(without_title.contains(r#"<svg class="art""#));
}

#[test]
fn repeat_guard_checks_visible_labels_and_reframes_without_changing_content() {
    use ferimenty_scene::continuity::{SequenceFrame, reframe_repeat, repeat_findings};

    let mut input = base();
    input["props"] = json!([{"id":"ic-calculator","slot":"above-right"}]);
    let mut original = spec(&input);
    composition::compose(
        &mut original,
        &st(),
        &ctx("El guardia espera.", None),
        1080.0,
        1920.0,
    );
    let style = StyleConfig::default();
    let visible = SequenceFrame {
        spec: &original,
        show_title: true,
    };
    let hidden = SequenceFrame {
        show_title: false,
        ..visible
    };
    let previous = [visible; 4];
    let findings = repeat_findings(&previous, visible);
    for code in [
        "repetition_blocked",
        "shot_repeats",
        "template_streak",
        "expression_stuck",
        "background_streak",
        "decoration_repeats",
        "label_repeats",
    ] {
        assert!(
            findings.iter().any(|issue| issue.code == code),
            "{code}: {findings:?}"
        );
    }
    assert!(
        !repeat_findings(&previous, hidden)
            .iter()
            .any(|issue| issue.code == "label_repeats")
    );

    let mut alternative = reframe_repeat(&original, &style).expect("reencuadre válido");
    let old = original.composition.as_ref().unwrap();
    let changed = alternative.composition.as_mut().unwrap();
    assert_ne!(old.anchor, changed.anchor);
    changed.anchor = old.anchor;
    assert_eq!(alternative, original);
}

#[test]
fn a_visible_change_of_time_allows_the_same_clock() {
    use ferimenty_scene::continuity::{SequenceFrame, repeat_findings};
    let mut before = spec(&base());
    before.props = serde_json::from_value(json!([{"id":"reloj","slot":"above-right"}])).unwrap();
    before.title.text = "07:30".into();
    let mut after = before.clone();
    after.title.text = "08:00".into();
    let frame_before = SequenceFrame {
        spec: &before,
        show_title: true,
    };
    let frame_after = SequenceFrame {
        spec: &after,
        show_title: true,
    };
    assert!(
        repeat_findings(&[frame_before], frame_before)
            .iter()
            .any(|issue| issue.code == "clock_repeats")
    );
    assert!(
        !repeat_findings(&[frame_before], frame_after)
            .iter()
            .any(|issue| issue.code == "clock_repeats")
    );
    assert!(
        repeat_findings(
            &[frame_before],
            SequenceFrame {
                show_title: false,
                ..frame_after
            }
        )
        .iter()
        .any(|issue| issue.code == "clock_repeats")
    );
}

#[test]
fn hair_and_coat_colors_follow_the_actor_when_turning_away() {
    for preset in ["simple-eficaz", "pixel-retro"] {
        let tokens = StyleTokens::load(preset, None).unwrap();
        let mut value = base();
        value["style_ref"] = json!(preset);
        value["cast"][0]["look"] = json!({
            "variant": 123, "hair":"curly", "presentation":"feminine",
            "hair_color":"brown", "garment_color":"yellow"
        });
        for staging in [
            Value::Null,
            json!({"kind":"looking-out"}),
            json!({"kind":"steps-into-depth"}),
        ] {
            value["composition"] = json!({"shot":"general","anchor":"center","staging":staging});
            let html = compile_to_html(&spec(&value), &tokens, AssetCatalog::embedded()).html;
            for color in ["#67482e", "#c39534"] {
                assert!(
                    html.contains(&format!(r#"fill="{color}""#)),
                    "{preset} {staging} {color}"
                );
            }
        }
    }
}

#[test]
fn lighting_follows_the_style_and_stays_behind_the_cast() {
    use ferimenty_domain::{Aspect, logic::catalog::CORE_STYLE_PRESETS};
    for preset in CORE_STYLE_PRESETS {
        let tokens = StyleTokens::load(preset, None).unwrap();
        for aspect in Aspect::ALL {
            let mut value = base();
            value["aspect"] = json!(aspect);
            value["style_ref"] = json!(preset);
            value["bg"] =
                json!({"token":tokens.scene_bg["biblioteca"], "vignette":0, "scene":"biblioteca"});
            value["composition"] = json!({"shot":"general","anchor":"center"});
            value["cast"][0]["body"] = json!("parado");
            let scene = spec(&value);
            let render = || compile_to_html(&scene, &tokens, AssetCatalog::embedded()).html;
            let html = render();
            assert_eq!(html, render());
            let illustrated = matches!(*preset, "simple-eficaz" | "comic-warm" | "flat-night");
            assert_eq!(html.contains("data-light=\"ambient\""), illustrated);
            assert_eq!(html.contains("data-light=\"floor\""), illustrated);
            assert_eq!(
                html.contains("data-light=\"volume\""),
                matches!(*preset, "simple-eficaz" | "comic-warm")
            );
            let contact = html.find("data-light=\"contact\"");
            assert_eq!(
                contact.is_some(),
                *preset != "trazo-stickman",
                "{preset} {aspect:?}"
            );
            if let Some(index) = contact {
                assert!(index < html.find("data-character-art=").unwrap());
                if illustrated {
                    assert!(html.find("data-light=\"floor\"").unwrap() < index);
                }
            }
        }
    }
}

#[test]
fn no_ground_shadow_in_water_space_or_midair() {
    for (place, pose) in [
        ("bajo-agua", "front"),
        ("mar-abierto", "front"),
        ("espacio", "front"),
        ("bosque", "jump"),
    ] {
        let mut value = base();
        value["bg"]["scene"] = json!(place);
        value["composition"] = json!({"shot":"general","anchor":"center"});
        value["cast"][0]["body"] = json!("parado");
        value["cast"][0]["pose"] = json!(pose);
        let html = compile_to_html(&spec(&value), &st(), AssetCatalog::embedded()).html;
        assert!(!html.contains("data-light=\"contact\""));
    }
}

#[test]
fn review_corrects_only_unambiguous_actions_and_preserves_the_rest() {
    use ferimenty_scene::review::{corrected_gesture, wider_frame};
    let scene: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P03.json"
    ))
    .unwrap();
    let style = StyleConfig::default();
    let voice = "En la biblioteca, Inés señala hacia arriba con expresión de sorpresa.";
    let revised = corrected_gesture(&scene, voice, &style).unwrap();
    let mut expected = scene.clone();
    expected.cast[0].pose = "senala-arriba".into();
    assert_eq!(revised, expected);
    assert!(corrected_gesture(&revised, voice, &style).is_none());
    for phrase in [
        "Inés no señala hacia arriba.",
        "Una flecha apunta hacia arriba.",
        "Señala arriba y luego abajo.",
        "Mira hacia arriba.",
    ] {
        assert!(
            corrected_gesture(&scene, phrase, &style).is_none(),
            "{phrase}"
        );
    }
    let duo: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P02.json"
    ))
    .unwrap();
    assert!(corrected_gesture(&duo, voice, &style).is_none());
    let centered = wider_frame(&scene, &style).unwrap();
    assert_eq!(centered.cast, scene.cast);
    assert_eq!(centered.props, scene.props);
    assert!(wider_frame(&centered, &style).is_none());
}

#[test]
fn paired_contacts_are_aligned_in_every_format() {
    use ferimenty_domain::{Aspect, PropRef, Staging::*};
    let cat = AssetCatalog::embedded();
    for preset in ["simple-eficaz", "comic-warm"] {
        let tokens = StyleTokens::load(preset, None).unwrap();
        for aspect in [
            Aspect::Vertical,
            Aspect::Horizontal,
            Aspect::Square,
            Aspect::Portrait,
        ] {
            let style = StyleConfig {
                preset: preset.into(),
                aspecto: aspect,
                ..Default::default()
            };
            let (w, h) = style.size();
            let mut scene: SceneSpec = serde_json::from_str(include_str!(
                "../../../bench/fidelidad/iluminacion/P02.json"
            ))
            .unwrap();
            scene.style_ref = preset.into();
            scene.aspect = aspect;
            scene.bg.token = tokens.bgs.keys().next().unwrap().clone();
            scene.motion = None;
            for kind in [Facing, Conversation, Embrace, Handoff] {
                scene.composition.as_mut().unwrap().staging = Some(kind);
                if kind == Handoff {
                    scene.props.push(PropRef {
                        id: "ic-mail".into(),
                        slot: "below-right".into(),
                        tint: None,
                        count: None,
                        size: None,
                        faces: None,
                    });
                }
                let report = validate_spec(&json!(scene), &style);
                assert!(
                    report.ok,
                    "{preset} {aspect:?} {kind:?} {:?}",
                    report.errors
                );
                let items = composition::place_all(
                    &scene,
                    cat.template(scene.template),
                    &tokens,
                    cat,
                    w as f32,
                    h as f32,
                    h >= w,
                );
                let (a, b) = (items[0], items[1]);
                assert!(a.cx < b.cx);
                assert_eq!(a.cy + a.feet, b.cy + b.feet);
                let html = compile_to_html(&scene, &tokens, cat).html;
                assert_eq!(html.matches("data-gaze=\"partner\"").count(), 2);
                assert_eq!(
                    html.matches("data-contact=\"embrace\"").count(),
                    if kind == Embrace { 2 } else { 0 }
                );
                assert_eq!(html.matches("data-performer=").count(), 2);
                assert_eq!(
                    html.matches(r#"data-part="rear""#).count(),
                    if kind == Embrace { 2 } else { 0 }
                );
                assert_eq!(
                    html.matches(r#"data-part="held""#).count(),
                    usize::from(kind == Handoff)
                );
                if kind == Handoff {
                    let object = items[2];
                    assert!((object.cx - (a.cx + b.cx) * 0.5).abs() < 0.01);
                    for (actor, sign) in [(a, 1.), (b, -1.)] {
                        let palm = actor.cx + sign * actor.size * 0.55;
                        assert!((object.cx - palm).abs() < object.size * 0.5);
                        assert!(
                            (object.cy + object.size * 0.5 - actor.cy - actor.size * 0.43).abs()
                                < actor.size * 0.04
                        );
                    }
                }
            }
            scene.props.clear();
            assert!(!validate_spec(&json!(scene), &style).ok);
            scene.composition.as_mut().unwrap().staging = Some(Embrace);
            scene.cast.pop();
            assert!(!validate_spec(&json!(scene), &style).ok);
        }
    }
}

#[test]
fn all_presets_end_the_arms_in_circles() {
    let cat = AssetCatalog::embedded();
    let mut scene: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P01.json"
    ))
    .unwrap();
    for preset in [
        "simple-eficaz",
        "comic-warm",
        "flat-night",
        "hud-dark",
        "pixel-retro",
        "trazo-stickman",
    ] {
        let style = StyleTokens::load(preset, None).unwrap();
        scene.style_ref = preset.into();
        scene.bg.token = style.bgs.keys().next().unwrap().clone();
        for pose in &cat.poses {
            scene.cast[0].pose = pose.clone();
            let html = compile_to_html(&scene, &style, cat).html;
            assert_eq!(
                html.matches(r#"data-hand="round""#).count(),
                2,
                "{preset} {pose}"
            );
        }
    }
}

#[test]
fn both_illustrated_styles_have_two_hands_and_jointed_limbs_for_all_poses() {
    let cat = AssetCatalog::embedded();
    let mut scene: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P01.json"
    ))
    .unwrap();
    for preset in ["simple-eficaz", "comic-warm"] {
        let style = StyleTokens::load(preset, None).unwrap();
        scene.style_ref = preset.into();
        scene.bg.token = style.bgs.keys().next().unwrap().clone();
        for pose in &cat.poses {
            scene.cast[0].pose = pose.clone();
            let html = compile_to_html(&scene, &style, cat).html;
            for joint in ["elbow", "wrist", "knee"] {
                assert_eq!(
                    html.matches(&format!("data-joint=\"{joint}\"")).count(),
                    2,
                    "{preset} {pose} {joint}"
                );
            }
        }
    }
}

#[test]
fn cinematic_camera_validates_across_formats_and_keeps_manual_focus() {
    use ferimenty_domain::{Aspect, CameraMove, FigureView};
    for preset in ["simple-eficaz", "comic-warm"] {
        let tokens = StyleTokens::load(preset, None).unwrap();
        for aspecto in [
            Aspect::Vertical,
            Aspect::Horizontal,
            Aspect::Square,
            Aspect::Portrait,
        ] {
            let style = StyleConfig {
                preset: preset.into(),
                aspecto,
                ..Default::default()
            };
            let mut s: SceneSpec = serde_json::from_str(include_str!(
                "../../../bench/fidelidad/iluminacion/P01.json"
            ))
            .unwrap();
            s.aspect = aspecto;
            s.style_ref = preset.into();
            if preset == "comic-warm" {
                s.bg.token = "oliva".into();
            }
            s.cast[0].pose = "front".into();
            let choose = |s: &SceneSpec, e, prev: Option<&SceneSpec>| {
                composition::cinematic_shot(s, e, prev, &tokens, style.size())
            };
            assert!(choose(&s, Emotion::Neutral, None).is_none());
            for (mood, scale, movement, amount) in [
                (
                    Emotion::Tension,
                    ShotScale::PrimerPlano,
                    CameraMove::PushIn,
                    2,
                ),
                (Emotion::Humor, ShotScale::Medio, CameraMove::PullOut, 2),
                (Emotion::Calm, ShotScale::General, CameraMove::PullOut, 1),
                (
                    Emotion::Revelation,
                    ShotScale::PrimerPlano,
                    CameraMove::PushIn,
                    3,
                ),
            ] {
                s.viewpoint = Some(FigureView::TurnLeft);
                let a = choose(&s, mood, None).unwrap();
                assert_eq!(a.camera.movement, movement);
                assert_eq!(a.camera.amount, amount);
                assert_eq!(a.composition.as_ref().unwrap().shot, scale);
                assert!(a.framing.as_ref().unwrap().focus.x >= 0.5);
                let report = validate_spec(&json!(a), &style);
                assert!(
                    report.ok,
                    "{preset} {aspecto:?} {mood:?} {:?}",
                    report.errors
                );
                assert!(choose(&a, mood, None).is_none());
                let b = choose(&s, mood, Some(&a)).unwrap();
                assert_ne!(b.composition.unwrap().shot, scale);
            }
            s.cast[0].pose = "marcha".into();
            assert!(choose(&s, Emotion::Tension, None).is_none());
            s.cast[0].pose = "front".into();
            s.composition.as_mut().unwrap().staging = Some(ferimenty_domain::Staging::Hammer);
            assert!(choose(&s, Emotion::Tension, None).is_none());
        }
    }
}

#[test]
fn alternate_views_retain_shaved_hair_mustache_and_accessories() {
    use ferimenty_domain::{FacialHair, FigureView, Garment, HairShape};
    for preset in ["simple-eficaz", "comic-warm"] {
        let tokens = StyleTokens::load(preset, None).unwrap();
        let mut s: SceneSpec = serde_json::from_str(include_str!(
            "../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        s.style_ref = preset.into();
        s.viewpoint = Some(FigureView::TurnAway);
        let look = s.cast[0].look.as_mut().unwrap();
        look.hair = HairShape::Shaved;
        look.facial_hair = Some(FacialHair::Mustache);
        look.garment = Some(Garment::Sweater);
        for (outfit, token) in [
            ("corona", "--tok-amarillo"),
            ("casco-militar", "--tok-verde-d"),
            ("gorro-militar", "--tok-granate"),
            ("banda", "--tok-rojo"),
            ("capa", "--tok-rojo"),
            ("bata", "--tok-blanco"),
        ] {
            s.cast[0].outfit = Some(outfit.into());
            let html = compile_to_html(&s, &tokens, AssetCatalog::embedded()).html;
            let (_, views) = html.split_once("data-view=\"side\"").unwrap();
            let (side, back) = views.split_once("data-view=\"back\"").unwrap();
            assert!(side.contains("M17 5Q11 3") && !side.contains("M-5 4Q3 14"));
            assert!(!back.contains("M17 5Q11 3"));
            for view in [side, back] {
                assert!(
                    view.contains(token) && view.contains("#c39534") && view.contains("#67482e")
                );
                assert!(!view.contains("M-17-9Q0-27"));
            }
        }
    }
}

#[test]
fn a_story_infographic_draws_its_items_without_catalog_names() {
    use ferimenty_domain::{StyleConfig, Template};
    let style = StyleConfig::default();
    let beat: ferimenty_domain::Beat = serde_json::from_value(serde_json::json!({
        "id":"b01","tipo":"title","fase":"gancho","emocion":"neutral",
        "concepto":"noche","texto_narracion":"Esa noche no duerme.",
        "duracion_estimada_seg":3.0,"personajes_presentes":["cuerpo"]
    }))
    .unwrap();
    let mut spec = ferimenty_scene::fallback_spec(&beat, &style);
    assert_eq!(spec.template, Template::TitleInfographic);
    assert!(!spec.cast.is_empty() || !spec.props.is_empty());
    let tokens = ferimenty_scene::StyleTokens::load(&style.preset, None).unwrap();
    let cat = ferimenty_scene::AssetCatalog::embedded();
    let html = |spec: &_| ferimenty_scene::compile_to_html(spec, &tokens, cat).html;
    // Una spec anterior no trae el campo: mismo hash y mismos rótulos.
    assert!(
        !serde_json::to_string(&spec)
            .unwrap()
            .contains("hide_labels")
    );
    assert!(html(&spec).contains("data-m=\"label\""));
    spec.hide_labels = true;
    assert!(!html(&spec).contains("data-m=\"label\""));
    assert!(ferimenty_scene::validate_spec(&serde_json::json!(spec), &style).ok);
}

#[test]
fn illustrated_objects_are_counted_tinted_and_keep_their_own_ids() {
    let style = StyleConfig::default();
    let mut input = base();
    input["template"] = json!("prop-focus");
    input["cast"] = json!([]);
    input["hero"] = json!("props.0");
    input["props"] = json!([{"id":"fe-balloon","slot":"center"}]);
    let plain = spec(&input);
    assert!(!serde_json::to_string(&plain).unwrap().contains("count"));
    let mut many = plain.clone();
    many.props[0].count = Some(3);
    many.props[0].tint = Some("azul".into());
    assert_ne!(spec_hash(&plain), spec_hash(&many));
    let tokens = StyleTokens::load(&style.preset, None).unwrap();
    let cat = AssetCatalog::embedded();
    let natural = compile_to_html(&plain, &tokens, cat).html;
    let blue = compile_to_html(&many, &tokens, cat).html;
    assert_eq!(
        natural.matches("-p-fe-balloon\"").count(),
        2,
        "símbolo y un uso"
    );
    assert_eq!(
        blue.matches("-p-fe-balloon\"").count(),
        4,
        "símbolo y tres usos"
    );
    assert!(blue.contains("--fe-c0:#") && !natural.contains("--fe-c0:#"));
    assert!(
        !natural.contains("fe-automobile"),
        "solo viaja lo que se usa"
    );
}
