//! Etapa `segment`: el LLM propone beats + personajes, el código valida (de `nodos_objetivo - 2` al tope,
//! cobertura) y `RuleSegmenter` es el respaldo (docs/14 §2).

use crate::core::{Ctx, Outcome};
use crate::llm::{Generation, parse_segmentation, segmenter_user, system_prompt};
use crate::segmenter::RuleSegmenter;
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::timeline::allocate_beat_id;
use ferimenty_domain::{FerimentyError, PipelineState, Project, Stage};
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
    let nodos = p.ajustes.nodos_objetivo;
    ctx.progress(Stage::Segment, 1, 1, "Generando nodos de acción...", None)
        .await;

    let guard = inner.gate(tags::LLM).await?;
    let sys = system_prompt("segmentador");
    let user = segmenter_user(p, &script);
    let approved_cast = p
        .guion
        .approved_version()
        .and_then(|version| version.story_memory.as_ref())
        .map_or(&[][..], |memory| memory.cast.as_slice());
    let r = ctx
        .ask(
            &ctx.cancel,
            Generation::fast(LlmRole::Segmenter, 6144, 0.3),
            &sys,
            &user,
            |c| parse_segmentation(c, nodos, &script, approved_cast),
        )
        .await;
    inner.unload_llm().await?;
    drop(guard);

    let (proposal, used_rules) = match r {
        Ok(x) => (x, false),
        Err(FerimentyError::Cancelled) => return Ok(Outcome::canceled()),
        Err(FerimentyError::LlmOutput(msg)) => {
            ctx.warn(
                Stage::Segment,
                "segmenter_fallback",
                format!("el LLM no produjo una segmentación válida ({msg}); se usa RuleSegmenter"),
            )
            .await;
            (RuleSegmenter::segment(&script, nodos as usize), true)
        }
        Err(e) => return Err(e),
    };

    p.personajes = proposal.personajes;
    p.beats.clear();
    for mut b in proposal.beats {
        b.id = allocate_beat_id(p);
        p.beats.push(b);
    }
    ctx.change_state(p, PipelineState::Segmentado).await?;
    inner.save(p).await?;
    Ok(Outcome::done(
        json!({ "beats": p.beats.len(), "planned_images": p.planned_image_count(), "image_cap": nodos, "rule_segmenter": used_rules }),
    ))
}
