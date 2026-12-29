//! Acciones con papeles («A entrega X a B», «X cruza sobre Y») sobre una escena ya compuesta.
//! Aquí solo se decide quién hace qué; la geometría y el contacto con las manos los resuelve
//! `motion_actions.js` en el navegador. Sin acciones no se añade nada y el HTML queda como estaba.

use crate::motion::{Emphasis, Entrance, MotionPlan};
use ferimenty_domain::{CameraMove, Movement, SceneSpec, TipoAccion, VisualAction};
use serde_json::{Map, Value, json};

/// Segundo script de la escena; solo viaja cuando hay algo que hacer.
pub const ACTIONS_JS: &str = include_str!("motion_actions.js");

/// Elemento de la escena: `(es_persona, índice en cast o en props)`.
pub type Item = (bool, usize);
/// Dibujo que representa a una persona: id y estilo que oculta lo que lleva en la mano.
pub type Figure = (String, String);

fn reference(spec: &SceneSpec, (person, index): Item, figures: &[Figure]) -> Option<Value> {
    if person {
        return spec.cast.get(index).map(|_| json!({"cast": index}));
    }
    let id = &spec.props.get(index)?.id;
    let nth = spec.props[..index].iter().filter(|p| p.id == *id).count();
    Some(match figures.iter().find(|f| f.0 == *id) {
        Some((_, hide)) => json!({"prop": id, "n": nth, "figure": true, "hide": hide}),
        None => json!({"prop": id, "n": nth}),
    })
}

impl MotionPlan {
    /// `items[n]` es el elemento de la escena que corresponde al papel `n` (0 = sujeto, `n` =
    /// `must_show[n - 1]`). Una acción sin quién o sin qué reconocibles se ignora, igual que
    /// cualquiera sobre arte externo, que trae su propio movimiento. `figures` son los dibujos que
    /// representan a una persona: actúan como tal, aunque sin brazos que mover.
    pub fn act(
        &mut self,
        spec: &SceneSpec,
        action: &VisualAction,
        items: &[Option<Item>],
        figures: &[Figure],
    ) {
        if spec.art.is_some() {
            return;
        }
        let role = |n: Option<u8>| {
            n.and_then(|n| items.get(usize::from(n)).copied().flatten())
                .and_then(|item| reference(spec, item, figures))
        };
        let mut steps: Vec<Value> = Vec::new();
        for a in &action.acciones {
            let (quien, que) = (role(a.quien), role(a.que));
            let (desde, hacia) = (role(a.desde), role(a.hacia));
            let person = |r: &Option<Value>| {
                r.as_ref()
                    .is_some_and(|r| r.get("cast").is_some() || r.get("figure").is_some())
            };
            // Quien junta dos cosas lleva una hasta la otra; en «antes y después» las dos se quedan
            // en su lado y lo nuevo aparece.
            let carries = a.tipo == TipoAccion::Juntar
                && person(&quien)
                && que.is_some()
                && hacia.is_some()
                && !person(&que);
            let compared = a.tipo == TipoAccion::Cambiar
                && action.form.as_deref() == Some("antes-despues")
                && hacia.is_some();
            let (kind, que, hacia) = match (carries, compared) {
                (true, _) => (TipoAccion::Trasladar, que, hacia),
                (_, true) => (TipoAccion::Aparecer, hacia, None),
                _ => (a.tipo, que, hacia),
            };
            let enough = match kind {
                TipoAccion::Meter => que.is_some() && hacia.is_some(),
                TipoAccion::Sacar => que.is_some() && (desde.is_some() || hacia.is_some()),
                TipoAccion::Juntar | TipoAccion::Separar => {
                    [&quien, &que, &desde, &hacia]
                        .iter()
                        .filter(|r| r.is_some())
                        .count()
                        >= 2
                }
                _ => quien.is_some() || que.is_some(),
            };
            if !enough {
                continue;
            }
            let modo = match action.movement {
                _ if carries => "empujar",
                Some(Movement::Empujar) => "empujar",
                Some(Movement::Alejarse | Movement::Rebotar) => "lanzar",
                _ => "llevar",
            };
            let tipo = serde_json::to_value(kind).unwrap_or(Value::Null);
            let mut step = Map::new();
            step.insert("tipo".into(), tipo);
            step.insert("modo".into(), modo.into());
            for (key, value) in [
                ("quien", quien),
                ("que", que),
                ("desde", desde),
                ("hacia", hacia),
                ("con", role(a.con)),
            ] {
                if let Some(value) = value {
                    step.insert(key.into(), value);
                }
            }
            steps.push(step.into());
        }
        if steps.is_empty() {
            steps.extend(own_movement(spec, action));
        }
        if steps.is_empty() {
            return;
        }
        self.acting = Some(json!({"duration": self.duration_s, "steps": steps}));
        // Las acciones mandan sobre la trayectoria única, y nada debe mover el cuadro debajo.
        (self.movement, self.then, self.settled) = (None, None, None);
        self.hero_selector = None;
        (self.entrance, self.emphasis) = (Entrance::None, Emphasis::None);
        self.camera = CameraMove::None;
    }
}

/// Una persona protagonista y quieta a la que se le propuso un movimiento lo hace, sea cual sea
/// el verbo.
fn own_movement(spec: &SceneSpec, action: &VisualAction) -> Option<Value> {
    let index = spec.hero.strip_prefix("cast.")?.parse::<usize>().ok()?;
    let member = spec.cast.get(index)?;
    let still = matches!(member.pose.as_str(), "front" | "neutral" | "parado");
    let staged = spec
        .composition
        .as_ref()
        .is_some_and(|c| c.staging.is_some());
    if !still || staged {
        return None;
    }
    let kind = match action.movement? {
        Movement::Avanzar | Movement::Alejarse => "andar",
        Movement::Rebotar => "saltar",
        Movement::Caer => "caer",
        Movement::Girar | Movement::Balancear => "mecer",
        _ => return None,
    };
    Some(json!({"tipo": kind, "quien": {"cast": index}}))
}

/// Quien actúa camina con sus propias piernas: la zancada que recorre el cuadro por su cuenta se
/// apaga para que no se sumen dos recorridos.
pub(crate) fn hand_over(html: &str, acting: &Value) -> String {
    let mut html = html.to_string();
    let steps = acting["steps"].as_array().into_iter().flatten();
    for index in steps.flat_map(|s| {
        ["quien", "que", "hacia", "desde", "con"]
            .into_iter()
            .filter_map(|k| s[k]["cast"].as_u64())
    }) {
        for pose in ["corre", "marcha", "entrando"] {
            html = html.replace(
                &format!(r#"data-performer="{index}" data-action="{pose}""#),
                &format!(r#"data-performer="{index}" data-action="rest""#),
            );
        }
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{animate_html, motion_for_spec};

    fn spec() -> SceneSpec {
        serde_json::from_value(json!({
            "schema_version": 1, "scene_id": "s01", "beat_id": "b01", "est_duration": 3.0,
            "aspect": "9:16", "template": "solo-reaction", "style_ref": "simple-eficaz",
            "phase": "gancho", "bg": {"token": "teal", "vignette": 0, "scene": null},
            "title": {"text": "A", "accent_word": null}, "chip": null,
            "cast": [{"id": "cuerpo", "pose": "front", "expression": "neutral",
                      "slot": "center", "scale": 1.0}],
            "props": [{"id": "fe-package", "slot": "below-right"}],
            "marks": [], "hero": "cast.0", "framing": null,
            "camera": {"move": "none", "amount": 1, "anchor": "center"},
            "transition_in": {"kind":"cut"}, "fragment": null, "seed": 1
        }))
        .expect("spec")
    }

    const PAGE: &str = r#"<body><g data-performer="0" data-action="corre"></g></body>"#;

    #[test]
    fn without_actions_the_page_is_the_same_as_before() {
        let spec = spec();
        let action = VisualAction::default();
        let plain = motion_for_spec(&spec, 3.0, Some(&action));
        let mut acted = plain.clone();
        acted.act(&spec, &action, &[Some((true, 0))], &[]);
        assert_eq!(animate_html(PAGE, &plain), animate_html(PAGE, &acted));
    }

    #[test]
    fn an_action_names_its_roles_and_hands_the_walk_to_the_script() {
        let spec = spec();
        let action: VisualAction = serde_json::from_value(json!({
            "subject": "cartero", "movement": "empujar",
            "acciones": [{"tipo": "trasladar", "quien": 0, "que": 1, "cita": "empuja la caja"}]
        }))
        .expect("acción");
        let mut plan = motion_for_spec(&spec, 3.0, Some(&action));
        plan.act(&spec, &action, &[Some((true, 0)), Some((false, 0))], &[]);
        let html = animate_html(PAGE, &plan);
        assert!(html.contains(r#""modo":"empujar""#));
        assert!(html.contains(r#""prop":"fe-package""#));
        assert!(html.contains(r#"data-action="rest""#));
        // Sin nadie reconocible no se inventa nada.
        let mut idle = motion_for_spec(&spec, 3.0, Some(&action));
        idle.act(&spec, &action, &[None, None], &[]);
        assert!(idle.acting.is_none());
    }

    #[test]
    fn a_still_person_does_the_proposed_movement() {
        let spec = spec();
        let action: VisualAction =
            serde_json::from_value(json!({"subject": "cartero", "movement": "rebotar"}))
                .expect("acción");
        let mut plan = motion_for_spec(&spec, 3.0, Some(&action));
        plan.act(&spec, &action, &[Some((true, 0))], &[]);
        assert!(
            plan.acting
                .is_some_and(|a| a["steps"][0]["tipo"] == "saltar")
        );
    }
}
