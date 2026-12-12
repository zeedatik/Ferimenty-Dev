//! Plan visual de una IA de pago: antes de dibujar, la IA escribe por escena QUÉ se debe ver, dónde, con qué plano,
//! quién actúa y qué se mueve. Es lo que hacía el director del modelo pequeño y evita lo que pasa cuando una IA dibuja
//! sin pensar: la misma composición (un busto tras un mostrador) en todas las escenas mientras el guion cuenta acción.
//!
//! Reglas deterministas y baratas (sin llamar a ningún modelo). Por escena: describe una acción, tiene lugar, luz,
//! al menos dos cosas que se mueven, y dice en qué se distingue de la anterior. Del conjunto: variedad de planos, no
//! todo bustos, y la acción pide cuerpo.

use crate::ValidationIssue;
use serde::{Deserialize, Serialize};

/// Tipo de plano de la escena.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PlanShot {
    /// Lugar entero con las figuras pequeñas dentro.
    Wide,
    /// De la cintura para arriba, dos o tres figuras.
    Medium,
    /// Figuras de pies a cabeza actuando.
    FullBody,
    /// Un objeto o una mano (una jeringa, una carta, un reloj).
    Detail,
    /// Desde arriba.
    TopDown,
    /// Desde abajo: poder, amenaza.
    LowAngle,
    /// Lo que ve un personaje.
    Subjective,
}

/// Cuánto del cuerpo se ve.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PlanBody {
    Full,
    Half,
    Bust,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PlanCharacter {
    pub who: String,
    /// Qué hace con el cuerpo (corre hacia la cámara, se sienta, señala, cae…).
    pub pose: String,
    pub body: PlanBody,
    #[serde(default)]
    pub expression: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PlanMotion {
    /// Pieza que se mueve (un personaje, un objeto, el fondo).
    pub piece: String,
    /// Cómo se mueve y cuándo (entra corriendo por la izquierda al empezar, las cartas se reparten una a una…).
    pub action: String,
}

/// La intención visual de una escena.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneBrief {
    pub scene_id: String,
    /// Qué ocurre y qué se debe VER (no lo que se dice): una frase con verbo.
    pub what_happens: String,
    pub place: String,
    pub shot: PlanShot,
    #[serde(default)]
    pub characters: Vec<PlanCharacter>,
    #[serde(default)]
    pub objects: Vec<String>,
    pub motion: Vec<PlanMotion>,
    /// Emoción y luz de la escena.
    pub mood_and_light: String,
    /// En qué se distingue de la escena anterior (plano, lugar, composición). Obligatorio desde la segunda.
    #[serde(default)]
    pub different_from_previous: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metaphor: Option<String>,
}

fn issue(scene: &str, path: &str, message: impl Into<String>, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: "plan_rejected".into(),
        path: format!("/plans/{scene}{path}"),
        message: message.into(),
        hint: Some(hint.into()),
        fix: None,
    }
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Palabras que piden un cuerpo en acción (el cuerpo, no solo la cara).
const ACTION_STEMS: &[&str] = &[
    "corr", "camin", "entra", "sale", "persig", "salt", "golpe", "cae", "caí", "sient", "abre",
    "abri", "cruz", "lanz", "reparte", "entreg", "empuj", "huy", "huir", "baila", "pelea", "lucha",
    "levant", "señala", "abraz", "sube", "baja", "arrastr", "dispar", "juega", "juegan", "toma",
    "agarra", "recoge", "escapa", "vuela", "nada", "trepa",
];

/// Reglas de UNA escena. `previous` es la anterior en el orden del video (si la hay).
pub fn check_brief(brief: &SceneBrief, previous: Option<&SceneBrief>) -> Vec<ValidationIssue> {
    let s = brief.scene_id.as_str();
    let mut errors = Vec::new();
    if words(&brief.what_happens) < 6 || brief.what_happens.chars().count() > 400 {
        errors.push(issue(
            s,
            "/what_happens",
            "what_happens debe ser una frase de 6 a 60 palabras que diga qué ocurre y qué se VE",
            "describe la acción con un verbo («Matt corre hacia la salida mientras el barro le cubre un brazo»), no el tema",
        ));
    }
    if brief.place.trim().chars().count() < 3 {
        errors.push(issue(
            s,
            "/place",
            "falta el lugar",
            "di dónde ocurre (interior o exterior, rasgos del sitio)",
        ));
    }
    if brief.mood_and_light.trim().chars().count() < 3 {
        errors.push(issue(
            s,
            "/mood_and_light",
            "falta la emoción y la luz",
            "p. ej. «tensión, luz roja de emergencia»",
        ));
    }
    let moving: Vec<_> = brief
        .motion
        .iter()
        .filter(|m| m.piece.trim().len() >= 2 && words(&m.action) >= 2)
        .collect();
    if moving.len() < 2 {
        errors.push(issue(
            s,
            "/motion",
            "hacen falta al menos dos piezas que se mueven, cada una con piece y action",
            "p. ej. {piece:\"diablo\", action:\"entra por la izquierda con rebote al empezar\"} y {piece:\"nubes\", action:\"cruzan lento todo el tiempo\"}",
        ));
    }
    let text = brief.what_happens.to_lowercase();
    let acts = ACTION_STEMS.iter().any(|stem| text.contains(stem));
    if acts
        && !brief.characters.is_empty()
        && brief.characters.iter().all(|c| c.body == PlanBody::Bust)
    {
        errors.push(issue(
            s,
            "/characters",
            "la escena cuenta una acción pero todos los personajes están en busto",
            "una acción se ve con el cuerpo: pon body=full o half en quien actúa (y un plano medium, full_body o wide)",
        ));
    }
    if matches!(brief.shot, PlanShot::Wide | PlanShot::FullBody)
        && brief.characters.iter().any(|c| c.body == PlanBody::Bust)
    {
        errors.push(issue(
            s,
            "/characters",
            "un plano wide o full_body no admite personajes en busto",
            "en un plano general o de cuerpo completo las figuras se ven enteras (body=full)",
        ));
    }
    if let Some(prev) = previous {
        if words(&brief.different_from_previous) < 4 {
            errors.push(issue(
                s,
                "/different_from_previous",
                "di en qué se distingue de la escena anterior",
                "cambia plano, lugar o composición y descríbelo en una frase",
            ));
        }
        if prev.shot == brief.shot && prev.place.trim().eq_ignore_ascii_case(brief.place.trim()) {
            errors.push(issue(
                s,
                "/shot",
                "mismo plano y mismo lugar que la escena anterior",
                "cambia el plano (wide, medium, full_body, detail, top_down, low_angle, subjective) o el lugar",
            ));
        }
    }
    errors
}

/// Reglas del conjunto, cuando ya están planeadas todas las escenas (en el orden del video). Devuelve problemas en
/// palabras; vacío = el plan tiene la variedad que necesita un video.
pub fn check_plan(ordered: &[&SceneBrief]) -> Vec<String> {
    let mut problems = Vec::new();
    let n = ordered.len();
    if n < 4 {
        return problems;
    }
    let mut run = 1;
    for w in ordered.windows(2) {
        run = if w[0].shot == w[1].shot { run + 1 } else { 1 };
        if run > 2 {
            problems.push(format!(
                "tres escenas seguidas con el mismo plano en {} (cambia el de una de ellas)",
                w[1].scene_id
            ));
            break;
        }
    }
    let share = |pred: &dyn Fn(&SceneBrief) -> bool| {
        ordered.iter().filter(|b| pred(b)).count() as f32 / n as f32
    };
    for shot in [
        PlanShot::Wide,
        PlanShot::Medium,
        PlanShot::FullBody,
        PlanShot::Detail,
        PlanShot::TopDown,
        PlanShot::LowAngle,
        PlanShot::Subjective,
    ] {
        if share(&|b| b.shot == shot) > 0.4 {
            problems.push(format!(
                "más del 40 % de las escenas usan el mismo plano ({shot:?}): varía el encuadre"
            ));
        }
    }
    let bust = share(&|b| {
        !b.characters.is_empty() && b.characters.iter().all(|c| c.body == PlanBody::Bust)
    });
    if bust > 0.3 {
        problems.push(format!(
            "{:.0} % de las escenas son solo bustos: mínimo la mitad de las escenas con acción deben mostrar el cuerpo",
            bust * 100.0
        ));
    }
    if n >= 8 {
        if share(&|b| matches!(b.shot, PlanShot::Wide | PlanShot::FullBody)) < 0.15 {
            problems.push(
                "faltan planos generales o de cuerpo completo (al menos el 15 % de las escenas)"
                    .into(),
            );
        }
        if !ordered.iter().any(|b| b.shot == PlanShot::Detail) {
            problems.push(
                "falta al menos un plano detalle (un objeto o una mano que cuente algo)".into(),
            );
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief(id: &str, shot: PlanShot, place: &str, body: PlanBody) -> SceneBrief {
        SceneBrief {
            scene_id: id.into(),
            what_happens: "Matt corre hacia la salida mientras el barro le cubre un brazo".into(),
            place: place.into(),
            shot,
            characters: vec![PlanCharacter {
                who: "Matt".into(),
                pose: "corre hacia la cámara".into(),
                body,
                expression: "pánico".into(),
            }],
            objects: vec![],
            motion: vec![
                PlanMotion {
                    piece: "matt".into(),
                    action: "entra corriendo por la izquierda".into(),
                },
                PlanMotion {
                    piece: "humo".into(),
                    action: "sube lento todo el tiempo".into(),
                },
            ],
            mood_and_light: "tensión, luz roja de emergencia".into(),
            different_from_previous: "pasa del interior al exterior con plano general".into(),
            metaphor: None,
        }
    }

    #[test]
    fn a_scene_that_shows_an_action_with_the_body_passes() {
        assert!(
            check_brief(
                &brief("s01", PlanShot::FullBody, "pasillo", PlanBody::Full),
                None
            )
            .is_empty()
        );
    }

    #[test]
    fn an_action_told_with_busts_is_rejected_and_so_is_a_wide_shot_of_busts() {
        let e = check_brief(
            &brief("s02", PlanShot::Medium, "pasillo", PlanBody::Bust),
            None,
        );
        assert!(e.iter().any(|i| i.path.ends_with("/characters")), "{e:?}");
        let e = check_brief(
            &brief("s02", PlanShot::Wide, "pasillo", PlanBody::Bust),
            None,
        );
        assert!(e.iter().any(|i| i.message.contains("wide")), "{e:?}");
    }

    #[test]
    fn it_needs_two_moving_pieces_a_place_and_what_changes() {
        let mut b = brief("s02", PlanShot::Medium, "pasillo", PlanBody::Full);
        b.motion.truncate(1);
        b.place = String::new();
        b.different_from_previous = "igual".into();
        let prev = brief("s01", PlanShot::Medium, "", PlanBody::Full);
        let paths: Vec<String> = check_brief(&b, Some(&prev))
            .into_iter()
            .map(|i| i.path)
            .collect();
        for p in ["/motion", "/place", "/different_from_previous"] {
            assert!(paths.iter().any(|x| x.ends_with(p)), "{p}: {paths:?}");
        }
    }

    #[test]
    fn the_same_shot_in_the_same_place_twice_in_a_row_is_rejected() {
        let prev = brief("s01", PlanShot::Medium, "Sala", PlanBody::Full);
        let b = brief("s02", PlanShot::Medium, "sala", PlanBody::Full);
        assert!(
            check_brief(&b, Some(&prev))
                .iter()
                .any(|i| i.path.ends_with("/shot"))
        );
    }

    #[test]
    fn a_plan_of_all_busts_with_one_shot_has_problems_and_a_varied_one_does_not() {
        let same: Vec<SceneBrief> = (0..10)
            .map(|i| {
                brief(
                    &format!("s{i:02}"),
                    PlanShot::Medium,
                    "mostrador",
                    PlanBody::Bust,
                )
            })
            .collect();
        let refs: Vec<&SceneBrief> = same.iter().collect();
        let problems = check_plan(&refs);
        assert!(problems.len() >= 3, "{problems:?}");
        let shots = [
            PlanShot::Wide,
            PlanShot::Medium,
            PlanShot::FullBody,
            PlanShot::Detail,
            PlanShot::LowAngle,
            PlanShot::Medium,
            PlanShot::TopDown,
            PlanShot::FullBody,
            PlanShot::Subjective,
            PlanShot::Wide,
        ];
        let varied: Vec<SceneBrief> = shots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                brief(
                    &format!("s{i:02}"),
                    *s,
                    &format!("lugar {i}"),
                    PlanBody::Full,
                )
            })
            .collect();
        let refs: Vec<&SceneBrief> = varied.iter().collect();
        assert!(check_plan(&refs).is_empty(), "{:?}", check_plan(&refs));
    }
}
