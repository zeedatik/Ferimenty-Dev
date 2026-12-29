//! Validaciones de dominio (no de escenas: eso es `ferimenty-scene`). Devuelven `ValidationReport`
//! con los mismos `code`/`path`/`hint` que el resto del sistema.

use super::catalog;
use super::density::{
    MAX_NODES, MIN_NODES, SOFT_MAX_BEAT_WORDS, SOFT_MIN_BEAT_WORDS, SegmentTarget,
};
use super::llm_text::strip_sound_annotations;
use super::timeline::{MAX_DURATION_SEG, MAX_STORED_SPEED, MIN_DURATION_SEG, count_words};
use crate::model::{
    AiMode, Animation, Beat, ProjectSettings, RenderEngine, ValidationIssue, ValidationReport,
};
use serde_json::json;
use std::collections::HashSet;

/// Tolerancia heredada (proyectos v4 a v14): dos beats por debajo de `nodos_objetivo` (docs/14 §2).
pub const SEGMENT_TOLERANCE: u32 = 2;
/// `Beat.concepto` <= 8 palabras (docs/14 §3.1).
pub const CONCEPT_MAX_WORDS: usize = 8;
/// Cobertura mínima del texto del guion por la narración de los beats (palabras narradas / palabras
/// del guion, sin anotaciones). Por debajo es error; por encima de `COVERAGE_MAX` es aviso.
pub const COVERAGE_MIN: f32 = 0.80;
pub const COVERAGE_MAX: f32 = 1.25;

fn issue(
    code: &str,
    path: impl Into<String>,
    message: impl Into<String>,
    hint: Option<&str>,
) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message: message.into(),
        hint: hint.map(str::to_string),
        fix: None,
    }
}

fn finish(
    errors: Vec<ValidationIssue>,
    warnings: Vec<ValidationIssue>,
    metrics: serde_json::Value,
) -> ValidationReport {
    ValidationReport {
        ok: errors.is_empty(),
        errors,
        warnings,
        metrics,
        auto_fixes: Vec::new(),
    }
}

/// El score del crítico decide, no su `aprobado` (docs/14 §2): aprobado <=> `score >= umbral`.
pub fn script_approved(score: f32, threshold: f32) -> bool {
    score >= threshold
}

/// Rangos de docs/14 §3.1 para los ajustes y la duración objetivo.
pub fn validate_settings(s: &ProjectSettings, duracion_objetivo_seg: f32) -> ValidationReport {
    let (mut e, mut w) = (Vec::new(), Vec::new());
    if !(MIN_DURATION_SEG..=MAX_DURATION_SEG).contains(&duracion_objetivo_seg) {
        e.push(issue(
            "out_of_range",
            "/duracion_objetivo_seg",
            format!("{duracion_objetivo_seg} fuera de {MIN_DURATION_SEG}..={MAX_DURATION_SEG}"),
            Some(&format!(
                "duracion_objetivo_seg entre {MIN_DURATION_SEG} y {MAX_DURATION_SEG}"
            )),
        ));
    }
    if let Some(speed) = s.ritmo_video
        && !(1.0..=MAX_STORED_SPEED).contains(&speed)
    {
        e.push(issue(
            "out_of_range",
            "/ajustes/ritmo_video",
            format!("{speed} fuera de 1..={MAX_STORED_SPEED}"),
            Some("1 es Normal; el máximo es 1,3"),
        ));
    }
    if !(MIN_NODES..=MAX_NODES).contains(&s.nodos_objetivo) {
        e.push(issue(
            "out_of_range",
            "/ajustes/nodos_objetivo",
            format!("{} fuera de {MIN_NODES}..={MAX_NODES}", s.nodos_objetivo),
            Some("nodos_objetivo entre 3 y 200"),
        ));
    }
    e.extend(super::density::validate_density(s));
    if s.animacion == Some(Animation::ThreeD) {
        if s.ia.mode == AiMode::Hibrido {
            e.push(issue(
                "3d_needs_paid_ai",
                "/ajustes/animacion",
                "El 3D lo anima tu IA de pago conectada: no está disponible con solo IA local.",
                Some("Elige un modo con IA de pago o usa animación 2D."),
            ));
        }
        if s.render_engine != RenderEngine::AnimatedHtml {
            e.push(issue(
                "3d_needs_animated",
                "/ajustes/animacion",
                "El 3D necesita escenas con movimiento (render_engine animated_html).",
                Some("Usa render_engine=animated_html o animación 2D."),
            ));
        }
    }
    e.extend(s.ia.validate_shape());
    if !(0.0..=10.0).contains(&s.umbral_aprobacion_guion) {
        e.push(issue(
            "out_of_range",
            "/ajustes/umbral_aprobacion_guion",
            format!("{} fuera de 0..=10", s.umbral_aprobacion_guion),
            Some("umbral entre 0 y 10"),
        ));
    }
    if !(1..=15).contains(&s.max_iteraciones_guion) {
        e.push(issue(
            "out_of_range",
            "/ajustes/max_iteraciones_guion",
            format!("{} fuera de 1..=15", s.max_iteraciones_guion),
            Some("max_iteraciones_guion entre 1 y 15"),
        ));
    }
    if s.partes_video < 1 {
        e.push(issue(
            "out_of_range",
            "/ajustes/partes_video",
            "debe ser >= 1",
            Some("partes_video >= 1"),
        ));
    }
    if s.estilo
        .resolucion
        .is_some_and(|size| !size.fits(s.estilo.aspecto))
    {
        e.push(issue(
            "invalid_resolution",
            "/ajustes/estilo/resolucion",
            format!("La resolución debe mantener {}", s.estilo.aspecto.ratio()),
            Some("Usa dimensiones pares de 256 a 3840 píxeles"),
        ));
    }
    if s.idioma.trim().is_empty() {
        e.push(issue(
            "empty",
            "/ajustes/idioma",
            "el idioma no puede estar vacío",
            None,
        ));
    }
    for t in catalog::unknown_tones(&s.tonos_guion) {
        e.push(issue(
            "unknown_tone",
            "/ajustes/tonos_guion",
            format!("tono desconocido: {t}"),
            Some(&format!(
                "usa uno de estos tonos: {}",
                catalog::SCRIPT_TONES
                    .iter()
                    .map(|(slug, _)| *slug)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        ));
    }
    for c in catalog::unknown_constraints(&s.restricciones_guion_catalogo) {
        e.push(issue(
            "unknown_constraint",
            "/ajustes/restricciones_guion_catalogo",
            format!("restricción desconocida: {c}"),
            Some("usa un slug de GET /api/restricciones-guion"),
        ));
    }
    if !catalog::is_core_style_preset(&s.estilo.preset) {
        w.push(issue(
            "unknown_style_preset",
            "/ajustes/estilo/preset",
            format!("preset fuera del núcleo: {}", s.estilo.preset),
            None,
        ));
    }
    finish(e, w, json!({}))
}

/// Valida la propuesta del segmentador (docs/14 §2): cantidad de beats dentro de
/// `nodos_objetivo - 2 ..= nodos_objetivo`, ids únicos con formato `bNN`, narración no vacía y sin anotaciones
/// `[...]`, `concepto` <= 8 palabras, personajes presentes declarados y cobertura del guion. Si
/// falla, la app usa `RuleSegmenter` como respaldo.
pub fn validate_segmentation(
    beats: &[Beat],
    nodos_objetivo: u32,
    script_text: &str,
    known_characters: &[String],
) -> ValidationReport {
    validate_segmentation_target(
        beats,
        &SegmentTarget::legacy(nodos_objetivo),
        script_text,
        known_characters,
    )
}

/// Como `validate_segmentation`, con la cantidad exigida por el modo de densidad (contrato v15).
pub fn validate_segmentation_target(
    beats: &[Beat],
    target: &SegmentTarget,
    script_text: &str,
    known_characters: &[String],
) -> ValidationReport {
    let (mut e, mut w) = (Vec::new(), Vec::new());
    let n = beats.len() as u32;
    if !target.contains(n) {
        e.push(issue(
            "beat_count",
            "/beats",
            if target.min == target.max {
                format!("{n} beats; se piden exactamente {}", target.max)
            } else {
                format!("{n} beats; se piden de {} a {}", target.min, target.max)
            },
            Some("ajusta el número de momentos clave al objetivo"),
        ));
    }
    let mut ids = HashSet::new();
    for (i, b) in beats.iter().enumerate() {
        let p = format!("/beats/{i}");
        let id = b.id.as_str();
        let numeric = id
            .strip_prefix('b')
            .is_some_and(|r| !r.is_empty() && r.bytes().all(|c| c.is_ascii_digit()));
        if !numeric {
            e.push(issue(
                "bad_beat_id",
                format!("{p}/id"),
                format!("id inválido: {id:?}"),
                Some("ids con formato b01, b02..."),
            ));
        }
        if !ids.insert(id) {
            e.push(issue(
                "duplicate_beat_id",
                format!("{p}/id"),
                format!("id repetido: {id}"),
                None,
            ));
        }
        if b.texto_narracion.trim().is_empty() {
            e.push(issue(
                "empty_narration",
                format!("{p}/texto_narracion"),
                "narración vacía",
                None,
            ));
        } else if b.texto_narracion.contains('[')
            && strip_sound_annotations(&b.texto_narracion) != b.texto_narracion.trim()
        {
            e.push(issue(
                "sound_in_narration",
                format!("{p}/texto_narracion"),
                "la narración contiene una anotación [..]",
                Some("las anotaciones de sonido no van en la narración"),
            ));
        }
        let words = count_words(&b.texto_narracion);
        if !b.texto_narracion.trim().is_empty() && words < SOFT_MIN_BEAT_WORDS {
            w.push(issue(
                "beat_too_short",
                format!("{p}/texto_narracion"),
                format!("la narración tiene {words} palabras"),
                Some("une este beat con el vecino"),
            ));
        } else if words > SOFT_MAX_BEAT_WORDS {
            w.push(issue(
                "beat_too_long",
                format!("{p}/texto_narracion"),
                format!(
                    "la narración tiene {words} palabras (unos {:.0} s de voz)",
                    words as f32 / super::timeline::WORDS_PER_SECOND
                ),
                Some("divide este beat"),
            ));
        }
        if count_words(&b.concepto) > CONCEPT_MAX_WORDS {
            w.push(issue(
                "concept_too_long",
                format!("{p}/concepto"),
                format!("concepto de más de {CONCEPT_MAX_WORDS} palabras"),
                Some("concepto <= 8 palabras"),
            ));
        }
        for c in &b.personajes_presentes {
            if !known_characters
                .iter()
                .any(|k| super::art_plan::fold(k.trim()) == super::art_plan::fold(c.trim()))
            {
                w.push(issue(
                    "unknown_character",
                    format!("{p}/personajes_presentes"),
                    format!("personaje no declarado: {c}"),
                    None,
                ));
            }
        }
    }
    let script_words = count_words(&strip_sound_annotations(script_text));
    let narrated: usize = beats.iter().map(|b| count_words(&b.texto_narracion)).sum();
    let coverage = if script_words == 0 {
        1.0
    } else {
        narrated as f32 / script_words as f32
    };
    if script_words > 0 && coverage < COVERAGE_MIN {
        e.push(issue(
            "coverage",
            "/beats",
            format!(
                "la narración cubre {:.0}% del guion (mínimo {:.0}%)",
                coverage * 100.0,
                COVERAGE_MIN * 100.0
            ),
            Some("no omitas partes del guion"),
        ));
    } else if coverage > COVERAGE_MAX {
        w.push(issue(
            "coverage",
            "/beats",
            format!(
                "la narración excede el guion en {:.0}%",
                (coverage - 1.0) * 100.0
            ),
            None,
        ));
    }
    finish(
        e,
        w,
        json!({ "beats": n, "target": target.max, "min": target.min, "coverage": coverage }),
    )
}
