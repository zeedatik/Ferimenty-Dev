//! Dibuja un elemento que quedó fuera del catálogo con capas de formas y colores del preset.

use super::scene_drawing_shapes::recipe_layers;
use crate::core::Ctx;
use crate::llm::system_prompt;
use crate::stages::issue;
use ferimenty_domain::{
    ActionSource, Anchor, BeatType, Composition, FerimentyError, Fragment, PropRef, SceneBrief,
    SceneDirection, SceneSpec, ShotScale, StyleConfig, ValidationReport,
};
use ferimenty_playbook::brief::fold;
use ferimenty_playbook::fidelity::{catalog_gap, narration_gaps, resolve_element};
use ferimenty_ports::{ChatRequest, LlmRole, Thinking};
use ferimenty_scene::{AssetCatalog, DRAWN_PROP_ID, StyleTokens, validate_spec};
use serde_json::{Value, json};
use std::fmt::Write;

fn fragment(layers: &Value, tokens: &StyleTokens, background: &str) -> Option<Fragment> {
    let layers = layers.as_array()?;
    if !(4..=14).contains(&layers.len()) {
        return None;
    }
    let mut svg = String::new();
    for layer in layers {
        let color = layer.get("color")?.as_str()?;
        let hex = tokens.color(color)?;
        let color = if tokens.color(background) == Some(hex) {
            tokens.bgs.get(background)?.text.as_str()
        } else {
            color
        };
        let coords = layer.get("xy")?.as_array()?;
        if coords.len() > 24 {
            return None;
        }
        let coords: Vec<_> = coords
            .iter()
            .map(|v| v.as_u64().filter(|n| *n <= 100))
            .collect::<Option<_>>()?;
        let fill = format!("var(--tok-{color})");
        match (layer.get("shape")?.as_str()?, coords.as_slice()) {
            ("ellipse", [cx, cy, rx, ry])
                if (1..100).contains(cx) && (1..100).contains(cy) && *rx > 0 && *ry > 0 =>
            {
                let rx = (*rx).min(*cx).min(100 - cx);
                let ry = (*ry).min(*cy).min(100 - cy);
                let _ = write!(
                    svg,
                    r#"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill}"/>"#
                );
            }
            ("rect", [x, y, w, h]) if *x < 100 && *y < 100 && *w > 0 && *h > 0 => {
                let w = (*w).min(100 - x);
                let h = (*h).min(100 - y);
                let _ = write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{fill}"/>"#
                );
            }
            ("polygon", points) if points.len() >= 6 && points.len() % 2 == 0 => {
                let points = points
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| format!("{},{}", p[0], p[1]))
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = write!(svg, r#"<polygon points="{points}" fill="{fill}"/>"#);
            }
            _ => return None,
        }
    }
    Some(Fragment {
        slot: "center".into(),
        viewbox: "0 0 100 100".into(),
        svg,
    })
}

fn illustration(drawing: &Value, tokens: &StyleTokens, background: &str) -> Option<Fragment> {
    if drawing["recipe"].as_str() == Some("free") {
        return fragment(&drawing["layers"], tokens, background);
    }
    let body = drawing["body"].as_str()?;
    let detail = drawing["detail"].as_str()?;
    let line = if tokens.colors.contains_key("ink") {
        "ink"
    } else {
        tokens.bgs.get(background)?.text.as_str()
    };
    let layers = recipe_layers(drawing, body, detail, line)?;
    fragment(&layers, tokens, background)
}

pub(super) async fn fill_gap(
    ctx: &Ctx,
    brief: &SceneBrief,
    style: &StyleConfig,
    tokens: &StyleTokens,
    direction: Option<&SceneDirection>,
    spec: &mut SceneSpec,
    report: &mut ValidationReport,
) -> Result<(), FerimentyError> {
    if spec.fragment.is_some() || ctx.inner.d.llm.describe().adapter == "fake" {
        return Ok(());
    }
    let action = direction.and_then(|d| d.visual_action.as_ref());
    let fallback_subject = (action.is_none() && brief.beat.kind == BeatType::Prop)
        .then_some(brief.beat.concept.as_str());
    let missing_subject = action
        .map(|a| a.subject.as_str())
        .or(fallback_subject)
        .filter(|subject| {
            !subject.trim().is_empty() && resolve_element(subject, brief).kind.is_none()
        });
    let mut candidates: Vec<String> = missing_subject.into_iter().map(str::to_owned).collect();
    if let Some(action) = action {
        candidates.extend(
            action
                .resolved
                .iter()
                .filter(|r| r.kind.is_none() && Some(r.text.as_str()) != missing_subject)
                .map(|r| r.text.clone()),
        );
    }
    for gap in narration_gaps(&brief.beat.narration) {
        if !candidates.contains(&gap) {
            candidates.push(gap);
        }
    }
    candidates.truncate(6);
    let tpl = AssetCatalog::embedded().template(spec.template);
    if candidates.is_empty() || tpl.props_max == 0 {
        return Ok(());
    }
    let layout = if matches!(spec.aspect, ferimenty_domain::Aspect::Horizontal) {
        &tpl.h
    } else {
        &tpl.v
    };
    let mut slots = Vec::new();
    if spec.props.len() < tpl.props_max.min(3) {
        let mut free: Vec<_> = layout
            .props
            .iter()
            .filter(|(slot, _)| {
                !spec.props.iter().any(|p| p.slot == **slot)
                    && !spec.cast.iter().any(|c| c.slot == **slot)
            })
            .collect();
        free.sort_by(|(_, a), (_, b)| b[2].total_cmp(&a[2]));
        slots.extend(
            free.into_iter()
                .map(|(slot, _)| (slot, spec.props.len(), false)),
        );
    }
    // En un plano lleno, se pueden reemplazar apoyos secundarios. Si falta el sujeto,
    // también pueden ceder su sitio los símbolos elegidos automáticamente para sus detalles.
    if let Some(direction) = direction {
        slots.extend(spec.props.iter().enumerate().rev().filter_map(|(i, prop)| {
            let resolved =
                action.and_then(|a| a.resolved.iter().find(|r| r.id.as_ref() == Some(&prop.id)));
            let pinned = resolved.is_some_and(|r| r.via.as_deref() == Some("user"));
            let explicit = direction.props.contains(&prop.id) || pinned;
            (!explicit
                && spec.hero != format!("props.{i}")
                && (resolved.is_none() || missing_subject.is_some()))
            .then_some((&prop.slot, i, resolved.is_some()))
        }));
    }
    if slots.is_empty() {
        return Ok(());
    }

    let palette: Vec<_> = tokens.colors.keys().collect();
    let request = ChatRequest {
        role: LlmRole::SceneIllustrator,
        system: system_prompt("dibujante_escena"),
        user: format!(
            "beat_id: {}\n{}",
            brief.beat.id,
            json!({
                "narracion": brief.beat.narration,
                "accion_visual": action,
                "indicacion_usuario": direction.and_then(|d| d.user_note.as_deref()),
                "direccion": direction.map(|d| &d.action),
                "candidatos": candidates,
                "paleta": tokens.colors,
                "fondo": spec.bg.token,
            })
        ),
        json_schema: Some(json!({
            "type":"object","additionalProperties":false,"required":["candidate","recipe","features","body","detail","layers"],
            "properties":{
                "recipe":{"enum":["quadruped","horn-base","appliance","free","none"]},
                "features":{"type":"object","additionalProperties":false,"required":["muzzle","tail","ears","disc"],"properties":{
                    "muzzle":{"enum":["round","long","bill"]},
                    "tail":{"enum":["short","long","paddle"]},
                    "ears":{"type":"boolean"},
                    "disc":{"type":"boolean"}
                }},
                "body":{"enum":palette},
                "detail":{"enum":palette},
                "candidate":{"type":"integer","minimum":0,"maximum":candidates.len()-1},
                "layers":{"type":"array","maxItems":14,"items":{
                    "type":"object","additionalProperties":false,"required":["part","shape","xy","color"],
                    "properties":{
                        "part":{"type":"string","maxLength":32},
                        "shape":{"enum":["ellipse","rect","polygon"]},
                        "xy":{"type":"array","minItems":4,"maxItems":24,"items":{"type":"integer","minimum":0,"maximum":100}},
                        "color":{"enum":palette}
                    }
                }}
            }
        })),
        temperature: 0.25,
        max_tokens: 1400,
        thinking: Thinking::Off,
        stream_to: None,
    };
    let result = ctx.inner.d.llm.chat(request, &ctx.cancel).await;
    if ctx.cancelled() || matches!(result, Err(FerimentyError::Cancelled)) {
        return Err(FerimentyError::Cancelled);
    }
    let drawing = result
        .ok()
        .filter(|r| !r.truncated)
        .and_then(|r| serde_json::from_str::<Value>(&r.content).ok());
    if let Some(drawing) = drawing
        && let Some(index) = drawing["candidate"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
        && let Some(label) = candidates.get(index)
        && let Some(fragment) = illustration(&drawing, tokens, &spec.bg.token)
    {
        let is_subject = missing_subject.is_some_and(|subject| fold(subject) == fold(label));
        let isolated = is_subject
            && brief.cast.is_empty()
            && direction.is_none_or(|d| d.cast.is_empty() && d.props.is_empty())
            && action.is_none_or(|a| {
                a.source != ActionSource::User
                    && !a.resolved.iter().any(|r| r.via.as_deref() == Some("user"))
            });
        for (slot, index, only_subject) in slots {
            if only_subject && !is_subject {
                continue;
            }
            let mut composed = spec.clone();
            composed.fragment = Some(fragment.clone());
            if is_subject {
                composed.hero = format!("props.{index}");
                composed.composition.get_or_insert(Composition {
                    shot: ShotScale::Medio,
                    anchor: Anchor::Center,
                    floor: false,
                });
            }
            let prop = PropRef {
                id: DRAWN_PROP_ID.into(),
                slot: slot.clone(),
            };
            if index == composed.props.len() {
                composed.props.push(prop);
            } else {
                composed.props[index] = prop;
            }
            if isolated {
                composed.cast.clear();
                composed.marks.clear();
                composed.motion = None;
                composed.props.retain(|prop| prop.id == DRAWN_PROP_ID);
                composed.hero = "props.0".into();
                composed.composition = Some(Composition {
                    shot: ShotScale::PrimerPlano,
                    anchor: Anchor::Center,
                    floor: false,
                });
            }
            let mut checked = validate_spec(&json!(composed), style);
            if !checked.ok && is_subject && !isolated {
                composed.hero.clone_from(&spec.hero);
                composed.composition.clone_from(&spec.composition);
                checked = validate_spec(&json!(composed), style);
            }
            if checked.ok {
                let replaced = spec.props.get(index);
                let gap = catalog_gap(label);
                report.warnings.retain(|w| {
                    (w.code != gap.code || w.message != gap.message)
                        && !(isolated && w.code == "coverage_imposed")
                        && !replaced.is_some_and(|prop| {
                            w.code == "coverage_imposed"
                                && w.message.contains(&format!("(prop {})", prop.id))
                        })
                });
                *spec = composed;
                if let (Some(metrics), Some(updated)) =
                    (report.metrics.as_object_mut(), checked.metrics.as_object())
                {
                    metrics.extend(updated.clone());
                }
                report.warnings.push(issue(
                    "local_drawing",
                    "/fragment",
                    format!("Dibujo local de «{label}». Revisa su parecido con lo que pediste."),
                    None,
                ));
                return Ok(());
            }
        }
    }
    report.warnings.push(issue(
        "local_drawing_unavailable",
        "/fragment",
        "El modelo local no entregó un dibujo que se pudiera colocar en esta escena.",
        Some("puedes precisar los rasgos en el prompt de imagen y regenerar"),
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_render_as_valid_svg_in_each_preset() {
        for (preset, background) in [
            ("simple-eficaz", "teal"),
            ("comic-warm", "sepia"),
            ("flat-night", "carbon"),
            ("hud-dark", "carbon"),
        ] {
            let tokens = StyleTokens::load(preset, None).unwrap();
            let bg = if tokens.bgs.contains_key(background) {
                background
            } else {
                tokens.bgs.keys().next().unwrap()
            };
            let colors: Vec<_> = tokens.colors.keys().take(2).collect();
            for recipe in ["quadruped", "horn-base", "appliance"] {
                let drawing = json!({
                    "recipe":recipe,
                    "features":{"muzzle":"bill","tail":"paddle","ears":true,"disc":true},
                    "body":colors[0], "detail":colors[1]
                });
                let svg = illustration(&drawing, &tokens, bg).unwrap().svg;
                assert!(
                    ferimenty_scene::sanitize_svg(&svg).is_ok(),
                    "{preset}: {recipe}"
                );
            }
            assert!(illustration(&json!({"recipe":"unknown"}), &tokens, bg).is_none());
        }
    }

    #[test]
    fn drawing_accepts_palette_and_geometry_and_rejects_invalid_coords() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut layers = json!([
            {"color":"azul","shape":"rect","xy":[10,10,80,80]},
            {"color":"blanco","shape":"ellipse","xy":[50,50,25,15]},
            {"color":"blanco","shape":"polygon","xy":[30,30,40,35,34,46]},
            {"color":"ink","shape":"ellipse","xy":[50,50,3,3]}
        ]);
        let valid = fragment(&layers, &tokens, "blanco").unwrap();
        assert!(ferimenty_scene::sanitize_svg(&valid.svg).is_ok());
        assert!(!valid.svg.contains("--tok-blanco"));
        layers[1]["xy"] = json!([50, 75, 20, 30]);
        let fitted = fragment(&layers, &tokens, "blanco").unwrap();
        assert!(fitted.svg.contains(r#"ry="25""#));

        layers[0]["color"] = json!("url(https://example.org/color)");
        assert!(fragment(&layers, &tokens, "blanco").is_none());
        layers[0]["color"] = json!("azul");
        layers[0]["xy"] = json!([10, 10, 200, 80]);
        assert!(fragment(&layers, &tokens, "blanco").is_none());
        layers[0]["xy"] = json!(r#""/><path d="M 0 0 Z"#);
        assert!(fragment(&layers, &tokens, "blanco").is_none());
        assert!(fragment(&json!([]), &tokens, "blanco").is_none());
    }
}
