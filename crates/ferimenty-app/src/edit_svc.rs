//! `SceneEditService`: edición de beats/escenas. Editar la narración invalida audio y PNG por hash
//! (nunca se borra); editar la spec invalida solo el PNG (docs/14 §3.2).

use crate::core::{App, Plan};
use crate::stages::scenes::{check_spec, precheck_apply, tokens_for};
use crate::stages::{issue, validation};
use crate::tags;
use async_trait::async_trait;
use ferimenty_domain::logic::hash::{png_is_stale, scene_input_hash};
use ferimenty_domain::logic::llm_text::strip_sound_annotations;
use ferimenty_domain::logic::state;
use ferimenty_domain::logic::timeline::{
    allocate_beat_id, count_words, estimate_duration_seg, reorder_beats,
};
use ferimenty_domain::logic::validate::CONCEPT_MAX_WORDS;
use ferimenty_domain::{
    Beat, BeatId, CancelToken, EventKind, FerimentyError, JobId, PipelineState, PngArtifact,
    Project, ProjectId, SceneOrigin, SceneState, SceneStatus, ValidationReport,
};
use ferimenty_playbook::AssetCatalog;
use ferimenty_ports::{
    BeatInput, BeatPatch, CaptureLevel, CaptureRequest, CaptureResult, RegenMode, SceneEditService,
    SceneSubmitReport, SceneSummary, ValidateLevel,
};
use ferimenty_scene::{COMPILER_VERSION, compile_to_html, spec_hash, validate_spec};
use serde_json::json;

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

fn need_beats(p: &Project) -> Result<(), FerimentyError> {
    if state::rank(p.estado) < state::rank(PipelineState::Segmentado) {
        return Err(FerimentyError::InvalidTransition {
            from: p.estado,
            to: PipelineState::Segmentado,
        });
    }
    Ok(())
}

impl App {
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
    ) -> Result<CaptureResult, FerimentyError> {
        let inner = &self.inner;
        let sc = beat.escena.as_ref().ok_or_else(|| {
            FerimentyError::NotFound(format!("el beat {} no tiene escena", beat.id))
        })?;
        let tokens = tokens_for(&p.ajustes.estilo)?;
        let guard = inner.gate(tags::CHROMIUM).await?;
        let compiled = compile_to_html(&sc.spec, &tokens, AssetCatalog::embedded());
        let out_png = inner.path(&p.id, rel).await?;
        let assets_dir = inner.path(&p.id, "assets").await?;
        let _ = tokio::fs::create_dir_all(&assets_dir).await;
        let (width, height) = compiled.expected_size;
        let r = inner
            .d
            .capturer
            .capture(
                CaptureRequest {
                    html: compiled.html,
                    assets_dir,
                    width,
                    height,
                    scale,
                    out_png,
                    level: CaptureLevel::DomAndPixels,
                },
                &CancelToken::new(),
            )
            .await;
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

    /// Valida + autofix. No captura (el trait no lleva `level`): usa `capture_scene` después.
    async fn submit_scene_spec(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        spec: serde_json::Value,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        let inner = &self.inner;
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
        let sh = spec_hash(&spec);
        let had_png = p.beats[i].escena.as_ref().is_some_and(|e| e.png.is_some());
        // El PNG anterior se conserva (obsoleto por hash) hasta recapturar.
        let prev_png = p.beats[i].escena.as_ref().and_then(|e| e.png.clone());
        let fixes = report.auto_fixes.clone();
        p.beats[i].escena = Some(SceneState {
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
        inner.save(&mut p).await?;
        if had_png {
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
            png: None,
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
            let cap = self.capture_beat(&p, b, 1, &rel).await?;
            for i in cap.issues {
                report.errors.push(i);
            }
            report.ok = report.errors.is_empty();
            report.metrics = json!({ "dom": cap.dom_metrics, "pixels": cap.pixel_metrics });
        }
        Ok(report)
    }

    async fn capture_scene(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        scale: u32,
    ) -> Result<PngArtifact, FerimentyError> {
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
        let rel = if scale == 1 {
            format!("png/{sid}.png")
        } else {
            format!("png/{sid}@{scale}x.png")
        };
        let cap = self.capture_beat(&p, &p.beats[i], scale, &rel).await?;
        let sh = p.beats[i]
            .escena
            .as_ref()
            .map(|e| e.spec_hash.clone())
            .unwrap_or_default();
        let png = PngArtifact {
            ruta: rel,
            ancho: cap.width,
            alto: cap.height,
            sha256: cap.sha256,
            input_hash: scene_input_hash(&sh, &p.ajustes, COMPILER_VERSION),
        };
        if scale == 1 {
            if let Some(e) = p.beats[i].escena.as_mut() {
                e.png = Some(png.clone());
                if matches!(
                    e.estado,
                    SceneStatus::Valida | SceneStatus::Pendiente | SceneStatus::Fallida
                ) {
                    e.estado = SceneStatus::Capturada;
                }
            }
            inner.save(&mut p).await?;
        }
        Ok(png)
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
        self.edit(id, move |p| {
            need_beats(p)?;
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
                },
            );
            if p.personajes.is_empty() {
                p.personajes = crate::segmenter::default_characters();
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
        self.edit(id, move |p| {
            let ids: Vec<String> = order.iter().map(|b| b.to_string()).collect();
            reorder_beats(&mut p.beats, &ids)?;
            Ok(((), Vec::new()))
        })
        .await
    }
}
