//! Variedad y continuidad entre escenas consecutivas (contrato v13). Todo es determinista y se calcula
//! sobre las specs ya generadas, en orden de video. Complementa la variedad que `composition::compose`
//! impone escena a escena (nunca el mismo plano que la anterior): aquí se mide sobre la secuencia
//! completa y se avisa de lo que no se pudo corregir.
//!
//! Reglas (avisos, no errores: una escena válida no falla por su vecina):
//! - `shot_repeats`: dos escenas seguidas con el mismo plano y anclaje.
//! - `template_streak`: tres o más escenas seguidas con la misma plantilla.
//! - `expression_stuck`: el mismo personaje con la misma pose y expresión en tres escenas seguidas.
//! - `palette_drift`: dos escenas seguidas de la misma fase con fondos de color distintos.
//! - `character_unknown`: un personaje que no está en el reparto del proyecto.

use ferimenty_domain::{Anchor, ResolvedBy, SceneSpec, StyleConfig, ValidationIssue};
use ferimenty_playbook::brief::fold;
use serde_json::json;
use std::collections::BTreeMap;

fn finding(code: &str, i: usize, message: String, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: format!("/scenes/{i}"),
        message,
        hint: Some(hint.into()),
        fix: None,
    }
}

/// Avisos de la secuencia. `cast` es el reparto permitido del proyecto (vacío = no se comprueba).
pub fn check_sequence(specs: &[&SceneSpec], cast: &[String]) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let mut streak = 1usize;
    for (i, s) in specs.iter().enumerate() {
        for c in &s.cast {
            if !cast.is_empty() && !cast.contains(&c.id) {
                out.push(finding(
                    "character_unknown",
                    i,
                    format!("«{}» no está en el reparto del proyecto", c.id),
                    "usa solo los personajes de la memoria aprobada",
                ));
            }
        }
        let Some(prev) = i.checked_sub(1).map(|j| specs[j]) else {
            continue;
        };
        if let (Some(a), Some(b)) = (&prev.composition, &s.composition)
            && a.shot == b.shot
            && a.anchor == b.anchor
        {
            out.push(finding(
                "shot_repeats",
                i,
                "mismo plano y anclaje que la escena anterior".into(),
                "cambia el plano (general, medio, primer plano) o el anclaje",
            ));
        }
        if prev.template == s.template {
            streak += 1;
            if streak == 3 {
                out.push(finding(
                    "template_streak",
                    i,
                    format!("tres escenas seguidas con la plantilla {:?}", s.template),
                    "alterna plantillas: reacción, dúo, objeto, dato",
                ));
            }
        } else {
            streak = 1;
        }
        if prev.phase == s.phase && prev.bg.token != s.bg.token {
            out.push(finding(
                "palette_drift",
                i,
                format!(
                    "la fase {:?} cambia de fondo ({} a {})",
                    s.phase, prev.bg.token, s.bg.token
                ),
                "el fondo de cada fase lo fija el estilo",
            ));
        }
        if i >= 2 {
            let before = specs[i - 2];
            let key = |sp: &SceneSpec| -> BTreeMap<String, (String, String)> {
                sp.cast
                    .iter()
                    .map(|c| (c.id.clone(), (c.pose.clone(), c.expression.clone())))
                    .collect()
            };
            let (a, b, c) = (key(before), key(prev), key(s));
            if c.iter()
                .any(|(id, v)| a.get(id) == Some(v) && b.get(id) == Some(v))
            {
                out.push(finding(
                    "expression_stuck",
                    i,
                    "el mismo personaje repite pose y expresión en tres escenas seguidas".into(),
                    "varía la expresión según la emoción del beat",
                ));
            }
        }
    }
    out
}

/// B4 permanece apagado por defecto. El llamador controla los presupuestos de autoría y captura.
pub const REPEAT_FLAG: &str = "FERIMENTY_SCENE_REPEAT_GUARD";
const PREVIOUS_FRAMES: usize = 4;

pub fn repeat_guard_enabled() -> bool {
    std::env::var(REPEAT_FLAG).is_ok_and(|value| value == "1")
}

/// La autoría compara solo los rótulos que el compilador dibujará en ese plano.
#[derive(Clone, Copy)]
pub struct SequenceFrame<'a> {
    pub spec: &'a SceneSpec,
    pub show_title: bool,
}

impl<'a> SequenceFrame<'a> {
    fn raw_labels(self) -> impl Iterator<Item = &'a str> {
        self.show_title
            .then_some(self.spec.title.text.as_str())
            .into_iter()
            .chain(self.spec.chip.as_deref())
            .chain(self.spec.panels.iter().map(|panel| panel.label.as_str()))
    }

    fn labels(self) -> impl Iterator<Item = String> {
        self.raw_labels()
            .map(|text| {
                text.split(|c: char| !c.is_alphanumeric())
                    .filter(|word| !word.is_empty())
                    .map(|word| fold(&word.to_lowercase()))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|text| !text.is_empty())
    }
}

fn visible_times(frame: SequenceFrame<'_>) -> Vec<(u8, u8)> {
    frame
        .raw_labels()
        .flat_map(|text| text.split(|c: char| !(c.is_ascii_digit() || c == ':')))
        .filter_map(|part| {
            let (hour, minute) = part.split_once(':')?;
            if minute.len() != 2 || hour.len() > 2 {
                return None;
            }
            let time = (hour.parse().ok()?, minute.parse().ok()?);
            (time.0 < 24 && time.1 < 60).then_some(time)
        })
        .collect()
}

fn marker(spec: &SceneSpec) -> bool {
    spec.resolution
        .as_ref()
        .is_some_and(|resolution| resolution.resolved_by == ResolvedBy::Placeholder)
}

/// Evalúa solo el candidato. Los planos aprobados quedan intactos y el llamador puede pedir una
/// corrección guiada por el hallazgo de bloqueo si la bandera está activa.
pub fn repeat_findings(
    previous: &[SequenceFrame<'_>],
    candidate: SequenceFrame<'_>,
) -> Vec<ValidationIssue> {
    if marker(candidate.spec) {
        return Vec::new();
    }
    let start = previous.len().saturating_sub(PREVIOUS_FRAMES);
    let previous = &previous[start..];
    let Some(last) = previous.last() else {
        return Vec::new();
    };
    let current = candidate.spec;
    let index = previous.len();
    let specs: Vec<_> = previous
        .iter()
        .map(|frame| frame.spec)
        .chain([current])
        .collect();
    let current_path = format!("/scenes/{index}");
    let mut reasons: Vec<_> = check_sequence(&specs, &[])
        .into_iter()
        .filter(|issue| issue.path == current_path)
        .collect();
    let last_two: Vec<_> = previous
        .iter()
        .rev()
        .take(2)
        .map(|frame| frame.spec)
        .collect();
    if last_two.len() == 2 {
        if last_two.iter().all(|p| p.template == current.template)
            && !reasons.iter().any(|issue| issue.code == "template_streak")
        {
            reasons.push(finding(
                "template_streak",
                index,
                "la plantilla supera dos planos seguidos".into(),
                "varía la puesta en escena sin cambiar los hechos",
            ));
        }
        if current.bg.scene.is_none() && last_two.iter().all(|p| p.bg == current.bg) {
            reasons.push(finding(
                "background_streak",
                index,
                "el fondo genérico se repite en tres planos".into(),
                "varía la composición manteniendo el lugar y la paleta",
            ));
        }
        if let Some(prop) = current.props.iter().enumerate().find_map(|(i, prop)| {
            (ferimenty_playbook::icons::is_library_id(&prop.id)
                && current.hero != format!("props.{i}")
                && last_two.iter().all(|p| p.props.contains(prop)))
            .then_some(prop)
        }) {
            reasons.push(finding(
                "decoration_repeats",
                index,
                format!("se repite el icono «{}» en tres planos", prop.id),
                "retira el icono si no aporta un hecho de este plano",
            ));
        }
    }
    if !marker(last.spec) {
        let previous_labels: Vec<_> = last.labels().collect();
        if let Some(repeated) = candidate
            .labels()
            .find(|label| previous_labels.contains(label))
        {
            reasons.push(finding(
                "label_repeats",
                index,
                format!("rótulo visible repetido «{repeated}»"),
                "omite el rótulo redundante o muestra el nuevo dato",
            ));
        }
    }
    let repeat_clock = current.props.iter().any(|prop| {
        matches!(prop.id.as_str(), "reloj" | "reloj-arena" | "ic-clock")
            && last
                .spec
                .props
                .iter()
                .any(|previous| previous.id == prop.id)
    });
    if repeat_clock {
        let new_times = visible_times(candidate);
        let previous_times = visible_times(*last);
        if new_times.is_empty() || new_times == previous_times {
            reasons.push(finding(
                "clock_repeats",
                index,
                "el reloj se repite sin un cambio de hora visible".into(),
                "omite el reloj repetido o muestra la hora que pidió la narración",
            ));
        }
    }
    if reasons.is_empty() {
        return reasons;
    }
    let detail = reasons
        .iter()
        .map(|issue| issue.message.as_str())
        .collect::<Vec<_>>()
        .join(". ");
    reasons.insert(
        0,
        finding(
            "repetition_blocked",
            index,
            detail,
            "propón un cambio visible de encuadre o puesta en escena que conserve los hechos",
        ),
    );
    reasons
}

/// Devuelve el mismo código bloqueante para una captura casi idéntica a alguna de las cuatro
/// anteriores. El candidato no se añade a la ventana hasta que la etapa lo acepta.
pub fn png_repeat_finding(
    previous: &crate::image_metrics::ImageSequence,
    candidate: &[u8],
) -> Result<Option<ValidationIssue>, String> {
    let repeats = previous
        .preview_novelty(candidate)?
        .dup_in_window
        .unwrap_or(0);
    Ok((repeats > 0).then(|| ValidationIssue {
        code: "repetition_blocked".into(),
        path: "/png".into(),
        message: format!(
            "La captura es casi idéntica a {repeats} de los cuatro planos anteriores."
        ),
        hint: Some("prueba otro anclaje y compara la captura antes de aceptarla".into()),
        fix: None,
    }))
}

/// Propone un único reencuadre para una recaptura, sin alterar escala, ambientación, arte o texto.
pub fn reframe_repeat(spec: &SceneSpec, style: &StyleConfig) -> Option<SceneSpec> {
    if !crate::composition::is_composable(spec.template) || marker(spec) {
        return None;
    }
    let mut alternative = spec.clone();
    let composition = alternative.composition.as_mut()?;
    if composition.staging.is_some() {
        return None;
    }
    composition.anchor = match composition.anchor {
        Anchor::ThirdLeft => Anchor::ThirdRight,
        Anchor::Center | Anchor::CenterLow | Anchor::ThirdRight => Anchor::ThirdLeft,
    };
    crate::validate_spec(&json!(alternative), style)
        .ok
        .then_some(alternative)
}
