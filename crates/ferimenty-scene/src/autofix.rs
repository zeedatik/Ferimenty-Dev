//! `autofix`: correcciones deterministas SIN LLM (recortar, bajar scale/amount, quitar acento...).

use crate::fallback::fit_title;
use crate::layout;
use ferimenty_domain::{CameraMove, SceneSpec, Template, ValidationReport};
use ferimenty_playbook::{AssetCatalog, StyleTokens};

fn index_of(path: &str, prefix: &str) -> Option<usize> {
    path.strip_prefix(prefix)?.split('/').next()?.parse().ok()
}

fn fix_slots(spec: &mut SceneSpec, log: &mut Vec<String>) {
    let cat = AssetCatalog::embedded();
    let tpl = cat.template(spec.template);
    let lay = if layout::is_vertical(spec.aspect) {
        &tpl.v
    } else {
        &tpl.h
    };
    let mut taken: Vec<String> = Vec::new();
    let mut keep = Vec::new();
    for mut c in std::mem::take(&mut spec.cast) {
        if lay.cast.contains_key(&c.slot) && !taken.contains(&c.slot) {
            taken.push(c.slot.clone());
            keep.push(c);
        } else if let Some(s) = lay.cast.keys().find(|k| !taken.contains(k)) {
            log.push(format!("cast slot `{}` -> `{s}`", c.slot));
            c.slot = s.clone();
            taken.push(s.clone());
            keep.push(c);
        } else {
            log.push(format!("personaje `{}` quitado: sin slot libre", c.id));
        }
    }
    spec.cast = keep;
    let mut taken: Vec<String> = Vec::new();
    let mut keep = Vec::new();
    for mut p in std::mem::take(&mut spec.props) {
        if lay.props.contains_key(&p.slot) && !taken.contains(&p.slot) {
            taken.push(p.slot.clone());
            keep.push(p);
        } else if let Some(s) = lay.props.keys().find(|k| !taken.contains(k)) {
            log.push(format!("prop slot `{}` -> `{s}`", p.slot));
            p.slot = s.clone();
            taken.push(s.clone());
            keep.push(p);
        } else {
            log.push(format!("prop `{}` quitado: sin slot libre", p.id));
        }
    }
    spec.props = keep;
}

/// Aplica las correcciones automáticas que el informe pide. Devuelve la spec y la lista de cambios.
pub fn autofix(spec: SceneSpec, report: &ValidationReport) -> (SceneSpec, Vec<String>) {
    let mut s = spec;
    let mut log: Vec<String> = Vec::new();
    let cat = AssetCatalog::embedded();
    let st = StyleTokens::load(&s.style_ref, None)
        .or_else(|_| StyleTokens::load("simple-eficaz", None))
        .expect("estilo");
    let has = |c: &str| report.errors.iter().any(|e| e.code == c);
    let mut removed_cast: Vec<usize> = Vec::new();
    let (mut rm_props, mut rm_marks): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());

    for e in &report.errors {
        match e.code.as_str() {
            "unknown_asset" if e.path == "/bg/scene" => {
                log.push(format!(
                    "fondo `{}` desconocido quitado",
                    s.bg.scene.take().unwrap_or_default()
                ));
            }
            "unknown_asset" => {
                if let Some(i) = index_of(&e.path, "/cast/") {
                    let Some(c) = s.cast.get_mut(i) else { continue };
                    // Si el plano ya tiene un objeto protagonista, no se inventa una persona.
                    if e.path.ends_with("/id")
                        && s.hero.starts_with("props.")
                        && AssetCatalog::embedded().template(s.template).cast_min == 0
                    {
                        log.push(format!("personaje `{}` quitado", c.id));
                        removed_cast.push(i);
                    } else if e.path.ends_with("/id") {
                        log.push(format!("personaje `{}` -> cuerpo", c.id));
                        c.id = "cuerpo".into();
                    } else if e.path.ends_with("/outfit") {
                        log.push(format!(
                            "atuendo `{}` desconocido quitado",
                            c.outfit.take().unwrap_or_default()
                        ));
                    } else if e.path.ends_with("/body") {
                        log.push(format!(
                            "cuerpo `{}` desconocido quitado",
                            c.body.take().unwrap_or_default()
                        ));
                    } else if e.path.ends_with("/pose") {
                        log.push(format!("pose `{}` -> front", c.pose));
                        c.pose = "front".into();
                    } else {
                        log.push(format!("expresion `{}` -> neutral", c.expression));
                        c.expression = "neutral".into();
                    }
                } else if let Some(i) = index_of(&e.path, "/props/") {
                    rm_props.push(i);
                } else if let Some(i) = index_of(&e.path, "/marks/") {
                    rm_marks.push(i);
                }
            }
            "unknown_token" if e.path == "/bg/token" => {
                if let Some(t) = st.phase_bg.get(crate::fallback::phase_key(s.phase)) {
                    log.push(format!("fondo `{}` -> `{t}`", s.bg.token));
                    s.bg.token = t.clone();
                }
            }
            "low_contrast" => {
                if s.title.accent_word.take().is_some() {
                    log.push("accent_word quitado por contraste".into());
                }
            }
            "duration_out_of_range" => {
                s.est_duration = s.est_duration.clamp(1.5, 8.0);
                s.duration = s.duration.map(|d| d.clamp(1.5, 8.0));
                log.push("duracion ajustada a [1.5, 8]".into());
            }
            _ => {}
        }
    }
    for &i in removed_cast.iter().rev() {
        if i < s.cast.len() {
            s.cast.remove(i);
        }
    }
    for i in rm_props.into_iter().rev() {
        if i < s.props.len() {
            log.push(format!("prop `{}` desconocido quitado", s.props[i].id));
            s.props.remove(i);
        }
    }
    for i in rm_marks.into_iter().rev() {
        if i < s.marks.len() {
            s.marks.remove(i);
            log.push("marca desconocida quitada".into());
        }
    }
    if has("too_many_cast") && s.cast.len() > 3 {
        removed_cast.extend(3..s.cast.len());
        s.cast.truncate(3);
        log.push("reparto recortado a 3".into());
    }
    if has("too_many_props") {
        s.props.truncate(3);
        log.push("props recortados a 3".into());
    }
    if has("too_many_marks") {
        s.marks.truncate(4);
        log.push("marcas recortadas a 4".into());
    }
    if has("fragment_rejected") && s.fragment.is_some() {
        s.fragment = None;
        log.push("fragmento rechazado quitado".into());
    }
    if s.template == Template::SceneVector && s.fragment.is_none() {
        s.template = if s.cast.is_empty() {
            Template::QuoteCard
        } else {
            Template::SoloReaction
        };
        log.push(format!(
            "plantilla scene-vector sin fragmento -> {:?}",
            s.template
        ));
    }
    if has("bad_slot")
        || has("slot_conflict")
        || s.template != Template::SceneVector
            && report.errors.iter().any(|e| e.code == "fragment_rejected")
    {
        fix_slots(&mut s, &mut log);
    }
    if has("html_not_supported") {
        s.html = None;
    }
    if has("unknown_style") {
        // style_ref lo decide el proyecto; se normaliza a un preset que existe.
        if StyleTokens::load(&s.style_ref, None).is_err() {
            s.style_ref = "simple-eficaz".into();
            log.push("style_ref -> simple-eficaz".into());
        }
    }

    // texto
    let (w, h) = s.aspect.size();
    let vert = layout::is_vertical(s.aspect);
    let tpl = cat.template(s.template);
    let lay = if vert { &tpl.v } else { &tpl.h };
    if has("text_overflow") || has("unreadable_at_576") || has("empty_title") {
        let fitted = fit_title(&s.title.text, &st, &lay.title, s.aspect);
        if fitted != s.title.text.to_uppercase() || fitted != s.title.text {
            log.push(format!("titulo `{}` -> `{fitted}`", s.title.text));
            s.title.text = fitted;
        }
        if let Some(a) = s.title.accent_word.clone()
            && !s.title.text.to_uppercase().contains(&a.to_uppercase())
        {
            s.title.accent_word = None;
        }
    }
    if let Some(c) = s.chip.clone()
        && c.chars().count() > 28
    {
        s.chip = Some(
            c.chars()
                .take(28)
                .collect::<String>()
                .trim_end()
                .to_string(),
        );
        log.push("chip recortado a 28".into());
    }
    let _ = (w, h);

    // zona segura: baja scale paso a paso; si es un prop, lo mueve a un slot libre
    if has("out_of_safe_zone") {
        let (wf, hf) = (w as f32, h as f32);
        for _ in 0..24 {
            let items = crate::composition::place_all(&s, tpl, &st, cat, wf, hf, vert);
            let Some(it) = items
                .iter()
                .find(|i| layout::overflow_px(i, wf, hf, vert, &st).is_some())
            else {
                break;
            };
            if let Some(c) = s.composition.as_mut()
                && crate::composition::is_composable(s.template)
            {
                // composición: se baja el plano (el tamaño sale del plano, no de `scale`)
                use ferimenty_domain::ShotScale as S;
                let next = match c.shot {
                    S::PrimerPlano => S::Medio,
                    S::Medio => S::General,
                    S::General => break,
                };
                log.push(format!("plano {:?} -> {next:?} por zona segura", c.shot));
                c.shot = next;
            } else if it.is_cast {
                let c = &mut s.cast[it.idx];
                c.scale = ((c.scale - 0.1) * 10.0).round() / 10.0;
                log.push(format!("scale de cast.{} -> {}", it.idx, c.scale));
                if c.scale < 0.3 {
                    c.scale = 0.3;
                    break;
                }
            } else {
                s.props.remove(it.idx);
                log.push("prop fuera de zona segura quitado".into());
            }
        }
        if s.camera.movement != CameraMove::None {
            let m = layout::focus_margin(layout::max_zoom(s.camera.movement, s.camera.amount));
            if let Some(f) = &mut s.framing
                && [f.focus.x, f.focus.y]
                    .iter()
                    .any(|v| *v < m || *v > 1.0 - m)
            {
                f.focus.x = f.focus.x.clamp(m, 1.0 - m);
                f.focus.y = f.focus.y.clamp(m, 1.0 - m);
                log.push("framing.focus acercado al centro".into());
            }
        }
    }

    // hero siempre apunta a algo
    let hero_ok = match s.hero.split_once('.') {
        None => s.hero == "title",
        Some(("cast", n)) => n.parse::<usize>().is_ok_and(|n| n < s.cast.len()),
        Some(("props", n)) => n.parse::<usize>().is_ok_and(|n| n < s.props.len()),
        _ => false,
    };
    if !hero_ok {
        s.hero = if s.cast.is_empty() {
            "title".into()
        } else {
            "cast.0".into()
        };
        log.push(format!("hero -> {}", s.hero));
    }
    (s, log)
}

#[cfg(test)]
mod person_tests {
    use super::*;

    #[test]
    fn an_unknown_figure_beside_a_hero_object_is_not_replaced_by_a_person() {
        let style = ferimenty_domain::StyleConfig::default();
        let beat: ferimenty_domain::Beat = serde_json::from_value(serde_json::json!({
            "id": "b01", "texto_narracion": "Un globo sube.", "concepto": "globo", "tipo": "prop",
            "emocion": "neutral", "fase": "gancho", "duracion_estimada_seg": 4.0,
            "personajes_presentes": []
        }))
        .unwrap();
        let mut spec = crate::fallback_spec(&beat, &style);
        spec.hero = "props.0".into();
        spec.cast = serde_json::from_value(serde_json::json!([
            {"id":"globo","slot":"below-left","pose":"front","expression":"neutral","scale":1.0}
        ]))
        .unwrap();
        let report = crate::validate_spec(&serde_json::json!(spec), &style);
        let (fixed, _) = autofix(spec, &report);
        assert!(fixed.cast.is_empty());
    }
}
