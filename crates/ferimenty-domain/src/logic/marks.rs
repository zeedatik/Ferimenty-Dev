//! Marcas de escenas que conviene mejorar (modo híbrido): las calcula la app con un motivo visible y la persona
//! puede añadir las suyas o quitarlas. Lógica pura: no toca disco ni red.

use crate::{Beat, MarkReason, ResolvedBy, SceneMark, SceneState};

/// Avisos del compilador y de las guardias, agrupados por el motivo con el que se marca la escena.
const SUBJECT_CODES: [&str; 4] = [
    "subject_missing",
    "subject_sticker",
    "empty_frame",
    "irrelevant_icon",
];
const REPEAT_CODES: [&str; 3] = ["repetition_blocked", "repeat_reframed", "shot_repeats"];
const COVERAGE_CODES: [&str; 3] = ["coverage_partial", "coverage_imposed", "hero_too_small"];

fn has(scene: &SceneState, codes: &[&str]) -> bool {
    scene.informe.as_ref().is_some_and(|r| {
        r.warnings
            .iter()
            .chain(&r.errors)
            .any(|w| codes.contains(&w.code.as_str()))
    })
}

/// El motivo por el que una escena debería mejorarse, o `None` si está bien. Si hay varios, manda el más grave:
/// un marcador honesto, luego un sujeto ausente, luego una repetición y por último una cobertura parcial.
pub fn mark_reason(scene: &SceneState) -> Option<MarkReason> {
    if scene
        .spec
        .resolution
        .as_ref()
        .is_some_and(|r| r.resolved_by == ResolvedBy::Placeholder)
    {
        return Some(MarkReason::Placeholder);
    }
    if has(scene, &SUBJECT_CODES) {
        Some(MarkReason::SubjectMissing)
    } else if has(scene, &REPEAT_CODES) {
        Some(MarkReason::Repeats)
    } else if has(scene, &COVERAGE_CODES) {
        Some(MarkReason::LowCoverage)
    } else {
        None
    }
}

/// Marcas automáticas de todas las escenas con imagen, en el orden de la línea de tiempo.
pub fn auto_marks(beats: &[Beat]) -> Vec<SceneMark> {
    beats
        .iter()
        .filter_map(|beat| {
            let reason = mark_reason(beat.escena.as_ref()?)?;
            Some(SceneMark {
                beat_id: beat.id.as_str().to_owned(),
                reason,
                auto: true,
            })
        })
        .collect()
}

/// Une las marcas guardadas con las automáticas recién calculadas. Las MANUALES de la persona se conservan
/// (si el beat sigue existiendo) y mandan sobre una automática del mismo beat; las automáticas viejas se
/// sustituyen por las nuevas, de modo que una escena ya arreglada deja de estar marcada.
pub fn merge_marks(stored: &[SceneMark], auto: Vec<SceneMark>, beats: &[Beat]) -> Vec<SceneMark> {
    let exists = |id: &str| beats.iter().any(|b| b.id.as_str() == id);
    let mut merged: Vec<SceneMark> = stored
        .iter()
        .filter(|m| !m.auto && exists(&m.beat_id))
        .cloned()
        .collect();
    for mark in auto {
        if !merged.iter().any(|m| m.beat_id == mark.beat_id) {
            merged.push(mark);
        }
    }
    let position = |id: &str| {
        beats
            .iter()
            .position(|b| b.id.as_str() == id)
            .unwrap_or(usize::MAX)
    };
    merged.sort_by_key(|m| position(&m.beat_id));
    merged
}

/// Quita la marca de una escena (por ejemplo, cuando la IA externa ya entregó su ilustración).
pub fn clear_mark(marks: &mut Vec<SceneMark>, beat_id: &str) {
    marks.retain(|m| m.beat_id != beat_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BeatType, Emotion, Phase, SceneOrigin, SceneSpec, SceneStatus, ValidationIssue,
        ValidationReport,
    };
    use serde_json::json;

    fn scene(warnings: &[&str], placeholder: bool) -> SceneState {
        let mut spec: SceneSpec =
            serde_json::from_str(include_str!("../model/fixtures/scene_spec_duo.json")).unwrap();
        spec.resolution = placeholder.then(|| crate::SceneResolution {
            resolved_by: ResolvedBy::Placeholder,
            placeholder: Some(crate::Placeholder {
                subject: "pulpo".into(),
                reason: "sin forma".into(),
            }),
        });
        SceneState {
            spec,
            direction: None,
            spec_hash: "h".into(),
            origen: SceneOrigin::Llm,
            intentos: 1,
            estado: SceneStatus::ConAdvertencias,
            informe: Some(ValidationReport {
                ok: true,
                errors: vec![],
                warnings: warnings
                    .iter()
                    .map(|code| ValidationIssue {
                        code: (*code).into(),
                        path: "/".into(),
                        message: "x".into(),
                        hint: None,
                        fix: None,
                    })
                    .collect(),
                metrics: json!({}),
                auto_fixes: vec![],
            }),
            png: None,
            historial: vec![],
        }
    }

    fn beat(id: &str, escena: Option<SceneState>) -> Beat {
        Beat {
            id: crate::BeatId::new(id),
            texto_narracion: "texto".into(),
            concepto: "c".into(),
            tipo: BeatType::Solo,
            emocion: Emotion::Neutral,
            fase: Phase::Concepto,
            personajes_presentes: vec![],
            duracion_estimada_seg: 3.0,
            audio: None,
            escena,
            visual_split: None,
            voz: None,
        }
    }

    #[test]
    fn each_scene_gets_its_most_serious_reason_or_none() {
        assert_eq!(
            mark_reason(&scene(&[], true)),
            Some(MarkReason::Placeholder)
        );
        // El marcador manda sobre cualquier aviso.
        assert_eq!(
            mark_reason(&scene(&["repetition_blocked"], true)),
            Some(MarkReason::Placeholder)
        );
        assert_eq!(
            mark_reason(&scene(&["subject_missing", "repetition_blocked"], false)),
            Some(MarkReason::SubjectMissing)
        );
        assert_eq!(
            mark_reason(&scene(&["empty_frame"], false)),
            Some(MarkReason::SubjectMissing)
        );
        assert_eq!(
            mark_reason(&scene(&["shot_repeats", "coverage_partial"], false)),
            Some(MarkReason::Repeats)
        );
        assert_eq!(
            mark_reason(&scene(&["hero_too_small"], false)),
            Some(MarkReason::LowCoverage)
        );
        // Avisos de composición o de catálogo no son un defecto de la imagen.
        assert_eq!(
            mark_reason(&scene(
                &["catalog_gap", "composition_imposed", "empty_quadrant"],
                false
            )),
            None
        );
        assert_eq!(mark_reason(&scene(&[], false)), None);
    }

    #[test]
    fn auto_marks_follow_the_timeline_and_skip_scenes_without_image_or_defects() {
        let beats = vec![
            beat("b01", Some(scene(&["subject_missing"], false))),
            beat("b02", None),
            beat("b03", Some(scene(&[], false))),
            beat("b04", Some(scene(&[], true))),
        ];
        let marks = auto_marks(&beats);
        assert_eq!(
            marks
                .iter()
                .map(|m| (m.beat_id.as_str(), m.reason, m.auto))
                .collect::<Vec<_>>(),
            [
                ("b01", MarkReason::SubjectMissing, true),
                ("b04", MarkReason::Placeholder, true)
            ]
        );
    }

    #[test]
    fn merging_keeps_manual_marks_replaces_stale_auto_ones_and_drops_missing_beats() {
        let beats = vec![
            beat("b01", Some(scene(&[], false))),
            beat("b02", Some(scene(&["shot_repeats"], false))),
            beat("b03", Some(scene(&[], false))),
        ];
        let stored = vec![
            SceneMark {
                beat_id: "b01".into(),
                reason: MarkReason::Placeholder,
                auto: true,
            }, // ya arreglada
            SceneMark {
                beat_id: "b03".into(),
                reason: MarkReason::Manual,
                auto: false,
            },
            SceneMark {
                beat_id: "b09".into(),
                reason: MarkReason::Manual,
                auto: false,
            }, // ya no existe
        ];
        let merged = merge_marks(&stored, auto_marks(&beats), &beats);
        assert_eq!(
            merged
                .iter()
                .map(|m| (m.beat_id.as_str(), m.reason, m.auto))
                .collect::<Vec<_>>(),
            [
                ("b02", MarkReason::Repeats, true),
                ("b03", MarkReason::Manual, false)
            ]
        );
        // Una marca manual manda sobre la automática del mismo beat.
        let manual = vec![SceneMark {
            beat_id: "b02".into(),
            reason: MarkReason::Manual,
            auto: false,
        }];
        let merged = merge_marks(&manual, auto_marks(&beats), &beats);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            (merged[0].reason, merged[0].auto),
            (MarkReason::Manual, false)
        );
        // Calcular dos veces da lo mismo (idempotente).
        assert_eq!(merge_marks(&merged, auto_marks(&beats), &beats), merged);
        let mut marks = merged;
        clear_mark(&mut marks, "b02");
        assert!(marks.is_empty());
    }
}
