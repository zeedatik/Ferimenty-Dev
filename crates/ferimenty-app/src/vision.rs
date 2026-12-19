//! Se revisa la captura elegida mientras se conserva el turno de recurso pesado.
//! Los avisos de visión nunca invalidan ni sustituyen el dibujo.
use crate::{core::Inner, stages::issue};
use ferimenty_domain::{CancelToken, SceneSpec, ValidationReport};
use ferimenty_ports::Visibility::{No, Yes};
use serde_json::json;
use std::path::Path;

pub(crate) async fn review(
    inner: &Inner,
    settings: &ferimenty_domain::ProjectSettings,
    spec: &SceneSpec,
    path: &Path,
    report: &mut ValidationReport,
    cancel: &CancelToken,
) {
    let Some(model) = inner.vision_for(settings) else {
        return;
    };
    if spec.art.is_none() && spec.cast.is_empty() {
        return;
    }
    report.warnings.retain(|w| !w.code.starts_with("vision_"));
    if !report.metrics.is_object() {
        report.metrics = json!({});
    }
    let Ok(seen) = model.inspect(path, cancel).await else {
        report.metrics["vision"] = json!({"model":model.model(),"status":"unavailable"});
        report.warnings.push(issue(
            "vision_unavailable",
            "/png",
            "No se pudo revisar la imagen con el modelo local.",
            Some("Comprueba Ollama y el modelo de visión."),
        ));
        return;
    };
    report.metrics["vision"] =
        json!({"model":model.model(),"status":"reviewed","observations":seen});
    let mut warn = |code: &str, message: &str| {
        report.warnings.push(issue(
            code,
            "/png",
            message,
            Some("Comprueba la captura antes de modificar la escena."),
        ))
    };
    if seen.cut_off_head == Yes {
        warn("vision_head_crop", "La cabeza podría quedar recortada.");
    }
    let ground = if let Some(help) = &spec.bg.assistance {
        !help.contacts.is_empty()
    } else {
        spec.art.is_none()
            && spec.cast.len() == 1
            && spec.cast[0].body.is_some()
            && spec.cast[0].pose != "jump"
            && !matches!(
                spec.bg.scene.as_deref(),
                Some("bajo-agua" | "mar-abierto" | "espacio" | "interior-cuerpo")
            )
            && spec
                .composition
                .as_ref()
                .is_some_and(|c| c.staging.is_none())
    };
    if ground && seen.floating == Yes {
        warn(
            "vision_floating",
            "La figura podría estar separada del suelo.",
        );
    }
    if spec.art.is_none()
        && let [actor] = spec.cast.as_slice()
    {
        if actor.outfit.as_deref() == Some("gafas") && seen.glasses == No {
            warn(
                "vision_glasses",
                "No se distinguen las gafas previstas para el personaje.",
            );
        }
        if actor.pose == "levanta-mano" && seen.raised_hand == No {
            warn(
                "vision_hand",
                "No se distingue la mano levantada que pide el plano.",
            );
        }
    }
}
