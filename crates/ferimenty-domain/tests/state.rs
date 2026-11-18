mod common;
use common::*;
use ferimenty_domain::logic::state::*;
use ferimenty_domain::{FerimentyError, PipelineState as S, Stage};

/// Tabla de docs/14 §3.2, escrita aparte de la implementación.
fn expected(from: S) -> Vec<S> {
    match from {
        S::Borrador => vec![S::GuionGenerado],
        S::GuionGenerado => vec![S::GuionGenerado, S::GuionAprobado],
        S::GuionAprobado => vec![S::Segmentado, S::GuionGenerado],
        S::Segmentado => vec![S::AudioListo, S::GuionAprobado],
        S::AudioListo => vec![S::ImagenesListas, S::Segmentado],
        S::ImagenesListas => vec![S::Ensamblado, S::AudioListo],
        S::Ensamblado => vec![S::Editado, S::Ensamblado],
        S::Editado => vec![S::Editado, S::Ensamblado],
    }
}

#[test]
fn transition_table_is_complete_8x8() {
    let mut allowed = 0;
    for from in ALL_STATES {
        for to in ALL_STATES {
            let ok = validate_transition(from, to).is_ok();
            assert_eq!(ok, expected(from).contains(&to), "{from:?} -> {to:?}");
            if ok {
                allowed += 1;
            } else {
                assert_eq!(
                    validate_transition(from, to),
                    Err(FerimentyError::InvalidTransition { from, to })
                );
            }
        }
    }
    assert_eq!(allowed, 1 + 2 + 2 + 2 + 2 + 2 + 2 + 2);
}

#[test]
fn skipping_the_human_checkpoint_is_rejected() {
    assert!(validate_transition(S::Borrador, S::Segmentado).is_err());
    assert!(validate_transition(S::GuionGenerado, S::Segmentado).is_err());
}

#[test]
fn state_names_match_the_original() {
    let names: Vec<String> = ALL_STATES
        .iter()
        .map(|s| {
            serde_json::to_value(s)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        names,
        [
            "BORRADOR",
            "GUION_GENERADO",
            "GUION_APROBADO",
            "SEGMENTADO",
            "AUDIO_LISTO",
            "IMAGENES_LISTAS",
            "ENSAMBLADO",
            "EDITADO"
        ]
    );
}

#[test]
fn required_state_per_stage() {
    assert_eq!(
        required_state_for(Stage::Script),
        [S::Borrador, S::GuionGenerado]
    );
    assert_eq!(required_state_for(Stage::Segment), [S::GuionAprobado]);
    assert_eq!(required_state_for(Stage::Voice), [S::Segmentado]);
    assert_eq!(required_state_for(Stage::Scenes), [S::AudioListo]);
    assert_eq!(
        required_state_for(Stage::Assemble),
        [S::ImagenesListas, S::Ensamblado, S::Editado]
    );
}

#[test]
fn every_stage_runs_from_a_required_state_and_leaves_via_a_valid_transition() {
    for stage in ALL_STAGES {
        let target = target_state_of(stage);
        for from in ALL_STATES {
            let runnable = required_state_for(stage).contains(&from);
            let p = project(from, vec![]);
            assert_eq!(can_run(&p, stage), runnable);
            assert_eq!(ensure_can_run(&p, stage).is_ok(), runnable);
            if runnable {
                assert!(
                    validate_transition(from, target).is_ok(),
                    "{from:?}->{target:?}"
                );
            }
        }
    }
}

#[test]
fn reopen_moves_back_exactly_per_table() {
    let cases = [
        (Stage::Script, S::GuionAprobado, S::GuionGenerado),
        (Stage::Segment, S::Segmentado, S::GuionAprobado),
        (Stage::Voice, S::AudioListo, S::Segmentado),
        (Stage::Scenes, S::ImagenesListas, S::AudioListo),
    ];
    for (stage, from, to) in cases {
        let mut p = project(from, vec![]);
        reopen_from(&mut p, stage);
        assert_eq!(p.estado, to, "{stage:?}");
        assert!(
            validate_transition(from, to).is_ok(),
            "retroceso unitario válido"
        );
    }
}

#[test]
fn reopen_never_advances_and_is_idempotent() {
    for stage in ALL_STAGES {
        for from in ALL_STATES {
            let mut p = project(from, vec![]);
            reopen_from(&mut p, stage);
            assert!(rank(p.estado) <= rank(from), "{stage:?} desde {from:?}");
            let after = p.estado;
            let marks_again = reopen_from(&mut p, stage);
            assert_eq!(p.estado, after);
            assert!(
                marks_again
                    .iter()
                    .all(|m| m.artifact != "beats" || stage != Stage::Voice)
            );
        }
    }
}

#[test]
fn reopen_from_a_later_state_cascades_back() {
    let mut p = project(S::Editado, vec![]);
    reopen_from(&mut p, Stage::Voice);
    assert_eq!(p.estado, S::Segmentado);
    let mut p = project(S::Ensamblado, vec![]);
    reopen_from(&mut p, Stage::Assemble);
    assert_eq!(p.estado, S::Ensamblado, "reensamblar no retrocede");
}

#[test]
fn reopen_marks_stale_without_deleting() {
    let beats = vec![
        with_scene(with_audio(beat("b01", "uno"), 2.0, "A1"), "P1"),
        with_scene(with_audio(beat("b02", "dos"), 3.0, "A2"), "P2"),
    ];
    let mut p = project(S::Ensamblado, beats);
    let marks = reopen_from(&mut p, Stage::Voice);
    assert_eq!(p.estado, S::Segmentado);
    let audio: Vec<_> = marks.iter().filter(|m| m.artifact == "audio").collect();
    assert_eq!(audio.len(), 2);
    assert!(
        marks
            .iter()
            .any(|m| m.artifact == "video" && m.stage == Stage::Assemble)
    );
    assert!(
        marks.iter().all(|m| m.artifact != "png"),
        "voz no invalida PNG"
    );
    for b in &p.beats {
        let a = b.audio.as_ref().expect("no se borra");
        assert_eq!(a.input_hash, "");
        assert!(a.duracion_real_seg > 0.0);
        assert!(
            !b.escena
                .as_ref()
                .unwrap()
                .png
                .as_ref()
                .unwrap()
                .input_hash
                .is_empty()
        );
    }
}

#[test]
fn reopen_scenes_only_png_and_script_clears_approval() {
    let mut p = project(
        S::ImagenesListas,
        vec![with_scene(with_audio(beat("b01", "x"), 1.0, "A"), "P")],
    );
    let marks = reopen_from(&mut p, Stage::Scenes);
    assert!(marks.iter().any(|m| m.artifact == "png"));
    assert!(marks.iter().all(|m| m.artifact != "audio"));
    assert_eq!(p.beats[0].audio.as_ref().unwrap().input_hash, "A");

    let mut p = project(S::Segmentado, vec![beat("b01", "x")]);
    let marks = reopen_from(&mut p, Stage::Script);
    assert_eq!(p.estado, S::GuionGenerado);
    assert!(!p.guion.aprobado_por_usuario && p.guion.version_aprobada.is_none());
    assert!(marks.iter().any(|m| m.artifact == "approval"));
    assert!(marks.iter().any(|m| m.artifact == "beats"));
    assert_eq!(p.beats.len(), 1, "los beats no se borran");
}

#[test]
fn edit_rules() {
    let beats = vec![
        with_scene(with_audio(beat("b01", "x"), 1.0, "A"), "P"),
        with_scene(with_audio(beat("b02", "y"), 1.0, "A"), "P"),
    ];
    let mut p = project(S::Ensamblado, beats);
    let m = invalidate_for_narration_edit(&mut p, "b01");
    assert_eq!(m.len(), 2);
    assert!(p.beats[0].audio.as_ref().unwrap().input_hash.is_empty());
    assert_eq!(p.beats[1].audio.as_ref().unwrap().input_hash, "A");
    let m = invalidate_for_spec_edit(&mut p, "b02");
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].artifact, "png");
    assert_eq!(p.beats[1].audio.as_ref().unwrap().input_hash, "A");
    assert_eq!(p.estado, S::Ensamblado, "editar no cambia estado");
    assert!(invalidate_for_narration_edit(&mut p, "zz").is_empty());
}

#[test]
fn state_after_assemble_rule() {
    assert_eq!(state_after_assemble(true), S::Editado);
    assert_eq!(state_after_assemble(false), S::Ensamblado);
}
