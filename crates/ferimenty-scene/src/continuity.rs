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

use ferimenty_domain::{SceneSpec, ValidationIssue};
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
