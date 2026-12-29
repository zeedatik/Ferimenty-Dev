//! `validate_spec`: esquema + límites + coherencia con catálogo, plantilla y estilo.
//! Códigos estables: schema, text_overflow, empty_title, unreadable_at_576, low_contrast,
//! out_of_safe_zone, too_many_cast, too_many_props, too_many_marks, duration_out_of_range,
//! fragment_rejected, missing_fragment, unknown_asset, unknown_token, unknown_style, bad_slot,
//! slot_conflict, bad_hero, html_not_supported (errores); accent_not_found, template_mismatch,
//! aspect_mismatch (advertencias).

use crate::layout::{self, Item};
use crate::svg::sanitize_svg;
use ferimenty_domain::{SceneSpec, StyleConfig, ValidationIssue, ValidationReport};
use ferimenty_playbook::{AssetCatalog, SCENE_SCHEMA, StyleTokens, TemplateDef};
use jsonschema::error::ValidationErrorKind as K;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::OnceLock;

pub const MAX_WORDS: usize = 7;
const FRAGMENT_SLOTS: &[&str] = &["prop-1", "prop-2", "prop-3", "center"];

pub(crate) fn issue(
    code: &str,
    path: &str,
    message: impl Into<String>,
    hint: &str,
    fix: Option<Value>,
) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message: message.into(),
        hint: (!hint.is_empty()).then(|| hint.to_string()),
        fix,
    }
}

fn validator() -> &'static jsonschema::Validator {
    static V: OnceLock<jsonschema::Validator> = OnceLock::new();
    V.get_or_init(|| {
        let schema: Value = serde_json::from_str(SCENE_SCHEMA).expect("scene.schema.json");
        jsonschema::validator_for(&schema).expect("esquema compilable")
    })
}

fn schema_issues(spec: &Value, errors: &mut Vec<ValidationIssue>) {
    let mut seen = std::collections::BTreeSet::new();
    for e in validator().iter_errors(spec) {
        let path = e.instance_path().to_string();
        let msg = e.to_string();
        let (code, hint) = match (e.kind(), path.as_str()) {
            (K::MaxItems { .. }, "/cast") => (
                "too_many_cast",
                "maximo 3 personajes (el heroe y hasta dos secundarios)",
            ),
            (K::MaxItems { .. }, "/props") => ("too_many_props", "maximo 3 props"),
            (K::MaxItems { .. }, "/marks") => ("too_many_marks", "maximo 4 marcas"),
            (K::MaxLength { .. }, "/title/text") => (
                "text_overflow",
                "title.text a <= 5 palabras y <= 64 caracteres",
            ),
            (K::MaxLength { .. }, "/chip") => ("text_overflow", "chip a <= 28 caracteres"),
            (K::Minimum { .. } | K::Maximum { .. }, "/est_duration" | "/duration") => (
                "duration_out_of_range",
                "est_duration entre 1.5 y 8 segundos",
            ),
            (K::MaxLength { .. }, "/fragment/svg") => ("fragment_rejected", "fragmento <= 16 KB"),
            _ => (
                "schema",
                "respeta el esquema: campos y enums cerrados, sin campos extra",
            ),
        };
        if seen.insert((code, path.clone())) {
            errors.push(issue(code, &path, msg, hint, None));
        }
    }
}

fn contrast_of(st: &StyleTokens, a: &str, b: &str) -> Option<f32> {
    Some(ferimenty_playbook::contrast(st.color(a)?, st.color(b)?))
}

fn re_tok() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"var\(--([a-z][a-z0-9-]*)\)").expect("regex"))
}

fn fragment_issues(
    spec: &SceneSpec,
    st: &StyleTokens,
    cat: &AssetCatalog,
    errors: &mut Vec<ValidationIssue>,
) {
    let Some(f) = &spec.fragment else { return };
    if !FRAGMENT_SLOTS.contains(&f.slot.as_str()) {
        errors.push(issue(
            "bad_slot",
            "/fragment/slot",
            format!("slot de fragmento `{}` no existe", f.slot),
            "usa prop-1, prop-2, prop-3 o center",
            Some(json!({"path": "/fragment/slot", "value": "prop-1"})),
        ));
    }
    match sanitize_svg(&f.svg) {
        Err(v) => errors.extend(v),
        Ok(clean) => {
            for c in re_tok().captures_iter(&clean) {
                let name = &c[1];
                let ok = name == "ink"
                    || name
                        .strip_prefix("tok-")
                        .is_some_and(|t| st.color(t).is_some());
                if !ok {
                    errors.push(issue(
                        "fragment_rejected",
                        "/fragment/svg",
                        format!("color `var(--{name})` fuera del preset"),
                        "colores solo var(--tok-*) del preset y var(--ink)",
                        None,
                    ));
                }
            }
            let own: Vec<&str> = clean
                .split(" id=\"")
                .skip(1)
                .filter_map(|s| s.split('"').next())
                .collect();
            for h in clean
                .split("href=\"#")
                .skip(1)
                .filter_map(|s| s.split('"').next())
            {
                if !own.contains(&h) && cat.resolve_ref(h).is_none() {
                    errors.push(issue(
                        "fragment_rejected",
                        "/fragment/svg",
                        format!("<use href=\"#{h}\"> no existe en la biblioteca"),
                        "usa solo simbolos de la biblioteca (flor, campana, alerta, ...)",
                        None,
                    ));
                }
            }
        }
    }
}

fn slot_issues(spec: &SceneSpec, tpl: &TemplateDef, vert: bool, errors: &mut Vec<ValidationIssue>) {
    let lay = if vert { &tpl.v } else { &tpl.h };
    let mut used: Vec<&str> = Vec::new();
    for (i, c) in spec.cast.iter().enumerate() {
        let p = format!("/cast/{i}/slot");
        if !lay.cast.contains_key(&c.slot) {
            let first = lay.cast.keys().next().cloned().unwrap_or_default();
            errors.push(issue(
                "bad_slot",
                &p,
                format!("slot `{}` no existe en `{}`", c.slot, tpl.id),
                &format!(
                    "slots de reparto: {}",
                    lay.cast.keys().cloned().collect::<Vec<_>>().join(", ")
                ),
                Some(json!({"path": p, "value": first})),
            ));
        } else if used.contains(&c.slot.as_str()) {
            errors.push(issue(
                "slot_conflict",
                &p,
                format!("dos personajes en `{}`", c.slot),
                "un personaje por slot",
                None,
            ));
        }
        used.push(&c.slot);
    }
    let mut used: Vec<&str> = Vec::new();
    for (i, c) in spec.props.iter().enumerate() {
        let p = format!("/props/{i}/slot");
        if !lay.props.contains_key(&c.slot) {
            let first = lay.props.keys().next().cloned().unwrap_or_default();
            errors.push(issue(
                "bad_slot",
                &p,
                format!("slot `{}` no existe en `{}`", c.slot, tpl.id),
                &format!(
                    "slots de props: {}",
                    lay.props.keys().cloned().collect::<Vec<_>>().join(", ")
                ),
                Some(json!({"path": p, "value": first})),
            ));
        } else if used.contains(&c.slot.as_str()) {
            errors.push(issue(
                "slot_conflict",
                &p,
                format!("dos props en `{}`", c.slot),
                "un prop por slot",
                None,
            ));
        }
        used.push(&c.slot);
    }
}

fn asset_issues(spec: &SceneSpec, cat: &AssetCatalog, errors: &mut Vec<ValidationIssue>) {
    let bad = |errors: &mut Vec<ValidationIssue>,
               path: String,
               what: &str,
               v: &str,
               list: Vec<&String>,
               default: &str| {
        let hint = format!(
            "{what} de la lista: {}",
            list.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        errors.push(issue(
            "unknown_asset",
            &path,
            format!("{what} `{v}` no existe"),
            &hint,
            Some(json!({"path": path, "value": default})),
        ));
    };
    for (i, c) in spec.cast.iter().enumerate() {
        if !cat.cast.contains_key(&c.id) {
            bad(
                errors,
                format!("/cast/{i}/id"),
                "personaje",
                &c.id,
                cat.cast.keys().collect(),
                "cuerpo",
            );
        }
        if !cat.poses.contains(&c.pose) {
            bad(
                errors,
                format!("/cast/{i}/pose"),
                "pose",
                &c.pose,
                cat.poses.iter().collect(),
                "front",
            );
        }
        if !cat.expressions.contains(&c.expression) {
            bad(
                errors,
                format!("/cast/{i}/expression"),
                "expresion",
                &c.expression,
                cat.expressions.iter().collect(),
                "neutral",
            );
        }
        if let Some(body) = &c.body
            && !cat.bodies.contains_key(body)
        {
            bad(
                errors,
                format!("/cast/{i}/body"),
                "cuerpo",
                body,
                cat.bodies.keys().collect(),
                "",
            );
        }
        if let Some(outfit) = &c.outfit
            && !cat.outfits.contains_key(outfit)
        {
            bad(
                errors,
                format!("/cast/{i}/outfit"),
                "atuendo",
                outfit,
                cat.outfits.keys().collect(),
                "",
            );
        }
    }
    if spec
        .bg
        .local_png
        .as_deref()
        .is_some_and(|png| crate::local_backdrop_uri(png).is_none())
    {
        errors.push(issue(
            "invalid_backdrop",
            "/bg/local_png",
            "Fondo PNG local inválido",
            "Regenera el fondo o elimina la capa local.",
            None,
        ));
    }
    if let Some(help) = &spec.bg.assistance
        && (spec.art.is_none()
            || spec.bg.scene.as_deref() != Some(help.place.as_str())
            || (!help.contacts.is_empty()
                && matches!(help.place.as_str(), "mar-abierto" | "bajo-agua")))
    {
        errors.push(issue("invalid_assistance", "/bg/assistance", "El fondo asistido requiere arte propio y el mismo lugar. El agua no admite apoyos en el suelo.", "Revisa el lugar y los contactos.", None));
    }
    if let Some(scene) = &spec.bg.scene
        && !cat.backdrops.contains_key(scene)
    {
        bad(
            errors,
            "/bg/scene".to_string(),
            "fondo",
            scene,
            cat.backdrops.keys().collect(),
            "",
        );
    }
    for (i, p) in spec.props.iter().enumerate() {
        let drawn = p.id == crate::DRAWN_PROP_ID
            && spec.fragment.is_some()
            && spec
                .props
                .iter()
                .filter(|p| p.id == crate::DRAWN_PROP_ID)
                .count()
                == 1;
        if !drawn && !cat.has_prop(&p.id) {
            bad(
                errors,
                format!("/props/{i}/id"),
                "prop",
                &p.id,
                cat.props.keys().collect(),
                "flor",
            );
        }
    }
    for (i, m) in spec.marks.iter().enumerate() {
        if !cat.marks.contains_key(m) {
            bad(
                errors,
                format!("/marks/{i}"),
                "marca",
                m,
                cat.marks.keys().collect(),
                "sweat",
            );
        }
    }
}

fn hero_ok(spec: &SceneSpec) -> bool {
    match spec.hero.split_once('.') {
        None => spec.hero == "title",
        Some(("cast", n)) => n.parse::<usize>().is_ok_and(|n| n < spec.cast.len()),
        Some(("props", n)) => n.parse::<usize>().is_ok_and(|n| n < spec.props.len()),
        _ => false,
    }
}

fn semantic(
    spec: &SceneSpec,
    style: &StyleConfig,
    st: &StyleTokens,
    report: &mut ValidationReport,
) {
    let cat = AssetCatalog::embedded();
    let (w, h) = style.size();
    let (wf, hf) = (w as f32, h as f32);
    let vert = layout::is_vertical(spec.aspect);
    let tpl = cat.template(spec.template);
    let lay = if vert { &tpl.v } else { &tpl.h };
    let errors = &mut report.errors;
    if spec.viewpoint.is_some()
        && (spec.cast.len() != 1
            || spec.art.is_some()
            || spec.fragment.is_some()
            || !crate::composition::is_composable(spec.template)
            || spec
                .composition
                .as_ref()
                .is_some_and(|c| c.staging.is_some())
            || !matches!(
                st.character_art,
                ferimenty_playbook::CharacterArt::Human | ferimenty_playbook::CharacterArt::Comic
            ))
    {
        errors.push(issue(
            "bad_viewpoint",
            "/viewpoint",
            "la orientación requiere una figura local sin otra acción física",
            "usa una figura en Simple y eficaz o Cómic cálido",
            Some(json!({"path":"/viewpoint","value":null})),
        ));
    }
    if let Some(staging) = spec.composition.as_ref().and_then(|c| c.staging) {
        use ferimenty_domain::Staging;
        let valid = crate::composition::is_composable(spec.template)
            && match staging {
                Staging::OnSurface { .. } => {
                    spec.cast.is_empty() && spec.props.len() == 1 && spec.hero == "props.0"
                }
                Staging::Riding => {
                    spec.cast.len() <= 1
                        && spec.props.iter().filter(|p| p.id == "ic-bike").count() == 1
                        && spec
                            .props
                            .iter()
                            .filter(|p| matches!(p.id.as_str(), "ic-car" | "ic-barrier-block"))
                            .count()
                            <= 1
                        && spec.props.iter().all(|p| {
                            matches!(p.id.as_str(), "ic-bike" | "ic-car" | "ic-barrier-block")
                        })
                }
                Staging::Facing | Staging::Conversation | Staging::Embrace | Staging::Handoff => {
                    matches!(
                        st.character_art,
                        ferimenty_playbook::CharacterArt::Human
                            | ferimenty_playbook::CharacterArt::Comic
                    ) && spec.cast.len() == 2
                        && spec.props.len() == usize::from(staging == Staging::Handoff)
                        && spec
                            .props
                            .iter()
                            .all(|p| !cat.grounded_props.contains_key(&p.id))
                        && spec
                            .cast
                            .iter()
                            .all(|c| c.body.as_deref() == Some("parado"))
                }
                Staging::OpenDoor
                | Staging::SitDown
                | Staging::PickUp
                | Staging::ClimbStairs
                | Staging::Hammer => {
                    matches!(
                        st.character_art,
                        ferimenty_playbook::CharacterArt::Human
                            | ferimenty_playbook::CharacterArt::Comic
                    ) && spec.cast.len() == 1
                        && spec.cast[0].body.as_deref() == Some("parado")
                        && spec.hero == "cast.0"
                        && spec.props.len() == usize::from(staging == Staging::PickUp)
                        && spec
                            .props
                            .iter()
                            .all(|p| !cat.grounded_props.contains_key(&p.id))
                }
                Staging::Presenting => {
                    matches!(spec.cast.len(), 1 | 2)
                        && spec.props.len() == 1
                        && spec.hero == "cast.0"
                        // Lo que se sostiene es el protagonista; lo demás queda a los lados.
                        || spec.cast.len() == 1 && spec.hero.starts_with("props.")
                }
                Staging::StepsIntoDepth | Staging::LookingOut => {
                    spec.cast.len() == 1 && spec.props.is_empty() && spec.hero == "cast.0"
                }
                Staging::Parked => {
                    spec.cast.is_empty()
                        && spec.props.iter().filter(|p| p.id == "ic-bike").count() == 1
                        && spec.props.len() <= 2
                        && spec
                            .props
                            .iter()
                            .all(|p| matches!(p.id.as_str(), "ic-bike" | "puerta" | "ic-door"))
                }
            };
        if !valid {
            errors.push(issue(
                "bad_staging",
                "/composition/staging",
                "los elementos de la escena no coinciden con la relación física",
                "usa la composición prevista para la relación física",
                Some(json!({"path": "/composition/staging", "value": null})),
            ));
        }
    }
    for (i, prop) in spec.props.iter().enumerate() {
        if let Some(tint) = &prop.tint
            // Los objetos ilustrados tiñen con su propio color, no con los tonos del preset.
            && !((ferimenty_playbook::objects::is_drawn(&prop.id)
                || cat.symbol(&format!("draw-{}", prop.id)).is_some())
                && ferimenty_playbook::objects::color_hex(tint).is_some())
            && (!st.colors.contains_key(tint)
                || (cat.symbol(&format!("draw-{}", prop.id)).is_none()
                    && !ferimenty_playbook::icons::Library::embedded().contains(&prop.id)))
        {
            let path = format!("/props/{i}/tint");
            errors.push(issue(
                "bad_prop_tint",
                &path,
                "el tono no existe o el dibujo no admite cambiar de color",
                "usa un color del preset en un dibujo con color configurable",
                Some(json!({"path": path, "value": null})),
            ));
        }
    }

    if spec.html.is_some() {
        errors.push(issue(
            "html_not_supported",
            "/html",
            "el modo HtmlExperimental no esta soportado todavia",
            "usa template y campos",
            Some(json!({"path": "/html", "value": null})),
        ));
    }
    if spec.style_ref != style.preset {
        errors.push(issue(
            "unknown_style",
            "/style_ref",
            format!(
                "style_ref `{}` no coincide con el estilo del proyecto `{}`",
                spec.style_ref, style.preset
            ),
            "style_ref igual al preset del proyecto",
            Some(json!({"path": "/style_ref", "value": style.preset})),
        ));
    }
    if spec.aspect != style.aspecto {
        report.warnings.push(issue(
            "aspect_mismatch",
            "/aspect",
            "el aspecto de la escena difiere del proyecto",
            "usa el aspecto del proyecto",
            None,
        ));
    }
    let errors = &mut report.errors;

    // fondo y contraste
    let bg = &spec.bg.token;
    if !st.bgs.contains_key(bg) {
        let d = st.phase_bg.values().next().cloned().unwrap_or_default();
        let fix = serde_json::to_value(spec.phase)
            .ok()
            .and_then(|p| p.as_str().and_then(|p| st.phase_bg.get(p).cloned()))
            .unwrap_or(d);
        errors.push(issue(
            "unknown_token",
            "/bg/token",
            format!("fondo `{bg}` no existe en el preset"),
            &format!(
                "fondos: {}",
                st.bgs.keys().cloned().collect::<Vec<_>>().join(", ")
            ),
            Some(json!({"path": "/bg/token", "value": fix})),
        ));
    }

    // titulo
    let text = spec.title.text.trim();
    let words = text.split_whitespace().count();
    if text.is_empty() {
        errors.push(issue(
            "empty_title",
            "/title/text",
            "titulo vacio",
            "title.text de 2 a 5 palabras",
            None,
        ));
    }
    if words > MAX_WORDS {
        let short: Vec<&str> = text.split_whitespace().take(MAX_WORDS).collect();
        errors.push(issue(
            "text_overflow",
            "/title/text",
            format!("{words} palabras (> {MAX_WORDS})"),
            "title.text a <= 5 palabras",
            Some(json!({"path": "/title/text", "value": short.join(" ")})),
        ));
    } else if !text.is_empty() {
        let tl = layout::layout_title(text, wf, hf, vert, st, &lay.title);
        if tl.unreadable {
            errors.push(issue(
                "unreadable_at_576",
                "/title/text",
                "una palabra es demasiado larga para leerse a 576x1024",
                "usa palabras mas cortas o quita palabras",
                None,
            ));
        } else if tl.overflow {
            errors.push(issue(
                "text_overflow",
                "/title/text",
                format!("no cabe en {} lineas", lay.title.max_lines),
                "title.text a <= 5 palabras",
                None,
            ));
        }
        report.metrics = json!({
            "title_lines": tl.lines.len(),
            "title_size_px": tl.size_px,
            "title_pct_height": (tl.size_px / hf * 1000.0).round() / 10.0,
            "title_px_at_576": (tl.size_px * 576.0 / wf.min(hf)).round(),
        });
    }
    let errors = &mut report.errors;
    if let Some(a) = spec.title.accent_word.as_deref().filter(|a| !a.is_empty()) {
        let found = text.split_whitespace().any(|x| {
            x.trim_matches(|c: char| !c.is_alphanumeric())
                .eq_ignore_ascii_case(a)
        });
        if !found {
            report.warnings.push(issue(
                "accent_not_found",
                "/title/accent_word",
                format!("`{a}` no aparece en el titulo"),
                "accent_word debe ser una palabra del titulo",
                None,
            ));
        } else if let Some(at) = st.accent_token(bg)
            && contrast_of(st, bg, at).is_some_and(|c| c < 3.0)
        {
            errors.push(issue(
                "low_contrast",
                "/title/accent_word",
                format!("el acento `{at}` tiene poco contraste sobre `{bg}`"),
                "quita accent_word (el contraste se corrige solo)",
                Some(json!({"path": "/title/accent_word", "value": null})),
            ));
        }
    }

    asset_issues(spec, cat, errors);
    slot_issues(spec, tpl, vert, errors);
    if !hero_ok(spec) {
        let v = if spec.cast.is_empty() {
            "title"
        } else {
            "cast.0"
        };
        errors.push(issue(
            "bad_hero",
            "/hero",
            format!("hero `{}` no apunta a nada", spec.hero),
            "hero: cast.N, props.N o title",
            Some(json!({"path": "/hero", "value": v})),
        ));
    }
    if spec.cast.len() > tpl.cast_max || spec.cast.len() < tpl.cast_min {
        report.warnings.push(issue(
            "template_mismatch",
            "/cast",
            format!(
                "`{}` espera entre {} y {} personajes",
                tpl.id, tpl.cast_min, tpl.cast_max
            ),
            "elige la plantilla segun el numero de personajes",
            None,
        ));
    }
    if spec.props.len() > tpl.props_max {
        report.warnings.push(issue(
            "template_mismatch",
            "/props",
            format!("`{}` admite {} props", tpl.id, tpl.props_max),
            "menos props",
            None,
        ));
    }
    let errors = &mut report.errors;
    if tpl.requires_fragment && spec.fragment.is_none() {
        errors.push(issue(
            "missing_fragment",
            "/fragment",
            "scene-vector necesita un fragmento SVG",
            "agrega fragment o usa otra plantilla",
            None,
        ));
    }
    fragment_issues(spec, st, cat, errors);

    // zona segura
    for it in crate::composition::place_all(spec, tpl, st, cat, wf, hf, vert) {
        if let Some(px) = layout::overflow_px(&it, wf, hf, vert, st) {
            report.errors.push(safe_issue(spec, &it, px));
        }
    }
    // composición (contrato v12): tamaño del héroe, vacío por cuadrante; solo avisos
    if !text.is_empty() && (spec.hero != "title" || crate::composition::is_info(spec.template)) {
        let (m, warnings) = crate::composition::check(spec, None, st, cat, wf, hf);
        report.warnings.extend(warnings);
        report.metrics["composition"] = json!({
            "shot": spec.composition.as_ref().map(|c| c.shot),
            "hero_h_pct": (m.hero_h_pct * 1000.0).round() / 10.0,
            "hero_w_pct": (m.hero_w_pct * 1000.0).round() / 10.0,
            "hero_area_pct": (m.hero_area_pct * 1000.0).round() / 10.0,
            "max_empty_pct": (m.max_empty_pct * 1000.0).round() / 10.0,
        });
    }
    info_issues(spec, cat, &mut report.errors);
    if spec.camera.movement != ferimenty_domain::CameraMove::None {
        let m = layout::focus_margin(layout::max_zoom(spec.camera.movement, spec.camera.amount));
        if let Some(f) = &spec.framing
            && [f.focus.x, f.focus.y]
                .iter()
                .any(|v| *v < m || *v > 1.0 - m)
        {
            report.errors.push(issue(
                "out_of_safe_zone",
                "/framing/focus",
                format!(
                    "con zoom el foco ({:.2}, {:.2}) se recorta (margen {m:.2})",
                    f.focus.x, f.focus.y
                ),
                "centra framing.focus o baja camera.amount",
                Some(json!({"path": "/framing/focus", "value": {"x": 0.5, "y": 0.5}})),
            ));
        }
    }
    report.metrics["cast"] = json!(spec.cast.len());
    report.metrics["props"] = json!(spec.props.len());
}

/// Paneles y figuras de las plantillas de información (contrato v12).
fn info_issues(spec: &SceneSpec, cat: &AssetCatalog, errors: &mut Vec<ValidationIssue>) {
    use ferimenty_domain::Template as T;
    let known = |id: &str| cat.cast.contains_key(id) || cat.has_prop(id);
    match spec.template {
        T::FlowSteps if !(2..=4).contains(&spec.panels.len()) => errors.push(issue(
            "missing_panels",
            "/panels",
            "flow-steps necesita de 2 a 4 pasos en `panels`",
            "panels: [{\"label\": \"DETECTAS\"}, ...]",
            None,
        )),
        T::CompareSplit if spec.panels.len() != 2 => errors.push(issue(
            "missing_panels",
            "/panels",
            "compare-split necesita exactamente 2 paneles",
            "panels: [{\"label\": \"ANTES\"}, {\"label\": \"DESPUES\"}]",
            None,
        )),
        T::DataFigures => match &spec.figures {
            None => errors.push(issue(
                "missing_figures",
                "/figures",
                "data-figures necesita `figures`",
                "figures: {\"total\": 10, \"highlighted\": 9, \"icon\": \"doctor\"}",
                None,
            )),
            Some(f) => {
                if f.highlighted > f.total {
                    errors.push(issue(
                        "bad_figures",
                        "/figures/highlighted",
                        "highlighted no puede superar a total",
                        "highlighted <= total",
                        Some(json!({"path": "/figures/highlighted", "value": f.total})),
                    ));
                }
                if !known(&f.icon) {
                    errors.push(issue(
                        "unknown_asset",
                        "/figures/icon",
                        format!("icono `{}` no existe", f.icon),
                        "id de personaje o de prop del catalogo",
                        Some(json!({"path": "/figures/icon", "value": "cuerpo"})),
                    ));
                }
            }
        },
        _ => {}
    }
    for (i, p) in spec.panels.iter().enumerate() {
        if let Some(icon) = p.icon.as_deref().filter(|ic| !known(ic)) {
            errors.push(issue(
                "unknown_asset",
                &format!("/panels/{i}/icon"),
                format!("icono `{icon}` no existe"),
                "id de personaje o de prop del catalogo, o null",
                Some(json!({"path": format!("/panels/{i}/icon"), "value": null})),
            ));
        }
    }
}

fn safe_issue(spec: &SceneSpec, it: &Item, px: f32) -> ValidationIssue {
    let (path, fix) = if it.is_cast {
        let s = (spec.cast[it.idx].scale * (1.0 - px / it.size.max(1.0) * 2.2)).clamp(0.3, 1.0);
        (
            format!("/cast/{}/scale", it.idx),
            Some(
                json!({"path": format!("/cast/{}/scale", it.idx), "value": (s * 10.0).floor() / 10.0}),
            ),
        )
    } else {
        (format!("/props/{}/slot", it.idx), None)
    };
    issue(
        "out_of_safe_zone",
        &path,
        format!("se sale {px:.0}px de la zona segura"),
        "mover a otro slot o reducir scale",
        fix,
    )
}

/// Valida una spec (JSON) contra el esquema v1, los límites del playbook y el estilo.
pub fn validate_spec(spec: &Value, style: &StyleConfig) -> ValidationReport {
    let mut report = ValidationReport {
        metrics: json!({}),
        ..Default::default()
    };
    let tokens = match StyleTokens::load(&style.preset, style.acento.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            let code = if style.acento.is_some() && StyleTokens::load(&style.preset, None).is_ok() {
                "unknown_token"
            } else {
                "unknown_style"
            };
            report.errors.push(issue(
                code,
                "/style",
                e,
                "usa un preset y un acento del catalogo",
                None,
            ));
            report.ok = false;
            return report;
        }
    };
    schema_issues(spec, &mut report.errors);
    match serde_json::from_value::<SceneSpec>(spec.clone()) {
        Ok(s) => semantic(&s, style, &tokens, &mut report),
        Err(e) if report.errors.is_empty() => {
            report.errors.push(issue(
                "schema",
                "",
                e.to_string(),
                "respeta el esquema",
                None,
            ));
        }
        Err(_) => {}
    }
    report.ok = report.errors.is_empty();
    report
}
