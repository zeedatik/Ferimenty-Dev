//! Dibuja un elemento que quedó fuera del catálogo con capas de formas y colores del preset.

use super::scene_drawing_shapes::{
    entity_template_layers, grounded_route, handled_head, handled_object, recipe_layers,
    route_context,
};
use crate::core::Ctx;
use crate::stages::issue;
use ferimenty_domain::{
    ActionSource, Anchor, BeatType, Composition, FerimentyError, Fragment, PropRef, SceneBrief,
    SceneDirection, SceneSpec, ShotScale, ShotSize, StyleConfig, ValidationReport,
};
use ferimenty_playbook::CharacterArt;
use ferimenty_playbook::brief::fold;
use ferimenty_playbook::fidelity::{
    catalog_gap, narration_gaps, physical_state, resolve_element, split_pin,
};
use ferimenty_ports::{ChatRequest, LlmRole, Thinking};
use ferimenty_scene::{AssetCatalog, DRAWN_PROP_ID, StyleTokens, validate_spec};
use serde_json::{Value, json};
use std::fmt::Write;

/// Encuadre conservador del dibujo libre. Incluye los controles de las curvas y el
/// grosor de los trazos. No altera las coordenadas ni la relación de aspecto.
struct DrawingBounds {
    left: u64,
    top: u64,
    right: u64,
    bottom: u64,
}

impl DrawingBounds {
    fn include(&mut self, x: u64, y: u64, margin: u64) {
        self.left = self.left.min(x.saturating_sub(margin));
        self.top = self.top.min(y.saturating_sub(margin));
        self.right = self.right.max((x + margin).min(100));
        self.bottom = self.bottom.max((y + margin).min(100));
    }

    fn viewbox(&self) -> String {
        // Dejar aire y no ampliar más de 2× un detalle pequeño o incompleto.
        let span = (self.right - self.left).max(self.bottom - self.top);
        let side = (span + 10).clamp(50, 100);
        let start = |a: u64, b: u64| ((a + b).saturating_sub(side) / 2).min(100 - side);
        let x = start(self.left, self.right);
        let y = start(self.top, self.bottom);
        format!("{x} {y} {side} {side}")
    }
}

fn fragment(layers: &Value, tokens: &StyleTokens, background: &str) -> Option<Fragment> {
    build_fragment(layers, tokens, background, false)
}

fn build_fragment(
    layers: &Value,
    tokens: &StyleTokens,
    background: &str,
    auto_frame: bool,
) -> Option<Fragment> {
    let mut bounds = DrawingBounds {
        left: 100,
        top: 100,
        right: 0,
        bottom: 0,
    };
    let layers = layers.as_array()?;
    if !(1..=24).contains(&layers.len()) {
        return None;
    }
    let mut svg = String::new();
    for layer in layers {
        let label = fold(&layer["part"].as_str().unwrap_or("").trim().to_lowercase());
        let head = label.split_whitespace().next().unwrap_or("");
        if matches!(head, "lienzo" | "background" | "canvas" | "medallon")
            || matches!(
                label.as_str(),
                "fondo" | "marco decorativo" | "recuadro decorativo"
            )
            || label.starts_with("fondo de la escena")
        {
            continue;
        }
        let color = layer.get("color")?.as_str()?;
        let hex = tokens.color(color)?;
        let color = if tokens.color(background) == Some(hex) {
            tokens.bgs.get(background)?.text.as_str()
        } else {
            color
        };
        let coords = layer.get("xy")?.as_array()?;
        if coords.len() > 42 {
            return None;
        }
        let coords: Vec<_> = coords
            .iter()
            .map(|v| v.as_u64().filter(|n| *n <= 100))
            .collect::<Option<_>>()?;
        let fill = format!("var(--tok-{color})");
        let shape = layer.get("shape")?.as_str()?;
        if matches!(shape, "polygon" | "line" | "curve" | "curve-line") {
            let margin = if matches!(shape, "line" | "curve-line") {
                line_width(layer)?.div_ceil(2)
            } else {
                0
            };
            for &[x, y] in coords.as_chunks::<2>().0 {
                bounds.include(x, y, margin);
            }
        }
        match (shape, coords.as_slice()) {
            ("ellipse", [cx, cy, rx, ry])
                if (1..100).contains(cx) && (1..100).contains(cy) && *rx > 0 && *ry > 0 =>
            {
                let rx = (*rx).min(*cx).min(100 - cx);
                let ry = (*ry).min(*cy).min(100 - cy);
                bounds.include(cx - rx, cy - ry, 0);
                bounds.include(cx + rx, cy + ry, 0);
                let _ = write!(
                    svg,
                    r#"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill}"/>"#
                );
            }
            // El fondo pertenece a la escena, no al objeto generado.
            ("rect", [0, 0, 100, 100]) => continue,
            ("rect", [_, _, w, h])
                if *w >= 85
                    && *h >= 85
                    && matches!(head, "fondo" | "encimera" | "mesa" | "suelo" | "pared") =>
            {
                continue;
            }
            ("rect", [x, y, w, h]) if *x < 100 && *y < 100 && *w > 0 && *h > 0 => {
                let w = (*w).min(100 - x);
                let h = (*h).min(100 - y);
                bounds.include(*x, *y, 0);
                bounds.include(x + w, y + h, 0);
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
            ("strip", points) => {
                let (rows, extra) = points.as_chunks::<3>();
                if rows.len() < 2
                    || !extra.is_empty()
                    || rows.iter().any(|[_, left, right]| left >= right)
                    || rows.windows(2).any(|pair| pair[0][0] >= pair[1][0])
                {
                    return None;
                }
                for &[y, left, right] in rows {
                    bounds.include(left, y, 0);
                    bounds.include(right, y, 0);
                }
                let mut path = format!("M {} {}", rows[0][1], rows[0][0]);
                for [y, left, _] in &rows[1..] {
                    let _ = write!(path, " L {left} {y}");
                }
                for [y, _, right] in rows.iter().rev() {
                    let _ = write!(path, " L {right} {y}");
                }
                let _ = write!(svg, r#"<path d="{path} Z" fill="{fill}"/>"#);
            }
            ("line", points) if points.len() >= 4 && points.len() % 2 == 0 => {
                let width = line_width(layer)?;
                let points = points
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|[x, y]| format!("{x},{y}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = write!(
                    svg,
                    r#"<polyline points="{points}" fill="none" stroke="{fill}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"#
                );
            }
            (shape @ ("curve" | "curve-line"), [x, y, segments @ ..]) if segments.len() >= 4 => {
                let mut path = format!("M {x} {y}");
                let (curves, end) = segments.as_chunks::<4>();
                for [cx, cy, x, y] in curves {
                    let _ = write!(path, " Q {cx} {cy} {x} {y}");
                }
                if let [x, y, ..] = end {
                    let _ = write!(path, " L {x} {y}");
                }
                if shape == "curve" {
                    let _ = write!(svg, r#"<path d="{path} Z" fill="{fill}"/>"#);
                } else {
                    let width = line_width(layer)?;
                    let _ = write!(
                        svg,
                        r#"<path d="{path}" fill="none" stroke="{fill}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"#
                    );
                }
            }
            _ => return None,
        }
    }
    (!svg.is_empty()).then(|| Fragment {
        slot: "center".into(),
        viewbox: if auto_frame {
            bounds.viewbox()
        } else {
            "0 0 100 100".into()
        },
        svg,
    })
}

fn line_width(layer: &Value) -> Option<u64> {
    match layer.get("width") {
        Some(value) => value.as_u64().filter(|width| (1..=12).contains(width)),
        None => Some(3),
    }
}

/// Token de color de un adjetivo de color que acompaña al nombre del sujeto, si lo hay.
fn name_color(name: &str) -> Option<&'static str> {
    fold(&name.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .find_map(|word| match word {
            "blanco" | "blanca" => Some("blanco"),
            "rojo" | "roja" => Some("rojo"),
            "amarillo" | "amarilla" => Some("amarillo"),
            "azul" => Some("azul"),
            "verde" => Some("verde"),
            "naranja" | "anaranjado" | "anaranjada" => Some("naranja"),
            "negro" | "negra" => Some("carbon"),
            "gris" | "plateado" | "plateada" => Some("gris"),
            "morado" | "morada" | "violeta" => Some("violeta"),
            "rosa" | "rosado" | "rosada" => Some("rosa"),
            "celeste" => Some("celeste"),
            _ => None,
        })
}

pub(super) fn specific_template(head: &str) -> Option<&'static str> {
    Some(match head {
        "delfin" => "dolphin",
        "ballena" => "whale",
        "serpiente" | "culebra" => "snake",
        "elefante" => "elephant",
        "pangolin" => "pangolin",
        "jirafa" => "giraffe",
        "ajolote" => "axolotl",
        "tortuga" => "turtle",
        "mariposa" => "butterfly",
        "bicicleta" => "bicycle",
        "piano" => "keyboard",
        _ => return None,
    })
}

/// El director local suele pedir el sujeto completo con @dibujo incluso en un plano
/// de detalle. Las instrucciones del editor y las variantes físicas siguen la vía libre.
fn automatic_subject<'a>(direction: &SceneDirection, label: &'a str) -> Option<&'a str> {
    let action = direction.visual_action.as_ref()?;
    let (name, pin) = split_pin(label);
    if action.source != ActionSource::Model
        || direction.user_note.is_some()
        || action.metaphor.is_some()
        || pin.is_some_and(|p| p != "dibujo")
        || physical_state(&action.verb).is_some()
        || action.moment.as_deref().and_then(physical_state).is_some()
        || !name.eq_ignore_ascii_case(action.subject.trim())
    {
        return None;
    }
    let (head, _) = ferimenty_playbook::subject_class::known_subject(name)?;
    specific_template(head)?;
    // Una descripción adicional puede pedir otra postura o rasgos que la plantilla no incluye.
    let mut words = name.split_whitespace().filter(|w| {
        !matches!(
            w.to_lowercase().as_str(),
            "un" | "una" | "el" | "la" | "los" | "las" | "unos" | "unas"
        )
    });
    words.next()?;
    words.all(|w| name_color(w).is_some()).then_some(name)
}

/// Un plano sin nada que mostrar intenta la cascada del sujeto (catálogo, silueta de su clase,
/// símbolo). El marcador solo se pone si tampoco hay un escenario que enseñar (`blank`).
pub(super) fn rescue(
    spec: &mut SceneSpec,
    report: &mut ValidationReport,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    (style, tokens): (&StyleConfig, &StyleTokens),
    blank: bool,
) {
    let background = spec.bg.token.clone();
    let template =
        |name: &str, class: Option<&str>| subject_template(name, class, tokens, &background);
    let mut candidate = spec.clone();
    let found = ferimenty_scene::subject_guard::apply_with(
        &mut candidate,
        brief,
        direction,
        ferimenty_scene::subject_guard::SubjectDrawing::Cascade(&template),
        style,
        tokens,
    );
    let marker = candidate
        .resolution
        .as_ref()
        .is_some_and(|r| r.placeholder.is_some());
    let drawn = !marker
        && (candidate.fragment.is_some()
            || !candidate.props.is_empty()
            || !candidate.cast.is_empty());
    // Una persona no se repone con un marcador: la voz en off no es una figura.
    let person = direction
        .and_then(|d| d.visual_action.as_ref())
        .is_some_and(|a| a.subject_kind == Some(ferimenty_domain::SubjectKind::Persona));
    if (drawn || blank && marker && !person) && validate_spec(&json!(candidate), style).ok {
        *spec = candidate;
        report.warnings.extend(found);
    }
}

fn subject_template(
    name: &str,
    class: Option<&str>,
    tokens: &StyleTokens,
    bg: &str,
) -> Option<Fragment> {
    use ferimenty_playbook::subject_class::{head_word, known_subject};
    let word = head_word(name)?;
    let (head, inferred) = known_subject(name).unwrap_or((&word, class.unwrap_or(&word)));
    let specific = specific_template(head);
    let template = match (specific, inferred) {
        (Some(template), _) => template,
        (_, class) => match class {
            "mamifero" => "quadruped",
            "reptil_anfibio" => "amphibian",
            "pez" => "fish",
            "ave" => "bird",
            "insecto" => "insect",
            "cefalopodo" => "cephalopod",
            "vehiculo_terrestre" => "vehicle",
            "vehiculo_aereo" => "aircraft",
            "vehiculo_acuatico" => "boat",
            "maquina" => "machine",
            "edificio" => "building",
            "instrumento" => "instrument",
            _ => return None,
        },
    };
    // Rasgos que eligió el modelo (lista cerrada): una misma plantilla dibuja especies distintas.
    let mut template = template;
    let mut features = Value::Null;
    if specific.is_none()
        && let Some(chosen) = super::subject_llm::features_for(name)
    {
        match inferred {
            "mamifero" | "reptil_anfibio" => {
                template = "quadruped";
                features = chosen;
            }
            "vehiculo_terrestre" => {
                template = match chosen["form"].as_str() {
                    Some("two_wheeler") => "bicycle",
                    Some("board") => "skateboard",
                    _ => template,
                };
            }
            _ => {}
        }
    }
    let preferred = match template {
        "dolphin" => "celeste",
        "whale" => "azul",
        "elephant" => "gris",
        "snake" => "verde",
        "axolotl" => "rosa",
        "pangolin" => "beige",
        _ => "",
    };
    // Un color que el nombre del sujeto trae («avión blanco», «bicicleta roja») manda sobre el de la paleta.
    let named = name_color(name).filter(|color| tokens.color(color).is_some());
    let body = if let Some(color) = named {
        color
    } else if tokens.color(preferred).is_some() {
        preferred
    } else {
        tokens.accent_token(bg)?
    };
    let preferred_detail = match template {
        "dolphin" | "whale" | "elephant" => "blanco-d",
        "snake" => "amarillo",
        "pangolin" => "beige-d",
        "axolotl" => "rojo",
        _ => "",
    };
    let detail = if tokens.color(preferred_detail).is_some() {
        preferred_detail
    } else {
        &tokens.bgs.get(bg)?.text
    };
    class_illustration(
        &json!({"template":template, "body":body, "detail":detail, "features":features}),
        tokens,
        bg,
    )
}

fn class_illustration(drawing: &Value, tokens: &StyleTokens, background: &str) -> Option<Fragment> {
    let body = drawing["body"].as_str()?;
    let detail = drawing["detail"].as_str()?;
    let ink = if tokens.color("ink").is_some() {
        "ink"
    } else {
        tokens.bgs.get(background)?.text.as_str()
    };
    fragment(
        &entity_template_layers(drawing, body, detail, ink)?,
        tokens,
        background,
    )
}

fn illustration(drawing: &Value, tokens: &StyleTokens, background: &str) -> Option<Fragment> {
    if drawing["recipe"].as_str() == Some("none") {
        return None;
    }
    // Las capas descritas para el sujeto tienen prioridad sobre cualquier receta.
    if drawing["recipe"].as_str() == Some("free")
        || drawing["layers"]
            .as_array()
            .is_some_and(|layers| !layers.is_empty())
    {
        return build_fragment(&drawing["layers"], tokens, background, true);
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

/// Compone una orientación distinta a partir de una silueta conocida.
fn oriented_subject(label: &str, subject: &str, brief: &SceneBrief) -> Option<Fragment> {
    let (_, states) = physical_state(split_pin(label).0)?;
    let angle = if states.contains(&"fallen") {
        80
    } else if states.contains(&"inverted") {
        180
    } else {
        return None;
    };
    let base = resolve_element(subject, brief);
    let id = base.id.filter(|_| base.kind.as_deref() == Some("prop"))?;
    AssetCatalog::embedded().resolve_ref(&id)?;
    Some(Fragment {
        slot: "center".into(),
        viewbox: "0 0 100 100".into(),
        svg: format!(
            r##"<g transform="rotate({angle} 50 50)"><use href="#{id}" x="10" y="10" width="80" height="80"/></g>"##
        ),
    })
}

fn illustrated_subject(
    label: &str,
    subject: &str,
    verb: &str,
    narration: &str,
) -> Option<Fragment> {
    let head = handled_head(subject)?;
    let state = physical_state(split_pin(label).0).or_else(|| physical_state(verb));
    if state.is_some_and(|(_, variant)| !variant.contains(&"bent")) {
        return None;
    }
    let narration = fold(&narration.to_lowercase());
    let words: Vec<_> = narration
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let stain = words.windows(3).find_map(|span| match span {
        ["mancha" | "manchas", "de", "miel"] => Some("amarillo"),
        ["mancha" | "manchas", "de", "barro" | "tierra"] => Some("beige-d"),
        ["mancha" | "manchas", "de", "tinta"] => Some("marino"),
        ["mancha" | "manchas", "de", "harina"] => Some("blanco"),
        _ => None,
    });
    Some(Fragment {
        slot: "center".into(),
        viewbox: "0 0 100 100".into(),
        svg: handled_object(head, state.is_some(), stain)?,
    })
}

/// Rasgos explícitos permiten fijar la geometría cuando ya determinan un perfil.
fn drawing_from_traits(
    narration: &str,
    subject: &str,
    tokens: &StyleTokens,
    background: &str,
) -> Option<Fragment> {
    let narration = fold(&narration.to_lowercase());
    let subject = fold(&subject.to_lowercase());
    let words = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let voice = words(&narration);
    let has = |part: &str| voice.iter().any(|word| word.starts_with(part));
    let count_before = |part: &str| {
        voice
            .iter()
            .position(|word| word == part || word == &format!("{part}s"))
            .and_then(|at| {
                voice[..at]
                    .iter()
                    .rev()
                    .take(3)
                    .find_map(|word| match word.as_str() {
                        "un" | "uno" | "1" => Some(1),
                        "dos" | "2" => Some(2),
                        "tres" | "3" => Some(3),
                        "cuatro" | "4" => Some(4),
                        "cinco" | "5" => Some(5),
                        _ => None,
                    })
            })
    };
    let token = |word: &str| {
        let color = match word {
            "blanca" => "blanco",
            "roja" => "rojo",
            "amarilla" => "amarillo",
            "negra" | "negro" => "carbon",
            "morada" | "morado" => "violeta",
            "anaranjada" | "anaranjado" => "naranja",
            _ => word,
        };
        (matches!(
            color,
            "blanco"
                | "celeste"
                | "verde"
                | "amarillo"
                | "carbon"
                | "violeta"
                | "azul"
                | "naranja"
                | "rosa"
                | "gris"
                | "rojo"
        ) && tokens.color(color).is_some())
        .then(|| color.to_owned())
    };
    let color_after = |part: &str| {
        voice
            .iter()
            .position(|word| word == part)
            .and_then(|at| voice[at + 1..].iter().take(2).find_map(|word| token(word)))
    };
    let subject_color = color_after("piel").or_else(|| color_after(subject.as_str()));
    let eyes = count_before("ojo");
    let horns = has("cuerno");
    let (recipe, body, detail) = if has("oval") && has("cupula") && (has("flot") || has("suspend"))
    {
        (
            "suspended-oval",
            subject_color.unwrap_or_else(|| "gris".into()),
            color_after("cupula").unwrap_or_else(|| "celeste".into()),
        )
    } else if has("ondulad") && (has("desvanec") || has("vapor") || has("flot")) {
        (
            "draped-silhouette",
            subject_color.unwrap_or_else(|| "blanco".into()),
            "celeste".into(),
        )
    } else if eyes.is_some_and(|n| n != 2) || (eyes.is_some() && horns) {
        (
            "frontal-creature",
            subject_color.unwrap_or_else(|| "verde".into()),
            color_after("cuernos").unwrap_or_else(|| "beige".into()),
        )
    } else {
        return None;
    };
    illustration(
        &json!({"recipe":recipe,"body":body,"detail":detail,"features":{"eyes":eyes,"horns":horns}}),
        tokens,
        background,
    )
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
    // El autor puede proponer arte. La resolución describe únicamente la decisión de Rust.
    spec.resolution = None;
    if ctx.inner.cfg.class_templates && ferimenty_scene::subject_guard::is_automatic(direction) {
        let background = spec.bg.token.clone();
        let template =
            |name: &str, class: Option<&str>| subject_template(name, class, tokens, &background);
        report
            .warnings
            .extend(ferimenty_scene::subject_guard::apply_with(
                spec,
                brief,
                direction,
                ferimenty_scene::subject_guard::SubjectDrawing::Cascade(&template),
                style,
                tokens,
            ));
        report.metrics = validate_spec(&json!(spec), style).metrics;
        return Ok(());
    }
    let drawing = draw_gap(ctx, brief, style, tokens, direction, spec, report).await?;
    if ctx.inner.cfg.subject_guard && ferimenty_scene::subject_guard::is_automatic(direction) {
        report
            .warnings
            .extend(ferimenty_scene::subject_guard::apply(
                spec,
                brief,
                direction,
                drawing.as_deref(),
                style,
                tokens,
            ));
        let checked = validate_spec(&json!(spec), style);
        if checked.ok {
            report.metrics = checked.metrics;
        }
    }
    Ok(())
}

async fn draw_gap(
    ctx: &Ctx,
    brief: &SceneBrief,
    style: &StyleConfig,
    tokens: &StyleTokens,
    direction: Option<&SceneDirection>,
    spec: &mut SceneSpec,
    report: &mut ValidationReport,
) -> Result<Option<String>, FerimentyError> {
    // El ser que ya actúa como figura no se vuelve a dibujar como objeto suelto.
    let drawn_as_actor = direction
        .and_then(|d| d.visual_action.as_ref())
        .and_then(|a| ferimenty_playbook::species::species_of(&a.subject, ""))
        .is_some_and(|species| {
            spec.cast
                .iter()
                .any(|m| m.look.and_then(|l| l.species) == Some(species))
        });
    if drawn_as_actor
        || spec.fragment.is_some()
        || spec
            .composition
            .as_ref()
            .is_some_and(|c| c.staging.is_some())
        || ctx.inner.d.llm.describe().adapter == "fake"
    {
        return Ok(None);
    }
    let action = direction.and_then(|d| d.visual_action.as_ref());
    let fallback_subject = (action.is_none() && brief.beat.kind == BeatType::Prop)
        .then_some(brief.beat.concept.as_str());
    let subject = action.map(|a| a.subject.as_str()).or(fallback_subject);
    let describes_subject = |label: &str| {
        let label = fold(&split_pin(label).0.to_lowercase());
        subject.is_some_and(|name| {
            let name = fold(&name.to_lowercase());
            !name.is_empty()
                && label
                    .strip_prefix(&name)
                    .is_some_and(|tail| tail.chars().next().is_none_or(|c| !c.is_alphanumeric()))
        })
    };
    // El dibujo libre solo se hace cuando lo pide la persona. En lo automático mandan el objeto
    // ilustrado y las recetas cerradas; si no hay, nada.
    if !action.is_some_and(|a| a.source == ActionSource::User)
        && direction.is_none_or(|d| d.user_note.is_none())
    {
        return Ok(None);
    }
    let requested_subject = action
        .and_then(|a| a.must_show.first())
        .filter(|label| split_pin(label).1 == Some("dibujo") && describes_subject(label));
    let narration = fold(&brief.beat.narration.to_lowercase());
    let spoken: Vec<_> = narration.split(|c: char| !c.is_alphanumeric()).collect();
    let has_focal_prop = spec.hero.starts_with("props.");
    let can_draw = |label: &str| {
        let found = resolve_element(split_pin(label).0, brief);
        if action.is_none_or(|a| a.source == ActionSource::Model)
            && spec
                .props
                .iter()
                .any(|p| p.tint.is_some() && Some(&p.id) == found.id.as_ref())
        {
            return false;
        }
        let normalized = fold(&label.to_lowercase());
        let head = normalized
            .split(|c: char| !c.is_alphanumeric())
            .find(|word| !matches!(*word, "" | "la" | "el" | "un" | "una"));
        if spec.bg.scene.as_deref() == Some("estacion")
            && normalized.contains("linea amarilla")
            && action.is_some_and(|a| {
                a.source == ActionSource::Model && a.shot != Some(ShotSize::Detalle)
            })
        {
            return false;
        }
        let gesture = matches!(head, Some("mano" | "manos" | "brazo" | "brazos" | "mirada"));
        if gesture
            && action.is_some_and(|a| {
                a.source == ActionSource::Model && a.shot != Some(ShotSize::Detalle)
            })
            && direction.is_some_and(|d| !d.cast.is_empty())
        {
            return false;
        }
        // Evita dibujar terreno independiente cuando el fondo ya lo representa.
        if action.is_some_and(|a| {
            a.source == ActionSource::Model
                && a.shot != Some(ShotSize::Detalle)
                && a.metaphor.as_deref() != Some(label)
        }) && split_pin(label).1.is_none()
            && !describes_subject(label)
            && (matches!(
                (spec.bg.scene.as_deref(), head),
                (Some("montana"), Some("sendero" | "camino" | "colina"))
                    | (Some("calle"), Some("acera" | "carretera" | "calle"))
            ) || (tokens.character_art == CharacterArt::Pixel
                && matches!(
                    (spec.bg.scene.as_deref(), head),
                    (Some("ciudad"), Some("acera" | "carretera" | "calle"))
                )))
        {
            return false;
        }
        action.is_none_or(|a| {
            a.source == ActionSource::User
                || direction.is_none_or(|d| d.cast.is_empty())
                || a.metaphor.as_deref() == Some(label)
                || ((!has_focal_prop || describes_subject(label))
                    && fold(&label.to_lowercase())
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| word.chars().count() >= 4 && spoken.contains(&word)))
        })
    };
    let refers_to_cast = |label: &str| {
        let label = fold(&label.to_lowercase());
        let begins_with = |name: &str| {
            let name = fold(&name.to_lowercase());
            label
                .strip_prefix(&name)
                .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric()))
        };
        direction.is_some_and(|d| {
            d.cast.iter().any(|figure| {
                figure.role.as_deref().is_some_and(begins_with) || begins_with(&figure.who)
            })
        })
    };
    let missing_subject = subject.filter(|subject| {
        !subject.trim().is_empty()
            && !refers_to_cast(subject)
            && can_draw(subject)
            && resolve_element(subject, brief).kind.is_none()
            && !action.is_some_and(|a| {
                let subject = fold(subject);
                a.resolved.iter().any(|r| {
                    r.kind.as_deref() == Some("prop")
                        && fold(&r.text).starts_with(&format!("{subject} "))
                })
            })
    });
    let mut candidates: Vec<String> = missing_subject.into_iter().map(str::to_owned).collect();
    if let Some(action) = action {
        candidates.extend(
            action
                .resolved
                .iter()
                .filter(|r| {
                    r.kind.is_none()
                        && Some(r.text.as_str()) != missing_subject
                        && !refers_to_cast(&r.text)
                        && can_draw(&r.text)
                })
                .map(|r| r.text.clone()),
        );
    }
    if action.is_none() {
        candidates.extend(narration_gaps(&brief.beat.narration));
    }
    if spec.bg.scene.is_some() || spec.composition.as_ref().is_some_and(|c| c.floor) {
        candidates.retain(|label| fold(label) != "suelo");
    }
    let requested = requested_subject
        .cloned()
        .or_else(|| {
            missing_subject
                .filter(|_| {
                    action.is_some_and(|a| {
                        a.source == ActionSource::Model
                            && !(a.form.as_deref() == Some("metafora") && a.metaphor.is_some())
                    })
                })
                .map(str::to_owned)
        })
        .or_else(|| {
            candidates
                .iter()
                .find(|label| split_pin(label).1 == Some("dibujo"))
                .cloned()
        });
    if let Some(label) = &requested {
        candidates = vec![label.clone()];
    }
    candidates.truncate(6);
    let structured_subject = requested.is_some()
        && brief.beat.kind == BeatType::Prop
        && action.is_some_and(|a| a.source == ActionSource::Model);
    let route_recipe = action.is_some_and(|a| {
        a.source == ActionSource::Model && route_context(&brief.beat.narration, &a.verb)
    });
    let mut recipes = if structured_subject {
        vec!["frontal-creature", "draped-silhouette", "suspended-oval"]
    } else if requested.is_some() {
        vec![]
    } else {
        vec!["quadruped", "horn-base", "appliance"]
    };
    if route_recipe {
        recipes.push("obstructed-route");
    }
    recipes.extend(["free", "none"]);
    let tpl = AssetCatalog::embedded().template(spec.template);
    if candidates.is_empty() || tpl.props_max == 0 {
        return Ok(None);
    }
    let layout = if matches!(spec.aspect, ferimenty_domain::Aspect::Horizontal) {
        &tpl.h
    } else {
        &tpl.v
    };
    let mut slots = Vec::new();
    // El dibujo del estado puede ocupar el sitio del símbolo normal del mismo objeto.
    if let Some(label) = requested_subject {
        let plain = resolve_element(split_pin(label).0, brief);
        let generic = subject.map(|name| resolve_element(name, brief));
        if let Some((index, prop)) = spec.props.iter().enumerate().find(|(_, prop)| {
            (plain.id.as_ref() == Some(&prop.id)
                || generic.as_ref().and_then(|item| item.id.as_ref()) == Some(&prop.id))
                && !action.is_some_and(|a| {
                    a.resolved.iter().any(|item| {
                        item.id.as_ref() == Some(&prop.id) && item.via.as_deref() == Some("user")
                    })
                })
        }) {
            slots.push((&prop.slot, index, true));
        }
    }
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
        return Ok(None);
    }

    let illustration_from_parts = requested_subject.and_then(|label| {
        let action = action.filter(|a| a.source == ActionSource::Model)?;
        let subject = subject?;
        let stain_planned = [
            Some(label.as_str()),
            action.moment.as_deref(),
            Some(&action.verb),
        ]
        .into_iter()
        .flatten()
        .any(|field| field.to_lowercase().contains("manch"));
        let details = if stain_planned {
            &brief.beat.narration
        } else {
            ""
        };
        grounded_route(
            &brief.beat.narration,
            action.moment.as_deref().unwrap_or(subject),
            &action.verb,
        )
        .and_then(|drawing| illustration(&drawing, tokens, &spec.bg.token))
        .or_else(|| illustrated_subject(label, subject, &action.verb, details))
        .or_else(|| oriented_subject(label, subject, brief))
        .or_else(|| {
            structured_subject
                .then(|| {
                    drawing_from_traits(&brief.beat.narration, subject, tokens, &spec.bg.token)
                })
                .flatten()
        })
    });
    let illustration_from_parts = illustration_from_parts.or_else(|| {
        if route_recipe || !structured_subject {
            return None;
        }
        let name = automatic_subject(direction?, requested.as_deref()?)?;
        subject_template(name, None, tokens, &spec.bg.token)
    });
    let selected = if let Some(fragment) = illustration_from_parts {
        Some((0, fragment, true))
    } else {
        let palette: Vec<_> = tokens.colors.keys().collect();
        let required = if requested.is_some() && !structured_subject {
            json!(["candidate", "recipe", "layers"])
        } else {
            json!([
                "candidate",
                "recipe",
                "features",
                "body",
                "detail",
                "layers"
            ])
        };
        let context = if requested.is_some() {
            json!({
                "sujeto": subject,
                "estado": action.map(|a| &a.verb),
                "momento": action.and_then(|a| a.moment.as_deref()),
            })
        } else {
            json!(action)
        };
        let mut request = ChatRequest {
            role: LlmRole::SceneIllustrator,
            system: ferimenty_playbook::prompts::drawer_system(),
            user: format!(
                "beat_id: {}\n{}",
                brief.beat.id,
                json!({
                    "narracion": brief.beat.narration,
                    "accion_visual": context,
                    "indicacion_usuario": direction.and_then(|d| d.user_note.as_deref()),
                    "recorrido_obstruido_disponible": route_recipe,
                    "dibujo_libre_solicitado": requested.is_some() && !structured_subject,
                    "silueta_protagonista": structured_subject,
                    "candidatos": candidates.iter().map(|label| split_pin(label).0).collect::<Vec<_>>(),
                    "paleta": tokens.colors,
                    "fondo": spec.bg.token,
                })
            ),
            json_schema: Some(json!({
                "type":"object","additionalProperties":false,"required":required,
                "properties":{
                    "recipe":{"enum":recipes},
                    "features":{"type":"object","additionalProperties":false,"required":["muzzle","tail","ears","disc"],"properties":{
                        "muzzle":{"enum":["round","long","bill"]},
                        "tail":{"enum":["short","long","paddle"]},
                        "ears":{"type":"boolean"},
                        "disc":{"type":"boolean"},
                        "eyes":{"type":"integer","minimum":0,"maximum":5},
                        "horns":{"type":"boolean"},
                        "obstacle":{"enum":["branches","box","bar","round"]}
                    }},
                    "body":{"enum":palette},
                    "detail":{"enum":palette},
                    "candidate":{"type":"integer","minimum":0,"maximum":candidates.len()-1},
                    "layers":{"type":"array","maxItems":24,"items":{
                        "type":"object","additionalProperties":false,"required":["part","shape","xy","color"],
                        "properties":{
                            "part":{"type":"string","maxLength":32},
                            "shape":{"enum":["ellipse","rect","polygon","strip","line","curve","curve-line"]},
                            "xy":{"type":"array","minItems":4,"maxItems":42,"items":{"type":"integer","minimum":0,"maximum":100}},
                            "color":{"enum":palette},
                            "width":{"type":"integer","minimum":1,"maximum":12}
                        }
                    }}
                }
            })),
            temperature: 0.25,
            max_tokens: 2400,
            thinking: Thinking::Off,
            stream_to: None,
        };
        let decode = |drawing: Value| {
            let index = drawing["candidate"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())?;
            candidates.get(index)?;
            // Algunos proveedores no aplican el esquema de salida.
            if !recipes.contains(&drawing["recipe"].as_str()?) {
                return None;
            }
            let fragment = illustration(&drawing, tokens, &spec.bg.token)?;
            Some((index, fragment, false))
        };
        let mut chosen = None;
        for attempt in 0..=usize::from(requested.is_some()) {
            if attempt == 1 {
                request.user.push_str(
                    "\nEl dibujo anterior no era utilizable. Elige una receta si representa la relación física. Para free usa pocos polígonos rellenos. Cada polígono lleva pares x,y y al menos tres vértices. Dibuja las piezas grandes y el contacto que explica la escena.",
                );
                request.temperature = 0.1;
            }
            let result = ctx.inner.d.llm.chat(request.clone(), &ctx.cancel).await;
            if ctx.cancelled() || matches!(result, Err(FerimentyError::Cancelled)) {
                return Err(FerimentyError::Cancelled);
            }
            let Ok(response) = result else {
                break;
            };
            let drawing = (!response.truncated)
                .then(|| serde_json::from_str::<Value>(&response.content).ok())
                .flatten();
            if drawing.as_ref().is_some_and(|d| d["recipe"] == "none") {
                break;
            }
            chosen = drawing.and_then(decode);
            if chosen.is_some() {
                break;
            }
        }
        chosen
    };
    if let Some((index, fragment, used_parts)) = selected
        && let Some(label) = candidates.get(index)
    {
        let is_subject = describes_subject(label);
        let isolated = is_subject
            && (brief.cast.is_empty()
                || action.is_some_and(|a| {
                    a.source == ActionSource::Model
                        && a.form.as_deref() == Some("elipsis")
                        && a.shot == Some(ferimenty_domain::ShotSize::Detalle)
                }))
            && direction.is_none_or(|d| d.cast.is_empty() && d.props.is_empty())
            && action.is_none_or(|a| {
                (a.source != ActionSource::User || (requested.is_some() && a.must_show.len() == 1))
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
                    staging: None,
                    rider_look: None,
                    note_number: None,
                });
            }
            let prop = PropRef {
                id: DRAWN_PROP_ID.into(),
                slot: slot.clone(),
                tint: None,
                count: None,
                size: None,
                faces: None,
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
                    staging: None,
                    rider_look: None,
                    note_number: None,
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
                if !used_parts {
                    report.warnings.push(issue(
                        "local_drawing",
                        "/fragment",
                        format!(
                            "Dibujo local de «{}». Revisa su parecido con lo que pediste.",
                            split_pin(label).0
                        ),
                        None,
                    ));
                }
                return Ok(Some(split_pin(label).0.trim().to_owned()));
            }
        }
    }
    report.warnings.push(issue(
        "local_drawing_unavailable",
        "/fragment",
        "El modelo local no entregó un dibujo que se pudiera colocar en esta escena.",
        Some("puedes precisar los rasgos en el prompt de imagen y regenerar"),
    ));
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn described_traits_form_one_silhouette_and_keep_an_explicit_count() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let ghost = drawing_from_traits(
            "Una silueta ondulada se desvanecía mientras flotaba.",
            "silueta",
            &tokens,
            "arcilla",
        )
        .unwrap();
        assert!(ghost.svg.contains("var(--tok-blanco)"));
        let detailed = drawing_from_traits(
            "La criatura tenía piel verde, tres ojos y dos cuernos.",
            "criatura",
            &tokens,
            "pino",
        )
        .unwrap();
        assert_eq!(detailed.svg.matches("var(--tok-blanco)").count(), 3);
        assert!(detailed.svg.contains("var(--tok-verde)"));
        assert!(
            drawing_from_traits(
                "Una taza quedó al lado de una luz.",
                "taza",
                &tokens,
                "pino"
            )
            .is_none()
        );
    }

    #[test]
    fn object_parts_render_distinct_heads_and_preserve_the_bend() {
        let spoon = illustrated_subject("cuchara @dibujo", "cuchara", "encontrar", "").unwrap();
        let hooked =
            illustrated_subject("cuchara @dibujo", "cuchara", "mango doblado", "").unwrap();
        let pan = illustrated_subject("sartén doblada", "sartén", "encontrar", "").unwrap();
        for art in [&spoon, &hooked, &pan] {
            assert!(ferimenty_scene::sanitize_svg(&art.svg).is_ok());
        }
        assert_ne!(spoon.svg, hooked.svg);
        assert_ne!(hooked.svg, pan.svg);
        assert!(illustrated_subject("cuchara partida", "cuchara", "encontrar", "").is_none());
        let stained =
            illustrated_subject("lupita", "lupita", "ver", "Había una mancha de barro.").unwrap();
        assert!(stained.svg.contains("var(--tok-beige-d)"));
    }

    #[test]
    #[ignore = "requiere los proyectos históricos de b2a-dibujante-v2"]
    fn regenerate_b2a_templates() {
        use ferimenty_domain::{Project, ResolvedBy, ShotKind};
        use ferimenty_playbook::brief::{BriefInput, compose};
        use ferimenty_scene::subject_guard::{SubjectDrawing, apply_with};
        use std::{fs, path::PathBuf};

        let root =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/fidelidad-a/bloques");
        let out = root.join("b5-replay");
        fs::create_dir_all(&out).unwrap();
        for (name, focal) in [("pangolin", "b02"), ("ajolote", "b01")] {
            let file = root.join(format!("b2a-dibujante-v2/{name}/{name}-low.json"));
            let project: Project = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            let style = &project.ajustes.estilo;
            let tokens = StyleTokens::load(&style.preset, style.acento.as_deref()).unwrap();
            assert!(project.beats.iter().any(|b| b.id.as_str() == focal));
            for beat in &project.beats {
                let scene = beat.escena.as_ref().unwrap();
                let brief = compose(&BriefInput {
                    project: &project,
                    beat,
                    shot: ShotKind::Single,
                    tokens: &tokens,
                    findings: &[],
                });
                let mut spec = scene.spec.clone();
                spec.resolution = None;
                let bg = spec.bg.token.clone();
                let template =
                    |name: &str, class: Option<&str>| subject_template(name, class, &tokens, &bg);
                let findings = apply_with(
                    &mut spec,
                    &brief,
                    scene.direction.as_ref(),
                    SubjectDrawing::Cascade(&template),
                    style,
                    &tokens,
                );
                if beat.id.as_str() == focal {
                    assert_eq!(
                        spec.resolution.as_ref().map(|r| &r.resolved_by),
                        Some(&ResolvedBy::Template),
                        "{name}: {findings:?}"
                    );
                    assert!(spec.cast.is_empty());
                    assert_eq!(spec.hero, "props.0");
                }
                assert!(validate_spec(&json!(spec), style).ok);
                let html = ferimenty_scene::compile_to_html_with_title(
                    &spec,
                    &tokens,
                    AssetCatalog::embedded(),
                    style.size(),
                    false,
                )
                .html;
                let stem = format!("{name}-{}", beat.id.as_str());
                fs::write(out.join(format!("{stem}.html")), html).unwrap();
                fs::write(
                    out.join(format!("{stem}.json")),
                    serde_json::to_vec_pretty(&spec).unwrap(),
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn director_class_routes_unseen_names_and_overrides_the_legacy_noun() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        for class in [
            "mamifero",
            "ave",
            "reptil_anfibio",
            "pez",
            "cefalopodo",
            "insecto",
            "vehiculo_terrestre",
            "vehiculo_aereo",
            "vehiculo_acuatico",
            "maquina",
            "instrumento",
            "edificio",
        ] {
            let art = subject_template("Nadia", Some(class), &tokens, "teal").expect(class);
            assert!(ferimenty_scene::sanitize_svg(&art.svg).is_ok(), "{class}");
        }
        for class in ["persona", "fenomeno_lugar", "otro", "inventada"] {
            // Un sustantivo desconocido con una clase que no es de especie no tiene plantilla; uno conocido
            // (ajolote) la tiene aunque el modelo se equivoque de clase.
            assert!(subject_template("sirena", Some(class), &tokens, "teal").is_none());
            assert!(subject_template("ajolote", Some(class), &tokens, "teal").is_some());
        }
        assert!(subject_template("sujeto desconocido", None, &tokens, "teal").is_none());
    }

    #[test]
    fn automatic_drawing_distinguishes_director_requests_from_manual_edits() {
        let mut direction = SceneDirection::basic("nada", "aleta dorsal", "perfil");
        direction.visual_action = Some(
            serde_json::from_value(json!({
                "subject":"delfín","verb":"nada de perfil","form":"elipsis",
                "must_show":["delfín @dibujo"],"source":"model","shot":"detalle"
            }))
            .unwrap(),
        );
        let label = "delfín @dibujo";
        assert_eq!(automatic_subject(&direction, label), Some("delfín"));
        assert!(automatic_subject(&direction, "delfín herido @dibujo").is_none());
        assert!(automatic_subject(&direction, "delfín @ic-fish").is_none());
        direction.user_note = Some("Con una cicatriz".into());
        assert!(automatic_subject(&direction, label).is_none());
        direction.user_note = None;
        direction.visual_action.as_mut().unwrap().source = ActionSource::User;
        assert!(automatic_subject(&direction, label).is_none());
    }

    #[test]
    fn specialized_shapes_survive_plurals_and_conflicting_features() {
        use super::super::subject_llm::remember_features;
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let svg = |name: &str| {
            subject_template(name, Some("persona"), &tokens, "teal")
                .unwrap()
                .svg
        };
        let mut seen = std::collections::HashSet::new();
        for (singular, plural) in [
            ("delfín", "los delfines"),
            ("ballena", "ballenas"),
            ("serpiente", "las serpientes"),
            ("elefante", "elefantes"),
            ("pangolín", "pangolines"),
            ("ajolote", "ajolotes"),
            ("mariposa", "mariposas"),
            ("bicicleta", "bicicletas"),
        ] {
            let art = svg(singular);
            remember_features(plural, json!({"muzzle":"bill","tail":"paddle","ears":true}));
            assert_eq!(art, svg(plural), "{singular}");
            assert!(seen.insert(art), "{singular}");
        }
        assert_eq!(svg("culebra"), svg("serpiente"));
        assert_ne!(svg("delfín"), svg("perro"));
        assert_ne!(svg("serpiente"), svg("rana"));
        assert!(svg("elefante rosa").contains("--tok-rosa"));
    }

    #[test]
    fn route_requires_both_a_physical_path_and_an_obstruction() {
        assert!(route_context("La caja bloquea la rampa.", "bloquea"));
        assert!(!route_context("La ballena nada en el océano.", "nada"));
        assert!(!route_context("En la pista nada un delfín.", "nada"));
        assert!(!route_context("La puerta se atasca.", "se atasca"));
        assert!(!route_context(
            "El camino sigue libre en la rampa.",
            "no bloquea"
        ));
    }

    #[test]
    fn species_have_their_own_silhouette_and_the_code_class_wins() {
        use ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS;
        let tokens = StyleTokens::load(CORE_STYLE_PRESETS[0], None).unwrap();
        let bg = tokens.bgs.keys().next().unwrap().clone();
        let svg = |name: &str, class: Option<&str>| {
            subject_template(name, class, &tokens, &bg).map(|f| f.svg)
        };
        let car = svg("coche", None).unwrap();
        let bike = svg("bicicleta", None).unwrap();
        let ant = svg("hormiga", None).unwrap();
        let butterfly = svg("mariposa", None).unwrap();
        let horse = svg("perro", None).unwrap();
        let giraffe = svg("jirafa", None).unwrap();
        assert!(bike != car && butterfly != ant && giraffe != horse);
        // La clase equivocada del modelo no cambia la silueta de un sustantivo conocido.
        assert_eq!(svg("tortuga", Some("persona")), svg("tortuga", None));
        assert_eq!(svg("mariposa", Some("ave")), svg("mariposa", None));
        // Un sujeto que no es una especie conocida respeta la clase del modelo y una persona no tiene plantilla.
        assert!(svg("lila", Some("persona")).is_none());
        assert!(svg("zzz", Some("mamifero")).is_some());
    }

    #[test]
    fn a_color_in_the_subject_name_colors_the_template() {
        use ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS;
        let tokens = StyleTokens::load(CORE_STYLE_PRESETS[0], None).unwrap();
        let bg = tokens.bgs.keys().next().unwrap().clone();
        let svg = |name: &str| subject_template(name, None, &tokens, &bg).unwrap().svg;
        assert_eq!(name_color("Avión blanco @dibujo"), Some("blanco"));
        assert_eq!(name_color("la bicicleta roja"), Some("rojo"));
        assert_eq!(name_color("piano de cola negro"), Some("carbon"));
        assert_eq!(name_color("pulpo"), None);
        assert_ne!(svg("coche rojo"), svg("coche"));
        assert_ne!(svg("coche rojo"), svg("coche azul"));
        // Un color que la paleta del preset no tiene no se aplica.
        assert!(subject_template("coche rojo", None, &tokens, &bg).is_some());
    }

    #[test]
    fn model_chosen_features_make_one_template_draw_different_species() {
        use super::super::subject_llm::remember_features;
        use ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS;
        let tokens = StyleTokens::load(CORE_STYLE_PRESETS[0], None).unwrap();
        let bg = tokens.bgs.keys().next().unwrap().clone();
        let svg = |name: &str, class: &str| {
            subject_template(name, Some(class), &tokens, &bg).map(|f| f.svg)
        };
        let plain = svg("rasgo-sin", "mamifero").unwrap();
        remember_features(
            "rasgo-pico",
            json!({"muzzle":"bill","tail":"paddle","ears":false}),
        );
        remember_features(
            "rasgo-largo",
            json!({"muzzle":"long","tail":"long","ears":true}),
        );
        let bill = svg("rasgo-pico", "mamifero").unwrap();
        let long = svg("rasgo-largo", "reptil_anfibio").unwrap();
        assert!(bill != plain && long != plain && bill != long);
        // Los rasgos solo valen para su clase: un ave con rasgos de cuadrúpedo sigue siendo un ave.
        remember_features(
            "rasgo-ave",
            json!({"muzzle":"bill","tail":"paddle","ears":false}),
        );
        assert_eq!(svg("rasgo-ave", "ave"), svg("rasgo-sin", "ave"));
        // Vehículos: la forma elegida cambia la silueta.
        remember_features("rasgo-tabla", json!({"form":"board"}));
        remember_features("rasgo-dos", json!({"form":"two_wheeler"}));
        remember_features("rasgo-coche", json!({"form":"car"}));
        let board = svg("rasgo-tabla", "vehiculo_terrestre").unwrap();
        let two = svg("rasgo-dos", "vehiculo_terrestre").unwrap();
        let car = svg("rasgo-coche", "vehiculo_terrestre").unwrap();
        assert!(board != two && two != car && board != car);
        assert_eq!(car, svg("rasgo-sin2", "vehiculo_terrestre").unwrap());
        // Las especies con plantilla propia no se tocan.
        remember_features(
            "tortuga",
            json!({"muzzle":"bill","tail":"paddle","ears":false}),
        );
        assert_eq!(svg("tortuga", "reptil_anfibio"), svg("tortuga", "persona"));
    }

    #[test]
    fn class_templates_use_only_closed_geometry_and_palette_colors() {
        use ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS;
        for preset in CORE_STYLE_PRESETS {
            let tokens = StyleTokens::load(preset, None).unwrap();
            let bg = tokens.bgs.keys().next().unwrap();
            let body = tokens.accent_token(bg).unwrap();
            let detail = &tokens.bgs[bg].text;
            for template in super::super::scene_drawing_shapes::ENTITY_TEMPLATES {
                let model = json!({
                    "template":template, "body":body, "detail":detail,
                    "layers":[{"shape":"script","xy":[0,0,90,90],"color":body}]
                });
                let art = class_illustration(&model, &tokens, bg)
                    .unwrap_or_else(|| panic!("{preset}: {template}"));
                assert!(art.svg.len() > 100, "{preset}: {template}");
                assert!(!art.svg.contains("script"));
                assert!(
                    ferimenty_scene::sanitize_svg(&art.svg).is_ok(),
                    "{preset}: {template}: {}",
                    art.svg
                );
            }
            assert!(
                class_illustration(
                    &json!({"template":"<script>", "body":body, "detail":detail}),
                    &tokens,
                    bg
                )
                .is_none()
            );
            assert!(
                class_illustration(
                    &json!({"template":"boat", "body":"bad-token", "detail":detail}),
                    &tokens,
                    bg
                )
                .is_none()
            );
        }
    }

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
    fn free_drawing_recenters_small_subjects_without_cropping_strokes_or_backgrounds() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let view = |layers: Value| {
            illustration(&json!({"recipe":"free","layers":layers}), &tokens, "teal")
                .unwrap()
                .viewbox
        };
        assert_eq!(
            view(json!([
                {"shape":"rect","xy":[0,0,100,100],"color":"rojo"},
                {"shape":"ellipse","xy":[70,30,10,12],"color":"azul"}
            ])),
            "45 5 50 50"
        );
        assert_eq!(
            view(json!([{"shape":"line","xy":[15,50,85,50],"width":10,"color":"azul"}])),
            "5 5 90 90"
        );
        assert_eq!(
            view(json!([{"shape":"curve","xy":[5,50,100,0,5,70],"color":"azul"}])),
            "0 0 100 100"
        );
        assert_eq!(
            view(json!([{"shape":"strip","xy":[5,1,9,33,2,11],"color":"azul"}])),
            "0 0 50 50"
        );
    }

    #[test]
    fn free_drawing_accepts_open_and_closed_curves_with_bounded_strokes() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut layers = json!([
            {"shape":"curve","color":"naranja","xy":[20,40,45,5,80,40,55,90,20,40]},
            {"shape":"curve-line","color":"blanco","xy":[30,40,50,15,70,40],"width":2},
            {"shape":"line","color":"azul","xy":[35,45,45,55,55,45]}
        ]);
        let svg = fragment(&layers, &tokens, "teal").unwrap().svg;
        assert!(svg.contains(r#"d="M 20 40 Q 45 5 80 40 Q 55 90 20 40 Z""#));
        assert!(svg.contains(r#"stroke-width="2""#));
        assert!(svg.contains(r#"stroke-width="3""#));
        assert!(ferimenty_scene::sanitize_svg(&svg).is_ok());
        let artwork = json!({"recipe":"appliance","layers":[
            {"shape":"rect","color":"teal","xy":[0,0,100,100]},
            {"part":"fondo de la escena","shape":"rect","color":"blanco","xy":[10,10,90,90]},
            {"part":"encimera","shape":"rect","color":"beige","xy":[10,10,90,90]},
            layers[0]
        ]});
        let free = illustration(&artwork, &tokens, "teal").unwrap();
        assert!(free.svg.starts_with("<path "));
        let mixed = json!([{"shape":"curve","color":"azul","xy":[20,40,45,5,80,40,72,50,75]}]);
        assert!(
            fragment(&mixed, &tokens, "teal")
                .unwrap()
                .svg
                .contains("Q 45 5 80 40 L 72 50 Z")
        );
        assert!(!free.svg.contains("<rect"));
        assert!(illustration(&json!({"recipe":"none","layers":layers}), &tokens, "teal").is_none());
        layers[1]["width"] = json!(13);
        assert!(fragment(&layers, &tokens, "teal").is_none());
        layers[1]["width"] = json!(2);
        layers[1]["xy"] = json!([30, 40, 50, 15, 70]);
        assert!(fragment(&layers, &tokens, "teal").is_none());
    }

    #[test]
    fn strip_keeps_both_edges_on_the_same_rows() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut layers = json!([{
            "part": "recorrido", "shape": "strip", "color": "azul",
            "xy": [18,46,57,49,35,63,84,18,76]
        }]);
        let artwork = fragment(&layers, &tokens, "blanco").unwrap();
        assert!(
            artwork
                .svg
                .contains("M 46 18 L 35 49 L 18 84 L 76 84 L 63 49 L 57 18 Z")
        );
        for invalid in [
            json!([49, 35, 63, 18, 46, 57]),
            json!([18, 57, 46, 49, 35, 63]),
        ] {
            layers[0]["xy"] = invalid;
            assert!(fragment(&layers, &tokens, "blanco").is_none());
        }
    }

    #[test]
    fn obstructed_route_composes_the_surface_and_different_obstacles() {
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut drawing = json!({
            "recipe":"obstructed-route", "body":"gris", "detail":"beige",
            "features":{"obstacle":"box"}, "layers":[]
        });
        let with_box = illustration(&drawing, &tokens, "pino").unwrap();
        drawing["features"]["obstacle"] = json!("branches");
        let with_branches = illustration(&drawing, &tokens, "pino").unwrap();
        assert_ne!(with_box.svg, with_branches.svg);
        for artwork in [with_box, with_branches] {
            assert!(artwork.svg.starts_with("<path "));
            assert!(artwork.svg.contains("var(--tok-beige)"));
            assert!(ferimenty_scene::sanitize_svg(&artwork.svg).is_ok());
        }
    }

    #[test]
    fn route_geometry_requires_an_obstacle_and_a_physical_path() {
        let narration = "Una roca tapa el sendero y quedan cajas sobre el carro.";
        let route = grounded_route(narration, "roca sobre el sendero", "bloquea").unwrap();
        assert_eq!(route["features"]["obstacle"], "round");
        assert!(grounded_route(narration, "", "bloquea").is_none());
        assert!(grounded_route(narration, "roca", "no está bloqueado").is_none());
        assert!(
            grounded_route("Una roca le hizo perder el equilibrio.", "roca", "bloquea").is_none()
        );
        let branches = grounded_route(
            "Las ramas bloquean el cauce del canal.",
            "ramas",
            "bloquean",
        )
        .unwrap();
        for preset in ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS {
            let tokens = StyleTokens::load(preset, None).unwrap();
            assert!(
                tokens
                    .bgs
                    .keys()
                    .all(|background| illustration(&branches, &tokens, background).is_some()),
                "no se pudo componer el dibujo con la paleta de {preset}"
            );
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
