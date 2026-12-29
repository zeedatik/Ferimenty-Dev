//! Ejecutor de etapas: cada etapa corre dentro de un job (uno por proyecto), toma la puerta del
//! recurso pesado que necesita, guarda lo hecho beat a beat y solo avanza el estado al terminar.

pub(crate) mod assemble;
pub(crate) mod narration;
mod scene_backdrop;
mod scene_check;
mod scene_drawing;
mod scene_drawing_shapes;
mod scene_ensemble;
pub(crate) mod scene_look;
mod scene_mechanism;
mod scene_motifs;
mod scene_staging;
pub(crate) mod scenes;
pub(crate) mod script;
pub(crate) mod segment;
mod story_state;
mod subject_llm;
pub(crate) mod voice;

use crate::core::{Ctx, Inner, Outcome, Plan};
use ferimenty_domain::logic::state;
use ferimenty_domain::{
    BeatId, EventKind, FerimentyError, JobId, JobStatus, PipelineState, Project, Stage,
    ValidationIssue, ValidationReport,
};
use ferimenty_ports::RegenMode;
use serde_json::{Value, json};

pub(crate) fn issue(
    code: &str,
    path: &str,
    message: impl Into<String>,
    hint: Option<&str>,
) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message: message.into(),
        hint: hint.map(str::to_string),
        fix: None,
    }
}

pub(crate) fn image_budget_issue(max: u32) -> ValidationIssue {
    issue(
        "image_budget",
        "/ajustes/nodos_objetivo",
        format!("el proyecto tiene un máximo de {max} imágenes"),
        Some("aumenta el tope de imágenes o libera una plaza antes de añadir otro beat"),
    )
}

pub(crate) fn validation(errors: Vec<ValidationIssue>) -> FerimentyError {
    FerimentyError::Validation(ValidationReport {
        ok: false,
        errors,
        warnings: Vec::new(),
        metrics: Value::Null,
        auto_fixes: Vec::new(),
    })
}

pub(crate) async fn run_plan(ctx: &Ctx, plan: Plan) -> Result<Outcome, FerimentyError> {
    let mut p = ctx.inner.load(&ctx.pid).await?;
    match plan {
        Plan::Stage(s) => exec_stage(ctx, &mut p, s).await,
        Plan::All { force_approve } => run_all(ctx, &mut p, force_approve).await,
        Plan::Export(options) => {
            let stage = Stage::Assemble;
            ctx.set_stage(stage);
            ctx.emit(EventKind::StageStarted { stage }).await;
            if ctx.require_3d && !crate::montage_svc::has_montage(&ctx.inner, &p.id).await {
                crate::scene3d::materialize(&ctx.inner, &mut p).await?;
            }
            let out = assemble::export(ctx, &p, options).await?;
            if !out.canceled {
                ctx.emit(EventKind::StageCompleted { stage }).await;
            }
            Ok(out)
        }
        Plan::Scene { beat, mode } => {
            ctx.set_stage(Stage::Scenes);
            ctx.emit(EventKind::StageStarted {
                stage: Stage::Scenes,
            })
            .await;
            let out = scenes::run(ctx, &mut p, Some((beat, mode)), None).await?;
            if !out.canceled {
                ctx.emit(EventKind::StageCompleted {
                    stage: Stage::Scenes,
                })
                .await;
            }
            Ok(out)
        }
        Plan::Redo {
            beat,
            rewrite_narration,
            image,
            voice,
            reason,
        } => redo(ctx, &mut p, beat, rewrite_narration, image, voice, reason).await,
        Plan::Memory { version } => {
            ctx.set_stage(Stage::Script);
            let out = crate::memory::run_refresh(ctx, &mut p, version).await?;
            Ok(out)
        }
        Plan::Voice { beat } => {
            ctx.set_stage(Stage::Voice);
            ctx.emit(EventKind::StageStarted {
                stage: Stage::Voice,
            })
            .await;
            let out = voice::run(ctx, &mut p, Some(beat)).await?;
            if !out.canceled {
                ctx.emit(EventKind::StageCompleted {
                    stage: Stage::Voice,
                })
                .await;
            }
            Ok(out)
        }
    }
}

/// Rehace partes de una sola escena (contrato v9): narración (LLM), dirección e imagen, y voz. Las
/// demás escenas no se tocan: cada paso trabaja sobre el beat indicado y guarda al terminar.
async fn redo(
    ctx: &Ctx,
    p: &mut Project,
    beat: BeatId,
    rewrite_narration: bool,
    image: Option<RegenMode>,
    voice: bool,
    reason: &'static str,
) -> Result<Outcome, FerimentyError> {
    let mut result = json!({"beat_id": beat, "steps": []});
    let mut done = |step: &str, r: Value| {
        result["steps"]
            .as_array_mut()
            .expect("arreglo")
            .push(json!(step));
        result[step] = r;
    };
    if rewrite_narration {
        ctx.set_stage(Stage::Scenes);
        ctx.emit(EventKind::StageStarted {
            stage: Stage::Scenes,
        })
        .await;
        let out = narration::rewrite(ctx, p, &beat).await?;
        if out.canceled {
            return Ok(out);
        }
        done("narration", out.result);
    }
    if let Some(mode) = image {
        ctx.set_stage(Stage::Scenes);
        ctx.emit(EventKind::StageStarted {
            stage: Stage::Scenes,
        })
        .await;
        let out = scenes::run(ctx, p, Some((beat.clone(), mode)), Some(reason)).await?;
        if out.canceled {
            return Ok(out);
        }
        ctx.emit(EventKind::StageCompleted {
            stage: Stage::Scenes,
        })
        .await;
        done("image", out.result);
    }
    if voice {
        ctx.set_stage(Stage::Voice);
        ctx.emit(EventKind::StageStarted {
            stage: Stage::Voice,
        })
        .await;
        let out = voice::run(ctx, p, Some(beat.clone())).await?;
        if out.canceled {
            return Ok(out);
        }
        ctx.emit(EventKind::StageCompleted {
            stage: Stage::Voice,
        })
        .await;
        done("voice", out.result);
    }
    Ok(Outcome::done(result))
}

async fn exec_stage(ctx: &Ctx, p: &mut Project, stage: Stage) -> Result<Outcome, FerimentyError> {
    let montage =
        stage == Stage::Assemble && crate::montage_svc::has_montage(&ctx.inner, &p.id).await;
    if !montage && ctx.require_3d && matches!(stage, Stage::Scenes | Stage::Assemble) {
        // Las imágenes del editor salen del 3D: un proyecto 3D nunca pide dibujos 2D al modelo.
        if stage == Stage::Scenes && crate::scene3d::applies(&ctx.inner, p) {
            state::ensure_can_run(p, stage)?;
            ctx.set_stage(stage);
            ctx.emit(EventKind::StageStarted { stage }).await;
            let made = crate::scene3d::materialize(&ctx.inner, p).await?;
            ctx.emit(EventKind::StageCompleted { stage }).await;
            return Ok(Outcome::done(json!({"scenes_3d": p.beats.len(), "editor_images": made})));
        }
        if stage == Stage::Assemble {
            crate::scene3d::materialize(&ctx.inner, p).await?;
        }
    }
    if !montage {
        state::ensure_can_run(p, stage)?;
    }
    ctx.set_stage(stage);
    ctx.emit(EventKind::StageStarted { stage }).await;
    let out = match stage {
        Stage::Script => script::run(ctx, p).await?,
        Stage::Segment => segment::run(ctx, p).await?,
        Stage::Voice => voice::run(ctx, p, None).await?,
        Stage::Scenes => scenes::run(ctx, p, None, None).await?,
        Stage::Assemble => assemble::run(ctx, p).await?,
    };
    if !out.canceled {
        ctx.emit(EventKind::StageCompleted { stage }).await;
    }
    Ok(out)
}

/// `run_all`: encadena las etapas que faltan. Solo cruza el checkpoint humano del guion si
/// `force_approve` o si el mejor score alcanza el umbral (docs/14 §2, `correr_automatico`).
async fn run_all(
    ctx: &Ctx,
    p: &mut Project,
    force_approve: bool,
) -> Result<Outcome, FerimentyError> {
    let mut ran: Vec<Stage> = Vec::new();
    let mut last = Value::Null;
    loop {
        if ran.last() == Some(&Stage::Assemble) {
            break;
        }
        let stage = match p.estado {
            PipelineState::Borrador => Stage::Script,
            PipelineState::GuionGenerado => match decide_approval(ctx, p, force_approve).await? {
                None => continue,
                Some(reason) => {
                    ctx.warn(Stage::Script, "awaiting_approval", reason.clone())
                        .await;
                    return Ok(Outcome::done(json!({
                        "stages": ran,
                        "stopped_at": "GUION_GENERADO",
                        "reason": reason,
                    })));
                }
            },
            PipelineState::GuionAprobado => Stage::Segment,
            PipelineState::Segmentado => Stage::Voice,
            PipelineState::AudioListo
                if crate::montage_svc::has_montage(&ctx.inner, &p.id).await =>
            {
                Stage::Assemble
            }
            PipelineState::AudioListo
                if ctx.require_3d && crate::scene3d::applies(&ctx.inner, p) =>
            {
                let missing = crate::scene3d::readiness(&ctx.inner, p).await?;
                if !missing.is_empty() {
                    return Ok(Outcome::done(json!({
                        "stages": ran,
                        "stopped_at": "AUDIO_LISTO",
                        "reason": "Faltan las escenas 3D o su aprobación; no se dibuja respaldo 2D.",
                        "missing": missing,
                    })));
                }
                Stage::Assemble
            }
            PipelineState::AudioListo => Stage::Scenes,
            PipelineState::ImagenesListas | PipelineState::Ensamblado | PipelineState::Editado => {
                Stage::Assemble
            }
        };
        ctx.set_stage(stage);
        if ctx.cancelled() {
            return Ok(Outcome::canceled());
        }
        let out = exec_stage(ctx, p, stage).await?;
        if out.canceled {
            return Ok(out);
        }
        ran.push(stage);
        last = out.result;
    }
    let mut result = if last.is_object() { last } else { json!({}) };
    result["stages"] = json!(ran);
    result["state"] = json!(p.estado);
    Ok(Outcome::done(result))
}

/// `None` = aprobado y listo para seguir; `Some(motivo)` = detenerse en `GUION_GENERADO`.
async fn decide_approval(
    ctx: &Ctx,
    p: &mut Project,
    force: bool,
) -> Result<Option<String>, FerimentyError> {
    // Mejor versión evaluada; entre empates, la más reciente. Aprueba solo si el crítico la dio por
    // buena con sus vetos y los hallazgos del programa (`aprobado`), no por el puntaje a secas.
    let best = p
        .guion
        .versiones
        .iter()
        .filter_map(|v| {
            v.feedback
                .as_ref()
                .map(|f| (v.version, f.score, f.aprobado))
        })
        .fold(None::<(u32, f32, bool)>, |acc, (ver, sc, ok)| match acc {
            Some((_, bs, _)) if bs > sc => acc,
            _ => Some((ver, sc, ok)),
        });
    let latest = p.guion.versiones.last().map(|v| v.version);
    let Some(latest) = latest else {
        return Err(validation(vec![issue(
            "no_script",
            "/guion",
            "no hay versiones del guion",
            Some("ejecuta la etapa script o envía un guion"),
        )]));
    };
    let umbral = p.ajustes.umbral_aprobacion_guion;
    let (version, ok) = match best {
        Some((v, _, approved)) => (v, force || approved),
        None => (latest, force),
    };
    if !ok {
        return Ok(Some(match best {
            Some((v, s, _)) => format!(
                "la mejor versión ({v}) tiene score {s} < umbral {umbral}: revisa y aprueba a mano"
            ),
            None => "el guion no tiene evaluación del crítico: revisa y aprueba a mano".into(),
        }));
    }
    ctx.inner
        .approve_script_inner(p, version, Some(&ctx.job_id))
        .await?;
    ctx.inner
        .ensure_continuity(p, version, Some(&ctx.job_id), &ctx.cancel)
        .await;
    Ok(None)
}

impl Inner {
    /// Checkpoint humano (también lo usa `run_all` con `force_approve`).
    pub(crate) async fn approve_script_inner(
        &self,
        p: &mut Project,
        version: u32,
        job: Option<&JobId>,
    ) -> Result<(), FerimentyError> {
        if !p.guion.versiones.iter().any(|v| v.version == version) {
            return Err(validation(vec![issue(
                "unknown_version",
                "/version",
                format!("no existe la versión {version} del guion"),
                None,
            )]));
        }
        state::validate_transition(p.estado, PipelineState::GuionAprobado)?;
        let from = p.estado;
        p.guion.aprobado_por_usuario = true;
        p.guion.version_aprobada = Some(version);
        p.estado = PipelineState::GuionAprobado;
        self.save(p).await?;
        self.bus
            .emit(
                &p.id,
                job,
                EventKind::StateChanged {
                    from,
                    to: PipelineState::GuionAprobado,
                },
            )
            .await;
        Ok(())
    }

    /// Versión del proyecto justo después del último ensamblado exitoso (para saber si hubo
    /// ediciones desde el último MP4).
    pub(crate) async fn last_assembled_version(
        &self,
        id: &ferimenty_domain::ProjectId,
    ) -> Option<u64> {
        let jobs = self.d.jobs.list_by_project(id, 50).await.ok()?;
        jobs.iter()
            .filter(|j| j.status == JobStatus::Succeeded)
            .filter_map(|j| j.result.as_ref()?.get("assembled_version")?.as_u64())
            .max()
    }
}
