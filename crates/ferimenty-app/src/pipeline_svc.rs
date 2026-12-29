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

fn check_formats(options: &ExportVideos) -> Result<(), FerimentyError> {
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
    Ok(())
}

#[async_trait]
impl PipelineService for App {
    async fn jobs(
        &self,
        id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::Job>, FerimentyError> {
        self.inner.d.jobs.list_by_project(id, 100).await
    }

    async fn run_stage(&self, id: &ProjectId, stage: Stage) -> Result<JobId, FerimentyError> {
        self.launch(id, Plan::Stage(stage)).await
    }

    async fn create_language_variant(
        &self,
        id: &ProjectId,
        input: ferimenty_ports::LanguageVariantInput,
    ) -> Result<serde_json::Value, FerimentyError> {
        self.make_language_variant(id, input).await
    }

    async fn language_variants(&self, id: &ProjectId) -> Result<serde_json::Value, FerimentyError> {
        self.variants_view(id).await
    }

    async fn outputs(&self, id: &ProjectId) -> Result<serde_json::Value, FerimentyError> {
        App::outputs(self, id).await
    }

    async fn import_render(
        &self,
        id: &ProjectId,
        input: ferimenty_ports::ImportRender,
    ) -> Result<serde_json::Value, FerimentyError> {
        self.register_render(id, input).await
    }

    async fn submit_montage(
        &self,
        id: &ProjectId,
        montage: Option<serde_json::Value>,
        expected_version: Option<u64>,
        dry_run: bool,
    ) -> Result<serde_json::Value, FerimentyError> {
        self.save_montage(id, montage, expected_version, dry_run)
            .await
    }

    async fn montage(
        &self,
        id: &ProjectId,
        preview: Vec<String>,
        max_px: u32,
    ) -> Result<ferimenty_ports::MotionPreview, FerimentyError> {
        self.montage_view(id, preview, max_px).await
    }

    async fn publication(&self, id: &ProjectId) -> Result<serde_json::Value, FerimentyError> {
        self.publication_view(id).await
    }

    async fn submit_publication(
        &self,
        id: &ProjectId,
        input: ferimenty_ports::PublicationInput,
    ) -> Result<serde_json::Value, FerimentyError> {
        self.publish_kit(id, input).await
    }

    async fn run_all(&self, id: &ProjectId, force_approve: bool) -> Result<JobId, FerimentyError> {
        self.launch(id, Plan::All { force_approve }).await
    }

    async fn export_videos(
        &self,
        id: &ProjectId,
        options: ExportVideos,
    ) -> Result<JobId, FerimentyError> {
        check_formats(&options)?;
        self.launch(id, Plan::Export(options)).await
    }

    async fn assemble_2d(&self, id: &ProjectId) -> Result<JobId, FerimentyError> {
        self.launch_with(id, Plan::Stage(Stage::Assemble), Some(false))
            .await
    }

    async fn export_videos_2d(
        &self,
        id: &ProjectId,
        options: ExportVideos,
    ) -> Result<JobId, FerimentyError> {
        check_formats(&options)?;
        self.launch_with(id, Plan::Export(options), Some(false))
            .await
    }

    async fn assemble_3d(&self, id: &ProjectId) -> Result<JobId, FerimentyError> {
        self.launch_with(id, Plan::Stage(Stage::Assemble), Some(true))
            .await
    }

    async fn export_videos_3d(
        &self,
        id: &ProjectId,
        options: ExportVideos,
    ) -> Result<JobId, FerimentyError> {
        check_formats(&options)?;
        self.launch_with(id, Plan::Export(options), Some(true))
            .await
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

    async fn review_script(
        &self,
        id: &ProjectId,
        criteria: serde_json::Value,
        weaknesses: Vec<String>,
        comments: String,
    ) -> Result<ferimenty_ports::ScriptReviewReport, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        if p.estado != PipelineState::GuionGenerado {
            return Err(FerimentyError::InvalidTransition {
                from: p.estado,
                to: PipelineState::GuionGenerado,
            });
        }
        let bad = |path: &str, msg: &str, hint: &str| {
            validation(vec![issue("script_review_rejected", path, msg, Some(hint))])
        };
        let parsed = ferimenty_domain::logic::rubric::CriticCriteria::from_json(&criteria)
            .map_err(|m| bad("/criteria", &m, "siete criterios, cada uno 0, 1 o 2"))?;
        let concrete = weaknesses
            .iter()
            .filter(|w| w.split_whitespace().count() >= 6)
            .count();
        if concrete < 2 {
            return Err(bad(
                "/weaknesses",
                "una revisión honesta nombra al menos dos debilidades concretas (de 6 palabras o más cada una)",
                "aunque apruebes, di qué mejorarías: un gancho flojo, un tramo lento, un dato sin verificar, un final apresurado",
            ));
        }
        if comments.chars().count() > 1200 {
            return Err(bad(
                "/comments",
                "los comentarios admiten hasta 1200 caracteres",
                "resume",
            ));
        }
        let score = parsed.score();
        let veto = parsed.veto().map(str::to_owned);
        let threshold = p.ajustes.umbral_aprobacion_guion;
        let approved = ferimenty_domain::logic::rubric::script_approved_strict(
            score,
            threshold,
            0,
            veto.as_deref(),
        );
        let mut notes = comments.trim().to_owned();
        notes.push_str("\n\nDebilidades detectadas:");
        for w in weaknesses.iter().filter(|w| !w.trim().is_empty()) {
            notes.push_str("\n- ");
            notes.push_str(w.trim());
        }
        let version = {
            let last = p
                .guion
                .versiones
                .last_mut()
                .ok_or_else(|| FerimentyError::NotFound("versión del guion".into()))?;
            last.feedback = Some(ferimenty_domain::CriticFeedback {
                score,
                comentarios: notes,
                aprobado: approved,
            });
            last.version
        };
        inner.save(&mut p).await?;
        let message = if approved {
            format!(
                "Revisión guardada: {score:.1}/10 (umbral {threshold:.1}). Ya puedes mostrarle el guion a la persona."
            )
        } else if let Some(v) = &veto {
            format!(
                "{score:.1}/10 y hay un veto: {v}. Reescribe el guion y vuelve a revisarlo antes de mostrárselo."
            )
        } else {
            format!(
                "{score:.1}/10, por debajo del umbral {threshold:.1}. Reescribe atendiendo tus debilidades y vuelve a revisarlo antes de mostrárselo."
            )
        };
        Ok(ferimenty_ports::ScriptReviewReport {
            version,
            score,
            threshold,
            approved,
            veto,
            message,
        })
    }

    async fn submit_story_memory(
        &self,
        id: &ProjectId,
        memory: serde_json::Value,
    ) -> Result<(), FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        let version = p
            .guion
            .versiones
            .last()
            .map(|v| (v.version, script_text_hash(&v.texto)))
            .ok_or_else(|| FerimentyError::NotFound("versión del guion".into()))?;
        let bad = |msg: &str| {
            validation(vec![issue(
                "story_memory_rejected",
                "/memory",
                msg,
                Some(
                    "protagonist.name, characters[].appearance con el aspecto REAL verificado, locations[] con id y name",
                ),
            )])
        };
        let mut value = memory;
        let Some(obj) = value.as_object_mut() else {
            return Err(bad("la memoria debe ser un objeto"));
        };
        // La investigación (qué es real y de dónde se sacó el aspecto) se guarda aparte y es obligatoria.
        let research = crate::research::Research::from_value(
            &obj.remove("research").unwrap_or(serde_json::Value::Null),
        )
        .ok_or_else(|| {
            bad("falta research: {real_subject: true|false, sources: [{subject, url}]}")
        })?;
        obj.insert(
            "meta".into(),
            serde_json::json!({
                "text_sha256": version.1,
                "depth": "estandar",
                "extractor": "external_ai",
                "architecture": "B",
                "created_at": inner.d.clock.now().to_rfc3339(),
            }),
        );
        let continuity: ferimenty_domain::StoryContinuity =
            serde_json::from_value(value).map_err(|e| bad(&format!("forma no válida: {e}")))?;
        // Igual que en local: sin señal de persona en la voz no hace falta protagonista.
        let people = p
            .guion
            .versiones
            .last()
            .is_some_and(|v| ferimenty_playbook::protagonist::has_person(&v.texto));
        if people && continuity.protagonist.name.trim().is_empty() {
            return Err(bad("el protagonista necesita nombre"));
        }
        if continuity.characters.len() > 24 || continuity.locations.len() > 16 {
            return Err(bad("hasta 24 personajes y 16 lugares"));
        }
        let target = p
            .guion
            .versiones
            .iter_mut()
            .find(|v| v.version == version.0)
            .ok_or_else(|| FerimentyError::NotFound("versión del guion".into()))?;
        let check = crate::research::check(&research, &continuity);
        if !check.is_empty() {
            return Err(validation(check));
        }
        let bytes = serde_json::to_vec(&research.to_value())
            .map_err(|e| FerimentyError::Internal(format!("investigación: {e}")))?;
        inner
            .d
            .artifacts
            .put_bytes(id, crate::research::ARTIFACT, &bytes)
            .await?;
        target.continuity = Some(continuity);
        inner.save(&mut p).await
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
        // Segundos del video final, ya acelerado.
        let est_seconds = words as f32 / WORDS_PER_SECOND / p.ajustes.video_pace();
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
            default_characters(&script)
        } else {
            p.personajes.clone()
        };
        let mut names: Vec<String> = characters.iter().map(|c| c.nombre.clone()).collect();
        if let Some(approved) = p.guion.approved_version() {
            if let Some(memory) = &approved.story_memory {
                names.extend(memory.cast.iter().map(|c| c.name.clone()));
            }
            if let Some(c) = &approved.continuity
                && c.meta.text_sha256 == script_text_hash(&approved.texto)
            {
                names.push(c.protagonist.name.clone());
                names.extend(c.characters.iter().map(|c| c.name.clone()));
            }
        }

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
        // Con una IA externa que ilustra, ella decide cuántas ilustraciones necesita cada narración (varias por idea
        // cuando cambia lo que se ve): el presupuesto sube hasta el máximo en lugar de frenarla.
        let external = !matches!(q.ajustes.ia.mode, ferimenty_domain::AiMode::Hibrido);
        let mut raised_from = None;
        if external
            && count > q.ajustes.nodos_objetivo as usize
            && count <= ferimenty_domain::logic::density::MAX_NODES as usize
        {
            raised_from = Some(q.ajustes.nodos_objetivo);
            q.ajustes.nodos_objetivo = count as u32;
        }
        if count > q.ajustes.nodos_objetivo as usize && (added || count > p.planned_image_count()) {
            report.ok = false;
            report
                .errors
                .push(image_budget_issue(q.ajustes.nodos_objetivo));
        }
        if let Some(from) = raised_from.filter(|_| report.ok) {
            report.warnings.push(issue(
                "image_budget_raised",
                "/ajustes/nodos_objetivo",
                format!(
                    "el presupuesto de imágenes subió de {from} a {count} para cubrir tus cortes"
                ),
                Some("es normal cuando una narración usa más de una ilustración; el máximo es 200"),
            ));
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
        // Cobertura del reparto: una historia con personajes nombrados cuyos beats casi nunca los listan se dibuja sin
        // personas (objetos y símbolos). No bloquea, pero lo dice con números para que quien llama lo corrija.
        let named = p
            .guion
            .versiones
            .iter()
            .rev()
            .find_map(|v| v.continuity.as_ref())
            .map_or(0, |c| 1 + c.characters.len());
        let with_people = built
            .iter()
            .filter(|b| !b.personajes_presentes.is_empty())
            .count();
        if named >= 3 && !built.is_empty() && with_people * 10 < built.len() * 3 {
            report.warnings.push(issue(
                "cast_coverage_low",
                "/beats",
                format!(
                    "la historia tiene {named} personajes con nombre y solo {with_people} de {} beats dicen quién aparece",
                    built.len()
                ),
                Some("completa `characters` en cada beat con quién actúa en esa escena; si no, la IA dibujará objetos o símbolos en lugar de personas"),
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
