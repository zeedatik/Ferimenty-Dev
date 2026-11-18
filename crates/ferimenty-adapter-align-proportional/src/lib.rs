//! Alineación proporcional (docs/14 §6.5): reparte la duración real del audio entre las
//! palabras en proporción a sus caracteres, con pausas mínimas tras la puntuación. Sin ML.
//! Devuelve tiempos LOCALES al beat.

use async_trait::async_trait;
use ferimenty_domain::{AlignedWord, FerimentyError};
use ferimenty_ports::SubtitleAligner;
use std::path::Path;

/// Pausa (s) tras coma/punto y coma/dos puntos y tras fin de oración.
const PAUSE_SOFT: f32 = 0.12;
const PAUSE_HARD: f32 = 0.25;
/// Las pausas nunca pueden ocupar más de esta fracción de la duración.
const MAX_PAUSE_SHARE: f32 = 0.35;

#[derive(Default, Clone, Copy, Debug)]
pub struct ProportionalAligner;

fn weight(w: &str) -> f32 {
    w.chars().filter(|c| c.is_alphanumeric()).count().max(1) as f32
}

fn pause_after(w: &str) -> f32 {
    let t = w.trim_end_matches(['"', '\'', ')', '»', '”']);
    if t.ends_with(['.', '!', '?', '…']) {
        PAUSE_HARD
    } else if t.ends_with([',', ';', ':']) {
        PAUSE_SOFT
    } else {
        0.0
    }
}

/// Núcleo puro y determinista.
pub fn align_proportional(text: &str, duration_s: f32) -> Vec<AlignedWord> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    if n == 0 {
        return vec![];
    }
    let dur = duration_s.max(0.0);
    // pausas entre palabras (no tras la última)
    let mut pauses: Vec<f32> = words
        .iter()
        .enumerate()
        .map(|(i, w)| if i + 1 < n { pause_after(w) } else { 0.0 })
        .collect();
    let total_pause: f32 = pauses.iter().sum();
    let cap = dur * MAX_PAUSE_SHARE;
    if total_pause > cap && total_pause > 0.0 {
        let k = cap / total_pause;
        pauses.iter_mut().for_each(|p| *p *= k);
    }
    let speech = (dur - pauses.iter().sum::<f32>()).max(0.0);
    let total_w: f32 = words.iter().map(|w| weight(w)).sum();
    let mut t = 0.0f32;
    let mut out = Vec::with_capacity(n);
    for (i, w) in words.iter().enumerate() {
        let end = if i + 1 == n {
            dur
        } else {
            (t + speech * weight(w) / total_w).min(dur)
        };
        out.push(AlignedWord {
            texto: (*w).to_string(),
            inicio_seg: t,
            fin_seg: end,
        });
        t = (end + pauses[i]).min(dur);
    }
    out
}

#[async_trait]
impl SubtitleAligner for ProportionalAligner {
    async fn align(
        &self,
        _wav: &Path,
        text: &str,
        _language: &str,
        duration_s: f32,
    ) -> Result<Vec<AlignedWord>, FerimentyError> {
        Ok(align_proportional(text, duration_s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    ferimenty_testkit::aligner_suite!(proportional, ProportionalAligner);

    #[test]
    fn proportional_to_characters() {
        let w = align_proportional("aa bbbb", 3.0);
        assert!((w[0].fin_seg - 1.0).abs() < 1e-3, "{w:?}");
        assert!((w[1].inicio_seg - 1.0).abs() < 1e-3);
        assert!((w[1].fin_seg - 3.0).abs() < 1e-3);
    }

    #[test]
    fn pauses_after_punctuation() {
        let w = align_proportional("Hola, mundo.", 2.0);
        assert!(w[1].inicio_seg - w[0].fin_seg >= PAUSE_SOFT - 1e-4, "{w:?}");
        assert!(
            (w[1].fin_seg - 2.0).abs() < 1e-4,
            "la última llena hasta el final"
        );
    }

    #[test]
    fn pauses_are_capped_on_short_audio() {
        let w = align_proportional("a. b. c. d.", 0.4);
        assert!(w.last().unwrap().fin_seg <= 0.4 + 1e-4);
        assert!(w.windows(2).all(|p| p[1].inicio_seg >= p[0].fin_seg - 1e-5));
    }

    #[test]
    fn zero_duration_and_empty() {
        assert!(align_proportional("   ", 2.0).is_empty());
        let w = align_proportional("a b", 0.0);
        assert!(w.iter().all(|x| x.inicio_seg == 0.0 && x.fin_seg == 0.0));
    }

    #[test]
    fn monotonic_and_bounded_property() {
        for dur in [0.3f32, 1.0, 3.7, 12.0] {
            let w = align_proportional("Esto es, sin duda; una prueba. ¿Verdad? Sí: claro.", dur);
            let mut prev = 0.0;
            for x in &w {
                assert!(
                    x.inicio_seg >= prev - 1e-5
                        && x.fin_seg >= x.inicio_seg
                        && x.fin_seg <= dur + 1e-4,
                    "{x:?}"
                );
                prev = x.inicio_seg;
            }
        }
    }
}
