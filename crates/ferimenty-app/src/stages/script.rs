//! Etapa `script`: escritor <-> crítico por esfuerzo (contrato v8). El escritor entrega SOLO el texto;
//! el código lo valida (longitud, protagonista, gancho, cierre) antes de gastar al crítico; el
//! crítico puntúa con criterios discretos y el puntaje y los vetos los calcula el código. Al cerrar
//! el bucle, un extractor instruct lee el texto fijo de la mejor versión y escribe la memoria.
//! Siempre termina en `GUION_GENERADO` si hay al menos una versión.

use crate::core::{Ctx, Outcome};
use crate::llm::{Generation, parse_script};
use crate::script_prompts::{
    Editorial, critic_system, critic_user, editorial, parse_critic, rewrite_user,
    suggested_protagonist, unprovided_documentary_numbers, writer_system, writer_user,
};
use ferimenty_domain::logic::effort::{EffortPolicy, ThinkingPlan};
use ferimenty_domain::logic::rubric::script_approved_strict;
use ferimenty_domain::logic::script_checks::{ScriptFindings, story_words_band};
use ferimenty_domain::{
    CancelToken, CriticFeedback, EventKind, FerimentyError, PipelineState, Project, ScriptVersion,
    Stage,
};
use ferimenty_ports::{LlmRole, Thinking};
use serde_json::json;
use std::time::{Duration, Instant};

fn resolve_thinking(
    plan: ThinkingPlan,
    profile_budget: Option<u32>,
) -> Result<Thinking, FerimentyError> {
    let missing = || {
        FerimentyError::ToolMissing(
            "Este esfuerzo del guion requiere un perfil con modelo de razonamiento y presupuesto positivo en [llm].".into(),
        )
    };
    let profile = profile_budget.filter(|n| *n > 0);
    match plan {
        ThinkingPlan::Off => Ok(Thinking::Off),
        ThinkingPlan::Profile => profile
            .map(|max_tokens| Thinking::Budget { max_tokens })
            .ok_or_else(missing),
        ThinkingPlan::Fixed(max_tokens) => profile
            .map(|_| Thinking::Budget { max_tokens })
            .ok_or_else(missing),
    }
}

pub(crate) async fn run(ctx: &Ctx, p: &mut Project) -> Result<Outcome, FerimentyError> {
    let policy = EffortPolicy::for_settings(&p.ajustes);
    let budget = ctx.inner.cfg.script_thinking_budget_tokens;
    let writer_thinking = resolve_thinking(policy.writer_thinking, budget)?;
    let critic_thinking = resolve_thinking(policy.critic_thinking, budget)?;
    let guard = ctx.inner.gate(crate::tags::LLM).await?;
    let before = p.guion.versiones.len();
    let r = iterate(ctx, p, &policy, writer_thinking, critic_thinking).await;
    let mut best = None;
    let mut canceled = false;
    let mut failure = None;
    match r {
        Ok((c, b)) => {
            canceled = c;
            best = b;
        }
        Err(FerimentyError::Cancelled) => canceled = true,
        Err(e) => failure = Some(e),
    }
    // Extractor de memoria sobre el texto fijo de la mejor versión (mismo turno del LLM). Un fallo
    // no tumba la historia: se avisa y el flujo sigue.
    if !canceled
        && failure.is_none()
        && let Some(version) = best
    {
        ctx.progress(
            Stage::Script,
            1,
            1,
            format!("Extrayendo la memoria de la versión {version}..."),
            None,
        )
        .await;
        match ctx
            .inner
            .extract_into(&ctx.cancel, Some(&ctx.job_id), p, version)
            .await
        {
            Ok(()) => {}
            Err(FerimentyError::Cancelled) => canceled = true,
            Err(e) => {
                ctx.warn(
                    Stage::Script,
                    "memory_fallback",
                    format!(
                        "No se pudo extraer la memoria del guion; la historia se conserva sin ella: {e}"
                    ),
                )
                .await;
            }
        }
    }
    let _ = ctx.inner.unload_llm().await;
    drop(guard);
    let had_new = p.guion.versiones.len() > before;
    if let Some(e) = failure {
        if had_new {
            let _ = ctx.inner.save(p).await;
        }
        return Err(e);
    }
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
        "best_version": best,
        "score": last.and_then(|v| v.feedback.as_ref()).map(|f| f.score),
        "effort": policy.effort,
        "story_depth": p.ajustes.profundidad_historia,
        "memory": best.and_then(|b| p.guion.versiones.iter().find(|v| v.version == b))
            .is_some_and(|v| v.continuity.is_some()),
    })))
}

fn push_version(p: &mut Project, ctx: &Ctx, version: u32, text: String) {
    p.guion.versiones.push(ScriptVersion {
        version,
        texto: text,
        story_memory: None,
        continuity: None,
        feedback: None,
        creado_en: ctx.inner.d.clock.now(),
    });
}

struct Record {
    version: u32,
    errors: usize,
    score: Option<f32>,
}

/// Mejor versión: menos errores, mayor puntaje, más reciente. Una versión sin evaluar vale -1.
fn best_version(records: &[Record]) -> Option<u32> {
    records
        .iter()
        .min_by(|a, b| {
            a.errors
                .cmp(&b.errors)
                .then(
                    b.score
                        .unwrap_or(-1.0)
                        .partial_cmp(&a.score.unwrap_or(-1.0))
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
                .then(b.version.cmp(&a.version))
        })
        .map(|r| r.version)
}

async fn emit_findings(ctx: &Ctx, findings: &ScriptFindings) {
    for f in findings.errors.iter().chain(&findings.warnings) {
        ctx.warn(Stage::Script, &f.code, f.message.clone()).await;
    }
}

/// `Ok((cancelado, mejor_versión))`.
async fn iterate(
    ctx: &Ctx,
    p: &mut Project,
    policy: &EffortPolicy,
    writer_thinking: Thinking,
    critic_thinking: Thinking,
) -> Result<(bool, Option<u32>), FerimentyError> {
    let writer = Generation {
        thinking: writer_thinking,
        ..Generation::fast(LlmRole::ScriptWriter, 4096, 0.8)
    };
    let critic = Generation {
        thinking: critic_thinking,
        ..Generation::fast(LlmRole::Critic, 600, 0.2)
    };
    let max_iter = p.ajustes.max_iteraciones_guion.max(1);
    let umbral = p.ajustes.umbral_aprobacion_guion;
    let purpose = editorial(&p.prompt_inicial);
    let (sys_w, sys_c) = (writer_system(policy, p), critic_system(policy, purpose));
    let suggested = suggested_protagonist(&p.prompt_inicial);
    let band = story_words_band(p.duracion_objetivo_seg, p.ajustes.profundidad_historia);
    let budget = ctx
        .inner
        .cfg
        .script_time_budget
        .unwrap_or_else(|| Duration::from_secs(policy.time_budget_s));
    let started = Instant::now();
    let mut version = p.guion.versiones.last().map_or(1, |v| v.version + 1);
    let mut records: Vec<Record> = Vec::new();
    let mut texto = String::new();
    let mut findings = ScriptFindings::default();
    let mut feedback: Option<CriticFeedback> = None;

    for round in 1..=max_iter {
        ctx.progress(
            Stage::Script,
            round,
            max_iter,
            if round == 1 {
                format!(
                    "Escribiendo la primera versión del guion (esfuerzo {:?})...",
                    policy.effort
                )
            } else {
                format!("Reescribiendo el guion (ronda {round} de {max_iter})...")
            },
            None,
        )
        .await;
        let user = if round == 1 {
            writer_user(p)
        } else {
            rewrite_user(
                p,
                &texto,
                &findings,
                feedback.as_ref(),
                policy.hook_warning_rewrites,
            )
        };
        let next = match ctx
            .ask(&ctx.cancel, writer, &sys_w, &user, parse_script)
            .await
        {
            Ok(t) => t,
            Err(FerimentyError::Cancelled) => return Ok((true, best_version(&records))),
            Err(e) => return Err(e),
        };
        if round > 1 {
            version += 1;
        }
        texto = next;
        push_version(p, ctx, version, texto.clone());
        findings =
            crate::dialogue::check_script(&texto, band, suggested.as_deref(), &p.ajustes.idioma);
        if purpose != Editorial::Story {
            findings
                .errors
                .retain(|f| f.code != "sin_protagonista_nombrado");
        }
        if p.ajustes.modo_voz == Some(ferimenty_domain::VoiceMode::Narrator)
            && crate::dialogue::has_voice_marks(&texto)
        {
            findings.errors.push(ferimenty_domain::logic::script_checks::Finding {
                code: "voice_marks_in_narrator_mode".into(),
                message: "El proyecto pide un narrador y el guion trae marcas de voz [voz …: NOMBRE]. Reescríbelo como una sola voz en off, sin marcas: si los personajes hablan, el narrador cuenta lo que dicen.".into(),
            });
        }
        if purpose == Editorial::Documentary {
            let numbers = unprovided_documentary_numbers(&p.prompt_inicial, &texto);
            if !numbers.is_empty() {
                findings.errors.push(ferimenty_domain::logic::script_checks::Finding {
                    code: "documentary_numbers_without_source".into(),
                    message: format!("Quita estas cifras o fechas ausentes de la idea original: {}. Explica los hechos con contexto cualitativo y conserva solo los datos aportados.", numbers.join(", ")),
                });
            }
        }
        emit_findings(ctx, &findings).await;
        let over_budget = started.elapsed() >= budget;
        let can_rewrite = round < max_iter && !over_budget && !ctx.cancelled();
        let wants_rewrite = !findings.errors.is_empty()
            || (policy.hook_warning_rewrites && findings.has_code("script_hook_weak"));
        if wants_rewrite && can_rewrite {
            // Pre-gate: se reescribe sin gastar al crítico (la ronda cuenta contra el máximo).
            records.push(Record {
                version,
                errors: findings.errors.len(),
                score: None,
            });
            ctx.emit(EventKind::ScriptVersion {
                version,
                score: None,
            })
            .await;
            feedback = None;
            continue;
        }

        ctx.progress(
            Stage::Script,
            round,
            max_iter,
            format!(
                "Evaluando la versión {version} con el crítico (ronda {round} de {max_iter})..."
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
        let reply = match ctx
            .ask(
                &critic_cancel,
                critic,
                &sys_c,
                &critic_user(p, &texto, &findings),
                parse_critic,
            )
            .await
        {
            Ok(r) => r,
            Err(FerimentyError::Cancelled) => {
                records.push(Record {
                    version,
                    errors: findings.errors.len(),
                    score: None,
                });
                return Ok((true, best_version(&records)));
            }
            Err(e) => return Err(e),
        };
        let blocking = findings.errors.len();
        let approved = script_approved_strict(reply.score, umbral, blocking, reply.veto.as_deref());
        let mut comentarios = reply.comentarios.clone();
        if let Some(veto) = &reply.veto {
            comentarios.push_str(&format!("\nVETO: {veto}."));
        }
        let lines = findings.as_prompt_lines(false);
        if !lines.is_empty() {
            comentarios.push_str(&format!("\nHALLAZGOS DEL PROGRAMA:\n{}", lines.join("\n")));
        }
        let fb = CriticFeedback {
            score: reply.score,
            comentarios: comentarios.trim().to_string(),
            aprobado: approved,
        };
        if let Some(v) = p.guion.versiones.last_mut() {
            v.feedback = Some(fb.clone());
        }
        records.push(Record {
            version,
            errors: blocking,
            score: Some(reply.score),
        });
        ctx.emit(EventKind::ScriptVersion {
            version,
            score: Some(reply.score),
        })
        .await;
        if approved {
            return Ok((ctx.cancelled(), Some(version)));
        }
        if round == max_iter || over_budget {
            let best = best_version(&records).unwrap_or(version);
            let code = if over_budget && round < max_iter {
                "script_time_budget"
            } else {
                "script_max_iterations"
            };
            ctx.warn(
                Stage::Script,
                code,
                format!(
                    "{} sin llegar al umbral ({} < {umbral}); la mejor fue la versión {best}",
                    if code == "script_time_budget" {
                        "Presupuesto de tiempo del guion agotado"
                    } else {
                        "Máximo de rondas"
                    },
                    reply.score
                ),
            )
            .await;
            return Ok((ctx.cancelled(), Some(best)));
        }
        if ctx.cancelled() {
            return Ok((true, best_version(&records)));
        }
        ctx.progress(
            Stage::Script,
            round + 1,
            max_iter,
            format!(
                "Puntaje {} < umbral {umbral}: reescribiendo...",
                reply.score
            ),
            None,
        )
        .await;
        feedback = Some(fb);
    }
    Ok((ctx.cancelled(), best_version(&records)))
}
