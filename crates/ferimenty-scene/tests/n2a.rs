//! Criterio de salida N2a (docs/14 §4.2): specs válidas e inválidas del playbook, SVG hostiles,
//! determinismo del HTML compilado y límite de 150 líneas.

use ferimenty_domain::{
    Aspect, Beat, BeatId, BeatType, Emotion, Phase, SceneSpec, StyleConfig, ValidationReport,
};
use ferimenty_playbook::{AssetCatalog, StyleTokens, invalid_examples, valid_examples};
use ferimenty_scene::{
    autofix, compile_to_html, fallback_spec, sanitize_svg, spec_hash, validate_spec,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn style() -> StyleConfig {
    StyleConfig::default()
}

fn tokens(cfg: &StyleConfig) -> StyleTokens {
    StyleTokens::load(&cfg.preset, cfg.acento.as_deref()).unwrap()
}

fn codes(r: &ValidationReport) -> BTreeSet<String> {
    r.errors.iter().map(|e| e.code.clone()).collect()
}

fn one(c: &str) -> BTreeSet<String> {
    BTreeSet::from([c.to_string()])
}

#[test]
fn six_valid_examples_validate_and_compile() {
    let ex = valid_examples();
    assert_eq!(ex.len(), 6);
    for e in ex {
        let v: Value = serde_json::from_str(e.json).unwrap();
        let r = validate_spec(&v, &style());
        assert!(r.ok, "{}: {:?}", e.name, r.errors);
        let spec: SceneSpec = serde_json::from_value(v).unwrap();
        let c = compile_to_html(&spec, &tokens(&style()), AssetCatalog::embedded());
        assert_eq!(c.expected_size, (1080, 1920));
        assert!(c.metrics_script_present && c.html.contains("window.__scene"));
        assert!(c.html.contains(&c.root_id));
        assert!(
            c.html.lines().count() <= 150,
            "{}: {} lineas",
            e.name,
            c.html.lines().count()
        );
    }
}

#[test]
fn twelve_invalid_examples_give_exactly_the_expected_code() {
    let ex = invalid_examples();
    assert_eq!(ex.len(), 12);
    for e in ex {
        let d: Value = serde_json::from_str(e.json).unwrap();
        let cfg = StyleConfig {
            acento: d["style_acento"].as_str().map(String::from),
            ..style()
        };
        let r = validate_spec(&d["spec"], &cfg);
        let want = d["expect_code"].as_str().unwrap();
        assert!(!r.ok, "{}: debia ser invalida", e.name);
        assert_eq!(codes(&r), one(want), "{}: {:?}", e.name, r.errors);
        let path = d["expect_path"].as_str().unwrap();
        assert!(
            r.errors.iter().any(|i| i.path == path),
            "{}: path {path} en {:?}",
            e.name,
            r.errors
        );
        assert!(
            r.errors.iter().all(|i| i.hint.is_some()),
            "{}: sin hint",
            e.name
        );
    }
}

#[test]
fn autofix_repairs_every_deserializable_invalid_example() {
    let mut fixed_n = 0;
    for e in invalid_examples() {
        let d: Value = serde_json::from_str(e.json).unwrap();
        let cfg = StyleConfig {
            acento: d["style_acento"].as_str().map(String::from),
            ..style()
        };
        let Ok(spec) = serde_json::from_value::<SceneSpec>(d["spec"].clone()) else {
            continue;
        };
        let report = validate_spec(&d["spec"], &cfg);
        let (fixed, log) = autofix(spec, &report);
        assert!(!log.is_empty(), "{}: sin cambios", e.name);
        let again = validate_spec(&serde_json::to_value(&fixed).unwrap(), &cfg);
        assert!(again.ok, "{}: {:?} (log {log:?})", e.name, again.errors);
        fixed_n += 1;
    }
    assert!(fixed_n >= 10, "{fixed_n}");
}

#[test]
fn hostile_svg_is_rejected() {
    let bad = [
        "<g><script>alert(1)</script></g>",
        "<g><foreignObject width=\"9\" height=\"9\"/></g>",
        "<g><use href=\"http://x.test/a.svg#b\"/></g>",
        "<g><use xlink:href=\"//x.test/a.svg#b\"/></g>",
        "<g><use href=\"data:image/svg+xml;base64,AAAA\"/></g>",
        "<g><image href=\"https://x.test/a.png\" width=\"10\" height=\"10\"/></g>",
        "<g><rect width=\"9\" height=\"9\" style=\"fill:url(https://x.test/p)\"/></g>",
        "<g><rect width=\"9\" height=\"9\" style=\"fill:red\"/></g>",
        "<g onclick=\"alert(1)\"><rect width=\"9\" height=\"9\"/></g>",
        "<g><rect width=\"9\" height=\"9\" onload=\"x()\"/></g>",
        "<g><style>@import url(https://x.test/a.css);</style></g>",
        "<g><rect width=\"9\" height=\"9\" fill=\"url(https://x.test/a)\"/></g>",
        "<g><rect width=\"9\" height=\"9\" fill=\"#ff0000\"/></g>",
        "<g><rect width=\"9\" height=\"9\" filter=\"url(#f)\"/></g>",
        "<g><animate attributeName=\"x\" to=\"3\"/></g>",
        "<g><text>hola</text></g>",
        "<g><!-- nota --></g>",
        "<g><![CDATA[x]]></g>",
        "<!DOCTYPE svg [<!ENTITY a \"b\">]><g/>",
        "<g><a href=\"javascript:alert(1)\"/></g>",
        "<g><circle r=\"9\"",
        "<g><use href=\"#a\"/>texto suelto</g>",
    ];
    for s in bad {
        let r = sanitize_svg(s);
        assert!(r.is_err(), "debia rechazar: {s} -> {r:?}");
        assert!(r.unwrap_err().iter().all(|i| i.code == "fragment_rejected"));
    }
    let big = format!(
        "<g>{}</g>",
        "<circle cx=\"1\" cy=\"1\" r=\"1\"/>".repeat(41)
    );
    assert!(sanitize_svg(&big).is_err(), "41 nodos");
    let huge = format!("<g><path d=\"{}\"/></g>", "M0 0 ".repeat(4000));
    assert!(sanitize_svg(&huge).is_err(), "> 16 KB");
}

#[test]
fn good_svg_is_normalized() {
    let ok = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 200\"><g><use y=\"20\" href=\"#bell\" x=\"40\"/><circle stroke=\"var(--ink)\" cx=\"100\" cy=\"140\" r=\"18\" fill=\"var(--tok-acento)\"/></g></svg>";
    let out = sanitize_svg(ok).unwrap();
    assert_eq!(
        out,
        "<g><use href=\"#bell\" x=\"40\" y=\"20\"/><circle cx=\"100\" cy=\"140\" fill=\"var(--tok-acento)\" r=\"18\" stroke=\"var(--ink)\"/></g>"
    );
    assert_eq!(sanitize_svg(&out).unwrap(), out, "idempotente");
}

#[test]
fn every_library_symbol_passes_the_sanitizer() {
    let cat = AssetCatalog::embedded();
    let ids: Vec<String> = cat
        .cast
        .keys()
        .flat_map(|c| [format!("c-{c}"), format!("c-{c}-o")])
        .chain(["sh", "a-up", "a-down"].map(String::from))
        .chain(cat.expressions.iter().map(|e| format!("f-{e}")))
        .chain(cat.props.keys().map(|p| format!("p-{p}")))
        .chain(cat.marks.keys().map(|m| format!("m-{m}")))
        .collect();
    let mut n = 0;
    for id in ids {
        let Some(sym) = cat.symbol(&id) else {
            assert!(id.ends_with("-o"), "falta {id}");
            continue;
        };
        let body = sym.split_once('>').unwrap().1.trim_end_matches("</symbol>");
        sanitize_svg(body).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        n += 1;
    }
    assert!(n >= 30, "{n}");
}

fn beat(tipo: BeatType, fase: Phase, emocion: Emotion) -> Beat {
    Beat {
        id: BeatId::new("b07"),
        texto_narracion: "La primera vez que el polen entra en contacto con la piel.".into(),
        concepto: "La primera vez que entra en contacto".into(),
        tipo,
        emocion,
        fase,
        personajes_presentes: vec!["cuerpo".into(), "defensa".into()],
        duracion_estimada_seg: 3.7,
        audio: None,
        escena: None,
        visual_split: None,
        voz: None,
    }
}

#[test]
fn fallback_is_valid_and_compiles_for_every_type_phase_and_aspect() {
    let types = [
        BeatType::Title,
        BeatType::Solo,
        BeatType::Duo,
        BeatType::Prop,
        BeatType::Compare,
        BeatType::Thought,
        BeatType::Alert,
        BeatType::Stat,
        BeatType::Quote,
        BeatType::List,
        BeatType::Cta,
    ];
    let phases = [
        Phase::Gancho,
        Phase::Concepto,
        Phase::Mecanismo,
        Phase::Ejemplo,
        Phase::Peligro,
        Phase::Cierre,
    ];
    let mut templates = BTreeSet::new();
    for aspect in [Aspect::Vertical, Aspect::Horizontal] {
        let cfg = StyleConfig {
            aspecto: aspect,
            ..style()
        };
        for t in types {
            for p in phases {
                for em in [Emotion::Neutral, Emotion::Tension, Emotion::Revelation] {
                    // Con alguien que actúa: sin persona no hay figura de relleno ni plantillas de reparto.
                    let mut shot = beat(t, p, em);
                    shot.texto_narracion =
                        "La doctora mira el polen que entra en contacto con la piel.".into();
                    let spec = fallback_spec(&shot, &cfg);
                    let r = validate_spec(&serde_json::to_value(&spec).unwrap(), &cfg);
                    assert!(r.ok, "{t:?}/{p:?}/{aspect:?}: {:?}", r.errors);
                    let c = compile_to_html(&spec, &tokens(&cfg), AssetCatalog::embedded());
                    assert!(c.html.lines().count() <= 150);
                    assert_eq!(c.expected_size, aspect.size());
                    templates.insert(format!("{:?}", spec.template));
                }
            }
        }
    }
    assert_eq!(templates.len(), 9, "{templates:?}");
}

#[test]
fn fallback_truncates_long_text() {
    let mut b = beat(BeatType::Solo, Phase::Concepto, Emotion::Neutral);
    b.concepto =
        "una defensa se equivoco de enemigo y confundio el polen con un virus peligroso".into();
    let spec = fallback_spec(&b, &style());
    assert!(spec.title.text.split_whitespace().count() <= 7);
    assert!(spec.title.text.chars().count() <= 64);
    assert!(validate_spec(&serde_json::to_value(&spec).unwrap(), &style()).ok);
}

#[test]
fn compile_is_deterministic_and_static() {
    for e in valid_examples() {
        let spec: SceneSpec = serde_json::from_str(e.json).unwrap();
        let st = tokens(&style());
        let a = compile_to_html(&spec, &st, AssetCatalog::embedded());
        let b = compile_to_html(&spec.clone(), &tokens(&style()), AssetCatalog::embedded());
        assert_eq!(a.html, b.html, "{}", e.name);
        assert_eq!(
            a.html.matches("<script").count(),
            1,
            "solo el script de metricas"
        );
        for banned in [
            "http://",
            "https://",
            "@import",
            "Math.random",
            "Date.now",
            "animation",
            "transition",
            "<img",
            "<link",
            "url(",
        ] {
            assert!(!a.html.contains(banned), "{}: contiene {banned}", e.name);
        }
        assert_eq!(spec_hash(&spec), spec_hash(&spec.clone()));
    }
    let a: SceneSpec = serde_json::from_str(valid_examples()[0].json).unwrap();
    let mut b = a.clone();
    b.title.text = "OTRO TITULO".into();
    assert_ne!(spec_hash(&a), spec_hash(&b));
    assert_eq!(spec_hash(&a).len(), 64);
}

#[test]
fn title_and_chip_text_is_escaped() {
    let mut spec: SceneSpec = serde_json::from_str(valid_examples()[1].json).unwrap();
    spec.title.text = "A <b>&</b> \"B\"".into();
    spec.chip = Some("<img src=x>".into());
    let c = compile_to_html(&spec, &tokens(&style()), AssetCatalog::embedded());
    assert!(!c.html.contains("<b>") && !c.html.contains("<img"));
    assert!(c.html.contains("&lt;B&gt;"));
}

#[test]
fn horizontal_compiles_to_1920x1080() {
    let cfg = StyleConfig {
        aspecto: Aspect::Horizontal,
        ..style()
    };
    let mut spec: SceneSpec = serde_json::from_str(valid_examples()[1].json).unwrap();
    spec.aspect = Aspect::Horizontal;
    spec.framing = None;
    let r = validate_spec(&serde_json::to_value(&spec).unwrap(), &cfg);
    assert!(r.ok, "{:?}", r.errors);
    let c = compile_to_html(&spec, &tokens(&cfg), AssetCatalog::embedded());
    assert_eq!(c.expected_size, (1920, 1080));
    assert!(c.html.contains("width:1920px"));
}

#[test]
fn other_error_codes_are_stable() {
    let base: Value = serde_json::from_str(valid_examples()[1].json).unwrap();
    let mutate = |f: &dyn Fn(&mut Value)| {
        let mut d = base.clone();
        f(&mut d);
        codes(&validate_spec(&d, &style()))
    };
    assert_eq!(
        mutate(&|d| d["props"] = json!([
            {"id":"flor","slot":"above-left"},{"id":"nube","slot":"above-right"},
            {"id":"lupa","slot":"below-left"},{"id":"cruz","slot":"below-right"}
        ])),
        one("too_many_props")
    );
    assert_eq!(
        mutate(&|d| d["marks"] = json!(["sweat", "tear", "spark", "star", "shake"])),
        one("too_many_marks")
    );
    assert_eq!(
        mutate(&|d| d["est_duration"] = json!(9.5)),
        one("duration_out_of_range")
    );
    assert_eq!(
        mutate(&|d| d["chip"] = json!("X".repeat(29))),
        one("text_overflow")
    );
    assert_eq!(
        mutate(&|d| d["bg"]["token"] = json!("fucsia")),
        one("unknown_token")
    );
    assert_eq!(mutate(&|d| d["hero"] = json!("cast.5")), one("bad_hero"));
    assert_eq!(
        mutate(&|d| d["cast"][0]["slot"] = json!("center")),
        one("bad_slot")
    );
    assert_eq!(
        mutate(&|d| d["cast"][1]["slot"] = json!("left")),
        one("slot_conflict")
    );
    assert_eq!(
        mutate(&|d| d["cast"][0]["expression"] = json!("loca")),
        one("unknown_asset")
    );
    assert_eq!(
        mutate(&|d| d["marks"] = json!(["rayo"])),
        one("unknown_asset")
    );
    assert_eq!(
        mutate(&|d| d["title"]["text"] = json!("  ")),
        one("empty_title")
    );
    assert_eq!(
        mutate(&|d| d["template"] = json!("scene-vector")),
        one("missing_fragment")
    );
    assert_eq!(
        mutate(&|d| d["style_ref"] = json!("hud-dark")),
        one("unknown_style")
    );
    assert_eq!(
        mutate(&|d| d["html"] = json!("<div/>")),
        one("html_not_supported")
    );
    assert_eq!(
        mutate(&|d| d["framing"]["focus"]["x"] = json!(0.99)),
        one("out_of_safe_zone")
    );
    let frag = |svg: &str| json!({"slot":"prop-1","viewbox":"0 0 200 200","svg":svg});
    assert_eq!(
        mutate(&|d| d["fragment"] =
            frag("<g><circle cx=\"9\" cy=\"9\" r=\"9\" fill=\"var(--tok-fucsia)\"/></g>")),
        one("fragment_rejected")
    );
    assert_eq!(
        mutate(&|d| d["fragment"] = frag("<g><use href=\"#dragon\"/></g>")),
        one("fragment_rejected")
    );
    assert_eq!(
        mutate(&|d| d["fragment"] = json!({"slot":"nada","viewbox":"0 0 200 200","svg":"<g/>"})),
        one("bad_slot")
    );
    let mut d = base.clone();
    d["title"]["accent_word"] = json!("LUNA");
    let r = validate_spec(&d, &style());
    assert!(r.ok && r.warnings.iter().any(|w| w.code == "accent_not_found"));
    let r = validate_spec(
        &base,
        &StyleConfig {
            preset: "x".into(),
            ..style()
        },
    );
    assert_eq!(codes(&r), one("unknown_style"));
    let r = validate_spec(
        &base,
        &StyleConfig {
            acento: Some("fucsia".into()),
            ..style()
        },
    );
    assert_eq!(codes(&r), one("unknown_token"));
}

#[test]
fn report_has_metrics_for_legibility_at_576() {
    let v: Value = serde_json::from_str(valid_examples()[1].json).unwrap();
    let r = validate_spec(&v, &style());
    assert!(r.ok);
    let px = r.metrics["title_px_at_576"].as_f64().unwrap();
    assert!(px >= 46.0, "titulo a 576x1024: {px}px");
}

#[test]
fn optional_styles_compile() {
    for id in ["hud-dark", "flat-night", "comic-warm"] {
        let st = StyleTokens::load(id, None).unwrap();
        let cfg = StyleConfig {
            preset: id.into(),
            ..style()
        };
        let spec = fallback_spec(
            &beat(BeatType::Duo, Phase::Mecanismo, Emotion::Tension),
            &cfg,
        );
        let r = validate_spec(&serde_json::to_value(&spec).unwrap(), &cfg);
        assert!(r.ok, "{id}: {:?}", r.errors);
        let c = compile_to_html(&spec, &st, AssetCatalog::embedded());
        assert!(c.html.lines().count() <= 150);
    }
}

/// Vuelca el HTML compilado de los ejemplos válidos (y de las 10 plantillas) para revisarlos con
/// un navegador: `FERIMENTY_DUMP_DIR=/ruta cargo test -p ferimenty-scene -- --ignored dump_html`.
#[test]
#[ignore = "utilidad visual; requiere FERIMENTY_DUMP_DIR"]
fn dump_html() {
    let Ok(dir) = std::env::var("FERIMENTY_DUMP_DIR") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for aspect in [Aspect::Vertical, Aspect::Horizontal] {
        let cfg = StyleConfig {
            aspecto: aspect,
            ..style()
        };
        let tag = if aspect == Aspect::Vertical { "v" } else { "h" };
        for e in valid_examples() {
            let mut spec: SceneSpec = serde_json::from_str(e.json).unwrap();
            if aspect == Aspect::Horizontal {
                spec.aspect = aspect;
                spec.framing = None;
            }
            let c = compile_to_html(&spec, &tokens(&cfg), AssetCatalog::embedded());
            std::fs::write(format!("{dir}/{tag}-{}.html", e.name), c.html).unwrap();
        }
        for t in [
            BeatType::Title,
            BeatType::Solo,
            BeatType::Duo,
            BeatType::Prop,
            BeatType::Compare,
            BeatType::Thought,
            BeatType::Alert,
            BeatType::Quote,
            BeatType::Cta,
        ] {
            let spec = fallback_spec(&beat(t, Phase::Mecanismo, Emotion::Tension), &cfg);
            let c = compile_to_html(&spec, &tokens(&cfg), AssetCatalog::embedded());
            std::fs::write(format!("{dir}/{tag}-fb-{t:?}.html"), c.html).unwrap();
        }
    }
}

#[test]
fn drawn_prop_requires_a_fragment_and_places_it_once() {
    let cfg = style();
    let example = valid_examples()
        .into_iter()
        .find(|e| e.name.contains("scene-vector"))
        .unwrap();
    let mut spec: SceneSpec = serde_json::from_str(example.json).unwrap();
    spec.props.push(ferimenty_domain::PropRef {
        id: ferimenty_scene::DRAWN_PROP_ID.into(),
        slot: "above-left".into(),
        tint: None,
        count: None,
        size: None,
        faces: None,
    });
    assert!(validate_spec(&json!(spec), &cfg).ok);
    let html = compile_to_html(&spec, &tokens(&cfg), AssetCatalog::embedded()).html;
    assert_eq!(html.matches("data-fragment=").count(), 1);
    spec.fragment = None;
    assert!(codes(&validate_spec(&json!(spec), &cfg)).contains("unknown_asset"));
}
