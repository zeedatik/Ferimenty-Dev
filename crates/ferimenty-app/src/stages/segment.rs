//! Etapa `segment`: el LLM propone beats + personajes, el código valida (cantidad según el modo de densidad,
//! cobertura) y `RuleSegmenter` es el respaldo (docs/14 §2).

use crate::core::{Ctx, Outcome};
use crate::llm::{Generation, parse_segmentation, segmenter_user, system_prompt};
use crate::segmenter::{RuleSegmenter, from_shots};
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::density::{
    adjust_to_target, brief_shots, count_feedback, segment_target, trim_splits,
};
use ferimenty_domain::logic::timeline::{BRIEF_BELOW_SEG, allocate_beat_id};
use ferimenty_domain::{FerimentyError, PipelineState, Project, SceneDensity, Stage};
use ferimenty_ports::LlmRole;
use serde_json::json;

pub(crate) async fn run(ctx: &Ctx, p: &mut Project) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    let script = p
        .guion
        .version_aprobada
        .and_then(|v| p.guion.versiones.iter().find(|x| x.version == v))
        .map(|v| v.texto.clone())
        .ok_or_else(|| {
            validation(vec![issue(
                "no_approved_script",
                "/guion",
                "el proyecto no tiene un guion aprobado",
                Some("aprueba una versión del guion antes de segmentar"),
            )])
        })?;
    let target = segment_target(&p.ajustes, p.duracion_objetivo_seg);
    let nodos = target.max;
    ctx.progress(Stage::Segment, 1, 1, "Generando nodos de acción...", None)
        .await;

    let dialogue_error =
        |message: String| validation(vec![issue("dialogue_setup", "/guion", message, None)]);
    if let Some(dialogue) =
        crate::dialogue::Dialogue::from_script(&script).map_err(dialogue_error)?
    {
        let voices = inner.d.tts.list_voices().await?;
        let cast = p
            .guion
            .approved_version()
            .and_then(|v| v.story_memory.as_ref())
            .map_or(&[][..], |memory| memory.cast.as_slice());
        let proposal = dialogue
            .segment(target, &voices, &p.ajustes.idioma, cast)
            .map_err(dialogue_error)?;
        if proposal.beats.len() > target.max as usize {
            ctx.warn(
                Stage::Segment,
                "dialogue_images_raised",
                format!(
                    "la conversación tiene {} turnos de voz y el proyecto pedía {} imágenes; se usan {} para dar a cada turno la suya",
                    proposal.beats.len(),
                    target.max,
                    proposal.beats.len()
                ),
            )
            .await;
        }
        p.personajes = proposal.personajes;
        p.beats.clear();
        for mut beat in proposal.beats {
            beat.id = allocate_beat_id(p);
            p.beats.push(beat);
        }
        ctx.change_state(p, PipelineState::Segmentado).await?;
        inner.save(p).await?;
        return Ok(Outcome::done(json!({
            "beats": p.beats.len(), "planned_images": p.planned_image_count(), "dialogue": true,
        })));
    }

    // Video breve en automático: las tomas son las frases; no hace falta el modelo.
    if p.ajustes.densidad == Some(SceneDensity::Automatico)
        && p.duracion_objetivo_seg < BRIEF_BELOW_SEG
    {
        let cast = p
            .guion
            .approved_version()
            .and_then(|v| v.story_memory.as_ref())
            .map_or(&[][..], |memory| memory.cast.as_slice());
        let shots = brief_shots(&script, target.max, p.ajustes.video_pace());
        let proposal = from_shots(shots, cast);
        p.personajes = proposal.personajes;
        p.beats.clear();
        for mut beat in proposal.beats {
            beat.id = allocate_beat_id(p);
            p.beats.push(beat);
        }
        ctx.change_state(p, PipelineState::Segmentado).await?;
        inner.save(p).await?;
        return Ok(Outcome::done(json!({
            "beats": p.beats.len(), "planned_images": p.planned_image_count(), "by_sentences": true,
        })));
    }

    let guard = inner.gate(tags::LLM).await?;
    let sys = system_prompt("segmentador");
    let user = segmenter_user(p, &script, &target);
    let approved_cast = p
        .guion
        .approved_version()
        .and_then(|version| version.story_memory.as_ref())
        .map_or(&[][..], |memory| memory.cast.as_slice());
    let generation = Generation::fast(LlmRole::Segmenter, 6144, 0.3);
    let preserve_voice = inner.d.llm.describe().adapter != "fake";
    let parse = |content: &str| {
        let mut proposal = parse_segmentation(content, &target, &script, approved_cast)?;
        if preserve_voice {
            restore_approved_narration(&script, &mut proposal.beats)?;
        }
        Ok(proposal)
    };
    let mut r = ctx.ask(&ctx.cancel, generation, &sys, &user, parse).await;
    // Cantidad equivocada: UN reintento con retroalimentación puntual (contrato v15).
    let mut llm_beats = None;
    if let Ok(first) = &r {
        let count = first.beats.len() as u32;
        llm_beats = Some(count);
        if !target.contains(count) {
            let retry = format!(
                "{user}\n\nTU RESPUESTA ANTERIOR NO CUMPLIÓ LA CANTIDAD: {}\nResponde de nuevo con el JSON completo.",
                count_feedback(count, &target)
            );
            let second = ctx.ask(&ctx.cancel, generation, &sys, &retry, parse).await;
            match second {
                Ok(next) => {
                    let (a, b) = (first.beats.len(), next.beats.len());
                    let dist = |n: usize| {
                        (target.min as usize)
                            .saturating_sub(n)
                            .max(n.saturating_sub(target.max as usize))
                    };
                    if dist(b) <= dist(a) {
                        r = Ok(next);
                    }
                }
                Err(FerimentyError::Cancelled) => r = Err(FerimentyError::Cancelled),
                Err(_) => {}
            }
        }
    }
    inner.unload_llm().await?;
    drop(guard);

    let (mut proposal, used_rules) = match r {
        Ok(x) => (x, false),
        Err(FerimentyError::Cancelled) => return Ok(Outcome::canceled()),
        Err(FerimentyError::LlmOutput(msg)) => {
            ctx.warn(
                Stage::Segment,
                "segmenter_fallback",
                format!("el LLM no produjo una segmentación válida ({msg}); se usa RuleSegmenter"),
            )
            .await;
            (RuleSegmenter::segment(&script, target.ideal as usize), true)
        }
        Err(e) => return Err(e),
    };
    let mut adjusted = None;
    if !target.contains(proposal.beats.len() as u32) {
        let adj = adjust_to_target(&mut proposal.beats, &target);
        trim_splits(&mut proposal.beats, target.max);
        ctx.warn(
            Stage::Segment,
            "segment_count_adjusted",
            format!(
                "el segmentador devolvió {} beats y se piden {}; se ajustó a {} ({} divisiones, {} uniones)",
                llm_beats.map_or(adj.before, |n| n as usize),
                if target.min == target.max {
                    target.max.to_string()
                } else {
                    format!("{} a {}", target.min, target.max)
                },
                adj.after,
                adj.splits,
                adj.merges
            ),
        )
        .await;
        if !target.contains(adj.after as u32) {
            ctx.warn(
                Stage::Segment,
                "segment_count_unreachable",
                format!(
                    "el guion no tiene palabras para {} beats; quedan {}",
                    target.ideal, adj.after
                ),
            )
            .await;
        }
        adjusted = Some(adj);
    }

    if target.range {
        for beat in &mut proposal.beats {
            if let Some(split) = super::scene_mechanism::closure_split(&beat.texto_narracion) {
                beat.visual_split = Some(split);
            }
        }
        trim_splits(&mut proposal.beats, target.max);
    }
    p.personajes = proposal.personajes;
    p.beats.clear();
    for mut b in proposal.beats {
        b.id = allocate_beat_id(p);
        p.beats.push(b);
    }
    ctx.change_state(p, PipelineState::Segmentado).await?;
    inner.save(p).await?;
    Ok(Outcome::done(json!({
        "beats": p.beats.len(),
        "planned_images": p.planned_image_count(),
        "image_cap": nodos,
        "target": { "min": target.min, "max": target.max },
        "llm_beats": llm_beats,
        "adjusted": adjusted.is_some(),
        "rule_segmenter": used_rules,
    })))
}

/// La segmentación elige los cortes. El guion aprobado aporta las palabras y la puntuación.
fn restore_approved_narration(
    script: &str,
    beats: &mut [ferimenty_domain::Beat],
) -> Result<(), String> {
    use ferimenty_domain::logic::{
        llm_text::strip_sound_annotations, timeline::estimate_duration_seg,
    };
    let clean = strip_sound_annotations(script);
    let source: Vec<_> = clean.split_whitespace().collect();
    let word = |s: &str| {
        s.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let terms: Vec<_> = source
        .iter()
        .enumerate()
        .filter_map(|(index, text)| {
            let key = word(text);
            (!key.is_empty()).then_some((index, key))
        })
        .collect();
    let error = |beat: &str| {
        format!(
            "La narración de {beat} no sigue el guion aprobado. Copia las palabras del guion en orden y cubre todo el texto sin añadir ni omitir hechos."
        )
    };
    let mut offset = 0;
    let mut ends = Vec::with_capacity(beats.len());
    for beat in &*beats {
        let matching: Vec<_> = beat
            .texto_narracion
            .split_whitespace()
            .map(word)
            .filter(|key| !key.is_empty())
            .collect();
        let end = offset + matching.len();
        if matching.is_empty()
            || terms
                .get(offset..end)
                .is_none_or(|section| section.iter().map(|(_, key)| key).ne(&matching))
        {
            return Err(error(beat.id.as_str()));
        }
        offset = end;
        let boundary = terms.get(end).map_or(source.len(), |(index, _)| *index);
        if boundary < source.len()
            && ferimenty_domain::logic::density::splits_meridiem(
                source[boundary - 1],
                source[boundary],
            )
        {
            return Err(format!(
                "El corte de {} separa una abreviatura de hora. Conserva la hora en un solo nodo.",
                beat.id
            ));
        }
        ends.push(boundary);
    }
    if offset != terms.len() {
        return Err(error("los últimos nodos"));
    }
    let mut start = 0;
    for (beat, end) in beats.iter_mut().zip(ends) {
        let restored = &source[start..end];
        if restored.len() != beat.texto_narracion.split_whitespace().count() {
            beat.visual_split = None;
        }
        beat.texto_narracion = restored.join(" ");
        beat.duracion_estimada_seg = estimate_duration_seg(&beat.texto_narracion);
        start = end;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_approved_voice_restores_punctuation_and_rejects_invented_lines() {
        let script = "¿Quién cerró la puerta? [sonido: viento] La guardiana siguió esperando.";
        let mut beats = RuleSegmenter::segment(script, 2).beats;
        beats[0].texto_narracion = "quién cerró la puerta".into();
        assert!(restore_approved_narration(script, &mut beats).is_ok());
        assert_eq!(beats[0].texto_narracion, "¿Quién cerró la puerta?");
        beats[1].texto_narracion = "La guardiana nunca volvió.".into();
        assert!(restore_approved_narration(script, &mut beats).is_err());
    }
}
