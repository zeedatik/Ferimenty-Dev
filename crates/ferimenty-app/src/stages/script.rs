//! Etapa `script`: escritor <-> crítico por esfuerzo (contrato v8). El escritor entrega SOLO el texto;
//! el código lo valida (longitud, protagonista, gancho, cierre) antes de gastar al crítico; el
//! crítico puntúa con criterios discretos y el puntaje y los vetos los calcula el código. Al cerrar
//! el bucle, un extractor instruct lee el texto fijo de la mejor versión y escribe la memoria.
//! Siempre termina en `GUION_GENERADO` si hay al menos una versión.

use crate::core::{Ctx, Outcome};
use crate::llm::{Generation, parse_script, script_floor_words};
use crate::script_prompts::{
    Editorial, brief_critic_system, critic_system, critic_user, editorial, must_match_idea,
    parse_critic, rewrite_user, suggested_protagonist, unprovided_documentary_numbers,
    writer_system, writer_user,
};
use ferimenty_domain::logic::effort::{EffortPolicy, ThinkingPlan};
use ferimenty_domain::logic::idea_fidelity::{check_idea, faithful_fallback, prune_inventions};
use ferimenty_domain::logic::llm_text::strip_sound_annotations;
use ferimenty_domain::logic::rubric::script_approved_strict;
use ferimenty_domain::logic::script_checks::{ScriptFindings, project_words_band, trim_to_band};
use ferimenty_domain::logic::timeline::count_words;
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
    // Red de seguridad antes de extraer la memoria, para que se lea el texto que se va a narrar.
    if failure.is_none() {
        best = fit_length(ctx, p, before, best).await;
        if !canceled && must_match_idea(p) {
            let writer = Generation {
                thinking: writer_thinking,
                ..Generation::fast(LlmRole::ScriptWriter, 4096, 0.3)
            };
            let system = writer_system(&policy, p);
            best = keep_to_idea(ctx, p, writer, &system, before, best).await;
        }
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

/// Si el modelo local insistió en pasar el límite duro, añade una versión recortada a frases
/// completas (la larga se conserva) y la devuelve como mejor. Solo toca versiones escritas en esta
/// ejecución: el texto de la persona o de una IA externa nunca se recorta.
async fn fit_length(ctx: &Ctx, p: &mut Project, before: usize, best: Option<u32>) -> Option<u32> {
    let band = project_words_band(p);
    let chosen = p.guion.versiones[before..]
        .iter()
        .find(|v| Some(v.version) == best)?;
    let words = count_words(&strip_sound_annotations(&chosen.texto));
    if words <= band.hard_max as usize {
        return best;
    }
    // Con varias voces, quitar frases podría cambiar quién dice qué.
    let trimmed = (!crate::dialogue::has_voice_marks(&chosen.texto))
        .then(|| trim_to_band(&chosen.texto, &p.prompt_inicial, band))
        .flatten();
    let approved = chosen.feedback.as_ref().is_some_and(|f| f.aprobado);
    let Some(text) = trimmed else {
        ctx.warn(
            Stage::Script,
            "script_over_length",
            format!(
                "El guion tiene {words} palabras (se pedían {}–{}) y no se pudo recortar sin dañarlo: el video durará más de lo pedido. Acórtalo antes de aprobarlo.",
                band.min, band.max
            ),
        )
        .await;
        return best;
    };
    let kept = count_words(&text);
    let original = best?;
    let version = p.guion.versiones.last().map_or(1, |v| v.version + 1);
    push_version(p, ctx, version, text);
    let note = format!(
        "El modelo escribió {words} palabras (se pedían {}–{}). El programa conservó frases completas ({kept} palabras) en la versión {version}; la versión {original} queda sin cambios.",
        band.min, band.max
    );
    rank_derived(p, &note, approved);
    ctx.warn(Stage::Script, "script_trimmed", note).await;
    ctx.emit(EventKind::ScriptVersion {
        version,
        score: None,
    })
    .await;
    Some(version)
}

/// Si un guion muy breve omite o inventa algo, un único reintento que dice qué; si vuelve a fallar,
/// la propia idea como frase. Nunca bloquea: un error del modelo lleva al mismo respaldo.
async fn keep_to_idea(
    ctx: &Ctx,
    p: &mut Project,
    writer: Generation,
    system: &str,
    before: usize,
    best: Option<u32>,
) -> Option<u32> {
    let chosen = p.guion.versiones[before..]
        .iter()
        .find(|v| Some(v.version) == best)?;
    let text = chosen.texto.clone();
    let approved = chosen.feedback.as_ref().is_some_and(|f| f.aprobado);
    let band = project_words_band(p);
    // Tras quitar frases el guion tiene que seguir cubriendo la duración pedida.
    let shortest = band.hard_min as usize;
    let pruned = prune_inventions(&p.prompt_inicial, &text, shortest);
    let gap = check_idea(&p.prompt_inicial, pruned.as_deref().unwrap_or(&text));
    if gap.is_empty() {
        // Caso normal: nada que quitar, o bastó quitar frases; sin otra llamada al modelo.
        let Some(next) = pruned else { return best };
        let note = "Se quitaron frases con cosas que la idea no dice.";
        return Some(derive(ctx, p, next, note, approved).await);
    }
    let mut problems = String::new();
    if !gap.missing.is_empty() {
        problems.push_str(&format!("- falta: {}\n", gap.missing.join(", ")));
    }
    if !gap.added.is_empty() {
        problems.push_str(&format!(
            "- sobra, no está en la idea: {}\n",
            gap.added.join(", ")
        ));
    }
    ctx.warn(
        Stage::Script,
        "script_fidelity_retry",
        format!("El guion no cuenta exactamente la idea; se pide una vez más.\n{problems}"),
    )
    .await;
    let user = format!(
        "{}\nGUION ANTERIOR:\n{text}\n\nCOMPARADO CON LA IDEA:\n{problems}Escribe de nuevo contando exactamente la idea, en 1 a 3 frases completas. Entrega solo el texto narrado.",
        writer_user(p)
    );
    let floor = script_floor_words(true);
    let retried = ctx
        .ask(&ctx.cancel, writer, system, &user, |c: &str| {
            parse_script(c, floor)
        })
        .await;
    if matches!(retried, Err(FerimentyError::Cancelled)) {
        return best;
    }
    let retried = retried
        .ok()
        .map(|t| trim_to_band(&t, &p.prompt_inicial, band).unwrap_or(t))
        .map(|t| prune_inventions(&p.prompt_inicial, &t, shortest).unwrap_or(t))
        .filter(|t| {
            check_idea(&p.prompt_inicial, t).is_empty()
                && count_words(&strip_sound_annotations(t)) <= band.hard_max as usize
        });
    let (next, note) = match retried {
        Some(next) => (next, "Segundo intento, fiel a la idea."),
        None => (
            faithful_fallback(&p.prompt_inicial, &text, band.max as usize),
            "El modelo no respetó la idea: se usa tu propia idea como guion, con lo que era válido.",
        ),
    };
    Some(derive(ctx, p, next, note, approved).await)
}

/// Añade la versión corregida por el programa y la anuncia.
async fn derive(ctx: &Ctx, p: &mut Project, text: String, note: &str, approved: bool) -> u32 {
    let version = p.guion.versiones.last().map_or(1, |v| v.version + 1);
    push_version(p, ctx, version, text);
    rank_derived(p, note, approved);
    ctx.warn(Stage::Script, "script_fidelity", note.to_string())
        .await;
    ctx.emit(EventKind::ScriptVersion {
        version,
        score: None,
    })
    .await;
    version
}

/// La versión que el programa deriva de otra debe ser la elegida al aprobar: toma el puntaje más
/// alto (los empates los gana la más reciente) y no queda menos aprobada que su origen. Sin ninguna
/// versión puntuada no hace falta: se aprueba la última.
fn rank_derived(p: &mut Project, note: &str, approved: bool) {
    let top = p
        .guion
        .versiones
        .iter()
        .filter_map(|v| v.feedback.as_ref().map(|f| f.score))
        .reduce(f32::max);
    if let (Some(score), Some(v)) = (top, p.guion.versiones.last_mut()) {
        v.feedback = Some(CriticFeedback {
            score,
            comentarios: note.to_string(),
            aprobado: approved,
        });
    }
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
    let band = project_words_band(p);
    let sys_w = writer_system(policy, p);
    let sys_c = if band.brief {
        brief_critic_system()
    } else {
        critic_system(policy, purpose)
    };
    let floor = script_floor_words(band.brief);
    let suggested = suggested_protagonist(&p.prompt_inicial);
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
            .ask(&ctx.cancel, writer, &sys_w, &user, |c: &str| {
                parse_script(c, floor)
            })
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
