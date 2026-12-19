//! Las marcas de voz se leen del guion aprobado. El texto del beat nunca incluye la marca.

use crate::segmenter::{RuleSegmenter, SegmentProposal};
use ferimenty_domain::logic::{
    density::{SegmentTarget, adjust_to_target},
    llm_text::strip_sound_annotations,
    script_checks::{Finding, ScriptFindings, WordsBand, check_script_with_language, fold},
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
        "voz femenina" | "female voice" => "f",
        "voz masculina" | "male voice" => "m",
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

/// ¿Alguna línea del guion trae una marca `[voz …: NOMBRE]` válida? (Con un narrador no debe haber ninguna.)
pub fn has_voice_marks(script: &str) -> bool {
    script.lines().any(|line| turn(line.trim()).0.is_some())
}

pub fn check_script(
    script: &str,
    band: WordsBand,
    protagonist: Option<&str>,
    language: &str,
) -> ScriptFindings {
    let spoken = script
        .lines()
        .map(|line| turn(line.trim()).1)
        .collect::<Vec<_>>()
        .join("\n");
    let mut findings = check_script_with_language(&spoken, band, protagonist, language);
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
        // Una conversación pedida tiene una imagen por turno como mínimo: si hay más turnos que imágenes se
        // suben las imágenes (la segmentación avisa) hasta un tope; más allá, el guion es demasiado partido.
        let limit = (target.max as usize * 3).max(12);
        if self.turns.len() > limit {
            return Err(format!(
                "El guion tiene {} turnos de voz y el proyecto permite {} imágenes (hasta {limit} con una conversación). Une intervenciones.",
                self.turns.len(),
                target.max,
            ));
        }
        let target = if self.turns.len() > target.max as usize {
            SegmentTarget::exact(self.turns.len() as u32)
        } else {
            target
        };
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
        // Más turnos que imágenes: se suben las imágenes en vez de rechazar el guion.
        assert_eq!(
            dialogue
                .segment(SegmentTarget::exact(3), &voices, "es", &[])
                .unwrap()
                .beats
                .len(),
            4
        );
        assert!(
            Dialogue::from_script("[voz femenina: Inés] Hola.\n[voz masculina: Inés] Hola.")
                .is_err()
        );
        let band = ferimenty_domain::logic::script_checks::words_band(30.);
        let checked = check_script(script, band, None, "es");
        assert!(!checked.has_code("corchetes_en_linea"));
        assert!(!checked.has_code("sin_protagonista_nombrado"));
    }

    #[test]
    fn english_dialogue_uses_voices_from_the_project_language() {
        let script = "[female voice: Nora] Where does the needle point?\n\n[male voice: Leo] Toward the old bridge.";
        assert!(has_voice_marks(script));
        let voices = [
            ("es-f", "es", "f"),
            ("en-serena", "en-US", "f"),
            ("en-ryan", "en-US", "m"),
        ]
        .map(|(id, language, gender)| {
            let mut voice = VoiceInfo::new(id, id, language, "builtin");
            voice.genero = Some(gender.into());
            voice
        });
        let beats = Dialogue::from_script(script)
            .unwrap()
            .unwrap()
            .segment(SegmentTarget::exact(2), &voices, "en", &[])
            .unwrap()
            .beats;
        assert_eq!(beats[0].voz, Some(VoiceRef::Builtin("en-serena".into())));
        assert_eq!(beats[1].voz, Some(VoiceRef::Builtin("en-ryan".into())));
        assert_eq!(beats[0].texto_narracion, "Where does the needle point?");
    }

    #[test]
    fn voice_marks_are_detected_and_long_conversations_raise_the_images() {
        // Una sola marca ya es una marca (con un narrador no debe haber ninguna), aunque no sea una conversación.
        assert!(has_voice_marks("[voz femenina: Ana] Hola, bienvenidos."));
        assert!(!has_voice_marks(
            "Hola, bienvenidos. Entre corchetes [así] no es una marca."
        ));
        assert!(!has_voice_marks("[sonido: viento] El mar se calma."));
        let script = "[voz femenina: Ana]\n¿Sabías que un taladro hace agujeros?\n\n[voz masculina: Carlos]\nNo lo hace con fuerza.\n\nEl final es sin marca.";
        assert!(matches!(Dialogue::from_script(script), Ok(Some(_))));
        // Una conversación de nueve turnos cabe en un proyecto de tres imágenes (se suben a nueve).
        let long: String = (0..9)
            .map(|i| {
                format!(
                    "[voz {}: {}] Frase número {i}.\n\n",
                    if i % 2 == 0 { "femenina" } else { "masculina" },
                    if i % 2 == 0 { "Ana" } else { "Carlos" }
                )
            })
            .collect();
        let voices = [("qwen-es-f", "f"), ("qwen-es-m", "m")].map(|(id, gender)| {
            let mut v = VoiceInfo::new(id, id, "es-MX", "builtin");
            v.genero = Some(gender.into());
            v
        });
        let dialogue = Dialogue::from_script(&long).unwrap().unwrap();
        assert_eq!(
            dialogue
                .segment(SegmentTarget::exact(3), &voices, "es", &[])
                .unwrap()
                .beats
                .len(),
            9
        );
        // Pero un guion de cuarenta turnos para tres imágenes se rechaza: no es una conversación, es ruido.
        let absurd: String = (0..40)
            .map(|i| {
                format!(
                    "[voz {}: {}] Frase {i}.\n\n",
                    if i % 2 == 0 { "femenina" } else { "masculina" },
                    if i % 2 == 0 { "Ana" } else { "Carlos" }
                )
            })
            .collect();
        let dialogue = Dialogue::from_script(&absurd).unwrap().unwrap();
        assert!(
            dialogue
                .segment(SegmentTarget::exact(3), &voices, "es", &[])
                .is_err()
        );
    }
}
