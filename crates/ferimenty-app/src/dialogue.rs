//! Las marcas de voz se leen del guion aprobado. El texto del beat nunca incluye la marca.

use crate::segmenter::{RuleSegmenter, SegmentProposal};
use ferimenty_domain::logic::{
    density::{SegmentTarget, adjust_to_target},
    llm_text::strip_sound_annotations,
    script_checks::{Finding, ScriptFindings, WordsBand, check_script_with_band, fold},
};
use ferimenty_domain::{BeatType, CastAnchor, Character, Phase, VoiceInfo, VoiceRef};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq)]
struct Speaker {
    name: String,
    gender: &'static str,
}

fn turn(paragraph: &str) -> (Option<Speaker>, &str) {
    let Some((label, text)) = paragraph.strip_prefix('[').and_then(|p| p.split_once(']')) else {
        return (None, paragraph);
    };
    let Some((kind, name)) = label.split_once(':') else {
        return (None, paragraph);
    };
    let gender = match kind.trim().to_lowercase().as_str() {
        "voz femenina" => "f",
        "voz masculina" => "m",
        _ => return (None, paragraph),
    };
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 48
        || !name
            .chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '-')
    {
        return (None, paragraph);
    }
    (
        Some(Speaker {
            name: name.into(),
            gender,
        }),
        text.trim(),
    )
}

/// El editor puede volver a enviar el guion. Conserva la marca validada junto al texto limpio.
pub fn clean_submitted_paragraph(paragraph: &str) -> String {
    let (speaker, narration) = turn(paragraph.trim());
    let narration = strip_sound_annotations(narration);
    match speaker {
        Some(speaker) => {
            let kind = if speaker.gender == "f" {
                "femenina"
            } else {
                "masculina"
            };
            format!("[voz {kind}: {}] {narration}", speaker.name)
        }
        None => narration,
    }
}

pub fn check_script(script: &str, band: WordsBand, protagonist: Option<&str>) -> ScriptFindings {
    let spoken = script
        .lines()
        .map(|line| turn(line.trim()).1)
        .collect::<Vec<_>>()
        .join("\n");
    let mut findings = check_script_with_band(&spoken, band, protagonist);
    match Dialogue::from_script(script) {
        Ok(Some(_)) => findings
            .errors
            .retain(|item| item.code != "sin_protagonista_nombrado"),
        Ok(None) => {}
        Err(message) => findings.errors.push(Finding {
            code: "dialogue_voice_conflict".into(),
            message,
        }),
    }
    findings
}

pub struct Dialogue {
    turns: Vec<(Option<Speaker>, String)>,
    speakers: BTreeMap<String, Speaker>,
}

impl Dialogue {
    pub fn from_script(script: &str) -> Result<Option<Self>, String> {
        let mut turns: Vec<(Option<Speaker>, String)> = Vec::new();
        let mut speakers: BTreeMap<String, Speaker> = BTreeMap::new();
        let mut current_speaker = None;
        for line in script.lines().map(str::trim) {
            if line.is_empty() {
                current_speaker = None;
                continue;
            }
            let (marked, words) = turn(line);
            if marked.is_some() {
                current_speaker = marked;
            }
            let speaker = current_speaker.clone();
            let words = strip_sound_annotations(words);
            if words.is_empty() {
                continue;
            }
            if let Some(speaker) = &speaker {
                let existing = speakers
                    .entry(fold(&speaker.name))
                    .or_insert_with(|| speaker.clone());
                if existing.gender != speaker.gender {
                    return Err(format!(
                        "{} tiene marcas de voz contradictorias.",
                        speaker.name
                    ));
                }
            }
            if let Some((last, text)) = turns.last_mut()
                && last.as_ref().map(|v| fold(&v.name)) == speaker.as_ref().map(|v| fold(&v.name))
            {
                text.push(' ');
                text.push_str(&words);
            } else {
                turns.push((speaker, words));
            }
        }
        Ok((speakers.len() >= 2).then_some(Self { turns, speakers }))
    }

    pub fn segment(
        &self,
        target: SegmentTarget,
        voices: &[VoiceInfo],
        language: &str,
        cast: &[CastAnchor],
    ) -> Result<SegmentProposal, String> {
        if self.turns.len() > target.max as usize {
            return Err(format!(
                "El guion tiene {} turnos de voz y el proyecto permite {} imágenes. Sube el límite o une intervenciones.",
                self.turns.len(),
                target.max,
            ));
        }
        let mut selected = BTreeMap::new();
        let mut characters = Vec::new();
        for (key, speaker) in &self.speakers {
            let voice = voices
                .iter()
                .filter(|v| {
                    v.tipo == "builtin"
                        && !v.requiere_modelo
                        && v.genero.as_deref() == Some(speaker.gender)
                        && v.idioma.split('-').next() == language.split('-').next()
                })
                .max_by_key(|v| {
                    let unused = !selected
                        .values()
                        .any(|used: &VoiceRef| *used == VoiceRef::Builtin(v.id.clone()));
                    (unused, v.calidad.as_deref() == Some("alta"))
                })
                .ok_or_else(|| {
                    format!(
                        "No hay una voz {} instalada para {}.",
                        if speaker.gender == "f" {
                            "femenina"
                        } else {
                            "masculina"
                        },
                        speaker.name
                    )
                })?;
            selected.insert(key.clone(), VoiceRef::Builtin(voice.id.clone()));
            let anchor = cast.iter().find(|c| fold(&c.name) == *key);
            characters.push(Character {
                nombre: speaker.name.clone(),
                descripcion: format!(
                    "{} · {}",
                    if speaker.gender == "f" {
                        "Mujer"
                    } else {
                        "Hombre"
                    },
                    anchor.map_or(speaker.name.as_str(), |c| c.anchor.as_str())
                ),
                symbol_id: anchor.map_or_else(|| "cuerpo".into(), |c| c.symbol_id.clone()),
            });
        }
        let mut portions = vec![1usize; self.turns.len()];
        let counts: Vec<_> = self
            .turns
            .iter()
            .map(|(_, t)| t.split_whitespace().count())
            .collect();
        let wanted = (target.ideal as usize).max(self.turns.len());
        for _ in self.turns.len()..wanted {
            let Some((index, _)) = counts
                .iter()
                .enumerate()
                .filter(|(i, count)| **count > portions[*i])
                .max_by_key(|(i, count)| **count * 1024 / portions[*i])
            else {
                break;
            };
            portions[index] += 1;
        }

        let mut beats = Vec::new();
        for ((speaker, line), size) in self.turns.iter().zip(portions) {
            let mut part = RuleSegmenter::segment(line, size).beats;
            adjust_to_target(&mut part, &SegmentTarget::exact(size as u32));
            for beat in &mut part {
                beat.tipo = BeatType::Solo;
                beat.fase = Phase::Concepto;
                beat.personajes_presentes.clear();
                if let Some(speaker) = speaker {
                    beat.personajes_presentes.push(speaker.name.clone());
                    beat.voz = selected.get(&fold(&speaker.name)).cloned();
                }
            }
            beats.extend(part);
        }
        if let Some(first) = beats.first_mut() {
            first.fase = Phase::Gancho;
        }
        if let Some(last) = beats.last_mut() {
            last.fase = Phase::Cierre;
        }
        Ok(SegmentProposal {
            personajes: characters,
            beats,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogue_keeps_speaker_voices_and_excludes_labels_from_audio() {
        let script = "La puerta se cerró.\n\n[voz femenina: Inés] ¿Trajiste la llave?\n\n[voz masculina: Darío] La dejé en el taller.\n\n[voz femenina: Inés] Entonces volvamos.";
        let dialogue = Dialogue::from_script(script).unwrap().unwrap();
        let voices = [("qwen-es-f", "f"), ("qwen-es-m", "m")].map(|(id, gender)| {
            let mut v = VoiceInfo::new(id, id, "es-MX", "builtin");
            v.genero = Some(gender.into());
            v
        });
        let beats = dialogue
            .segment(SegmentTarget::exact(4), &voices, "es", &[])
            .unwrap()
            .beats;
        assert_eq!(beats.len(), 4);
        assert_eq!(beats[0].voz, None);
        assert_eq!(beats[1].voz, Some(VoiceRef::Builtin("qwen-es-f".into())));
        assert_eq!(beats[2].voz, Some(VoiceRef::Builtin("qwen-es-m".into())));
        assert_eq!(beats[3].voz, beats[1].voz);
        assert_eq!(beats[1].texto_narracion, "¿Trajiste la llave?");
        assert!(
            dialogue
                .segment(SegmentTarget::exact(3), &voices, "es", &[])
                .is_err()
        );
        assert!(
            Dialogue::from_script("[voz femenina: Inés] Hola.\n[voz masculina: Inés] Hola.")
                .is_err()
        );
        let band = ferimenty_domain::logic::script_checks::words_band(30.);
        let checked = check_script(script, band, None);
        assert!(!checked.has_code("corchetes_en_linea"));
        assert!(!checked.has_code("sin_protagonista_nombrado"));
    }
}
