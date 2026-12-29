//! Densidad de escenas (contrato v15): resuelve cuántos beats exige el segmentador según el modo
//! elegido al crear el proyecto, y ajusta de forma determinista una segmentación que no lo cumple.

use super::script_checks::split_sentences;
use super::timeline::{BRIEF_BELOW_SEG, WORDS_PER_SECOND, count_words, estimate_duration_seg};
use crate::model::{
    Beat, BeatId, BeatType, Emotion, MIN_SHOT_SECONDS, Phase, ProjectSettings, SceneDensity,
    ValidationIssue,
};

/// Mínimo y máximo de imágenes de un proyecto.
pub const MIN_NODES: u32 = 3;
pub const MAX_NODES: u32 = 200;
/// Ritmo permitido, en segundos por imagen.
pub const MIN_RHYTHM_SEG: f32 = 1.5;
pub const MAX_RHYTHM_SEG: f32 = 30.0;
/// Ritmos propuestos por la interfaz.
pub const RHYTHM_PRESETS: [f32; 5] = [2.0, 3.0, 4.0, 6.0, 8.0];
/// Palabras mínimas que el ajuste determinista deja en un beat.
pub const MIN_BEAT_WORDS: usize = 3;
/// Palabras por debajo y por encima de lo razonable para un beat (solo aviso).
pub const SOFT_MIN_BEAT_WORDS: usize = 4;
pub const SOFT_MAX_BEAT_WORDS: usize = 45;

/// Cantidad de beats exigida al segmentador: `min..=max`, apuntando a `ideal` al ajustar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SegmentTarget {
    pub min: u32,
    pub max: u32,
    pub ideal: u32,
    /// `true` si es un rango (automático o heredado) y no un número exacto.
    pub range: bool,
}

impl SegmentTarget {
    pub const fn exact(n: u32) -> Self {
        Self {
            min: n,
            max: n,
            ideal: n,
            range: false,
        }
    }

    /// Proyectos v4 a v14: máximo `n` con tolerancia de dos por debajo.
    pub fn legacy(n: u32) -> Self {
        Self {
            min: n.saturating_sub(2).max(1),
            max: n,
            ideal: n,
            range: true,
        }
    }

    pub fn contains(&self, count: u32) -> bool {
        (self.min..=self.max).contains(&count)
    }
}

/// Imágenes exactas de un video breve que no pidió ninguna: una cada ~3 s y al menos `MIN_NODES`
/// (la misma regla que usa `run` en la CLI). El predeterminado general no cabe en pocos segundos.
pub fn brief_default_nodes(duracion_seg: f32) -> u32 {
    rhythm_nodes(duracion_seg, 3.0)
}

/// N para un ritmo: `round(duración / segundos)` entre `MIN_NODES` y `MAX_NODES`.
pub fn rhythm_nodes(duracion_seg: f32, segundos: f32) -> u32 {
    if segundos <= 0.0 || segundos.is_nan() {
        return MIN_NODES;
    }
    ((duracion_seg / segundos).round() as u32).clamp(MIN_NODES, MAX_NODES)
}

/// Una toma más corta no se entiende.
pub const MIN_BRIEF_SHOT_SEG: f32 = 2.0;

/// Tomas como máximo de un video breve en modo automático: de 1 a 3 entre 5 y 10 s.
pub fn brief_shot_limit(duracion_seg: f32) -> u32 {
    ((duracion_seg / MIN_BRIEF_SHOT_SEG) as u32)
        .min(brief_default_nodes(duracion_seg))
        .max(1)
}

/// Reparte un guion breve en tomas sin cortar nunca una frase: cada frase es una toma, y las que
/// duran menos de `MIN_BRIEF_SHOT_SEG` o sobran del límite se unen a la vecina más corta.
pub fn brief_shots(script: &str, limit: u32, pace: f32) -> Vec<String> {
    let narration = super::llm_text::strip_sound_annotations(script);
    let (mut shots, rest) = split_sentences(&narration);
    if !rest.is_empty() {
        shots.push(rest);
    }
    let shortest = (MIN_BRIEF_SHOT_SEG * WORDS_PER_SECOND * pace).floor() as usize;
    let limit = limit.max(1) as usize;
    while shots.len() > 1 {
        let size = |i: usize| count_words(&shots[i]);
        let at = if shots.len() > limit {
            (0..shots.len() - 1)
                .min_by_key(|&i| size(i) + size(i + 1))
                .unwrap_or(0)
        } else {
            let Some(i) = (0..shots.len())
                .min_by_key(|&i| size(i))
                .filter(|&i| size(i) < shortest)
            else {
                break;
            };
            if i == 0 || (i + 1 < shots.len() && size(i + 1) < size(i - 1)) {
                i
            } else {
                i - 1
            }
        };
        let next = shots.remove(at + 1);
        shots[at] = format!("{} {next}", shots[at]);
    }
    shots
}

/// Rango del modo automático: entre una imagen cada 8 s y una cada 2,5 s.
pub fn auto_range(duracion_seg: f32) -> (u32, u32) {
    let max = ((duracion_seg / 2.5).round() as u32).clamp(MIN_NODES, MAX_NODES);
    let min = ((duracion_seg / 8.0).round() as u32).clamp(MIN_NODES, max);
    (min, max)
}

/// Cantidad exigida al segmentar un proyecto con estos ajustes y esta duración.
pub fn segment_target(s: &ProjectSettings, duracion_seg: f32) -> SegmentTarget {
    match s.densidad {
        None => SegmentTarget::legacy(s.nodos_objetivo),
        Some(SceneDensity::Cantidad) => SegmentTarget::exact(s.nodos_objetivo),
        Some(SceneDensity::Ritmo { segundos }) => {
            let n = rhythm_nodes(duracion_seg, segundos);
            // ±1 solo cuando duración / segundos cae exactamente en la mitad: el redondeo es arbitrario.
            let ratio = duracion_seg / segundos;
            let half = (ratio - ratio.floor() - 0.5).abs() < 1e-4 && n > MIN_NODES;
            SegmentTarget {
                min: if half { n - 1 } else { n },
                max: n,
                ideal: n,
                range: false,
            }
        }
        Some(SceneDensity::Automatico) if duracion_seg < BRIEF_BELOW_SEG => {
            let max = brief_shot_limit(duracion_seg);
            SegmentTarget {
                min: 1,
                max,
                ideal: max,
                range: true,
            }
        }
        Some(SceneDensity::Automatico) => {
            let (min, max) = auto_range(duracion_seg);
            SegmentTarget {
                min,
                max,
                ideal: u32::midpoint(max, min),
                range: true,
            }
        }
    }
}

/// Deja `nodos_objetivo` coherente con el modo: en ritmo el N resuelto; en automático el tope.
pub fn sync_nodes(s: &mut ProjectSettings, duracion_seg: f32) {
    match s.densidad {
        Some(SceneDensity::Ritmo { segundos }) => {
            s.nodos_objetivo = rhythm_nodes(duracion_seg, segundos);
        }
        Some(SceneDensity::Automatico) if duracion_seg < BRIEF_BELOW_SEG => {
            s.nodos_objetivo = brief_default_nodes(duracion_seg);
        }
        Some(SceneDensity::Automatico) => s.nodos_objetivo = auto_range(duracion_seg).1,
        _ => {}
    }
}

/// Resultado esperado que muestra la interfaz y avisos de compatibilidad con la voz.
#[derive(Clone, PartialEq, Debug, serde::Serialize)]
pub struct DensityPreview {
    pub min: u32,
    pub max: u32,
    /// Segundos por imagen con la cantidad ideal.
    pub cada_seg: f32,
    pub palabras_por_beat: f32,
    pub avisos: Vec<String>,
}

pub fn preview(s: &ProjectSettings, duracion_seg: f32) -> DensityPreview {
    let t = segment_target(s, duracion_seg);
    let cada = duracion_seg / t.ideal.max(1) as f32;
    let words = cada * WORDS_PER_SECOND * s.video_pace();
    let mut avisos = Vec::new();
    if cada < MIN_SHOT_SECONDS {
        avisos.push(format!(
            "una imagen cada {cada:.1} s es más rápido que el mínimo legible de {MIN_SHOT_SECONDS} s"
        ));
    } else if words < SOFT_MIN_BEAT_WORDS as f32 {
        avisos.push(format!(
            "la voz dice unas {words:.0} palabras por imagen: demasiado poco para narrar"
        ));
    }
    if cada > 15.0 {
        avisos.push(format!(
            "una imagen cada {cada:.0} s se queda mucho tiempo en pantalla; sube la cantidad"
        ));
    }
    if matches!(s.densidad, Some(SceneDensity::Ritmo { segundos }) if duracion_seg / segundos < MIN_NODES as f32)
    {
        avisos.push(format!(
            "con ese ritmo salen menos de {MIN_NODES} imágenes; se usarán {MIN_NODES}"
        ));
    }
    DensityPreview {
        min: t.min,
        max: t.max,
        cada_seg: cada,
        palabras_por_beat: words,
        avisos,
    }
}

/// Valida el dato del modo (rango de `segundos`).
pub fn validate_density(s: &ProjectSettings) -> Vec<ValidationIssue> {
    let mut e = Vec::new();
    if let Some(SceneDensity::Ritmo { segundos }) = s.densidad
        && !(MIN_RHYTHM_SEG..=MAX_RHYTHM_SEG).contains(&segundos)
    {
        e.push(ValidationIssue {
            code: "out_of_range".into(),
            path: "/ajustes/densidad/segundos".into(),
            message: format!("{segundos} fuera de {MIN_RHYTHM_SEG}..={MAX_RHYTHM_SEG}"),
            hint: Some("segundos por imagen entre 1,5 y 30".into()),
            fix: None,
        });
    }
    e
}

fn describe(t: &SegmentTarget) -> String {
    if t.min == t.max {
        format!("EXACTAMENTE {}", t.max)
    } else {
        format!("entre {} y {}", t.min, t.max)
    }
}

/// Retroalimentación puntual para el único reintento del LLM.
pub fn count_feedback(count: u32, t: &SegmentTarget) -> String {
    if count < t.min {
        let falta = if t.range { t.min } else { t.ideal } - count;
        let (verbo, beats) = if falta == 1 {
            ("falta", "beat")
        } else {
            ("faltan", "beats")
        };
        format!(
            "te {verbo} {falta} {beats}: devolviste {count} y se piden {}. Divide los beats con la narración más larga en el límite de una oración, sin cambiar el texto.",
            describe(t)
        )
    } else {
        let sobra = count - if t.range { t.max } else { t.ideal };
        let (verbo, beats) = if sobra == 1 {
            ("sobra", "beat")
        } else {
            ("sobran", "beats")
        };
        format!(
            "te {verbo} {sobra} {beats}: devolviste {count} y se piden {}. Une los beats adyacentes más cortos, sin cambiar el texto.",
            describe(t)
        )
    }
}

/// Narración de todos los beats unida con un espacio y con los blancos normalizados.
pub fn joined_narration(beats: &[Beat]) -> String {
    beats
        .iter()
        .flat_map(|b| b.texto_narracion.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

fn words_of(b: &Beat) -> usize {
    count_words(&b.texto_narracion)
}

fn refresh(b: &mut Beat) {
    b.duracion_estimada_seg = estimate_duration_seg(&b.texto_narracion);
    b.concepto = b
        .texto_narracion
        .split_whitespace()
        .take(6)
        .collect::<Vec<_>>()
        .join(" ");
    b.audio = None;
    b.escena = None;
}

/// Índice (en palabras) donde partir `text` en dos: el límite de oración (o de coma) más cercano al
/// centro que deje al menos `MIN_BEAT_WORDS` a cada lado; si no hay, el centro.
fn split_point(text: &str) -> Option<usize> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    if n < 2 * MIN_BEAT_WORDS {
        return None;
    }
    let positions = || {
        (MIN_BEAT_WORDS..=n - MIN_BEAT_WORDS).filter(|&i| !splits_meridiem(words[i - 1], words[i]))
    };
    let pick = |marks: &[char]| {
        positions()
            .filter(|&i| words[i - 1].ends_with(marks))
            .min_by_key(|&i| i.abs_diff(n / 2))
    };
    pick(&['.', '!', '?', '…'])
        .or_else(|| pick(&[';', ':', ',']))
        .or_else(|| positions().min_by_key(|&i| i.abs_diff(n / 2)))
}

pub fn splits_meridiem(left: &str, right: &str) -> bool {
    matches!(left, "a." | "p." | "A." | "P.")
        && (right.starts_with("m.") || right.starts_with("M."))
}

/// Resultado del ajuste determinista.
#[derive(Clone, PartialEq, Debug)]
pub struct Adjustment {
    pub before: usize,
    pub after: usize,
    pub splits: usize,
    pub merges: usize,
}

/// Lleva `beats` a `min..=max`: divide el beat de narración más larga en el límite de oración o une
/// los dos adyacentes más cortos. La narración concatenada no cambia (salvo blancos). Si el guion no
/// tiene palabras suficientes para llegar, se queda en lo máximo posible sin beats vacíos.
pub fn adjust_to_target(beats: &mut Vec<Beat>, t: &SegmentTarget) -> Adjustment {
    let before = beats.len();
    let len = before as u32;
    let goal = if len > t.max {
        t.max
    } else if len < t.min {
        t.min
    } else {
        return Adjustment {
            before,
            after: before,
            splits: 0,
            merges: 0,
        };
    } as usize;
    let (mut splits, mut merges) = (0, 0);
    while beats.len() > goal && beats.len() > 1 {
        let i = (0..beats.len() - 1)
            .min_by_key(|&i| words_of(&beats[i]) + words_of(&beats[i + 1]))
            .unwrap_or(0);
        let next = beats.remove(i + 1);
        let keep_last = i + 1 == beats.len();
        let b = &mut beats[i];
        b.texto_narracion = format!(
            "{} {}",
            b.texto_narracion.trim(),
            next.texto_narracion.trim()
        );
        if keep_last {
            // El cierre conserva su tipo, emoción y fase.
            b.tipo = next.tipo;
            b.emocion = next.emocion;
            b.fase = next.fase;
            b.personajes_presentes = next.personajes_presentes;
        } else {
            for c in next.personajes_presentes {
                if !b.personajes_presentes.contains(&c) && b.personajes_presentes.len() < 3 {
                    b.personajes_presentes.push(c);
                }
            }
        }
        b.visual_split = None;
        refresh(b);
        merges += 1;
    }
    while beats.len() < goal {
        let Some((i, at)) = (0..beats.len())
            .filter_map(|i| split_point(&beats[i].texto_narracion).map(|at| (i, at)))
            .max_by_key(|&(i, _)| words_of(&beats[i]))
        else {
            break;
        };
        let words: Vec<&str> = beats[i].texto_narracion.split_whitespace().collect();
        let (a, z) = (words[..at].join(" "), words[at..].join(" "));
        let last = i + 1 == beats.len();
        let mut second = beats[i].clone();
        beats[i].texto_narracion = a;
        second.texto_narracion = z;
        beats[i].visual_split = None;
        second.visual_split = None;
        if i == 0 && beats[i].tipo == BeatType::Title {
            second.tipo = BeatType::Solo;
            second.emocion = Emotion::Neutral;
            if second.fase == Phase::Gancho {
                second.fase = Phase::Concepto;
            }
        } else if last && second.tipo == BeatType::Cta {
            beats[i].tipo = BeatType::Solo;
            beats[i].emocion = Emotion::Neutral;
            if beats[i].fase == Phase::Cierre {
                beats[i].fase = Phase::Peligro;
            }
        }
        refresh(&mut beats[i]);
        refresh(&mut second);
        beats.insert(i + 1, second);
        splits += 1;
    }
    // Ids provisionales consecutivos (la etapa asigna los definitivos).
    for (i, b) in beats.iter_mut().enumerate() {
        b.id = BeatId::from_counter(i as u32 + 1);
    }
    Adjustment {
        before,
        after: beats.len(),
        splits,
        merges,
    }
}

/// Palabras narradas del guion (sin anotaciones de sonido).
pub fn script_words_of(script: &str) -> usize {
    count_words(&super::llm_text::strip_sound_annotations(script))
}

/// Elimina los segundos planos que excedan el tope de imágenes (`cap` menos los beats).
pub fn trim_splits(beats: &mut [Beat], cap: u32) {
    let mut spare = (cap as usize).saturating_sub(beats.len());
    for b in beats {
        if b.visual_split.is_some() {
            if spare == 0 {
                b.visual_split = None;
            } else {
                spare -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beat(text: &str) -> Beat {
        Beat {
            id: BeatId::from_counter(1),
            texto_narracion: text.into(),
            duracion_estimada_seg: estimate_duration_seg(text),
            concepto: String::new(),
            tipo: BeatType::Solo,
            emocion: Emotion::Neutral,
            fase: Phase::Concepto,
            personajes_presentes: vec![],
            audio: None,
            escena: None,
            visual_split: None,
            voz: None,
        }
    }

    #[test]
    fn rhythm_rounds_and_clamps() {
        assert_eq!(rhythm_nodes(60.0, 3.0), 20);
        assert_eq!(rhythm_nodes(30.0, 4.0), 8); // 7,5 -> 8
        assert_eq!(rhythm_nodes(30.0, 30.0), 3);
        assert_eq!(rhythm_nodes(600.0, 1.5), 200);
    }

    #[test]
    fn brief_shots_never_cut_a_sentence() {
        assert_eq!([5.0, 8.0, 10.0].map(brief_shot_limit), [2, 3, 3]);
        let two =
            "El panadero saca una hogaza dorada del horno. La deja sobre la mesa de la cocina.";
        assert_eq!(brief_shots(two, 2, 1.1).len(), 2);
        // Una frase demasiado corta se une; una sola frase larga no se parte.
        assert_eq!(
            brief_shots("Llueve. El paraguas rojo se abre de golpe.", 3, 1.1).len(),
            1
        );
        let one = "La cometa sube, gira sobre el muelle y se pierde detrás de las nubes grises.";
        assert_eq!(brief_shots(one, 3, 1.1), [one]);
    }

    #[test]
    fn auto_range_is_ordered_and_bounded() {
        for d in [30.0, 45.0, 60.0, 120.0, 600.0] {
            let (a, b) = auto_range(d);
            assert!((MIN_NODES..=MAX_NODES).contains(&a) && a <= b && b <= MAX_NODES);
        }
        assert_eq!(auto_range(60.0), (8, 24));
    }

    #[test]
    fn targets_per_mode() {
        let mut s = ProjectSettings {
            nodos_objetivo: 12,
            ..Default::default()
        };
        assert_eq!(segment_target(&s, 60.0), SegmentTarget::legacy(12));
        s.densidad = Some(SceneDensity::Cantidad);
        assert_eq!(segment_target(&s, 60.0), SegmentTarget::exact(12));
        s.densidad = Some(SceneDensity::Ritmo { segundos: 6.0 });
        assert_eq!(segment_target(&s, 60.0), SegmentTarget::exact(10));
        // 30 / 4 = 7,5: el redondeo es arbitrario, se acepta 7 u 8.
        s.densidad = Some(SceneDensity::Ritmo { segundos: 4.0 });
        let t = segment_target(&s, 30.0);
        assert_eq!((t.min, t.max), (7, 8));
    }

    #[test]
    fn split_and_merge_preserve_text() {
        let mut v = vec![
            beat(
                "Una frase muy larga con muchas palabras. Otra frase igual de larga que la primera.",
            ),
            beat("Corta uno dos tres."),
        ];
        let h = joined_narration(&v);
        let a = adjust_to_target(&mut v, &SegmentTarget::exact(4));
        assert_eq!((a.after, a.splits), (4, 2));
        assert_eq!(joined_narration(&v), h);
        let a = adjust_to_target(&mut v, &SegmentTarget::exact(2));
        assert_eq!((a.after, a.merges), (2, 2));
        assert_eq!(joined_narration(&v), h);
    }

    #[test]
    fn unreachable_target_stops_without_empty_beats() {
        let mut v = vec![beat("uno dos tres cuatro cinco seis")];
        adjust_to_target(&mut v, &SegmentTarget::exact(10));
        assert_eq!(v.len(), 2);
        assert!(v.iter().all(|b| words_of(b) >= MIN_BEAT_WORDS));
    }

    #[test]
    fn feedback_names_the_difference() {
        assert!(count_feedback(8, &SegmentTarget::exact(10)).starts_with("te faltan 2 beats"));
        assert!(count_feedback(13, &SegmentTarget::exact(10)).starts_with("te sobran 3 beats"));
    }
}
