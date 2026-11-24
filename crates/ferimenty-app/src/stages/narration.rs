//! Reescritura de la narración de UN beat con el LLM (contrato v9, «rehacer escena completa»).
//! Es el primer paso opcional de `Plan::Redo`: usa el rol `Segmenter` (modelo instruct) porque trabaja
//! sobre el texto de un momento clave, no sobre el guion. El resultado se valida en código y los
//! hallazgos son avisos: la edición del usuario nunca se bloquea por un validador.

use crate::core::{Ctx, Outcome};
use crate::llm::{Generation, system_prompt};
use crate::tags;
use ferimenty_domain::logic::llm_text::{extract_json, strip_sound_annotations};
use ferimenty_domain::logic::timeline::{count_words, estimate_duration_seg};
use ferimenty_domain::{BeatId, EventKind, FerimentyError, Project, Stage};
use ferimenty_ports::LlmRole;
use serde_json::json;

/// Marca con la que arranca la entrada del reescritor (el LLM simulado la reconoce).
pub(crate) const REWRITE_MARK: &str = "REESCRITURA DE UN MOMENTO CLAVE";

fn user_input(p: &Project, i: usize) -> String {
    let beat = &p.beats[i];
    let neighbour = |idx: Option<usize>| {
        idx.and_then(|k| p.beats.get(k))
            .map_or(String::new(), |b| b.texto_narracion.clone())
    };
    let words = count_words(&beat.texto_narracion);
    let cast: Vec<&str> = beat
        .personajes_presentes
        .iter()
        .map(String::as_str)
        .collect();
    format!(
        "{REWRITE_MARK}\nnarración actual: {}\nconcepto: {}\nanterior: {}\nsiguiente: {}\nreparto: {}\nlargo: entre {} y {} palabras\n",
        json!(beat.texto_narracion),
        json!(beat.concepto),
        json!(neighbour(i.checked_sub(1))),
        json!(neighbour(Some(i + 1))),
        cast.join(", "),
        (words * 4 / 5).max(1),
        (words * 6 / 5).max(2),
    )
}

pub(crate) async fn rewrite(
    ctx: &Ctx,
    p: &mut Project,
    beat: &BeatId,
) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    let i = p
        .beats
        .iter()
        .position(|b| &b.id == beat)
        .ok_or_else(|| FerimentyError::NotFound(format!("beat {beat}")))?;
    ctx.progress(
        Stage::Scenes,
        1,
        1,
        format!("escena {beat}: reescribiendo la narración con el LLM"),
        Some(beat),
    )
    .await;
    let guard = inner.gate(tags::LLM).await?;
    let system = system_prompt("reescritor_beat");
    let user = user_input(p, i);
    let asked = ctx
        .ask(
            &ctx.cancel,
            Generation::fast(LlmRole::Segmenter, 400, 0.6),
            &system,
            &user,
            |content| {
                let v = extract_json(content, "reescritor").map_err(|e| e.to_string())?;
                let text = strip_sound_annotations(v["texto_narracion"].as_str().unwrap_or(""));
                if text.trim().is_empty() {
                    Err("falta \"texto_narracion\" o está vacío".to_string())
                } else {
                    Ok(text)
                }
            },
        )
        .await;
    // La descarga se confirma antes de soltar la puerta (igual que la etapa de escenas).
    let unloaded = inner.unload_llm().await;
    drop(guard);
    let text = match asked {
        Err(FerimentyError::Cancelled) => return Ok(Outcome::canceled()),
        other => other?,
    };
    unloaded?;
    let before = count_words(&p.beats[i].texto_narracion);
    let after = count_words(&text);
    if before > 0 && (after * 2 < before || after > before * 2) {
        ctx.warn(
            Stage::Scenes,
            "narration_length_changed",
            format!("La narración nueva de {beat} tiene {after} palabras (antes {before})."),
        )
        .await;
    }
    let b = &mut p.beats[i];
    b.duracion_estimada_seg = estimate_duration_seg(&text);
    b.texto_narracion = text;
    // Con otra narración los cortes por palabra del segundo plano ya no valen.
    b.visual_split = None;
    inner.save(p).await?;
    ctx.emit(EventKind::SceneEdited {
        beat_id: beat.clone(),
        action: "narracion".into(),
    })
    .await;
    Ok(Outcome::done(json!({"narration_words": after})))
}
