//! `RuleSegmenter`: respaldo determinista del segmentador LLM (docs/14 §2). Reparte las oraciones
//! del guion en `nodos_objetivo` momentos clave contiguos, alterna tipo/emoción/fase y declara dos
//! personajes del catálogo. Sin LLM, sin red: siempre produce algo válido.

use ferimenty_domain::logic::llm_text::strip_sound_annotations;
use ferimenty_domain::logic::timeline::estimate_duration_seg;
use ferimenty_domain::{Beat, BeatId, BeatType, Character, Emotion, Phase};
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
        for s in line.split_inclusive(['.', '!', '?', '…']) {
            let s = s.trim();
            if !s.is_empty() {
                v.push(s.to_string());
            }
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
        let parts: Vec<String> = p
            .split_inclusive([',', ';'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() > 1 {
            out.extend(parts);
        } else {
            out.push(p);
        }
    }
    out
}

pub(crate) fn default_characters() -> Vec<Character> {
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
        let personajes = default_characters();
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
