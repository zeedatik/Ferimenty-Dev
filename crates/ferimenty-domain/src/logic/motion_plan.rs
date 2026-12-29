//! Plan de movimiento: después de planear qué se ve, la IA decide qué se mueve en cada escena, cómo y POR QUÉ según la
//! historia. Es lo que evita el movimiento de plantilla (un barrido de luz, un paso al costado y una cabeza que se
//! inclina en las 60 escenas): cada movimiento tiene una razón de la escena, y el servidor comprueba después que las
//! pistas de movimiento del dibujo cumplan lo planeado.

use crate::logic::art_plan::{SceneBrief, fold, narrated_actions, repeated_phrase};
use crate::{ArtMotion, MotionTrack, ValidationIssue};
use serde::{Deserialize, Serialize};

/// Qué clase de movimiento es.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum MoverKind {
    /// Un personaje hace algo con el cuerpo (corre, golpea, se levanta, señala).
    Action,
    /// Un personaje reacciona a lo que pasa (retrocede, cae, se encoge, se vuelve a mirar).
    Reaction,
    /// Un personaje expresa lo que siente (tiembla, respira hondo, baja la cabeza).
    Emotion,
    /// Un objeto se mueve (la puerta se abre, la jeringa entra, las gotas suben).
    Object,
    /// El ambiente se mueve (lluvia, humo, luces, multitud de fondo).
    Environment,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Amplitude {
    /// Un gesto pequeño (respirar, parpadear, ladear la cabeza).
    Small,
    /// Un movimiento claro (caminar un paso, levantar un brazo).
    Medium,
    /// Un movimiento grande que se ve de lejos (correr, caer, golpear, atravesar la escena).
    Large,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    Start,
    Middle,
    End,
    Throughout,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum CameraKind {
    Hold,
    PushIn,
    PullBack,
    PanLeft,
    PanRight,
    TiltUp,
    TiltDown,
    Shake,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Mover {
    /// `id` de la pieza del dibujo que se mueve (el grupo del personaje, el objeto).
    pub piece: String,
    pub kind: MoverKind,
    /// Qué hace, en concreto (se lanza contra Frank y lo empuja contra el escritorio).
    pub what: String,
    /// Por qué se mueve así en la historia (la rabia lo desborda y ya no se controla).
    pub why: String,
    pub when: Timing,
    pub amplitude: Amplitude,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct CameraMove {
    pub kind: CameraKind,
    /// Por qué se mueve la cámara (se acerca a su cara cuando entiende que lo traicionaron). Obligatorio si se mueve.
    #[serde(default)]
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Staging3D {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    #[serde(default)]
    pub travel: Vec<String>,
    #[serde(default)]
    pub contacts: Vec<Contact3D>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Contact3D {
    pub actor: String,
    pub target: String,
}
/// El movimiento planeado de UNA escena.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct MotionBrief {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging: Option<Staging3D>,
    pub scene_id: String,
    /// Qué pasa en la historia en este punto y por qué la escena se mueve como se mueve (una a tres frases).
    pub story_context: String,
    pub movers: Vec<Mover>,
    pub camera: CameraMove,
    /// En qué se distingue el movimiento del de la escena anterior. Obligatorio desde la segunda.
    #[serde(default)]
    pub different_from_previous: String,
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn issue(scene: &str, path: &str, message: impl Into<String>, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: "motion_plan_rejected".into(),
        path: format!("/plans/{scene}{path}"),
        message: message.into(),
        hint: Some(hint.into()),
        fix: None,
    }
}

fn same_piece(a: &str, b: &str) -> bool {
    let (a, b) = (fold(a), fold(b));
    let (a, b) = (a.trim(), b.trim());
    !a.is_empty() && !b.is_empty() && (a == b || a.contains(b) || b.contains(a))
}

/// Reglas de UNA escena. `visual` es su plan visual; `narration`, el texto que se narra mientras dura.
pub fn check_motion_brief(
    brief: &MotionBrief,
    visual: &SceneBrief,
    narration: &str,
    previous: Option<&MotionBrief>,
) -> Vec<ValidationIssue> {
    let s = brief.scene_id.as_str();
    let mut out = Vec::new();
    if words(&brief.story_context) < 8 {
        out.push(issue(
            s,
            "/story_context",
            "falta el contexto: qué pasa en la historia en este punto y por qué la escena se mueve así",
            "escribe de 8 a 60 palabras: qué cambia para los personajes en este momento (lo que sabe, lo que quiere, lo que pierde) y cómo eso se traduce en movimiento",
        ));
    }
    if brief.movers.len() < 2 || brief.movers.len() > 10 {
        out.push(issue(
            s,
            "/movers",
            format!("{} piezas en movimiento (de 2 a 10)", brief.movers.len()),
            "al menos dos: quien actúa y quien reacciona, o quien actúa y el objeto que mueve",
        ));
    }
    for (i, m) in brief.movers.iter().enumerate() {
        let at = |f: &str| format!("/movers/{i}/{f}");
        if m.piece.trim().is_empty() {
            out.push(issue(
                s,
                &at("piece"),
                "falta la pieza que se mueve",
                "el id de la pieza del dibujo (el grupo del personaje)",
            ));
        }
        if words(&m.what) < 4 {
            out.push(issue(
                s,
                &at("what"),
                format!("«{}»: describe el movimiento con al menos 4 palabras", m.piece),
                "qué hace en concreto, hacia dónde y con qué (se lanza contra Frank y lo empuja contra el escritorio)",
            ));
        }
        if words(&m.why) < 6 || fold(&m.why) == fold(&m.what) {
            out.push(issue(
                s,
                &at("why"),
                format!("«{}»: falta el porqué en la historia (6 palabras o más, distinto de lo que hace)", m.piece),
                "la razón de ESTA escena: qué siente o qué quiere el personaje y qué cambió justo antes",
            ));
        }
    }
    let only_objects = brief
        .movers
        .iter()
        .all(|m| matches!(m.kind, MoverKind::Environment | MoverKind::Object));
    if visual.characters.is_empty() && !only_objects {
        out.push(issue(
            s,
            "/movers",
            "el plan visual no tiene actores pero el movimiento incluye una persona",
            "declara el personaje o usa objeto y ambiente para una toma sin personas",
        ));
    }
    if !visual.characters.is_empty() && only_objects {
        out.push(issue(
            s,
            "/movers",
            "ninguna persona se mueve: solo el ambiente o los objetos",
            "al menos un personaje actúa, reacciona o expresa algo con el cuerpo; el barrido de luz solo no cuenta la historia",
        ));
    }
    if !visual.characters.is_empty()
        && !brief.movers.iter().any(|m| {
            matches!(
                m.kind,
                MoverKind::Action | MoverKind::Reaction | MoverKind::Emotion
            ) && visual
                .characters
                .iter()
                .any(|c| same_piece(&c.who, &m.piece))
        })
    {
        out.push(issue(
            s,
            "/movers",
            "ningún personaje del plan visual se mueve",
            "la pieza que se mueve es el grupo del personaje que el plan visual dice que actúa (su nombre o su id)",
        ));
    }
    if brief.camera.kind != CameraKind::Hold && words(&brief.camera.why) < 5 {
        out.push(issue(
            s,
            "/camera/why",
            "la cámara se mueve y no dices por qué",
            "una razón de la historia (se acerca a su cara cuando entiende que lo traicionaron), o déjala quieta con `hold`",
        ));
    }
    if brief.camera.kind != CameraKind::Hold {
        // La cámara se hace con una pista sobre el grupo `camera` (ver la skill de movimiento).
    }
    if previous.is_some() && words(&brief.different_from_previous) < 5 {
        out.push(issue(
            s,
            "/different_from_previous",
            "falta decir en qué se distingue este movimiento del de la escena anterior",
            "quién se mueve, hacia dónde y con qué fuerza cambian: no repitas el mismo gesto",
        ));
    }
    // Lo que la narración cuenta tiene que moverse (el golpe, la caída, el abrazo).
    let said = narrated_actions(narration);
    let shown = fold(
        &brief
            .movers
            .iter()
            .map(|m| m.what.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    for (word, action) in said {
        let shows = action.shows.iter().any(|w| shown.contains(w));
        let after =
            action.aftermath.is_empty() || action.aftermath.iter().any(|w| shown.contains(w));
        let big = !action.literal
            || brief.movers.iter().any(|m| {
                m.amplitude == Amplitude::Large
                    && (matches!(m.kind, MoverKind::Action | MoverKind::Reaction))
            });
        if !shows || !after || !big {
            out.push(issue(
                s,
                "/movers",
                format!(
                    "la narración dice «{word}…» y el movimiento planeado no lo hace{}",
                    if shows && after {
                        " con la fuerza que pide (amplitud grande)"
                    } else {
                        ""
                    }
                ),
                action.hint,
            ));
        }
    }
    if visual.key_moment.is_some()
        && (brief.movers.len() < 3
            || (brief.camera.kind == CameraKind::Hold
                && !brief.movers.iter().any(|m| m.amplitude == Amplitude::Large)))
    {
        out.push(issue(
            s,
            "/movers",
            format!(
                "«{}» es un momento clave y su movimiento es corto",
                visual.key_moment.as_deref().unwrap_or("")
            ),
            "un momento clave lleva al menos 3 piezas en movimiento y un movimiento grande o un movimiento de cámara",
        ));
    }
    out
}

/// Problemas del conjunto de movimientos.
pub fn check_motion_set(ordered: &[&MotionBrief]) -> Vec<String> {
    let n = ordered.len();
    let mut problems = Vec::new();
    if n < 8 {
        return problems;
    }
    let texts: Vec<String> = ordered
        .iter()
        .map(|b| {
            let mut t = b.story_context.clone();
            for m in &b.movers {
                t.push(' ');
                t.push_str(&m.what);
                t.push(' ');
                t.push_str(&m.why);
            }
            t
        })
        .collect();
    if let Some((gram, count)) = repeated_phrase(&texts, (n * 3 / 10).max(6)) {
        problems.push(format!(
            "la frase «{gram}» aparece en {count} de {n} escenas: el movimiento es de plantilla; escribe qué se mueve y por qué en cada escena con las palabras de esa escena"
        ));
    }
    let mut run = 1;
    for w in ordered.windows(2) {
        run = if w[0].camera.kind == w[1].camera.kind && w[1].camera.kind != CameraKind::Hold {
            run + 1
        } else {
            1
        };
        if run > 2 {
            problems.push(format!(
                "tres escenas seguidas con el mismo movimiento de cámara ({:?}) hasta {}: varía o déjala quieta",
                w[1].camera.kind, w[1].scene_id
            ));
            break;
        }
    }
    let held = ordered
        .iter()
        .filter(|b| b.camera.kind == CameraKind::Hold)
        .count();
    if held * 10 > n * 8 {
        problems.push(format!(
            "la cámara está quieta en {held} de {n} escenas: mueve la cámara donde la historia sube de tono (acercarse en una revelación, alejarse en una pérdida)"
        ));
    }
    if n >= 12 {
        let large = ordered
            .iter()
            .filter(|b| b.movers.iter().any(|m| m.amplitude == Amplitude::Large))
            .count();
        if large * 10 < n {
            problems.push(format!(
                "solo {large} de {n} escenas tienen un movimiento grande: las escenas de acción (correr, golpear, caer) tienen que verse de lejos"
            ));
        }
    }
    problems
}

/// Excursión entre claves. Una pose desplazada pero constante no es movimiento.
fn measure(track: &MotionTrack, width: f32) -> (f32, f32, f32) {
    let mut span = (0.0_f32, 0.0_f32, 0.0_f32);
    // Hasta 32 claves. El máximo puede estar entre dos extremos intermedios.
    for (i, a) in track.keys.iter().enumerate() {
        for b in &track.keys[..i] {
            span.0 = span.0.max((a.x - b.x).hypot(a.y - b.y));
            span.1 = span.1.max((a.r - b.r).abs());
            span.2 = span.2.max((a.s - b.s).abs());
        }
    }
    span.0 *= 100.0 / width.max(1.0);
    span
}

fn meets(amp: Amplitude, (disp, rot, scale): (f32, f32, f32)) -> bool {
    match amp {
        Amplitude::Small => disp >= 0.4 || rot >= 2.0 || scale >= 0.02,
        Amplitude::Medium => disp >= 3.0 || rot >= 10.0 || scale >= 0.08,
        Amplitude::Large => disp >= 8.0 || rot >= 30.0 || scale >= 0.2,
    }
}

/// ¿Las pistas del dibujo cumplen el plan de movimiento? `ids` son los `id` del SVG; `width`, el ancho del viewBox.
pub fn check_tracks(
    brief: &MotionBrief,
    motion: Option<&ArtMotion>,
    ids: &std::collections::BTreeSet<String>,
    width: f32,
) -> Vec<ValidationIssue> {
    let fail = |path: String, message: String, hint: &str| ValidationIssue {
        code: "motion_rejected".into(),
        path,
        message,
        hint: Some(hint.into()),
        fix: None,
    };
    let Some(motion) = motion.filter(|m| {
        !m.tracks.is_empty() || m.rig.as_ref().is_some_and(|r| r.get("eyes").is_some())
    }) else {
        return vec![fail(
            "/motion".into(),
            "el plan de movimiento dice qué se mueve y la escena llega sin pistas de movimiento"
                .into(),
            "entrega `motion.tracks` con una pista por pieza planeada (target = el id de la pieza en el SVG)",
        )];
    };
    let mut out = Vec::new();
    for m in &brief.movers {
        // El solucionador escribe los tres segmentos. Solo la meta admite una pista directa.
        let goal = motion.rig.as_ref().and_then(|rig| {
            rig["arms"].as_array()?.iter().find(|arm| {
                ["upper", "lower", "hand"]
                    .iter()
                    .any(|k| arm[*k] == m.piece)
            })?["goal"]
                .as_str()
        });
        let blink = m.amplitude == Amplitude::Small
            && motion.rig.as_ref().is_some_and(|rig| {
                rig["eyes"].as_array().into_iter().flatten().any(|eye| {
                    eye["eye"] == m.piece
                        && eye["blink"]
                            .as_array()
                            .is_some_and(|windows| !windows.is_empty())
                })
            });
        let tracks: Vec<&MotionTrack> = motion
            .tracks
            .iter()
            .filter(|t| {
                goal == Some(t.target.as_str())
                    || t.target == m.piece
                    || t.target.starts_with(&format!("{}-", m.piece))
            })
            .collect();
        if !ids
            .iter()
            .any(|id| *id == m.piece || id.starts_with(&format!("{}-", m.piece)))
        {
            out.push(fail(
                format!("/svg#{}", m.piece),
                format!("el plan mueve «{}» y el dibujo no tiene un elemento con ese id", m.piece),
                "ponle ese id al grupo de la pieza en el SVG, o corrige el plan para usar el id que dibujaste",
            ));
            continue;
        }
        if blink {
            continue;
        }
        if tracks.is_empty() {
            out.push(fail(
                "/motion/tracks".into(),
                format!(
                    "el plan dice que «{}» {} y no hay ninguna pista con target «{}»",
                    m.piece, m.what, m.piece
                ),
                "añade la pista de esa pieza con la fuerza que planeaste",
            ));
            continue;
        }
        let best = tracks
            .iter()
            .map(|t| measure(t, width))
            .fold((0.0_f32, 0.0_f32, 0.0_f32), |a, b| {
                (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2))
            });
        if !meets(m.amplitude, best) {
            out.push(fail(
                "/motion/tracks".into(),
                format!(
                    "«{}» debía moverse con amplitud {:?} y la pista apenas llega a {:.1} % del ancho, {:.0}° de giro y {:.2} de escala",
                    m.piece, m.amplitude, best.0, best.1, best.2
                ),
                "grande = 8 % del ancho o 30° o 0,2 de escala; medio = 3 % o 10° o 0,08; pequeño = 0,4 % o 2° o 0,02. Súbele la amplitud a las claves de la pista",
            ));
        }
    }
    if brief.camera.kind != CameraKind::Hold {
        let cam: Vec<&MotionTrack> = motion
            .tracks
            .iter()
            .filter(|t| t.target == "camera")
            .collect();
        let moved = cam.iter().any(|t| {
            let (disp, rot, scale) = measure(t, width);
            match brief.camera.kind {
                CameraKind::PushIn | CameraKind::PullBack => scale >= 0.04,
                CameraKind::PanLeft | CameraKind::PanRight => disp >= 2.0,
                CameraKind::TiltUp | CameraKind::TiltDown => disp >= 1.5,
                CameraKind::Shake => t.repeat >= 3 && (disp >= 0.3 || rot >= 0.3),
                CameraKind::Hold => true,
            }
        });
        if !ids.contains("camera") || !moved {
            out.push(fail(
                "/motion/tracks".into(),
                format!("el plan mueve la cámara ({:?}) y no hay una pista que lo haga sobre el grupo `camera`", brief.camera.kind),
                "envuelve la escena en <g id=\"camera\"> y anima ese grupo: acercarse/alejarse = escala (0,04 o más), paneo = desplazamiento (2 % del ancho o más), temblor = repeat 3 o más",
            ));
        }
    }
    let planned = brief.movers.len() + usize::from(brief.camera.kind != CameraKind::Hold);
    if motion.tracks.len() > planned + 2 {
        out.push(fail(
            "/motion/tracks".into(),
            format!(
                "{} pistas y el plan solo habla de {planned}: las pistas de más son relleno",
                motion.tracks.len()
            ),
            "cada pista responde a una pieza del plan de movimiento (como mucho dos extras de ambiente)",
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::art_plan::{PlanBody, PlanCharacter, PlanMotion, PlanShot};
    use crate::{MotionKey, TrackEase};

    fn visual() -> SceneBrief {
        SceneBrief {
            scene_id: "s32".into(),
            what_happens: "Matt hunde la mano de barro en el rostro de Frank".into(),
            place: "oficina de Frank".into(),
            shot: PlanShot::FullBody,
            characters: vec![
                PlanCharacter {
                    who: "Matt".into(),
                    pose: "empuja a Frank".into(),
                    body: PlanBody::Full,
                    expression: "rabia".into(),
                },
                PlanCharacter {
                    who: "Frank".into(),
                    pose: "cae".into(),
                    body: PlanBody::Full,
                    expression: "terror".into(),
                },
            ],
            objects: vec!["escritorio".into()],
            motion: vec![
                PlanMotion {
                    piece: "matt".into(),
                    action: "empuja".into(),
                },
                PlanMotion {
                    piece: "frank".into(),
                    action: "cae".into(),
                },
            ],
            mood_and_light: "luz de lámpara".into(),
            different_from_previous: String::new(),
            metaphor: None,
            key_moment: None,
            before_after: false,
        }
    }

    fn mover(piece: &str, kind: MoverKind, what: &str, amp: Amplitude) -> Mover {
        Mover {
            piece: piece.into(),
            kind,
            what: what.into(),
            why: "la rabia de la traición lo desborda y ya no se controla".into(),
            when: Timing::Middle,
            amplitude: amp,
        }
    }

    fn brief() -> MotionBrief {
        MotionBrief {
            staging: None,
            scene_id: "s32".into(),
            story_context:
                "Frank acaba de confesar que ayudó a Szabo y Matt pierde el control de su cuerpo"
                    .into(),
            movers: vec![
                mover(
                    "matt",
                    MoverKind::Action,
                    "se lanza contra Frank y le hunde la mano en la cara hasta arrancarle la mandíbula",
                    Amplitude::Large,
                ),
                mover(
                    "frank",
                    MoverKind::Reaction,
                    "se desploma hacia atrás sobre el escritorio y queda inmóvil",
                    Amplitude::Large,
                ),
            ],
            camera: CameraMove {
                kind: CameraKind::PushIn,
                why: "la cámara se acerca porque la violencia es inevitable".into(),
            },
            different_from_previous: "pasa de la calma de la confesión a un ataque brusco".into(),
        }
    }

    #[test]
    fn a_motion_plan_with_reasons_that_shows_the_narrated_action_passes() {
        let narration = "Le arranca la mandíbula a Frank sin querer y lo mata.";
        let errs = check_motion_brief(&brief(), &visual(), narration, None);
        assert!(errs.is_empty(), "{errs:?}");
    }

    #[test]
    fn motion_without_story_reasons_or_people_is_rejected() {
        let mut b = brief();
        b.movers = vec![
            mover(
                "luz",
                MoverKind::Environment,
                "barrido de luz",
                Amplitude::Small,
            ),
            mover(
                "fondo",
                MoverKind::Environment,
                "humo que sube",
                Amplitude::Small,
            ),
        ];
        b.movers[0].why = "ambiente".into();
        let errs = check_motion_brief(&b, &visual(), "", None);
        let text = format!("{errs:?}");
        assert!(
            text.contains("ninguna persona") && text.contains("falta el porqué"),
            "{text}"
        );
        // La narración cuenta una muerte y el movimiento no la hace.
        let mut soft = brief();
        soft.movers[1].what = "da un paso a un lado y mira a Matt".into();
        soft.movers[1].amplitude = Amplitude::Small;
        let errs = check_motion_brief(&soft, &visual(), "Matt lo mata.", None);
        assert!(
            format!("{errs:?}").contains("la narración dice"),
            "{errs:?}"
        );
    }

    fn track(target: &str, x: f32, r: f32, s: f32) -> MotionTrack {
        let key = |t: f32, k: f32| MotionKey {
            t,
            x: x * k,
            y: 0.0,
            r: r * k,
            s: 1.0 + (s - 1.0) * k,
            o: 1.0,
            d: None,
        };
        MotionTrack {
            target: target.into(),
            keys: vec![key(0.0, 0.0), key(1.0, 1.0)],
            ease: TrackEase::Out,
            repeat: 1,
            yoyo: false,
            pivot: None,
        }
    }

    #[test]
    fn amplitude_ignores_static_offsets_and_counts_both_extremes() {
        let mut t = track("actor", 350.0, 45.0, 1.5);
        t.keys[0] = t.keys[1];
        t.keys[0].t = 0.0;
        assert_eq!(measure(&t, 1000.0), (0.0, 0.0, 0.0));
        t.keys[0].x = -350.0;
        assert_eq!(measure(&t, 1000.0).0, 70.0);
    }

    #[test]
    fn the_hand_uses_the_target_track_and_an_eye_can_blink_without_a_track() {
        let mut plan = brief();
        plan.camera.kind = CameraKind::Hold;
        plan.movers[0].piece = "hand".into();
        plan.movers[1].piece = "eye".into();
        plan.movers[1].amplitude = Amplitude::Small;
        let ids = ["eye", "hand", "goal"]
            .into_iter()
            .map(String::from)
            .collect();
        let mut motion = ArtMotion {
            rig: Some(serde_json::json!({
                "arms":[{"hand":"hand","goal":"goal"}],"eyes":[{"eye":"eye","blink":[[0.2,0.4]]}]
            })),
            entrance: Default::default(),
            tracks: vec![track("goal", 300.0, 0.0, 1.0)],
        };
        assert!(check_tracks(&plan, Some(&motion), &ids, 1920.0).is_empty());
        motion.tracks[0] = track("goal", 2.0, 0.0, 1.0);
        assert!(!check_tracks(&plan, Some(&motion), &ids, 1920.0).is_empty());
    }

    #[test]
    fn the_tracks_must_do_what_was_planned_with_the_strength_planned() {
        let ids: std::collections::BTreeSet<String> = ["matt", "frank", "camera"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let b = brief();
        let good = ArtMotion {
            rig: None,
            entrance: Default::default(),
            tracks: vec![
                track("matt", 300.0, 0.0, 1.0),
                track("frank", 120.0, 80.0, 1.0),
                track("camera", 0.0, 0.0, 1.08),
            ],
        };
        assert!(
            check_tracks(&b, Some(&good), &ids, 1920.0).is_empty(),
            "{:?}",
            check_tracks(&b, Some(&good), &ids, 1920.0)
        );
        // El boilerplate de siempre: un paso al costado, una cabeza que se inclina y un barrido de luz.
        let weak = ArtMotion {
            rig: None,
            entrance: Default::default(),
            tracks: vec![track("matt", 55.0, 0.0, 1.0), track("frank", 0.0, 4.0, 1.0)],
        };
        let text = format!("{:?}", check_tracks(&b, Some(&weak), &ids, 1920.0));
        assert!(
            text.contains("apenas llega") && text.contains("cámara"),
            "{text}"
        );
        assert!(!check_tracks(&b, None, &ids, 1920.0).is_empty());
    }

    #[test]
    fn a_set_of_template_motions_or_a_still_camera_is_reported() {
        let many: Vec<MotionBrief> = (0..20)
            .map(|i| {
                let mut b = brief();
                b.scene_id = format!("s{i}");
                b.camera.kind = CameraKind::Hold;
                b.story_context = format!(
                    "Contexto{i} distinto de la historia en el momento{i} con detalle{i} propio"
                );
                b.movers[0].what =
                    format!("Personaje{i} se mueve suavemente hacia la izquierda mientras observa");
                b
            })
            .collect();
        let refs: Vec<&MotionBrief> = many.iter().collect();
        let text = check_motion_set(&refs).join(" | ");
        assert!(
            text.contains("plantilla") && text.contains("cámara está quieta"),
            "{text}"
        );
    }
}
