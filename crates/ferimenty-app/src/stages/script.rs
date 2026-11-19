//! Etapa `script`: escritor <-> crítico (docs/14 §2, `generar_guion`). Score determinista contra el
//! umbral (se ignora el `aprobado` del LLM), mejor versión al agotar, evalúa lo ya escrito al
//! cancelar y siempre termina en `GUION_GENERADO` si hay al menos una versión.

use crate::core::{Ctx, Outcome};
use crate::llm::{
    Generation, ScriptDraft, critic_user, parse_critic, parse_script_draft, rewrite_user,
    system_prompt, writer_user,
};
use crate::tags;
use ferimenty_domain::logic::validate::script_approved;
use ferimenty_domain::{
    CancelToken, CriticFeedback, EventKind, FerimentyError, PipelineState, Project, ScriptMode,
    ScriptVersion, Stage,
};
use ferimenty_ports::{LlmRole, Thinking};
use serde_json::json;

pub(crate) async fn run(ctx: &Ctx, p: &mut Project) -> Result<Outcome, FerimentyError> {
    let thinking = match p.ajustes.modo_guion {
        ScriptMode::Fast => Thinking::Off,
        ScriptMode::Thinking => Thinking::Budget {
            max_tokens: ctx.inner.cfg.script_thinking_budget_tokens.filter(|n| *n > 0)
                .ok_or_else(|| FerimentyError::ToolMissing(
                    "El modo thinking requiere un perfil con modelo de razonamiento y presupuesto positivo en [llm].".into()
                ))?,
        },
    };
    let guard = ctx.inner.gate(tags::LLM).await?;
    let before = p.guion.versiones.len();
    let r = iterate(ctx, p, thinking).await;
    ctx.inner.unload_llm().await?;
    drop(guard);
    let had_new = p.guion.versiones.len() > before;
    let canceled = match r {
        Ok(c) => c,
        Err(FerimentyError::Cancelled) => true,
        Err(e) => {
            if had_new {
                let _ = ctx.inner.save(p).await;
            }
            return Err(e);
        }
    };
    if had_new {
        ctx.change_state(p, PipelineState::GuionGenerado).await?;
        ctx.inner.save(p).await?;
    }
    if canceled {
        return Ok(Outcome::canceled());
    }
    let last = p.guion.versiones.last();
    Ok(Outcome::done(json!({
        "version": last.map(|v| v.version),
        "score": last.and_then(|v| v.feedback.as_ref()).map(|f| f.score),
    })))
}

fn push_version(p: &mut Project, ctx: &Ctx, version: u32, draft: ScriptDraft) -> String {
    let text = draft.text;
    p.guion.versiones.push(ScriptVersion {
        version,
        texto: text.clone(),
        story_memory: draft.memory,
        feedback: None,
        creado_en: ctx.inner.d.clock.now(),
    });
    text
}

/// `Ok(true)` = cancelado.
async fn iterate(ctx: &Ctx, p: &mut Project, thinking: Thinking) -> Result<bool, FerimentyError> {
    let writer = Generation {
        thinking,
        ..Generation::fast(LlmRole::ScriptWriter, 4096, 0.8)
    };
    let critic = Generation {
        thinking,
        ..Generation::fast(LlmRole::Critic, 512, 0.2)
    };
    let style = crate::stages::scenes::tokens_for(&p.ajustes.estilo)?;
    let legacy = ctx.inner.d.llm.describe().adapter == "fake";
    let parse = |output: &str| parse_script_draft(output, &style, legacy);
    let max_iter = p.ajustes.max_iteraciones_guion.max(1);
    let umbral = p.ajustes.umbral_aprobacion_guion;
    let (sys_w, sys_c) = (system_prompt("escritor"), system_prompt("critico"));
    let mut version = p.guion.versiones.last().map_or(1, |v| v.version + 1);

    ctx.progress(
        Stage::Script,
        1,
        max_iter,
        "Generando primera versión del guion...",
        None,
    )
    .await;
    let draft = match ctx
        .ask(&ctx.cancel, writer, &sys_w, &writer_user(p), parse)
        .await
    {
        Ok(t) => t,
        Err(FerimentyError::Cancelled) => return Ok(true),
        Err(e) => return Err(e),
    };
    let mut texto = push_version(p, ctx, version, draft);
    let mut unevaluated = true;

    for i in 0..max_iter {
        ctx.progress(
            Stage::Script,
            i + 1,
            max_iter,
            format!(
                "Evaluando versión {version} con el crítico (intento {} de {max_iter})...",
                i + 1
            ),
            None,
        )
        .await;
        // Al cancelar se evalúa igualmente lo ya escrito (no se deja una versión sin score).
        let critic_cancel = if ctx.cancelled() {
            CancelToken::new()
        } else {
            ctx.cancel.clone()
        };
        let (score, comentarios) = match ctx
            .ask(
                &critic_cancel,
                critic,
                &sys_c,
                &critic_user(p, &texto),
                parse_critic,
            )
            .await
        {
            Ok(x) => x,
            Err(FerimentyError::Cancelled) => break,
            Err(e) => return Err(e),
        };
        let fb = CriticFeedback {
            score,
            comentarios,
            aprobado: script_approved(score, umbral),
        };
        if let Some(v) = p.guion.versiones.last_mut() {
            v.feedback = Some(fb.clone());
        }
        unevaluated = false;
        ctx.emit(EventKind::ScriptVersion {
            version,
            score: Some(score),
        })
        .await;
        if fb.aprobado {
            break;
        }
        if i == max_iter - 1 {
            let best = p
                .guion
                .versiones
                .iter()
                .filter_map(|v| v.feedback.as_ref().map(|f| (v.version, f.score)))
                .fold(
                    (version, score),
                    |acc, x| if x.1 >= acc.1 { x } else { acc },
                );
            ctx.warn(
                Stage::Script,
                "script_max_iterations",
                format!(
                    "Máximo de iteraciones sin llegar al umbral ({score} < {umbral}); la mejor fue la versión {} (score {})",
                    best.0, best.1
                ),
            )
            .await;
            break;
        }
        if ctx.cancelled() {
            break;
        }
        ctx.progress(
            Stage::Script,
            i + 2,
            max_iter,
            format!("Score {score} < umbral {umbral}: reescribiendo..."),
            None,
        )
        .await;
        let next = match ctx
            .ask(
                &ctx.cancel,
                writer,
                &sys_w,
                &rewrite_user(p, &texto, &fb),
                parse,
            )
            .await
        {
            Ok(next) => next,
            Err(FerimentyError::Cancelled) => break,
            Err(e) => return Err(e),
        };
        version += 1;
        texto = push_version(p, ctx, version, next);
        unevaluated = true;
    }
    if unevaluated {
        ctx.emit(EventKind::ScriptVersion {
            version,
            score: None,
        })
        .await;
    }
    Ok(ctx.cancelled())
}
