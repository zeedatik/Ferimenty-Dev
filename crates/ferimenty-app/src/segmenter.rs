//! `RuleSegmenter`: respaldo determinista del segmentador LLM (docs/14 §2). Reparte las oraciones
//! del guion en `nodos_objetivo` momentos clave contiguos, alterna tipo/emoción/fase y declara dos
//! personajes del catálogo. Sin LLM, sin red: siempre produce algo válido.

use ferimenty_domain::logic::llm_text::strip_sound_annotations;
use ferimenty_domain::logic::script_checks::name_in_text;
use ferimenty_domain::logic::timeline::estimate_duration_seg;
use ferimenty_domain::logic::validate::CONCEPT_MAX_WORDS;
use ferimenty_domain::{Beat, BeatId, BeatType, CastAnchor, Character, Emotion, Phase};
use ferimenty_playbook::AssetCatalog;

/// Propuesta del segmentador (ids provisionales `b01`...; la etapa asigna los definitivos).
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentProposal {
    pub personajes: Vec<Character>,
    pub beats: Vec<Beat>,
}

pub struct RuleSegmenter;

const MIDDLE: [(BeatType, Emotion); 9] = [
    (BeatType::Solo, Emotion::Neutral),
    (BeatType::Duo, Emotion::Tension),
    (BeatType::Prop, Emotion::Neutral),
    (BeatType::Compare, Emotion::Revelation),
    (BeatType::Thought, Emotion::Calm),
    (BeatType::Alert, Emotion::Tension),
    (BeatType::Stat, Emotion::Revelation),
    (BeatType::Quote, Emotion::Calm),
    (BeatType::List, Emotion::Neutral),
];

fn sentences(text: &str) -> Vec<String> {
    let mut v = Vec::new();
    for line in text.lines() {
        let mut start = 0;
        for (i, c) in line.char_indices() {
            let end = i + c.len_utf8();
            let rest = &line[end..];
            if c == '.' {
                let suffix = rest.trim_start();
                let hour = matches!(
                    line[..i].split_whitespace().next_back(),
                    Some("a" | "p" | "A" | "P")
                ) && (suffix.starts_with("m.") || suffix.starts_with("M."));
                if hour
                    || rest
                        .chars()
                        .next()
                        .is_some_and(|next| !next.is_whitespace())
                {
                    continue;
                }
            }
            if matches!(c, '.' | '!' | '?' | '…') && !line[start..end].trim().is_empty() {
                v.push(line[start..end].trim().to_string());
                start = end;
            }
        }
        if !line[start..].trim().is_empty() {
            v.push(line[start..].trim().to_string());
        }
    }
    v
}

/// Parte las oraciones largas por comas/punto y coma hasta tener al menos `n` piezas (si se puede).
fn split_to_at_least(mut pieces: Vec<String>, n: usize) -> Vec<String> {
    if pieces.len() >= n {
        return pieces;
    }
    let mut out = Vec::new();
    for p in pieces.drain(..) {
        let mut parts = Vec::new();
        let mut start = 0;
        for (i, c) in p.char_indices() {
            let decimal = c == ','
                && p[..i].ends_with(|c: char| c.is_ascii_digit())
                && p[i + 1..].starts_with(|c: char| c.is_ascii_digit());
            if matches!(c, ',' | ';') && !decimal {
                parts.push(p[start..=i].trim().to_string());
                start = i + 1;
            }
        }
        if !p[start..].trim().is_empty() {
            parts.push(p[start..].trim().to_string());
        }
        if parts.len() > 1 {
            out.extend(parts);
        } else {
            out.push(p);
        }
    }
    out
}

/// Reparto de relleno, solo para historias con alguna persona.
pub(crate) fn default_characters(story: &str) -> Vec<Character> {
    if !ferimenty_playbook::protagonist::has_person(story) {
        return Vec::new();
    }
    let cat = AssetCatalog::embedded();
    cat.cast
        .iter()
        .take(2)
        .map(|(id, def)| Character {
            nombre: id.clone(),
            descripcion: def.description.clone(),
            symbol_id: id.clone(),
        })
        .collect()
}

/// Tomas ya decididas por las frases (video breve en automático): sin modelo. El reparto sale de la
/// memoria aprobada; si no la hay, del de relleno cuando la historia tiene personas.
pub(crate) fn from_shots(shots: Vec<String>, approved: &[CastAnchor]) -> SegmentProposal {
    let story = shots.join(" ");
    let personajes: Vec<Character> = if approved.is_empty() {
        default_characters(&story)
    } else {
        approved
            .iter()
            .take(4)
            .map(|anchor| Character {
                nombre: anchor.name.trim().to_lowercase(),
                descripcion: anchor.anchor.clone(),
                symbol_id: anchor.symbol_id.clone(),
            })
            .collect()
    };
    let n = shots.len();
    let beats = shots
        .into_iter()
        .enumerate()
        .map(|(i, texto)| {
            let mut presentes: Vec<String> = personajes
                .iter()
                .filter(|c| name_in_text(&texto, &c.nombre))
                .take(3)
                .map(|c| c.nombre.clone())
                .collect();
            // El relleno solo entra si la historia señala a alguien de verdad.
            if presentes.is_empty()
                && ferimenty_playbook::protagonist::has_person(&texto)
                && ferimenty_playbook::protagonist::someone_in(&story)
            {
                presentes.extend(personajes.first().map(|c| c.nombre.clone()));
            }
            Beat {
                id: BeatId::from_counter(i as u32 + 1),
                duracion_estimada_seg: estimate_duration_seg(&texto),
                concepto: texto
                    .split_whitespace()
                    .take(CONCEPT_MAX_WORDS)
                    .collect::<Vec<_>>()
                    .join(" "),
                tipo: if presentes.len() > 1 {
                    BeatType::Duo
                } else {
                    BeatType::Solo
                },
                emocion: Emotion::Neutral,
                fase: if i == 0 {
                    Phase::Gancho
                } else if i == n - 1 {
                    Phase::Cierre
                } else {
                    Phase::Concepto
                },
                texto_narracion: texto,
                personajes_presentes: presentes,
                audio: None,
                escena: None,
                visual_split: None,
                voz: None,
            }
        })
        .collect();
    SegmentProposal { personajes, beats }
}

impl RuleSegmenter {
    pub fn segment(script: &str, nodos_objetivo: usize) -> SegmentProposal {
        let clean = strip_sound_annotations(script);
        let n_target = nodos_objetivo.max(1);
        let pieces = split_to_at_least(sentences(&clean), n_target);
        let pieces = if pieces.is_empty() {
            vec![clean.trim().to_string()]
        } else {
            pieces
        };
        let n = n_target.min(pieces.len()).max(1);
        let personajes = default_characters(&clean);
        let names: Vec<String> = personajes.iter().map(|c| c.nombre.clone()).collect();
        let beats = (0..n)
            .map(|i| {
                let (lo, hi) = (i * pieces.len() / n, (i + 1) * pieces.len() / n);
                let texto = pieces[lo..hi.max(lo + 1).min(pieces.len())].join(" ");
                let (tipo, emocion, fase) = if i == 0 {
                    (BeatType::Title, Emotion::Neutral, Phase::Gancho)
                } else if i == n - 1 && n > 1 {
                    (BeatType::Cta, Emotion::Calm, Phase::Cierre)
                } else {
                    let (t, e) = MIDDLE[(i - 1) % MIDDLE.len()];
                    let f = match i * 4 / n {
                        0 => Phase::Concepto,
                        1 => Phase::Mecanismo,
                        2 => Phase::Ejemplo,
                        _ => Phase::Peligro,
                    };
                    (t, e, f)
                };
                let presentes = match tipo {
                    BeatType::Title
                    | BeatType::Cta
                    | BeatType::Stat
                    | BeatType::List
                    | BeatType::Quote
                    | BeatType::Prop => vec![],
                    BeatType::Duo | BeatType::Compare => names.clone(),
                    _ => names.iter().take(1).cloned().collect(),
                };
                let concepto = texto
                    .split_whitespace()
                    .take(6)
                    .collect::<Vec<_>>()
                    .join(" ");
                Beat {
                    id: BeatId::from_counter(i as u32 + 1),
                    duracion_estimada_seg: estimate_duration_seg(&texto),
                    texto_narracion: texto,
                    concepto,
                    tipo,
                    emocion,
                    fase,
                    personajes_presentes: presentes,
                    audio: None,
                    escena: None,
                    visual_split: None,
                    voz: None,
                }
            })
            .collect();
        SegmentProposal { personajes, beats }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_keeps_numbers_and_time_abbreviations_together() {
        let parts = sentences(
            "Sale a las 6 a.m. Después mide 3,5 cm a las 8 p. m., y registra 1.500 casos.",
        );
        assert_eq!(parts[0], "Sale a las 6 a.m.");
        let chunks = split_to_at_least(parts, 8);
        assert!(chunks.iter().any(|p| p.contains("3,5 cm a las 8 p. m.")));
        assert!(chunks.iter().any(|p| p.contains("1.500 casos")));
    }
}
