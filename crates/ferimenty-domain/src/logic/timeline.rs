//! Línea de tiempo (docs/14 §2: `Timeline`, `_agrupar_nodos_en_partes`, aviso de duración).
//! Funciones puras sobre `&[Beat]`; el orden del vector ES el orden de la línea de tiempo.

use crate::error::FerimentyError;
use crate::model::{Beat, BeatId, Project, ValidationIssue, ValidationReport};
use std::ops::Range;

/// Rango de `duracion_objetivo_seg` de un proyecto. Única fuente para validación, MCP y CLI.
pub const MIN_DURATION_SEG: f32 = 5.0;
pub const MAX_DURATION_SEG: f32 = 600.0;
/// Por debajo de esta duración el video es breve: una idea en una o dos oraciones, sin exigir
/// planteamiento, nudo y desenlace.
pub const BRIEF_BELOW_SEG: f32 = 30.0;

/// Ritmo base del video final de los proyectos nuevos: lo que la persona ve como «Normal (1.15x)».
/// Es la única constante que hay que cambiar (el front la repite en `densidad.js`, con una prueba).
pub const BASE_VIDEO_PACE: f32 = 1.15;
/// Máximo que la persona puede acelerar SOBRE el ritmo base (1,15 x 1,3 = ~1,5 real): decisión del
/// dueño tras escuchar muestras.
pub const MAX_USER_SPEED: f32 = 1.3;
/// Mayor `ritmo_video` que se admite al validar: los proyectos guardados con el máximo anterior
/// (1,35) siguen siendo válidos y se reproducen a `MAX_USER_SPEED`.
pub const MAX_STORED_SPEED: f32 = 1.35;

/// Aceleración real respecto al audio grabado. Sin elección guardada (proyectos anteriores) es 1.
pub fn video_pace(user_speed: Option<f32>) -> f32 {
    user_speed.map_or(1.0, |speed| BASE_VIDEO_PACE * speed.min(MAX_USER_SPEED))
}

/// Palabras habladas por segundo (docs/14 §3.1: `duracion_estimada_seg = palabras / 2.7`).
pub const WORDS_PER_SECOND: f32 = 2.7;
/// Desvío (en %) de la duración real frente al objetivo a partir del cual se avisa.
pub const DURATION_WARN_PCT: f32 = 15.0;

pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Duración estimada de una narración: palabras / 2.7.
pub fn estimate_duration_seg(text: &str) -> f32 {
    count_words(text) as f32 / WORDS_PER_SECOND
}

/// Duración efectiva del beat: la real del audio si existe, si no la estimada.
pub fn beat_duration_seg(b: &Beat) -> f32 {
    b.audio
        .as_ref()
        .map(|a| a.duracion_real_seg)
        .unwrap_or(b.duracion_estimada_seg)
}

/// Suma de duraciones efectivas (`Timeline.duracion_total_seg`).
pub fn total_duration_seg(beats: &[Beat]) -> f32 {
    beats.iter().map(beat_duration_seg).sum()
}

/// Suma de duraciones reales (solo beats con audio); 0 si ninguno lo tiene.
pub fn total_real_duration_seg(beats: &[Beat]) -> f32 {
    beats
        .iter()
        .filter_map(|b| b.audio.as_ref().map(|a| a.duracion_real_seg))
        .sum()
}

/// Segundo de inicio de cada beat en el video completo (acumulado de duraciones efectivas).
pub fn beat_start_offsets(beats: &[Beat]) -> Vec<f32> {
    let mut acc = 0.0f32;
    beats
        .iter()
        .map(|b| {
            let start = acc;
            acc += beat_duration_seg(b);
            start
        })
        .collect()
}

/// Reparte los beats en `parts` grupos contiguos, cortando siempre entre beats y buscando
/// duraciones parejas (`_agrupar_nodos_en_partes`). Devuelve rangos de índices; nunca más de
/// `parts` ni grupos vacíos. `parts == 0` se trata como 1.
pub fn group_into_parts(beats: &[Beat], parts: u32) -> Vec<Range<usize>> {
    let parts = parts.max(1) as usize;
    if beats.is_empty() {
        return Vec::new();
    }
    let total = total_duration_seg(beats);
    let target = if total > 0.0 {
        total / parts as f32
    } else {
        0.0
    };
    let mut groups = Vec::new();
    let (mut start, mut acc) = (0usize, 0.0f32);
    for (i, b) in beats.iter().enumerate() {
        acc += beat_duration_seg(b);
        if acc >= target && groups.len() < parts - 1 && i + 1 < beats.len() {
            groups.push(start..i + 1);
            start = i + 1;
            acc = 0.0;
        }
    }
    groups.push(start..beats.len());
    groups
}

/// Desvío porcentual de `real` respecto a `target`; `None` si no hay objetivo.
pub fn duration_deviation_pct(real: f32, target: f32) -> Option<f32> {
    (target > 0.0).then(|| (real - target) / target * 100.0)
}

/// Aviso (no error) si la duración real se aleja del objetivo más de 15 %.
pub fn duration_mismatch_warning(real: f32, target: f32) -> Option<String> {
    let pct = duration_deviation_pct(real, target)?;
    (pct.abs() > DURATION_WARN_PCT + 1e-3).then(|| {
        format!(
            "Duración real ({real:.0}s) se aleja del objetivo ({target:.0}s) en {pct:+.0}%. \
             Edita o acorta el texto de algunos beats, o ajusta la duración objetivo."
        )
    })
}

fn beat_number(id: &str) -> Option<u32> {
    id.strip_prefix('b')?.parse().ok()
}

/// Reserva el siguiente id de beat libre ("b01", "b02"...). NUNCA reutiliza ni renumera: usa el
/// mayor entre `siguiente_beat` y el máximo existente + 1, y avanza el contador.
pub fn allocate_beat_id(p: &mut Project) -> BeatId {
    let max_existing = p
        .beats
        .iter()
        .filter_map(|b| beat_number(b.id.as_str()))
        .max()
        .unwrap_or(0);
    let n = p.siguiente_beat.max(max_existing + 1).max(1);
    p.siguiente_beat = n + 1;
    BeatId::from_counter(n)
}

/// Reordena `beats` según `order` (lista de ids que debe ser una permutación exacta). Los ids no
/// cambian. Error `Validation` (400) si falta, sobra o se repite algún id.
pub fn reorder_beats(beats: &mut Vec<Beat>, order: &[String]) -> Result<(), FerimentyError> {
    let mut issues = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for id in order {
        if !beats.iter().any(|b| b.id.as_str() == id) {
            issues.push(issue("unknown_beat", id, "el beat no existe"));
        } else if !seen.insert(id.as_str()) {
            issues.push(issue("duplicate_beat", id, "id repetido en el nuevo orden"));
        }
    }
    for b in beats.iter() {
        if !order.iter().any(|id| id == b.id.as_str()) {
            issues.push(issue(
                "missing_beat",
                b.id.as_str(),
                "el nuevo orden omite este beat",
            ));
        }
    }
    if !issues.is_empty() {
        return Err(FerimentyError::Validation(ValidationReport {
            ok: false,
            errors: issues,
            ..ValidationReport::default()
        }));
    }
    let mut old = std::mem::take(beats);
    for id in order {
        if let Some(pos) = old.iter().position(|b| b.id.as_str() == id) {
            beats.push(old.remove(pos));
        }
    }
    Ok(())
}

fn issue(code: &str, id: &str, message: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: format!("/order/{id}"),
        message: message.into(),
        hint: None,
        fix: None,
    }
}
