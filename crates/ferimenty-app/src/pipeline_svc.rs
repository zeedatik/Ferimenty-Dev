//! `PipelineService`: lanzar etapas (un job por proyecto), cancelar, aprobar, reabrir y recibir
//! contenido del LLM del cliente (`submit_*`, mismo validador).

use crate::core::{App, Plan};
use crate::segmenter::default_characters;
use crate::stages::{image_budget_issue, issue, validation};
use async_trait::async_trait;
use ferimenty_domain::logic::hash::script_text_hash;
use ferimenty_domain::logic::input;
use ferimenty_domain::logic::llm_text::strip_sound_annotations;
use ferimenty_domain::logic::state;
use ferimenty_domain::logic::timeline::{
    WORDS_PER_SECOND, allocate_beat_id, count_words, estimate_duration_seg,
};
use ferimenty_domain::logic::validate::validate_segmentation;
use ferimenty_domain::{
    Beat, BeatId, EventKind, FerimentyError, Job, JobId, PipelineState, ProjectId, ScriptVersion,
    Stage, StaleMark, ValidationReport,
};
use ferimenty_ports::{
    BeatInput, ExportVideos, PipelineService, ScriptParagraph, ScriptSubmitReport,
};

fn check_version(expected: Option<u64>, actual: u64) -> Result<(), FerimentyError> {
    match expected {
        Some(e) if e != actual => Err(FerimentyError::Conflict {
            expected: e,
            actual,
        }),
        _ => Ok(()),
    }
}

#[async_trait]
impl PipelineService for App {
    async fn run_stage(&self, id: &ProjectId, stage: Stage) -> Result<JobId, FerimentyError> {
        self.launch(id, Plan::Stage(stage)).await
    }

    async fn run_all(&self, id: &ProjectId, force_approve: bool) -> Result<JobId, FerimentyError> {
        self.launch(id, Plan::All { force_approve }).await
    }

    async fn export_videos(
        &self,
        id: &ProjectId,
        options: ExportVideos,
    ) -> Result<JobId, FerimentyError> {
        if !(1..=4).contains(&options.formatos.len()) {
            return Err(validation(vec![issue(
                "invalid_formats",
                "/formatos",
                "Elige entre uno y cuatro formatos",
                None,
            )]));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (index, format) in options.formatos.iter().enumerate() {
            if format
                .resolucion
                .is_some_and(|size| !size.fits(format.aspecto))
                || !seen.insert(format.size())
            {
                return Err(validation(vec![issue(
                    "invalid_format",
                    &format!("/formatos/{index}"),
                    "Elige dimensiones únicas, pares y de 256 a 3840 píxeles que respeten la proporción",
                    None,
                )]));
            }
        }
        self.launch(id, Plan::Export(options)).await
    }

    /// Cooperativa: el job termina en el siguiente punto de control (entre beats/etapas).
    async fn cancel(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        self.inner.load(id).await?;
        if let Some(r) = self.inner.running_of(id) {
            r.cancel.cancel();
        }
        Ok(())
    }

    async fn cancel_job(&self, id: &JobId) -> Result<(), FerimentyError> {
        let job = self.inner.d.jobs.get(id).await?;
        if let Some(running) = self.inner.running_of(&job.project_id)
            && running.active.lock().unwrap().id == *id
        {
            running.cancel.cancel();
        }
        Ok(())
    }

    async fn approve_script(
        &self,
        id: &ProjectId,
        version: u32,
    ) -> Result<PipelineState, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        inner.approve_script_inner(&mut p, version, None).await?;
        // Edición del texto o versión sin memoria: se extrae en un turno corto (un fallo no tumba la
        // aprobación).
        inner
            .ensure_continuity(&mut p, version, None, &ferimenty_domain::CancelToken::new())
            .await;
        Ok(p.estado)
    }

    async fn refresh_memory(
        &self,
        id: &ProjectId,
        version: Option<u32>,
    ) -> Result<JobId, FerimentyError> {
        self.launch(id, Plan::Memory { version }).await
    }

    async fn reopen_from(
        &self,
        id: &ProjectId,
        stage: Stage,
    ) -> Result<Vec<StaleMark>, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        let from = p.estado;
        let marks = state::reopen_from(&mut p, stage);
        if marks.is_empty() && p.estado == from {
            return Ok(marks);
        }
        inner.save(&mut p).await?;
        for m in marks.iter().filter(|m| m.artifact == "png") {
            if let Some(b) = &m.beat_id {
                inner
                    .bus
                    .emit(
                        id,
                        None,
                        EventKind::SceneStale {
                            beat_id: BeatId::new(b.clone()),
                        },
                    )
                    .await;
            }
        }
        if p.estado != from {
            inner
                .bus
                .emit(id, None, EventKind::StateChanged { from, to: p.estado })
                .await;
        }
        Ok(marks)
    }

    async fn submit_script(
        &self,
        id: &ProjectId,
        paragraphs: Vec<ScriptParagraph>,
        expected_version: Option<u64>,
    ) -> Result<ScriptSubmitReport, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        check_version(expected_version, p.version)?;
        if !matches!(
            p.estado,
            PipelineState::Borrador | PipelineState::GuionGenerado
        ) {
            return Err(FerimentyError::InvalidTransition {
                from: p.estado,
                to: PipelineState::GuionGenerado,
            });
        }
        // ENT-1: límites, control y bidi del guion enviado por el cliente.
        let mut limit_issues = Vec::new();
        let (clean, removed) = input::clean_script(
            &paragraphs
                .iter()
                .map(|para| (para.text.as_str(), para.emphasis.as_deref()))
                .collect::<Vec<_>>(),
            &mut limit_issues,
        );
        if !limit_issues.is_empty() {
            return Err(validation(limit_issues));
        }
        let paragraphs: Vec<ScriptParagraph> = paragraphs
            .into_iter()
            .zip(clean)
            .map(|(para, c)| ScriptParagraph {
                text: c.text,
                emphasis: c.emphasis,
                ..para
            })
            .collect();
        let (mut errors, mut warnings) = (Vec::new(), Vec::new());
        if removed > 0 {
            warnings.push(issue(
                "invisible_removed",
                "/paragraphs",
                format!("se eliminaron {removed} marcas bidireccionales o caracteres invisibles"),
                None,
            ));
        }
        if paragraphs.is_empty() {
            errors.push(issue(
                "empty_script",
                "/paragraphs",
                "el guion no tiene párrafos",
                None,
            ));
        }
        let texts: Vec<String> = paragraphs
            .iter()
            .enumerate()
            .map(|(i, para)| {
                let t = strip_sound_annotations(&para.text);
                if t.trim().is_empty() {
                    errors.push(issue(
                        "empty_paragraph",
                        &format!("/paragraphs/{i}/text"),
                        "párrafo vacío",
                        Some("cada párrafo necesita texto narrado"),
                    ));
                }
                t
            })
            .collect();
        let words = count_words(&texts.join("\n\n")) as u32;
        let joined = paragraphs
            .iter()
            .map(|paragraph| crate::dialogue::clean_submitted_paragraph(&paragraph.text))
            .collect::<Vec<_>>()
            .join("\n\n");
        let est_seconds = words as f32 / WORDS_PER_SECOND;
        let target = p.duracion_objetivo_seg;
        if errors.is_empty() && (est_seconds < target * 0.6 || est_seconds > target * 1.4) {
            warnings.push(issue(
                "duration_far",
                "/paragraphs",
                format!("~{est_seconds:.0} s de narración frente a un objetivo de {target:.0} s"),
                Some("ajusta la longitud del guion al objetivo"),
            ));
        }
        let last_version = p.guion.versiones.last().map_or(0, |v| v.version);
        if !errors.is_empty() {
            return Ok(ScriptSubmitReport {
                ok: false,
                script_version: last_version,
                words,
                est_seconds,
                errors,
                warnings,
            });
        }
        let version = last_version + 1;
        let from = p.estado;
        // Un cambio solo de espacios o saltos de línea no altera el hash del texto: la memoria
        // extraída de la versión anterior sigue valiendo y no hace falta volver a extraer.
        let (story_memory, continuity) = p
            .guion
            .versiones
            .last()
            .filter(|prev| script_text_hash(&prev.texto) == script_text_hash(&joined))
            .map_or((None, None), |prev| {
                (prev.story_memory.clone(), prev.continuity.clone())
            });
        p.guion.versiones.push(ScriptVersion {
            version,
            texto: joined,
            story_memory,
            continuity,
            feedback: None,
            creado_en: inner.d.clock.now(),
        });
        p.estado = PipelineState::GuionGenerado;
        inner.save(&mut p).await?;
        inner
            .bus
            .emit(
                id,
                None,
                EventKind::ScriptVersion {
                    version,
                    score: None,
                },
            )
            .await;
        if from != p.estado {
            inner
                .bus
                .emit(id, None, EventKind::StateChanged { from, to: p.estado })
                .await;
        }
        Ok(ScriptSubmitReport {
            ok: true,
            script_version: version,
            words,
            est_seconds,
            errors,
            warnings,
        })
    }

    async fn submit_beats(
        &self,
        id: &ProjectId,
        beats: Vec<BeatInput>,
        expected_version: Option<u64>,
    ) -> Result<ValidationReport, FerimentyError> {
        let beats = crate::edit_svc::clean_beat_inputs(beats)?;
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let p = inner.load(id).await?;
        check_version(expected_version, p.version)?;
        if !matches!(
            p.estado,
            PipelineState::GuionAprobado | PipelineState::Segmentado
        ) {
            return Err(FerimentyError::InvalidTransition {
                from: p.estado,
                to: PipelineState::Segmentado,
            });
        }
        let script = p
            .guion
            .version_aprobada
            .and_then(|v| p.guion.versiones.iter().find(|x| x.version == v))
            .map(|v| v.texto.clone())
            .unwrap_or_default();
        let characters = if p.personajes.is_empty() {
            default_characters()
        } else {
            p.personajes.clone()
        };
        let names: Vec<String> = characters.iter().map(|c| c.nombre.clone()).collect();

        // Se trabaja sobre una copia: si no valida, el proyecto no cambia.
        let mut q = p.clone();
        let old = std::mem::take(&mut q.beats);
        let explicit: Vec<&str> = beats
            .iter()
            .filter_map(|b| b.beat_id.as_ref().map(BeatId::as_str))
            .collect();
        let mut built: Vec<Beat> = Vec::with_capacity(beats.len());
        for b in &beats {
            let bid = match &b.beat_id {
                Some(x) => x.clone(),
                None => loop {
                    let c = allocate_beat_id(&mut q);
                    if !explicit.contains(&c.as_str()) {
                        break c;
                    }
                },
            };
            let texto = strip_sound_annotations(&b.texto_narracion);
            let prev = old.iter().find(|o| o.id == bid);
            let visual_split = prev
                .filter(|o| o.texto_narracion == texto)
                .and_then(|o| o.visual_split.clone());
            built.push(Beat {
                id: bid,
                duracion_estimada_seg: estimate_duration_seg(&texto),
                texto_narracion: texto,
                concepto: b.concepto.trim().to_string(),
                tipo: b.tipo,
                emocion: b.emocion,
                fase: b.fase,
                personajes_presentes: b.personajes_presentes.clone(),
                audio: prev.and_then(|o| o.audio.clone()),
                escena: prev.and_then(|o| o.escena.clone()),
                visual_split,
                voz: prev.and_then(|o| o.voz.clone()),
            });
        }
        // El cliente decide cuántos beats, respetando el tope y preservando los existentes.
        let mut report = validate_segmentation(&built, built.len() as u32, &script, &names);
        let count: usize = built
            .iter()
            .map(|b| 1 + usize::from(b.visual_split.is_some()))
            .sum();
        let added = built.iter().any(|b| !old.iter().any(|o| o.id == b.id));
        if count > q.ajustes.nodos_objetivo as usize && (added || count > p.planned_image_count()) {
            report.ok = false;
            report
                .errors
                .push(image_budget_issue(q.ajustes.nodos_objetivo));
        }
        if !report.ok {
            return Ok(report);
        }
        // Pocas escenas para la duración: no bloquea (el cliente decide), pero se le dice para que las divida.
        let total_s: f32 = built.iter().map(|b| b.duracion_estimada_seg).sum();
        if !built.is_empty() && total_s / built.len() as f32 > 8.0 {
            report.warnings.push(issue(
                "few_scenes",
                "/beats",
                format!(
                    "{} escenas para ~{total_s:.0} s: cada imagen dura ~{:.0} s y el video se siente estático",
                    built.len(),
                    total_s / built.len() as f32
                ),
                Some("separa por momentos visuales (lugar, acción o personaje nuevo): una imagen cada 4 a 6 s; puedes volver a llamar a define_beats con más beats"),
            ));
        }
        let from = q.estado;
        q.beats = built;
        q.personajes = characters;
        q.estado = PipelineState::Segmentado;
        inner.save(&mut q).await?;
        if from != q.estado {
            inner
                .bus
                .emit(id, None, EventKind::StateChanged { from, to: q.estado })
                .await;
        }
        Ok(report)
    }

    async fn get_job(&self, job: &JobId) -> Result<Job, FerimentyError> {
        self.inner.d.jobs.get(job).await
    }
}
