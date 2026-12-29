//! Etapa `voice`: un WAV por beat (TTS + alineación), cancelación ENTRE beats guardando lo hecho,
//! silencio de 1.5 s si no hay texto (docs/14 §2, `generar_audio`).

use crate::core::{Ctx, Outcome};
use crate::tags;
use ferimenty_domain::logic::hash::{audio_input_hash, audio_is_stale, sha256_hex};
use ferimenty_domain::logic::timeline::{duration_mismatch_warning, total_real_duration_seg};
use ferimenty_domain::{AudioArtifact, BeatId, FerimentyError, PipelineState, Project, Stage};
use ferimenty_ports::SpeechRequest;
use serde_json::json;

const SILENCE_SECONDS: f32 = 1.5;

pub(crate) async fn run(
    ctx: &Ctx,
    p: &mut Project,
    only: Option<BeatId>,
) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    let tts_version = inner.d.tts.version();
    let idxs: Vec<usize> = match &only {
        Some(b) => vec![
            p.beats
                .iter()
                .position(|x| &x.id == b)
                .ok_or_else(|| FerimentyError::NotFound(format!("beat {b}")))?,
        ],
        None => (0..p.beats.len()).collect(),
    };
    let total = idxs.len() as u32;
    let guard = inner.gate(tags::TTS).await?;
    let mut canceled = false;
    let mut made = 0u32;
    for (k, &i) in idxs.iter().enumerate() {
        // Entre beats: lo ya hecho queda guardado; el estado no avanza.
        if ctx.cancelled() {
            canceled = true;
            break;
        }
        let beat = p.beats[i].clone();
        ctx.progress(
            Stage::Voice,
            k as u32 + 1,
            total,
            format!(
                "Sintetizando voz del beat {} ({} de {total})",
                beat.id,
                k + 1
            ),
            Some(&beat.id),
        )
        .await;
        let rel = format!("audio/{}.wav", beat.id);
        if only.is_none()
            && beat.audio.is_some()
            && !audio_is_stale(&beat, &p.ajustes, &tts_version)
            && inner.d.artifacts.exists(&p.id, &rel).await
        {
            continue; // ya hecho (reanudación tras cancelar)
        }
        let wav = inner.path(&p.id, &rel).await?;
        let text = beat.texto_narracion.trim().to_string();
        let (duration, words) = if text.is_empty() {
            inner.d.assembler.silence(&wav, SILENCE_SECONDS).await?;
            ctx.warn(
                Stage::Voice,
                "silent_beat",
                format!(
                    "beat {} sin texto narrado: silencio de {SILENCE_SECONDS} s",
                    beat.id
                ),
            )
            .await;
            (SILENCE_SECONDS, Vec::new())
        } else {
            let r = inner
                .d
                .tts
                .synthesize(
                    SpeechRequest {
                        text: text.clone(),
                        voice: beat.voz.clone().unwrap_or_else(|| p.ajustes.voz.clone()),
                        language: p.ajustes.idioma.clone(),
                        out_wav: wav.clone(),
                    },
                    &ctx.cancel,
                )
                .await?;
            let words = inner
                .d
                .aligner
                .align(&wav, &text, &p.ajustes.idioma, r.duration_s)
                .await?;
            (r.duration_s, words)
        };
        let bytes = tokio::fs::read(&wav)
            .await
            .map_err(|e| FerimentyError::Internal(format!("leer {}: {e}", wav.display())))?;
        p.beats[i].audio = Some(AudioArtifact {
            ruta: rel,
            duracion_real_seg: duration,
            sha256: sha256_hex(&bytes),
            input_hash: audio_input_hash(&beat, &p.ajustes, &tts_version),
            palabras: words,
        });
        inner.save(p).await?;
        made += 1;
    }
    // El modelo de voz sale de la memoria ANTES de soltar el turno: el siguiente recurso pesado
    // (Chromium o el LLM) nunca coincide con él (contrato v14). Un fallo avisa, no tumba la etapa.
    if let Err(e) = inner.d.tts.unload().await {
        ctx.warn(
            Stage::Voice,
            "tts_unload_failed",
            format!("no se pudo descargar el modelo de voz: {e}"),
        )
        .await;
    }
    drop(guard);
    if canceled {
        return Ok(Outcome::canceled());
    }
    if only.is_none() {
        if let Some(w) = duration_mismatch_warning(
            total_real_duration_seg(&p.beats) / p.ajustes.video_pace(),
            p.duracion_objetivo_seg,
        ) {
            ctx.warn(Stage::Voice, "duration_mismatch", w).await;
        }
        ctx.change_state(p, PipelineState::AudioListo).await?;
        if crate::edit_svc::scenes_ready(p) {
            ctx.change_state(p, PipelineState::ImagenesListas).await?;
        }
        inner.save(p).await?;
    }
    Ok(Outcome::done(
        json!({ "beats": total, "synthesized": made }),
    ))
}
