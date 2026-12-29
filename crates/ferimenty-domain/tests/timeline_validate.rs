#![allow(clippy::field_reassign_with_default, clippy::single_range_in_vec_init)]
mod common;
use common::*;
use ferimenty_domain::logic::density::{SegmentTarget, segment_target};
use ferimenty_domain::logic::timeline::*;
use ferimenty_domain::logic::validate::*;
use ferimenty_domain::{FerimentyError, PipelineState, ProjectSettings, SceneDensity};

fn dur(id: &str, secs: f32) -> ferimenty_domain::Beat {
    with_audio(beat(id, "x"), secs, "h")
}

#[test]
fn durations() {
    assert_eq!(count_words("  uno dos\ttres\ncuatro "), 4);
    assert!(
        (estimate_duration_seg("uno dos tres cuatro cinco seis siete") - 7.0 / 2.7).abs() < 1e-6
    );
    let mut b = beat("b01", "x");
    b.duracion_estimada_seg = 3.0;
    assert_eq!(beat_duration_seg(&b), 3.0);
    let b = with_audio(b, 4.5, "h");
    assert_eq!(beat_duration_seg(&b), 4.5);
    let beats = vec![dur("b01", 2.0), beat("b02", "x"), dur("b03", 1.0)];
    assert_eq!(total_duration_seg(&beats), 5.0);
    assert_eq!(total_real_duration_seg(&beats), 3.0);
    assert_eq!(beat_start_offsets(&beats), [0.0, 2.0, 4.0]);
    assert!(beat_start_offsets(&[]).is_empty());
}

#[test]
fn parts_grouping() {
    let beats: Vec<_> = (1..=6).map(|i| dur(&format!("b{i:02}"), 10.0)).collect();
    assert_eq!(group_into_parts(&beats, 1), [0..6]);
    assert_eq!(group_into_parts(&beats, 2), [0..3, 3..6]);
    assert_eq!(group_into_parts(&beats, 3), [0..2, 2..4, 4..6]);
    assert_eq!(group_into_parts(&beats, 0), [0..6]);
    // más partes que beats: nunca grupos vacíos
    let g = group_into_parts(&beats, 50);
    assert_eq!(g.len(), 6);
    assert!(g.iter().all(|r| !r.is_empty()));
    assert!(group_into_parts(&[], 3).is_empty());
    // cubre todo, contiguo, sin solape
    let uneven = vec![
        dur("b01", 1.0),
        dur("b02", 20.0),
        dur("b03", 1.0),
        dur("b04", 1.0),
        dur("b05", 9.0),
    ];
    for parts in 1..=6 {
        let g = group_into_parts(&uneven, parts);
        assert!(g.len() <= parts as usize);
        assert_eq!(g.first().unwrap().start, 0);
        assert_eq!(g.last().unwrap().end, 5);
        assert!(g.windows(2).all(|w| w[0].end == w[1].start));
    }
}

#[test]
fn duration_warning_threshold() {
    assert_eq!(duration_deviation_pct(60.0, 0.0), None);
    assert!(duration_mismatch_warning(60.0, 60.0).is_none());
    assert!(
        duration_mismatch_warning(69.0, 60.0).is_none(),
        "+15 % justo no avisa"
    );
    let w = duration_mismatch_warning(72.0, 60.0).unwrap();
    assert!(w.contains("+20%"), "{w}");
    assert!(
        duration_mismatch_warning(40.0, 60.0)
            .unwrap()
            .contains("-33%")
    );
}

#[test]
fn beat_ids_never_reused() {
    let mut p = project(
        PipelineState::Segmentado,
        vec![beat("b01", "a"), beat("b02", "b"), beat("b03", "c")],
    );
    assert_eq!(allocate_beat_id(&mut p).as_str(), "b04");
    assert_eq!(allocate_beat_id(&mut p).as_str(), "b05");
    p.beats.remove(0); // borrar no libera ids
    p.beats.truncate(1);
    assert_eq!(allocate_beat_id(&mut p).as_str(), "b06");
    // contador desfasado por debajo del máximo existente
    let mut q = project(PipelineState::Segmentado, vec![beat("b09", "a")]);
    q.siguiente_beat = 1;
    assert_eq!(allocate_beat_id(&mut q).as_str(), "b10");
    let mut e = project(PipelineState::Borrador, vec![]);
    e.siguiente_beat = 0;
    assert_eq!(allocate_beat_id(&mut e).as_str(), "b01");
    let mut big = project(PipelineState::Borrador, vec![]);
    big.siguiente_beat = 100;
    assert_eq!(allocate_beat_id(&mut big).as_str(), "b100");
}

#[test]
fn reorder_beats_validates_permutation() {
    let mut v = vec![beat("b01", "a"), beat("b02", "b"), beat("b03", "c")];
    reorder_beats(&mut v, &["b03".into(), "b01".into(), "b02".into()]).unwrap();
    assert_eq!(
        v.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        ["b03", "b01", "b02"]
    );
    for bad in [
        vec!["b01", "b02"],
        vec!["b01", "b02", "b03", "b04"],
        vec!["b01", "b01", "b02", "b03"],
        vec![],
    ] {
        let order: Vec<String> = bad.into_iter().map(String::from).collect();
        let err = reorder_beats(&mut v, &order).unwrap_err();
        assert!(matches!(err, FerimentyError::Validation(_)));
        assert_eq!(
            v.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            ["b03", "b01", "b02"],
            "sin cambios si falla"
        );
    }
}

// ---------- validate ----------
#[test]
fn approval_is_score_vs_threshold() {
    assert!(script_approved(8.0, 8.0));
    assert!(script_approved(9.5, 8.0));
    assert!(!script_approved(7.99, 8.0));
}

#[test]
fn settings_ranges() {
    let s = ProjectSettings::default();
    let r = validate_settings(&s, 60.0);
    assert!(r.ok && r.errors.is_empty(), "{r}");
    // El mínimo bajó de 30 a 5 s a pedido del dueño (videos breves para cualquier usuario).
    for (dur_obj, ok) in [
        (4.9, false),
        (5.0, true),
        (8.0, true),
        (10.0, true),
        (30.0, true),
        (600.0, true),
        (601.0, false),
    ] {
        assert_eq!(validate_settings(&s, dur_obj).ok, ok, "{dur_obj}");
    }
    let mut bad = ProjectSettings::default();
    bad.nodos_objetivo = 2;
    bad.umbral_aprobacion_guion = 10.5;
    bad.max_iteraciones_guion = 0;
    bad.partes_video = 0;
    bad.idioma = " ".into();
    bad.tonos_guion = vec!["accion".into(), "zzz".into()];
    bad.restricciones_guion_catalogo = vec!["qqq".into()];
    bad.estilo.preset = "otro".into();
    let r = validate_settings(&bad, 60.0);
    let codes: Vec<_> = r
        .errors
        .iter()
        .map(|e| (e.code.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(codes.len(), 7, "{codes:?}");
    assert!(codes.contains(&("unknown_tone", "/ajustes/tonos_guion")));
    assert!(r.warnings.iter().any(|w| w.code == "unknown_style_preset"));
    assert!(!r.ok);
    for (v, ok) in [(2, false), (3, true), (8, true), (200, true), (201, false)] {
        let mut s = ProjectSettings::default();
        s.nodos_objetivo = v;
        assert_eq!(validate_settings(&s, 60.0).ok, ok, "{v}");
    }
    // Ritmo personalizado: de 1,5 a 30 s por imagen.
    for (seg, ok) in [(1.4, false), (1.5, true), (30.0, true), (31.0, false)] {
        let mut s = ProjectSettings::default();
        s.densidad = Some(SceneDensity::Ritmo { segundos: seg });
        assert_eq!(validate_settings(&s, 60.0).ok, ok, "{seg}");
    }
}

fn narr(n: usize, i: usize) -> String {
    (0..n)
        .map(|k| format!("p{i}x{k}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn beats_of(count: usize, words: usize) -> Vec<ferimenty_domain::Beat> {
    (1..=count)
        .map(|i| beat(&format!("b{i:02}"), &narr(words, i)))
        .collect()
}

#[test]
fn segmentation_count_tolerance() {
    let script = narr(200, 0);
    for (n, ok) in [
        (17, false),
        (18, true),
        (20, true),
        (21, false),
        (22, false),
    ] {
        let r = validate_segmentation(&beats_of(n, 200 / n.max(1)), 20, &script, &[]);
        // la cobertura puede fallar por redondeo: aislamos el código de cantidad
        let count_err = r.errors.iter().any(|e| e.code == "beat_count");
        assert_eq!(!count_err, ok, "n={n}");
    }
}

/// Cantidad exigida por modo (contrato v15): exacta en cantidad y ritmo, rango en automático.
#[test]
fn segmentation_count_by_density_mode() {
    let script = narr(300, 0);
    let count_err = |n: usize, t: &SegmentTarget| {
        validate_segmentation_target(&beats_of(n, 300 / n), t, &script, &[])
            .errors
            .iter()
            .any(|e| e.code == "beat_count")
    };
    for (n, bad) in [(3, true), (4, false), (5, true)] {
        assert_eq!(
            count_err(n, &SegmentTarget::exact(4)),
            bad,
            "exacta 4, n={n}"
        );
    }
    for (n, bad) in [(59, true), (60, false)] {
        assert_eq!(
            count_err(n, &SegmentTarget::exact(60)),
            bad,
            "exacta 60, n={n}"
        );
    }
    let mut s = ProjectSettings::default();
    s.densidad = Some(SceneDensity::Automatico);
    let t = segment_target(&s, 60.0); // 8..=24
    for (n, bad) in [(7, true), (8, false), (24, false), (25, true)] {
        assert_eq!(count_err(n, &t), bad, "automático, n={n}");
    }
}

#[test]
fn segmentation_structure_and_coverage() {
    let script = format!("{}\n[sonido: sirena]", narr(100, 0));
    let good = beats_of(10, 10);
    let r = validate_segmentation(&good, 10, &script, &[]);
    assert!(r.ok, "{r}");
    assert_eq!(r.metrics["beats"], 10);
    assert!((r.metrics["coverage"].as_f64().unwrap() - 1.0).abs() < 1e-6);

    // cobertura baja = error; alta = aviso
    let r = validate_segmentation(&beats_of(10, 7), 10, &script, &[]);
    assert!(r.errors.iter().any(|e| e.code == "coverage"));
    let r = validate_segmentation(&beats_of(10, 14), 10, &script, &[]);
    assert!(r.ok && r.warnings.iter().any(|w| w.code == "coverage"));

    // ids, narración, anotaciones, concepto, personajes
    let mut bad = beats_of(10, 10);
    bad[1].id = bad[0].id.clone();
    bad[2].id = ferimenty_domain::BeatId::new("x3");
    bad[3].texto_narracion = "  ".into();
    bad[4].texto_narracion = "Corre [sonido: sirena] ya".into();
    bad[5].concepto = "uno dos tres cuatro cinco seis siete ocho nueve".into();
    bad[6].personajes_presentes = vec!["ladron".into(), "fantasma".into()];
    let r = validate_segmentation(&bad, 10, &script, &["ladron".into()]);
    let codes: Vec<_> = r.errors.iter().map(|e| e.code.as_str()).collect();
    for c in [
        "duplicate_beat_id",
        "bad_beat_id",
        "empty_narration",
        "sound_in_narration",
    ] {
        assert!(codes.contains(&c), "{c} en {codes:?}");
    }
    let w: Vec<_> = r.warnings.iter().map(|e| e.code.as_str()).collect();
    assert!(
        w.contains(&"concept_too_long") && w.contains(&"unknown_character"),
        "{w:?}"
    );
    assert!(r.errors.iter().all(|e| e.path.starts_with("/beats")));
    assert!(
        validate_segmentation(&[], 10, &script, &[])
            .errors
            .iter()
            .any(|e| e.code == "beat_count")
    );
}
