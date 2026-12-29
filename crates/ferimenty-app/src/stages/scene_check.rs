//! Comprobación antes de capturar: compara lo que pidió la dirección con lo que quedó en la escena y
//! repone, una sola vez y sin llamar al modelo, lo que se haya perdido por el camino.

use ferimenty_domain::{
    ActionSource, AmbientEffect, Clima, Hora, SceneBrief, SceneDirection, SceneSpec, StyleConfig,
    Template, TipoAccion, ValidationReport, VisualAction,
};
use ferimenty_playbook::{AssetCatalog, brief::fold, objects};
use ferimenty_scene::{StyleTokens, validate_spec};

use crate::stages::issue;

/// Fondos sin escenario propio: con ellos, un plano sin nada más está en blanco.
const NEUTRAL: &str = "neutro-";
const SLOTS: [&str; 5] = [
    "center",
    "below-right",
    "below-left",
    "above-right",
    "above-left",
];

/// ¿La cita es un trozo literal de la narración?
pub(super) fn cited(cita: &str, narration: &str) -> bool {
    let plain = |text: &str| fold(&text.to_lowercase()).trim().to_owned();
    let cita = plain(cita);
    cita.chars().count() >= 3 && plain(narration).contains(&cita)
}

/// El elemento que ocupa un papel: 0 es el sujeto y `n` es `must_show[n - 1]`.
fn element(action: &VisualAction, index: u8) -> Option<&str> {
    let text = match usize::from(index).checked_sub(1) {
        None => action.subject.as_str(),
        Some(i) => action.must_show.get(i)?.as_str(),
    };
    let text = ferimenty_playbook::fidelity::split_pin(text).0.trim();
    (!text.is_empty()).then_some(text)
}

/// Lo que una acción respaldada por la voz necesita ver, aunque la voz no lo nombre (la canasta de
/// quien encesta).
pub(super) fn implied(action: Option<&VisualAction>, narration: &str) -> Vec<String> {
    let Some(action) = action else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for a in action.acciones.iter().filter(|a| cited(&a.cita, narration)) {
        for index in [a.quien, a.que, a.desde, a.hacia, a.con]
            .into_iter()
            .flatten()
        {
            if let Some(text) = element(action, index)
                && !out.iter().any(|t| t == text)
            {
                out.push(text.to_owned());
            }
        }
    }
    out
}

/// ¿Una acción citada habla del sujeto? Entonces su movimiento propuesto tiene respaldo.
pub(super) fn backs_movement(action: &VisualAction, narration: &str) -> bool {
    action
        .acciones
        .iter()
        .any(|a| (a.quien == Some(0) || a.que == Some(0)) && cited(&a.cita, narration))
}

/// Enganche del mecanismo A: Qwen elegirá entre candidatos para lo que no tiene dibujo seguro. Se
/// escribirá cuando el experimento diga si acierta; hasta entonces no elige nada.
fn choose_drawings(_gaps: &[String], _narration: &str) -> Vec<Option<String>> {
    Vec::new()
}

/// El dibujo de objeto para un elemento: el resuelto y, si no, el de su nombre sin modificadores.
/// Las personas no salen de aquí: las pone el reparto.
fn drawing_for(label: &str, brief: &SceneBrief) -> Option<String> {
    let found = ferimenty_playbook::fidelity::resolve_element(label, brief);
    let head = objects::head_noun(label);
    let id = match found.kind.as_deref() {
        Some("prop") => head
            .as_deref()
            .and_then(objects::content_of)
            .map(str::to_owned)
            .or(found.id),
        Some(_) => None,
        None => match objects::find(head.as_deref()?, &brief.beat.narration) {
            objects::Match::Found(id) => Some(id.to_owned()),
            _ => None,
        },
    }?;
    let person = objects::sheet(&id).is_some_and(|s| s.persona)
        || head
            .as_deref()
            .is_some_and(ferimenty_playbook::protagonist::names_a_person);
    (!person).then_some(id)
}

/// ¿El plano no enseña nada que no sea el fondo?
fn bare(spec: &SceneSpec) -> bool {
    spec.cast.is_empty()
        && spec.props.is_empty()
        && spec.marks.is_empty()
        && spec.panels.is_empty()
        && spec.figures.is_none()
        && spec.chip.is_none()
        && spec.fragment.is_none()
        && spec.html.is_none()
        && spec.art.is_none()
        && spec.resolution.is_none()
}

struct Wanted {
    label: String,
    id: Option<String>,
}

/// Lo que la dirección pidió, tiene respaldo y no está.
fn missing(spec: &SceneSpec, action: &VisualAction, brief: &SceneBrief, idea: &str) -> Vec<Wanted> {
    let narration = brief.beat.narration.as_str();
    let implied = implied(Some(action), narration);
    let empty = bare(spec);
    let said = |label: &str, id: Option<&str>| {
        let mut names: Vec<String> = objects::head_noun(label).into_iter().collect();
        if let Some(sheet) = id.and_then(objects::sheet) {
            names.extend(sheet.es.iter().cloned());
        }
        [narration, idea]
            .iter()
            .any(|text| objects::mentions(text, &names))
    };
    let change_form = action.form.as_deref() == Some("antes-despues");
    let labels = std::iter::once((action.subject.as_str(), true, false)).chain(
        action
            .must_show
            .iter()
            .enumerate()
            .map(|(i, m)| (m.as_str(), false, change_form && i < 2)),
    )
    .enumerate();
    let mut out: Vec<Wanted> = Vec::new();
    for (n, (label, subject, change)) in labels {
        let label = ferimenty_playbook::fidelity::split_pin(label).0.trim();
        // «Rosa», que el director llama mujer, es alguien: la pone el reparto.
        let someone = action
            .en
            .get(n)
            .is_some_and(|g| ferimenty_playbook::protagonist::english_person(g))
            && [narration, idea]
                .iter()
                .any(|t| ferimenty_playbook::protagonist::is_proper_name(t, label));
        if label.is_empty() || someone {
            continue;
        }
        let head: Vec<String> = objects::head_noun(label).into_iter().collect();
        if head
            .iter()
            .any(|w| ferimenty_playbook::fidelity::is_abstract(w))
            || objects::denied(narration, &head)
            || action.sin.iter().any(|s| s.eq_ignore_ascii_case(label))
        {
            continue;
        }
        let id = drawing_for(label, brief);
        let backed = implied.iter().any(|t| t == label) || said(label, id.as_deref());
        // En un plano vacío el sujeto se intenta siempre; el resto, solo con respaldo.
        if !(backed || change || (empty && subject)) {
            continue;
        }
        let name = |id: &str| {
            objects::sheet(id)
                .and_then(|s| s.es.first().cloned())
                .unwrap_or_else(|| id.to_owned())
        };
        let shown = id.as_ref().is_some_and(|id| {
            spec.props.iter().any(|p| {
                &p.id == id
                    || name(&p.id) == name(id)
                    // «maceta con planta» ya enseña la planta.
                    || head.iter().any(|w| {
                        objects::sheet(&p.id).is_some_and(|s| {
                            s.es.iter().any(|g| g.ends_with(&format!(" con {w}")))
                        })
                    })
                    || state_group(&p.id).is_some() && state_group(&p.id) == state_group(id)
            }) || out.iter().any(|w| w.id.as_ref() == Some(id))
        });
        // Quien actúa como figura, el fondo o el dibujo propio ya lo representan.
        let figure = subject
            && (!spec.cast.is_empty()
                || spec.fragment.is_some()
                || spec.props.iter().any(|p| {
                    p.id == ferimenty_scene::DRAWN_PROP_ID
                        || objects::sheet(&p.id).is_some_and(|s| s.persona)
                }));
        let place = ferimenty_playbook::fidelity::resolve_element(label, brief)
            .kind
            .is_some_and(|k| k != "prop");
        if !(shown || figure || place) {
            out.push(Wanted {
                label: label.to_owned(),
                id,
            });
        }
    }
    let gaps: Vec<String> = out
        .iter()
        .filter(|w| w.id.is_none())
        .map(|w| w.label.clone())
        .collect();
    let mut chosen = choose_drawings(&gaps, narration).into_iter();
    for wanted in out.iter_mut().filter(|w| w.id.is_none()) {
        wanted.id = chosen.next().flatten();
    }
    out
}

/// Pone un dibujo en un hueco libre. `false` si no cabe o la spec dejaría de ser válida.
fn place(spec: &mut SceneSpec, id: &str, style: &StyleConfig) -> bool {
    if spec
        .composition
        .as_ref()
        .is_some_and(|c| c.staging.is_some())
    {
        return false;
    }
    let mut candidate = spec.clone();
    if bare(&candidate)
        && AssetCatalog::embedded()
            .template(candidate.template)
            .props_max
            == 0
    {
        candidate.template = Template::PropFocus;
    }
    let template = AssetCatalog::embedded().template(candidate.template);
    if candidate.props.len() >= template.props_max.min(3) {
        return false;
    }
    let layout = if candidate.aspect == ferimenty_domain::Aspect::Horizontal {
        &template.h
    } else {
        &template.v
    };
    let Some(slot) = SLOTS.into_iter().find(|slot| {
        layout.props.contains_key(*slot)
            && !candidate.props.iter().any(|p| p.slot == *slot)
            && !candidate.cast.iter().any(|c| c.slot == *slot)
    }) else {
        return false;
    };
    candidate.props.push(ferimenty_domain::PropRef {
        id: id.into(),
        slot: slot.into(),
        tint: None,
        count: None,
        size: None,
        faces: None,
    });
    if candidate.hero == "title" || spec.props.is_empty() && candidate.cast.is_empty() {
        candidate.hero = format!("props.{}", candidate.props.len() - 1);
    }
    let valid = validate_spec(&serde_json::json!(candidate), style).ok;
    if valid {
        *spec = candidate;
    }
    valid
}

/// Un icono de algo que ya está dibujado sobra.
fn icon_twins(spec: &mut SceneSpec, style: &StyleConfig) {
    let drawn = |tail: &str| {
        spec.props
            .iter()
            .filter(|p| !p.id.starts_with("ic-"))
            .filter_map(|p| objects::sheet(&p.id))
            .any(|s| s.en.iter().any(|g| g == tail))
    };
    let twin = |id: &str| {
        id.strip_prefix("ic-")
            .is_some_and(|tail| drawn(&tail.replace('-', " ")))
    };
    let mut candidate = spec.clone();
    candidate.props.retain(|p| !twin(&p.id));
    if candidate.props.len() == spec.props.len() {
        return;
    }
    let hero = spec
        .hero
        .strip_prefix("props.")
        .and_then(|i| i.parse::<usize>().ok())
        .and_then(|i| spec.props.get(i));
    if let Some(hero) = hero {
        let at = candidate.props.iter().position(|p| p.id == hero.id);
        candidate.hero = format!("props.{}", at.unwrap_or(0));
    }
    if validate_spec(&serde_json::json!(candidate), style).ok {
        *spec = candidate;
    }
}

/// ¿La dirección pide ver un cambio?
fn shows_change(action: &VisualAction, narration: &str) -> bool {
    action.form.as_deref() == Some("antes-despues")
        || action
            .acciones
            .iter()
            .any(|a| a.tipo == TipoAccion::Cambiar && cited(&a.cita, narration))
}

fn state_group(id: &str) -> Option<&'static str> {
    objects::sheet(id).and_then(|s| s.estado_de.as_deref())
}

/// De un objeto con estados se ve uno, salvo que se cuente el cambio: entonces el de antes a la
/// izquierda y el de después a la derecha.
fn states(spec: &mut SceneSpec, action: &VisualAction, narration: &str, style: &StyleConfig) {
    if shows_change(action, narration) {
        for i in 0..spec.props.len() {
            let said = objects::states_in_text(&spec.props[i].id, narration);
            let shown = |id: &str| spec.props.iter().any(|p| p.id == id);
            if let (Some(first), Some(last)) = (said.first(), said.last())
                && first != last
                && !(shown(first) && shown(last))
            {
                // El dibujo resuelto suele ser el estado final: pasa a ser el de antes.
                let mut candidate = spec.clone();
                candidate.props[i].id = (*first).into();
                if place(&mut candidate, last, style) {
                    *spec = candidate;
                }
                return;
            }
        }
        return;
    }
    let mut seen: Vec<&str> = Vec::new();
    let hero = spec
        .hero
        .strip_prefix("props.")
        .and_then(|i| i.parse::<usize>().ok())
        .and_then(|i| spec.props.get(i))
        .map(|p| p.id.clone());
    let mut candidate = spec.clone();
    candidate.props.retain(|p| match state_group(&p.id) {
        Some(group) if seen.contains(&group) => false,
        Some(group) => {
            seen.push(group);
            true
        }
        None => true,
    });
    if candidate.props.len() == spec.props.len() {
        return;
    }
    if let Some(hero) = hero {
        let at = candidate.props.iter().position(|p| p.id == hero);
        candidate.hero = format!("props.{}", at.unwrap_or(0));
    }
    if validate_spec(&serde_json::json!(candidate), style).ok {
        *spec = candidate;
    }
}

/// En «antes y después», lo primero va a la izquierda.
fn before_and_after(spec: &mut SceneSpec, action: &VisualAction, brief: &SceneBrief) {
    let narration = brief.beat.narration.as_str();
    if !shows_change(action, narration) {
        return;
    }
    // Dos estados del mismo objeto en el orden contado; si no, los dos primeros que se piden.
    let by_state = spec.props.iter().find_map(|p| {
        let said = objects::states_in_text(&p.id, narration);
        let (first, last) = (said.first()?, said.last()?);
        (first != last).then(|| [(*first).to_owned(), (*last).to_owned()])
    });
    let pair: Vec<String> = match by_state {
        Some(pair) => pair.to_vec(),
        None => action
            .must_show
            .iter()
            .take(2)
            .filter_map(|label| {
                drawing_for(ferimenty_playbook::fidelity::split_pin(label).0, brief)
            })
            .collect(),
    };
    let mut at = pair
        .iter()
        .filter_map(|id| spec.props.iter().position(|p| &p.id == id));
    let (Some(first), Some(second)) = (at.next(), at.next()) else {
        return;
    };
    let template = AssetCatalog::embedded().template(spec.template);
    let layout = if spec.aspect == ferimenty_domain::Aspect::Horizontal {
        &template.h
    } else {
        &template.v
    };
    let taken = spec.props.iter().enumerate().any(|(i, p)| {
        i != first && i != second && (p.slot == "below-left" || p.slot == "below-right")
    });
    if first != second
        && !taken
        && layout.props.contains_key("below-left")
        && layout.props.contains_key("below-right")
    {
        spec.props[first].slot = "below-left".into();
        spec.props[second].slot = "below-right".into();
    }
}

/// Fondos que son un cielo, no un lugar.
pub(super) const SKIES: [&str; 4] = ["noche", "noche-estrellada", "amanecer", "lluvia"];

/// El cielo que la voz nombra, por los alias del catálogo.
fn sky_said(narration: &str) -> Option<&'static str> {
    let plain = |text: &str| {
        let words = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| fold(&w.to_lowercase()))
            .collect::<Vec<_>>()
            .join(" ");
        format!(" {words} ")
    };
    let said = plain(narration);
    SKIES.into_iter().find(|id| {
        AssetCatalog::embedded()
            .backdrops
            .get(*id)
            .is_some_and(|b| b.aliases.iter().any(|a| said.contains(&plain(a))))
    })
}

/// La hora y el clima: sin lugar conocido ponen su propio cielo; con lugar, tiñen el suyo. Lo que la
/// voz dice del color del cielo manda.
fn weather(
    spec: &mut SceneSpec,
    action: &VisualAction,
    narration: &str,
    previous: Option<&SceneSpec>,
) {
    let Some(scene) = spec.bg.scene.clone() else {
        return;
    };
    if spec.art.is_some() || spec.bg.local_png.is_some() {
        return;
    }
    let sky = match (action.hora, action.clima) {
        (Some(Hora::Noche), _) => Some("noche"),
        (_, Some(Clima::Lluvia)) => Some("lluvia"),
        (Some(Hora::Amanecer | Hora::Atardecer), _) => Some("amanecer"),
        (Some(Hora::Dia), _) => None,
        (None, _) => sky_said(narration).or_else(|| {
            // La noche sigue mientras la historia no cambie de lugar ni de hora.
            previous
                .filter(|p| {
                    p.bg.scene.as_ref() == Some(&scene) && p.sky_color.as_deref() == Some("carbon")
                })
                .map(|_| "noche")
        }),
    };
    if scene == "neutro-exterior" {
        if let Some(sky) = sky.filter(|id| AssetCatalog::embedded().backdrops.contains_key(*id)) {
            spec.bg.scene = Some(sky.into());
        }
    } else if !SKIES.contains(&scene.as_str()) && spec.sky_color.is_none() {
        let tint = match (sky, action.hora, action.clima) {
            (Some("noche" | "noche-estrellada"), ..) => Some("carbon"),
            (Some("lluvia"), ..) | (_, _, Some(Clima::Nublado | Clima::Niebla)) => Some("gris"),
            (Some("amanecer"), Some(Hora::Atardecer), _) => Some("naranja"),
            (Some("amanecer"), ..) => Some("rosa"),
            _ => None,
        };
        spec.sky_color = tint.map(str::to_owned);
    }
    let effect = match action.clima {
        Some(Clima::Lluvia) => AmbientEffect::Rain,
        Some(Clima::Viento) => AmbientEffect::Wind,
        _ => return,
    };
    if scene != "neutro-interior" && !spec.atmosphere.contains(&effect) {
        spec.atmosphere.push(effect);
    }
}

/// Lo que ya salió grande o pequeño lo sigue siendo.
fn keep_size(spec: &mut SceneSpec, previous: Option<&SceneSpec>) {
    for prop in spec.props.iter_mut().filter(|p| p.size.is_none()) {
        prop.size = previous
            .iter()
            .flat_map(|s| &s.props)
            .find(|p| p.id == prop.id)
            .and_then(|p| p.size.clone());
    }
}

/// Compara y repone. Devuelve sin tocar nada las escenas que no decide la máquina.
pub(super) fn run(
    spec: &mut SceneSpec,
    report: &mut ValidationReport,
    direction: Option<&SceneDirection>,
    (brief, idea): (&SceneBrief, &str),
    previous: Option<&SceneSpec>,
    (style, tokens): (&StyleConfig, &StyleTokens),
) {
    let Some(action) = direction
        .and_then(|d| d.visual_action.as_ref())
        .filter(|a| a.source == ActionSource::Model)
    else {
        return;
    };
    if spec.art.is_some()
        || spec.resolution.is_some()
        || !ferimenty_scene::composition::is_composable(spec.template) && !bare(spec)
    {
        return;
    }
    let mut checked = spec.clone();
    keep_size(&mut checked, previous);
    weather(&mut checked, action, &brief.beat.narration, previous);
    if checked != *spec && validate_spec(&serde_json::json!(checked), style).ok {
        *spec = checked;
    }
    let mut restored = Vec::new();
    let mut lost = Vec::new();
    // La elipsis deja fuera cosas a propósito; vacía no puede quedar.
    if action.form.as_deref() != Some("elipsis") || bare(spec) {
        for wanted in missing(spec, action, brief, idea) {
            match &wanted.id {
                Some(id) if place(spec, id, style) => restored.push(wanted.label),
                _ => lost.push(wanted.label),
            }
        }
    }
    icon_twins(spec, style);
    states(spec, action, &brief.beat.narration, style);
    before_and_after(spec, action, brief);
    if !restored.is_empty() {
        report
            .auto_fixes
            .push(format!("Se repuso lo que faltaba: {}", restored.join(", ")));
    }
    let subject = action.subject.trim();
    if bare(spec)
        && !subject.is_empty()
        && action.subject_kind != Some(ferimenty_domain::SubjectKind::Lugar)
        && ferimenty_playbook::fidelity::resolve_element(subject, brief)
            .kind
            .as_deref()
            != Some("bg")
    {
        let blank = spec
            .bg
            .scene
            .as_deref()
            .is_none_or(|id| id.starts_with(NEUTRAL));
        super::scene_drawing::rescue(spec, report, brief, direction, (style, tokens), blank);
    }
    if !lost.is_empty() {
        report.warnings.push(issue(
            "subject_not_drawn",
            "/props",
            format!("Sin dibujo o sin sitio: {}", lost.join(", ")),
            None,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_domain::Accion;

    fn action(cita: &str) -> VisualAction {
        VisualAction {
            subject: "pelota".into(),
            must_show: vec!["canasta".into()],
            acciones: vec![Accion {
                tipo: TipoAccion::Trasladar,
                quien: None,
                que: Some(0),
                desde: None,
                hacia: Some(1),
                con: Some(7),
                cita: cita.into(),
            }],
            ..VisualAction::default()
        }
    }

    #[test]
    fn only_a_literal_quote_backs_what_the_voice_does_not_name() {
        let voice = "Nora encestó desde lejos.";
        assert_eq!(
            implied(Some(&action("Encestó")), voice),
            ["pelota", "canasta"]
        );
        assert!(implied(Some(&action("mete gol")), voice).is_empty());
        assert!(implied(Some(&action("")), voice).is_empty());
        assert!(backs_movement(&action("encesto"), voice));
    }
}
