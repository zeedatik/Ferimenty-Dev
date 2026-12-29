//! `SceneEditService`: edición de beats/escenas. Editar la narración invalida audio y PNG por hash
//! (nunca se borra); editar la spec invalida solo el PNG (docs/14 §3.2).

use crate::core::{App, Plan};
use crate::stages::scenes::{check_spec, precheck_apply, prior_findings, shot_beat, tokens_for};
use crate::stages::{image_budget_issue, issue, validation};
use crate::tags;
use async_trait::async_trait;
use ferimenty_domain::logic::hash::{png_is_stale, scene_input_hash};
use ferimenty_domain::logic::input::{self, TextKind};
use ferimenty_domain::logic::llm_text::strip_sound_annotations;
use ferimenty_domain::logic::state;
use ferimenty_domain::logic::timeline::{
    allocate_beat_id, count_words, estimate_duration_seg, reorder_beats,
};
use ferimenty_domain::logic::validate::CONCEPT_MAX_WORDS;
use ferimenty_domain::{
    Beat, BeatId, CancelToken, EventKind, FerimentyError, JobId, PipelineState, PngArtifact,
    Project, ProjectId, SceneDirection, SceneOrigin, SceneState, SceneStatus, ShotKind,
    ValidationIssue, ValidationReport, VoiceRef,
};
use ferimenty_playbook::AssetCatalog;
use ferimenty_playbook::brief::{
    BriefInput, compose, normalize_user_direction, render_author_input, render_director_input,
};
use ferimenty_playbook::fidelity::image_prompt;
use ferimenty_ports::{
    BeatInput, BeatPatch, CaptureLevel, CaptureRequest, CaptureResult, CatalogService,
    DirectionCheck, NarrationEdit, RedoScene, RegenMode, SceneBriefView, SceneEditOutcome,
    SceneEditService, ScenePromptView, SceneRevisionInfo, SceneSubmitReport, SceneSummary,
    ValidateLevel,
};
use ferimenty_scene::{COMPILER_VERSION, compile_to_html_at, spec_hash, validate_spec};
use serde_json::json;

/// Más palabras que esto (unos 17 s de voz) y el aviso sugiere dividir la escena.
const NARRATION_WARN_WORDS: usize = 45;

fn find<'a>(p: &'a Project, beat: &BeatId) -> Result<&'a Beat, FerimentyError> {
    p.beats
        .iter()
        .find(|b| &b.id == beat)
        .ok_or_else(|| FerimentyError::NotFound(format!("beat {beat}")))
}

fn pos(p: &Project, beat: &BeatId) -> Result<usize, FerimentyError> {
    p.beats
        .iter()
        .position(|b| &b.id == beat)
        .ok_or_else(|| FerimentyError::NotFound(format!("beat {beat}")))
}

/// ENT-1: limpia y valida los beats que envía un cliente (`submit_beats`, `add_beat`).
pub(crate) fn clean_beat_inputs(beats: Vec<BeatInput>) -> Result<Vec<BeatInput>, FerimentyError> {
    let l = input::limits();
    let mut issues = Vec::new();
    if beats.len() > l.beats_max {
        issues.push(issue(
            "too_many",
            "/beats",
            format!(
                "se enviaron {} beats; el máximo es {}",
                beats.len(),
                l.beats_max
            ),
            Some("envía como máximo el tope de nodos del proyecto"),
        ));
    }
    let cleaned: Vec<BeatInput> = beats
        .into_iter()
        .take(l.beats_max)
        .enumerate()
        .map(|(i, b)| {
            let prefix = format!("/beats/{i}");
            if let Some(id) = &b.beat_id {
                issues
                    .extend(input::check_beat_id(&format!("{prefix}/beat_id"), id.as_str()).err());
            }
            let c = input::clean_beat_fields(
                &prefix,
                Some(&b.texto_narracion),
                Some(&b.concepto),
                Some(&b.personajes_presentes),
                &mut issues,
            );
            BeatInput {
                texto_narracion: c.narration.unwrap_or(b.texto_narracion),
                concepto: c.concept.unwrap_or(b.concepto),
                personajes_presentes: c.characters.unwrap_or(b.personajes_presentes),
                ..b
            }
        })
        .collect();
    if issues.is_empty() {
        Ok(cleaned)
    } else {
        Err(validation(issues))
    }
}

fn need_beats(p: &Project) -> Result<(), FerimentyError> {
    if state::rank(p.estado) < state::rank(PipelineState::Segmentado) {
        return Err(FerimentyError::InvalidTransition {
            from: p.estado,
            to: PipelineState::Segmentado,
        });
    }
    Ok(())
}

fn add_capture_diagnostics(report: &mut ValidationReport, capture: &CaptureResult) {
    report.warnings.retain(|w| !w.code.starts_with("vision_"));
    report.errors.extend(capture.issues.clone());
    report.warnings.retain(|w| w.code != "art_face_covered");
    if let Some(found) = capture.dom_metrics.get("art_warnings")
        && let Ok(found) =
            serde_json::from_value::<Vec<ferimenty_domain::ValidationIssue>>(found.clone())
    {
        report.warnings.extend(found);
    }
    report.ok = report.errors.is_empty();
    report.metrics = json!({"dom":capture.dom_metrics, "pixels":capture.pixel_metrics});
}

fn make_png(p: &Project, spec_hash: &str, ruta: String, capture: CaptureResult) -> PngArtifact {
    PngArtifact {
        ruta,
        ancho: capture.width,
        alto: capture.height,
        sha256: capture.sha256,
        input_hash: scene_input_hash(spec_hash, &p.ajustes, COMPILER_VERSION),
    }
}

pub(crate) fn scenes_ready(p: &Project) -> bool {
    !p.beats.is_empty()
        && p.beats.iter().all(|b| {
            b.escena.as_ref().is_some_and(|e| e.png.is_some())
                && b.active_split().is_none_or(|(split, _)| {
                    split.scene_after.as_ref().is_some_and(|s| s.png.is_some())
                })
                && !png_is_stale(b, &p.ajustes, COMPILER_VERSION)
        })
}

fn promote_complete_scenes(p: &mut Project) -> bool {
    if p.estado == PipelineState::AudioListo && scenes_ready(p) {
        p.estado = PipelineState::ImagenesListas;
        true
    } else {
        false
    }
}

/// Título de respaldo cuando el usuario edita una dirección sin título: las primeras palabras del
/// concepto en mayúsculas (la etapa 2 impone el título de la dirección).
fn fallback_title(beat: &Beat) -> String {
    let title =
        ferimenty_domain::logic::title::close_title(&beat.concepto, 7, |t| t.chars().count() <= 64)
            .to_uppercase();
    if title.is_empty() {
        "ESCENA".into()
    } else {
        title
    }
}

fn info(code: &str, path: &str, message: impl Into<String>) -> ValidationIssue {
    issue(code, path, message, None)
}

/// ¿Hay ya un MP4 que estas ediciones dejan atrás?
fn video_exists(p: &Project) -> bool {
    state::rank(p.estado) >= state::rank(PipelineState::Ensamblado)
}

fn revision_infos(scene: &SceneState) -> Vec<SceneRevisionInfo> {
    scene
        .historial
        .iter()
        .rev()
        .map(|r| SceneRevisionInfo {
            n: r.n,
            motivo: r.motivo.clone(),
            archivada_en: r.archivada_en,
            spec_hash: r.spec_hash.clone(),
            origen: r.origen,
            titulo: r.spec.title.text.clone(),
            png: r.png.clone(),
        })
        .collect()
}

impl App {
    /// Resultado común de las ediciones de escena.
    fn edit_outcome(
        p: &Project,
        beat: &BeatId,
        job_id: Option<JobId>,
        warnings: Vec<ValidationIssue>,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        let b = find(p, beat)?;
        let mut obsoletos = Vec::new();
        if b.audio.is_some() && b.audio.as_ref().is_some_and(|a| a.input_hash.is_empty()) {
            obsoletos.push("audio".to_string());
        }
        if png_is_stale(b, &p.ajustes, COMPILER_VERSION) {
            obsoletos.push("png".to_string());
        }
        Ok(SceneEditOutcome {
            beat: b.clone(),
            job_id,
            warnings,
            obsoletos,
            reensamblar: video_exists(p),
        })
    }

    /// Normaliza la dirección del usuario con el brief vigente. Los hallazgos son avisos.
    fn prepare_direction(
        p: &Project,
        beat: &Beat,
        direction: SceneDirection,
    ) -> Result<(SceneDirection, Vec<ValidationIssue>), FerimentyError> {
        let mut direction = direction;
        let mut limit_issues = Vec::new();
        input::clean_direction(&mut direction, &mut limit_issues);
        if !limit_issues.is_empty() {
            return Err(validation(limit_issues));
        }
        let tokens = tokens_for(&p.ajustes.estilo)?;
        let split = beat.active_split().is_some();
        let shot = if split {
            ShotKind::Before
        } else {
            ShotKind::Single
        };
        let scene_beat = shot_beat(beat, false);
        let brief = compose(&BriefInput {
            project: p,
            beat: &scene_beat,
            shot,
            tokens: &tokens,
            findings: &[],
        });
        let (mut d, warnings) = normalize_user_direction(&brief, direction);
        let mut warnings = warnings;
        // Una acción visual distinta de la guardada es del usuario: una regeneración no la reescribe.
        let stored = beat
            .escena
            .as_ref()
            .and_then(|s| s.direction.as_ref())
            .and_then(|d| d.visual_action.as_ref());
        if let Some(va) = d.visual_action.as_mut() {
            let same = stored.is_some_and(|s| {
                (&s.subject, &s.verb, &s.metaphor, &s.must_show)
                    == (&va.subject, &va.verb, &va.metaphor, &va.must_show)
            });
            if !same {
                va.source = ferimenty_domain::ActionSource::User;
                d.action = ferimenty_playbook::fidelity::action_prompt(va)
                    .chars()
                    .take(160)
                    .collect();
            } else if let Some(s) = stored {
                va.source = s.source;
            }
        }
        if d.title.is_none() {
            d.title = Some(fallback_title(beat));
            warnings.push(info(
                "title_from_concept",
                "/title",
                "La dirección no traía título: se usa el concepto en mayúsculas.",
            ));
        }
        Ok((d, warnings))
    }

    async fn emit_scenes_ready(&self, id: &ProjectId) {
        self.inner
            .bus
            .emit(
                id,
                None,
                EventKind::StateChanged {
                    from: PipelineState::AudioListo,
                    to: PipelineState::ImagenesListas,
                },
            )
            .await;
    }

    async fn remove_capture(&self, id: &ProjectId, rel: &str) {
        if let Ok(path) = self.inner.path(id, rel).await {
            let _ = tokio::fs::remove_file(path).await;
        }
    }

    /// Lee, aplica `f`, guarda y emite los eventos que `f` pida. Bloqueado mientras corra un job.
    async fn edit<R>(
        &self,
        id: &ProjectId,
        f: impl FnOnce(&mut Project) -> Result<(R, Vec<EventKind>), FerimentyError>,
    ) -> Result<R, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        let (r, events) = f(&mut p)?;
        inner.save(&mut p).await?;
        for e in events {
            inner.bus.emit(id, None, e).await;
        }
        Ok(r)
    }

    async fn capture_beat(
        &self,
        p: &Project,
        beat: &Beat,
        scale: u32,
        rel: &str,
        report: &mut ValidationReport,
    ) -> Result<CaptureResult, FerimentyError> {
        let inner = &self.inner;
        let sc = beat.escena.as_ref().ok_or_else(|| {
            FerimentyError::NotFound(format!("el beat {} no tiene escena", beat.id))
        })?;
        let tokens = tokens_for(&p.ajustes.estilo)?;
        let guard = inner.gate(tags::CHROMIUM).await?;
        let compiled = compile_to_html_at(
            &sc.spec,
            &tokens,
            AssetCatalog::embedded(),
            p.ajustes.estilo.size(),
        );
        let html = self
            .with_face_review(p, beat, &sc.spec, compiled.html)
            .await;
        let out_png = inner.path(&p.id, rel).await?;
        let assets_dir = inner.path(&p.id, "assets").await?;
        let _ = tokio::fs::create_dir_all(&assets_dir).await;
        let (width, height) = compiled.expected_size;
        let r = inner
            .d
            .capturer
            .capture(
                CaptureRequest {
                    html,
                    assets_dir,
                    width,
                    height,
                    scale,
                    out_png: out_png.clone(),
                    level: CaptureLevel::DomAndPixels,
                },
                &CancelToken::new(),
            )
            .await;
        if let Ok(cap) = &r {
            add_capture_diagnostics(report, cap);
            if report.ok {
                crate::vision::review(
                    inner,
                    &p.ajustes,
                    &sc.spec,
                    &out_png,
                    report,
                    &CancelToken::new(),
                )
                .await;
            }
        }
        drop(guard);
        r
    }
}

#[async_trait]
impl SceneEditService for App {
    async fn list_scenes(&self, id: &ProjectId) -> Result<Vec<SceneSummary>, FerimentyError> {
        let p = self.inner.load(id).await?;
        Ok(p.beats
            .iter()
            .map(|b| SceneSummary {
                scene_id: b.id.scene_id(),
                beat_id: b.id.clone(),
                estado: b.escena.as_ref().map(|e| e.estado),
                obsoleta: png_is_stale(b, &p.ajustes, COMPILER_VERSION),
                spec_hash: b.escena.as_ref().map(|e| e.spec_hash.clone()),
                png_hash: b
                    .escena
                    .as_ref()
                    .and_then(|e| e.png.as_ref())
                    .map(|x| x.sha256.clone()),
            })
            .collect())
    }

    async fn get_scene(&self, id: &ProjectId, beat: &BeatId) -> Result<Beat, FerimentyError> {
        let p = self.inner.load(id).await?;
        find(&p, beat).cloned()
    }

    async fn scene_brief(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        shot: ShotKind,
    ) -> Result<SceneBriefView, FerimentyError> {
        let p = self.inner.load(id).await?;
        let original = find(&p, beat)?;
        let after = shot == ShotKind::After;
        let scene = if after {
            original
                .active_split()
                .ok_or_else(|| FerimentyError::NotFound(format!("segundo plano de {beat}")))?
                .0
                .scene_after
                .as_ref()
        } else {
            original.escena.as_ref()
        };
        let tokens = tokens_for(&p.ajustes.estilo)?;
        let shot_beat = shot_beat(original, after);
        let compose_with = |findings: &[_]| {
            compose(&BriefInput {
                project: &p,
                beat: &shot_beat,
                shot,
                tokens: &tokens,
                findings,
            })
        };
        let base = compose_with(&[]);
        let direction = scene.and_then(|s| s.direction.clone());
        let direction_stale = direction
            .as_ref()
            .and_then(|d| d.brief_hash.as_deref())
            .is_some_and(|hash| hash != base.hash);
        // El hash identifica el contexto, no los avisos: es el que llevan la dirección y
        // `check_direction`, y contra el que se mide `direction_stale`.
        let mut brief = compose_with(&prior_findings(scene));
        brief.hash = base.hash;
        Ok(SceneBriefView {
            scene_authoring: p.ajustes.scene_authoring,
            brief,
            direction,
            direction_stale,
        })
    }

    async fn scene_prompt(
        &self,
        id: &ProjectId,
        beat: &BeatId,
    ) -> Result<ScenePromptView, FerimentyError> {
        let p = self.inner.load(id).await?;
        let b = find(&p, beat)?;
        let shot = if b.active_split().is_some() {
            ShotKind::Before
        } else {
            ShotKind::Single
        };
        let view = self.scene_brief(id, beat, shot).await?;
        let scene = b.escena.as_ref();
        Ok(ScenePromptView {
            scene_authoring: view.scene_authoring,
            director_prompt: render_director_input(&view.brief),
            author_prompt: view
                .direction
                .as_ref()
                .map(|d| render_author_input(&view.brief, d)),
            image_prompt: view.direction.as_ref().and_then(image_prompt),
            direction: view.direction,
            direction_stale: view.direction_stale,
            brief: view.brief,
            spec: scene.map(|s| s.spec.clone()),
            png: scene.and_then(|s| s.png.clone()),
            warnings: scene
                .and_then(|s| s.informe.as_ref())
                .map(|r| r.warnings.clone())
                .unwrap_or_default(),
            revisions: scene.map(revision_infos).unwrap_or_default(),
        })
    }

    async fn check_direction(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        direction: SceneDirection,
    ) -> Result<DirectionCheck, FerimentyError> {
        let p = self.inner.load(id).await?;
        let b = find(&p, beat)?;
        let (direction, warnings) = Self::prepare_direction(&p, b, direction)?;
        let shot = if b.active_split().is_some() {
            ShotKind::Before
        } else {
            ShotKind::Single
        };
        let tokens = tokens_for(&p.ajustes.estilo)?;
        let brief = compose(&BriefInput {
            project: &p,
            beat: &shot_beat(b, false),
            shot,
            tokens: &tokens,
            findings: &[],
        });
        Ok(DirectionCheck {
            author_prompt: render_author_input(&brief, &direction),
            image_prompt: image_prompt(&direction),
            direction,
            warnings,
        })
    }

    async fn regenerate_image_with_direction(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        direction: SceneDirection,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        let p = self.inner.load(id).await?;
        let (direction, warnings) = Self::prepare_direction(&p, find(&p, beat)?, direction)?;
        let job = self
            .launch(
                id,
                Plan::Redo {
                    beat: beat.clone(),
                    rewrite_narration: false,
                    image: Some(RegenMode::ApplyDirection(Box::new(direction))),
                    voice: false,
                    reason: "prompt_editado",
                },
            )
            .await?;
        Self::edit_outcome(&p, beat, Some(job), warnings)
    }

    async fn redo_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        what: RedoScene,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        if !(what.narracion || what.imagen || what.voz) {
            return Err(validation(vec![issue(
                "nothing_to_redo",
                "/",
                "Elige al menos una parte de la escena para rehacer.",
                Some("narracion, imagen o voz"),
            )]));
        }
        let p = self.inner.load(id).await?;
        find(&p, beat)?;
        let job = self
            .launch(
                id,
                Plan::Redo {
                    beat: beat.clone(),
                    rewrite_narration: what.narracion,
                    image: what.imagen.then_some(RegenMode::Llm),
                    voice: what.voz,
                    reason: "rehecha",
                },
            )
            .await?;
        Self::edit_outcome(&p, beat, Some(job), Vec::new())
    }

    async fn edit_narration(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        edit: NarrationEdit,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        let mut limit_issues = Vec::new();
        let clean = input::clean_text(
            "/texto",
            &edit.texto,
            TextKind::Block,
            input::limits().beat_narration_chars,
            false,
        );
        let text = match clean {
            Ok(c) => strip_sound_annotations(&c.text),
            Err(e) => {
                limit_issues.push(e);
                return Err(validation(limit_issues));
            }
        };
        let mut warnings = Vec::new();
        let words = count_words(&text);
        if words == 0 {
            warnings.push(info(
                "narration_empty",
                "/texto",
                "Sin texto narrado la escena queda en silencio de 1,5 s.",
            ));
        } else if words > NARRATION_WARN_WORDS {
            warnings.push(info(
                "narration_long",
                "/texto",
                format!(
                    "La narración tiene {words} palabras (unos {:.0} s): conviene dividir la escena.",
                    estimate_duration_seg(&text)
                ),
            ));
        }
        if !edit.regenerar_imagen {
            warnings.push(info(
                "image_not_regenerated",
                "/imagen",
                "La imagen se conserva tal cual; si ya no refleja lo que dice la narración, rehaz solo la imagen.",
            ));
        }
        let b = beat.clone();
        let t = text.clone();
        self.edit(id, move |p| {
            let i = pos(p, &b)?;
            let beat = &mut p.beats[i];
            if t.trim() == beat.texto_narracion.trim() {
                return Ok(((), Vec::new()));
            }
            beat.duracion_estimada_seg = estimate_duration_seg(&t);
            beat.texto_narracion = t;
            // El audio queda obsoleto por hash y se marca para que el estado lo muestre. La imagen
            // no depende de la narración: no se invalida. Los cortes por palabra ya no valen.
            if let Some(a) = beat.audio.as_mut() {
                a.input_hash.clear();
            }
            beat.visual_split = None;
            Ok((
                (),
                vec![EventKind::SceneEdited {
                    beat_id: b.clone(),
                    action: "narracion".into(),
                }],
            ))
        })
        .await?;
        let job = if edit.regenerar_voz || edit.regenerar_imagen {
            Some(
                self.launch(
                    id,
                    Plan::Redo {
                        beat: beat.clone(),
                        rewrite_narration: false,
                        image: edit.regenerar_imagen.then_some(RegenMode::Llm),
                        voice: edit.regenerar_voz,
                        reason: "narracion_editada",
                    },
                )
                .await?,
            )
        } else {
            None
        };
        let p = self.inner.load(id).await?;
        Self::edit_outcome(&p, beat, job, warnings)
    }

    async fn set_scene_voice(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        voice_id: Option<String>,
        regenerate: bool,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        if let Some(voice) = &voice_id
            && !self.voices().await?.iter().any(|v| &v.id == voice)
        {
            return Err(validation(vec![issue(
                "voice_unknown",
                "/voice_id",
                "Voz desconocida.",
                Some("elige una voz de GET /api/voces"),
            )]));
        }
        let b = beat.clone();
        self.edit(id, move |p| {
            let i = pos(p, &b)?;
            p.beats[i].voz = voice_id.map(VoiceRef::Builtin);
            Ok((
                (),
                vec![EventKind::SceneEdited {
                    beat_id: b.clone(),
                    action: "voz".into(),
                }],
            ))
        })
        .await?;
        let job = if regenerate {
            Some(
                self.launch(
                    id,
                    Plan::Redo {
                        beat: beat.clone(),
                        rewrite_narration: false,
                        image: None,
                        voice: true,
                        reason: "voz",
                    },
                )
                .await?,
            )
        } else {
            None
        };
        let p = self.inner.load(id).await?;
        Self::edit_outcome(&p, beat, job, Vec::new())
    }

    async fn revert_scene_image(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        revision: u32,
    ) -> Result<SceneEditOutcome, FerimentyError> {
        let p = self.inner.load(id).await?;
        let target = find(&p, beat)?
            .escena
            .as_ref()
            .and_then(|s| s.historial.iter().find(|r| r.n == revision))
            .cloned()
            .ok_or_else(|| FerimentyError::NotFound(format!("revisión {revision} de {beat}")))?;
        if let Some(png) = &target.png
            && !self.inner.d.artifacts.exists(id, &png.ruta).await
        {
            return Err(FerimentyError::NotFound(format!(
                "el PNG de la revisión {revision} ya no está en el disco"
            )));
        }
        let now = self.inner.d.clock.now();
        let b = beat.clone();
        let ready = self
            .edit(id, move |p| {
                let i = pos(p, &b)?;
                let scene = p.beats[i]
                    .escena
                    .as_mut()
                    .ok_or_else(|| FerimentyError::NotFound(format!("escena de {b}")))?;
                let n = scene.next_revision();
                let current = scene.to_revision(n, "restaurada", now);
                scene.historial.retain(|r| r.n != target.n);
                scene.historial.push(current);
                let extra = scene
                    .historial
                    .len()
                    .saturating_sub(ferimenty_domain::MAX_SCENE_REVISIONS);
                scene.historial.drain(..extra);
                scene.spec = target.spec;
                scene.direction = target.direction;
                scene.spec_hash = target.spec_hash;
                scene.origen = target.origen;
                scene.intentos = target.intentos;
                scene.estado = target.estado;
                scene.informe = target.informe;
                scene.png = target.png;
                let mut events = vec![EventKind::SceneEdited {
                    beat_id: b.clone(),
                    action: "revertir".into(),
                }];
                if promote_complete_scenes(p) {
                    events.push(EventKind::StateChanged {
                        from: PipelineState::AudioListo,
                        to: PipelineState::ImagenesListas,
                    });
                }
                Ok(((), events))
            })
            .await;
        ready?;
        let p = self.inner.load(id).await?;
        let mut warnings = Vec::new();
        if png_is_stale(find(&p, beat)?, &p.ajustes, COMPILER_VERSION) {
            warnings.push(info(
                "image_stale",
                "/png",
                "La imagen restaurada se hizo con otro estilo o compilador: recaptúrala para usarla.",
            ));
        }
        Self::edit_outcome(&p, beat, None, warnings)
    }

    async fn submit_scene_spec(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        spec: serde_json::Value,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        self.submit_scene_spec_with_level(id, beat, spec, ValidateLevel::Schema, expected_version)
            .await
    }

    async fn submit_scene_spec_with_level(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        spec: serde_json::Value,
        level: ValidateLevel,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        let inner = &self.inner;
        let spec_bytes = spec.to_string().len();
        if spec_bytes > input::limits().scene_spec_bytes {
            return Err(validation(vec![issue(
                "too_long",
                "/spec",
                format!(
                    "la spec ocupa {spec_bytes} bytes; el máximo es {}",
                    input::limits().scene_spec_bytes
                ),
                Some("reduce el SVG del fragmento o el texto de la escena"),
            )]));
        }
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        if let Some(e) = expected_version
            && e != p.version
        {
            return Err(FerimentyError::Conflict {
                expected: e,
                actual: p.version,
            });
        }
        let i = pos(&p, beat)?;
        let style = p.ajustes.estilo.clone();
        let mut extra = Vec::new();
        if spec["beat_id"].as_str() != Some(beat.as_str()) {
            extra.push(issue(
                "bad_beat",
                "/beat_id",
                format!("la spec debe llevar beat_id = {beat}"),
                Some("beat_id debe coincidir con el beat de la petición"),
            ));
        }
        let (parsed, mut report) = match check_spec(&spec, &style) {
            Ok((s, r)) => (Some(s), r),
            Err((errors, _)) => (
                None,
                ValidationReport {
                    ok: false,
                    errors,
                    ..ValidationReport::default()
                },
            ),
        };
        if !extra.is_empty() {
            report.errors.extend(extra);
            report.ok = false;
        }
        let Some(spec) = parsed.filter(|_| report.ok) else {
            return Ok(SceneSubmitReport {
                ok: false,
                validation: report,
                spec_hash: None,
                auto_fixes_applied: Vec::new(),
                png: None,
            });
        };
        // Nunca se guarda un dibujo de escena sin pasar por el saneador, venga de donde venga la spec.
        let mut spec = spec;
        if let Some(art) = spec.art.take() {
            let wrapped = format!("<svg viewBox=\"{}\">{}</svg>", art.viewbox, art.svg);
            match ferimenty_scene::sanitize_art_stored_for(
                &wrapped,
                style.size(),
                p.ajustes.cinematic(),
            ) {
                Ok(clean) => {
                    if let Some(m) = &art.motion
                        && let Err(errors) = ferimenty_scene::check_art_motion_for(
                            &clean.svg,
                            &clean.viewbox,
                            m,
                            p.ajustes.cinematic(),
                        )
                    {
                        return Ok(SceneSubmitReport {
                            ok: false,
                            validation: ValidationReport {
                                ok: false,
                                errors,
                                ..ValidationReport::default()
                            },
                            spec_hash: None,
                            auto_fixes_applied: Vec::new(),
                            png: None,
                        });
                    }
                    spec.art = Some(ferimenty_domain::SceneArt {
                        viewbox: clean.viewbox,
                        svg: clean.svg,
                        motion: art.motion,
                    });
                }
                Err(errors) => {
                    return Ok(SceneSubmitReport {
                        ok: false,
                        validation: ValidationReport {
                            ok: false,
                            errors,
                            ..ValidationReport::default()
                        },
                        spec_hash: None,
                        auto_fixes_applied: Vec::new(),
                        png: None,
                    });
                }
            }
        }
        let sh = spec_hash(&spec);
        let had_png = p.beats[i].escena.as_ref().is_some_and(|e| e.png.is_some());
        // El PNG anterior se conserva (obsoleto por hash) hasta recapturar.
        let prev_png = p.beats[i].escena.as_ref().and_then(|e| e.png.clone());
        let fixes = report.auto_fixes.clone();
        // La escena que se reemplaza pasa al historial (nunca se pierde); un guardado sin cambios no.
        let mut historial = p.beats[i]
            .escena
            .as_ref()
            .map(|s| s.historial.clone())
            .unwrap_or_default();
        if let Some(prev) = p.beats[i].escena.as_ref().filter(|s| s.spec_hash != sh) {
            historial.push(prev.to_revision(
                prev.next_revision(),
                "spec_manual",
                inner.d.clock.now(),
            ));
            let extra = historial
                .len()
                .saturating_sub(ferimenty_domain::MAX_SCENE_REVISIONS);
            historial.drain(..extra);
        }
        p.beats[i].escena = Some(SceneState {
            historial,
            direction: None,
            spec,
            spec_hash: sh.clone(),
            origen: SceneOrigin::Manual,
            intentos: 0,
            estado: if report.warnings.is_empty() {
                SceneStatus::Valida
            } else {
                SceneStatus::ConAdvertencias
            },
            informe: Some(report.clone()),
            png: prev_png,
        });
        let mut new_png = None;
        if level == ValidateLevel::Full {
            let rel = format!("png/{}-{}.png", beat.scene_id(), inner.d.ids.new_id());
            let cap = self
                .capture_beat(&p, &p.beats[i], 1, &rel, &mut report)
                .await;
            let cap = match cap {
                Ok(capture) => capture,
                Err(err) => {
                    self.remove_capture(id, &rel).await;
                    return Err(err);
                }
            };

            if !report.ok {
                self.remove_capture(id, &rel).await;
                return Ok(SceneSubmitReport {
                    ok: false,
                    validation: report,
                    spec_hash: None,
                    auto_fixes_applied: fixes,
                    png: None,
                });
            }
            if let Some(scene) = &p.beats[i].escena
                && let Some(help) = &scene.spec.bg.assistance
            {
                report.metrics["assisted_background"] = json!({
                    "place": help.place,
                    "source": if scene.spec.bg.local_png.is_some() { "local_png" } else { "vector" },
                    "contacts": help.contacts.len()
                });
            }
            let png = make_png(&p, &sh, rel, cap);
            let scene = p.beats[i].escena.as_mut().expect("escena recién validada");
            scene.png = Some(png.clone());
            scene.informe = Some(report.clone());
            if !report.warnings.is_empty() {
                scene.estado = SceneStatus::ConAdvertencias;
            } else if scene.estado == SceneStatus::Valida {
                scene.estado = SceneStatus::Capturada;
            }
            new_png = Some(png);
        }
        let ready = promote_complete_scenes(&mut p);
        if let Err(err) = inner.save(&mut p).await {
            if let Some(png) = &new_png {
                self.remove_capture(id, &png.ruta).await;
            }
            return Err(err);
        }
        if ready {
            self.emit_scenes_ready(id).await;
        }
        if had_png && new_png.is_none() {
            inner
                .bus
                .emit(
                    id,
                    None,
                    EventKind::SceneStale {
                        beat_id: beat.clone(),
                    },
                )
                .await;
        }
        Ok(SceneSubmitReport {
            ok: true,
            validation: report,
            spec_hash: Some(sh),
            auto_fixes_applied: fixes,
            png: new_png,
        })
    }

    async fn validate_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        level: ValidateLevel,
    ) -> Result<ValidationReport, FerimentyError> {
        let p = self.inner.load(id).await?;
        let b = find(&p, beat)?;
        let sc = b
            .escena
            .as_ref()
            .ok_or_else(|| FerimentyError::NotFound(format!("el beat {beat} no tiene escena")))?;
        let mut report = validate_spec(&json!(sc.spec), &p.ajustes.estilo);
        if level == ValidateLevel::Full && report.ok {
            let rel = format!("tmp/validate_{}.png", b.id.scene_id());
            self.capture_beat(&p, b, 1, &rel, &mut report).await?;
        }
        Ok(report)
    }

    async fn capture_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        scale: u32,
    ) -> Result<PngArtifact, FerimentyError> {
        self.capture_scene_with_report(id, beat, scale)
            .await
            .map(|(png, _)| png)
    }

    async fn capture_scene_with_report(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        scale: u32,
    ) -> Result<(PngArtifact, ValidationReport), FerimentyError> {
        let inner = &self.inner;
        if !(1..=2).contains(&scale) {
            return Err(validation(vec![issue(
                "bad_scale",
                "/scale",
                "scale debe ser 1 o 2",
                None,
            )]));
        }
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        let i = pos(&p, beat)?;
        let sid = p.beats[i].id.scene_id();
        let mut rel = if scale == 1 {
            format!("png/{sid}.png")
        } else {
            format!("png/{sid}@{scale}x.png")
        };
        // No se sobrescribe un PNG que una revisión archivada todavía referencia.
        if p.beats[i].escena.as_ref().is_some_and(|s| {
            s.historial
                .iter()
                .any(|r| r.png.as_ref().is_some_and(|x| x.ruta == rel))
        }) {
            rel = format!("png/{sid}-{}.png", inner.d.ids.new_id());
        }
        let scene = p.beats[i].escena.as_ref().expect("escena capturada");
        let mut report = scene.informe.clone().unwrap_or_default();
        let cap = self
            .capture_beat(&p, &p.beats[i], scale, &rel, &mut report)
            .await?;
        let png = make_png(&p, &scene.spec_hash, rel, cap);
        if scale == 1 {
            if let Some(e) = p.beats[i].escena.as_mut() {
                e.png = Some(png.clone());
                e.informe = Some(report.clone());
                if e.estado != SceneStatus::Respaldo {
                    e.estado = if report.warnings.is_empty() {
                        SceneStatus::Capturada
                    } else {
                        SceneStatus::ConAdvertencias
                    };
                }
            }
            let ready = promote_complete_scenes(&mut p);
            inner.save(&mut p).await?;
            if ready {
                self.emit_scenes_ready(id).await;
            }
        }
        Ok((png, report))
    }

    async fn regenerate_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        mode: RegenMode,
    ) -> Result<JobId, FerimentyError> {
        if let RegenMode::ApplySpec(spec) = &mode {
            let p = self.inner.load(id).await?;
            let b = find(&p, beat)?;
            precheck_apply(spec, b, &p.ajustes.estilo)?;
        }
        self.launch(
            id,
            Plan::Scene {
                beat: beat.clone(),
                mode,
            },
        )
        .await
    }

    async fn regenerate_voice(
        &self,
        id: &ProjectId,
        beat: &BeatId,
    ) -> Result<JobId, FerimentyError> {
        self.launch(id, Plan::Voice { beat: beat.clone() }).await
    }

    async fn edit_beat(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        patch: BeatPatch,
    ) -> Result<Beat, FerimentyError> {
        let beat = beat.clone();
        let mut limit_issues = Vec::new();
        let clean = input::clean_beat_fields(
            "",
            patch.texto_narracion.as_deref(),
            patch.concepto.as_deref(),
            patch.personajes_presentes.as_deref(),
            &mut limit_issues,
        );
        if !limit_issues.is_empty() {
            return Err(validation(limit_issues));
        }
        let patch = BeatPatch {
            texto_narracion: clean.narration,
            concepto: clean.concept,
            personajes_presentes: clean.characters,
            ..patch
        };
        self.edit(id, move |p| {
            let i = pos(p, &beat)?;
            if let Some(c) = &patch.concepto
                && count_words(c) > CONCEPT_MAX_WORDS
            {
                return Err(validation(vec![issue(
                    "concept_too_long",
                    "/concepto",
                    format!("el concepto tiene más de {CONCEPT_MAX_WORDS} palabras"),
                    Some("concepto <= 8 palabras"),
                )]));
            }
            let mut narration_changed = false;
            let mut spec_changed = false;
            {
                let b = &mut p.beats[i];
                if let Some(t) = &patch.texto_narracion {
                    let t = strip_sound_annotations(t);
                    if t.trim() != b.texto_narracion.trim() {
                        narration_changed = true;
                        b.duracion_estimada_seg = estimate_duration_seg(&t);
                        b.texto_narracion = t;
                    }
                }
                if let Some(c) = &patch.concepto {
                    spec_changed |= b.concepto != c.trim();
                    b.concepto = c.trim().to_string();
                }
                if let Some(t) = patch.tipo {
                    spec_changed |= b.tipo != t;
                    b.tipo = t;
                }
                if let Some(e) = patch.emocion {
                    spec_changed |= b.emocion != e;
                    b.emocion = e;
                }
                if let Some(f) = patch.fase {
                    spec_changed |= b.fase != f;
                    b.fase = f;
                }
                if let Some(pp) = &patch.personajes_presentes {
                    spec_changed |= &b.personajes_presentes != pp;
                    b.personajes_presentes = pp.clone();
                }
            }
            let mut marks = Vec::new();
            if narration_changed {
                marks.extend(state::invalidate_for_narration_edit(p, beat.as_str()));
            } else if spec_changed {
                marks.extend(state::invalidate_for_spec_edit(p, beat.as_str()));
            }
            let events = if marks.is_empty() {
                Vec::new()
            } else {
                vec![EventKind::SceneStale {
                    beat_id: beat.clone(),
                }]
            };
            Ok((p.beats[i].clone(), events))
        })
        .await
    }

    async fn add_beat(
        &self,
        id: &ProjectId,
        after: Option<BeatId>,
        input: BeatInput,
    ) -> Result<BeatId, FerimentyError> {
        let input = clean_beat_inputs(vec![input])?.remove(0);
        self.edit(id, move |p| {
            need_beats(p)?;
            if p.planned_image_count() >= p.ajustes.nodos_objetivo as usize {
                return Err(validation(vec![image_budget_issue(
                    p.ajustes.nodos_objetivo,
                )]));
            }
            let at = match &after {
                Some(a) => pos(p, a)? + 1,
                None => p.beats.len(),
            };
            let bid = allocate_beat_id(p);
            let texto = strip_sound_annotations(&input.texto_narracion);
            p.beats.insert(
                at,
                Beat {
                    id: bid.clone(),
                    duracion_estimada_seg: estimate_duration_seg(&texto),
                    texto_narracion: texto,
                    concepto: input.concepto.trim().to_string(),
                    tipo: input.tipo,
                    emocion: input.emocion,
                    fase: input.fase,
                    personajes_presentes: input.personajes_presentes,
                    audio: None,
                    escena: None,
                    visual_split: None,
                    voz: None,
                },
            );
            if p.personajes.is_empty() {
                let story: Vec<&str> = p.beats.iter().map(|b| b.texto_narracion.as_str()).collect();
                p.personajes = crate::segmenter::default_characters(&story.join(" "));
            }
            Ok((bid, Vec::new()))
        })
        .await
    }

    async fn delete_beat(&self, id: &ProjectId, beat: &BeatId) -> Result<(), FerimentyError> {
        let beat = beat.clone();
        self.edit(id, move |p| {
            let i = pos(p, &beat)?;
            p.beats.remove(i);
            Ok(((), Vec::new()))
        })
        .await
    }

    async fn reorder_beats(
        &self,
        id: &ProjectId,
        order: Vec<BeatId>,
    ) -> Result<(), FerimentyError> {
        let max = input::limits().beats_max.saturating_mul(2);
        let mut limit_issues: Vec<ValidationIssue> = order
            .iter()
            .take(max)
            .enumerate()
            .filter_map(|(i, b)| input::check_beat_id(&format!("/orden/{i}"), b.as_str()).err())
            .collect();
        if order.len() > max {
            limit_issues.push(issue(
                "too_many",
                "/orden",
                format!("el orden tiene {} ids; el máximo es {max}", order.len()),
                None,
            ));
        }
        if !limit_issues.is_empty() {
            return Err(validation(limit_issues));
        }
        self.edit(id, move |p| {
            let ids: Vec<String> = order.iter().map(|b| b.to_string()).collect();
            reorder_beats(&mut p.beats, &ids)?;
            Ok(((), Vec::new()))
        })
        .await
    }
}
