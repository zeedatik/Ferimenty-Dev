//! Correcciones conservadoras de la ilustración local. El llamador decide si puede editarla.
use ferimenty_domain::{Anchor, SceneSpec, ShotScale, StyleConfig};
use ferimenty_playbook::brief::fold;
use serde_json::json;

fn editable(scene: &SceneSpec) -> bool {
    scene.art.is_none()
        && !scene.cast.is_empty()
        && crate::composition::is_composable(scene.template)
        && scene
            .composition
            .as_ref()
            .is_none_or(|c| c.staging.is_none())
}

/// Solo un actor y una indicación afirmativa inequívoca en el plano actual.
pub fn corrected_gesture(
    scene: &SceneSpec,
    narration: &str,
    style: &StyleConfig,
) -> Option<SceneSpec> {
    if !editable(scene) || scene.cast.len() != 1 {
        return None;
    }
    let text = fold(&narration.to_lowercase());
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .collect();
    if words.iter().any(|w| {
        matches!(
            *w,
            "no" | "sin"
                | "nunca"
                | "tampoco"
                | "abajo"
                | "izquierda"
                | "derecha"
                | "luego"
                | "despues"
                | "flecha"
                | "brujula"
                | "aguja"
                | "cartel"
        )
    }) {
        return None;
    }
    let up = words
        .windows(2)
        .any(|w| matches!(w[0], "senala" | "senalo" | "apunta" | "apunto") && w[1] == "arriba")
        || words.windows(3).any(|w| {
            matches!(w[0], "senala" | "senalo" | "apunta" | "apunto")
                && w[1..] == ["hacia", "arriba"]
        });
    let greeting = words.windows(3).any(|w| {
        matches!(w[0], "levanta" | "levanto" | "alza" | "alzo")
            && matches!(&w[1..], ["la" | "una", "mano"] | ["el" | "un", "brazo"])
    });
    let greeting = greeting || words.windows(2).any(|w| w == ["hizo", "senas"]);
    let pose = if up {
        "senala-arriba"
    } else if greeting {
        "levanta-mano"
    } else {
        return None;
    };
    if scene.cast[0].pose == pose {
        return None;
    }
    let mut candidate = scene.clone();
    candidate.cast[0].pose = pose.into();
    crate::validate_spec(&json!(candidate), style)
        .ok
        .then_some(candidate)
}

/// Una sola alternativa, conservando el reparto, el gesto, los objetos y los textos.
pub fn wider_frame(scene: &SceneSpec, style: &StyleConfig) -> Option<SceneSpec> {
    if !editable(scene) {
        return None;
    }
    let mut candidate = scene.clone();
    let framing = candidate.composition.as_mut()?;
    framing.anchor = Anchor::Center;
    framing.shot = ShotScale::General;
    (candidate != *scene && crate::validate_spec(&json!(candidate), style).ok).then_some(candidate)
}
