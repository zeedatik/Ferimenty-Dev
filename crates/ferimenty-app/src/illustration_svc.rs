//! `IllustrationService`: el trabajo que se le deja a una IA externa (modos híbrido, optimizado y detallado).
//!
//! La app no llama a ninguna IA: calcula qué escenas le tocan, con su motivo y el estilo propio de la persona, y
//! recibe cada dibujo como un SVG. Ese SVG pasa por el mismo saneador que el dibujo local (solo formas básicas y
//! colores de la paleta, sin scripts), se compone como protagonista de la escena y se captura de nuevo.

use crate::core::App;
use crate::stages::scenes::tokens_for;
use crate::stages::{issue, validation};
use async_trait::async_trait;
use ferimenty_domain::logic::marks::{auto_marks, clear_mark, merge_marks};
use ferimenty_domain::{
    AiMode, Anchor, BeatId, Composition, FerimentyError, Fragment, MarkReason, ProjectId, PropRef,
    ResolvedBy, SceneMark, SceneResolution, ShotScale, Template, ValidationReport,
};
use ferimenty_ports::{
    IllustrationRules, IllustrationService, IllustrationTask, IllustrationTasks, SceneEditService,
    SceneSubmitReport, ValidateLevel,
};
use ferimenty_scene::{
    DRAWN_PROP_ID, FRAGMENT_MAX_BYTES, FRAGMENT_MAX_NODES, fragment_allowed_tags, sanitize_svg,
};

fn hex32(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

#[async_trait]
impl IllustrationService for App {
    async fn refresh_marks(&self, id: &ProjectId) -> Result<Vec<SceneMark>, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        let merged = merge_marks(&p.ajustes.ia.marks, auto_marks(&p.beats), &p.beats);
        if merged != p.ajustes.ia.marks {
            p.ajustes.ia.marks = merged.clone();
            inner.save(&mut p).await?;
        }
        Ok(merged)
    }

    async fn set_manual_marks(
        &self,
        id: &ProjectId,
        beats: Vec<BeatId>,
    ) -> Result<Vec<SceneMark>, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        if let Some(missing) = beats.iter().find(|b| !p.beats.iter().any(|x| &x.id == *b)) {
            return Err(FerimentyError::NotFound(format!("beat {missing}")));
        }
        let manual: Vec<SceneMark> = beats
            .iter()
            .map(|b| SceneMark {
                beat_id: b.as_str().to_owned(),
                reason: MarkReason::Manual,
                auto: false,
            })
            .collect();
        let merged = merge_marks(&manual, auto_marks(&p.beats), &p.beats);
        if merged != p.ajustes.ia.marks {
            p.ajustes.ia.marks = merged.clone();
            inner.save(&mut p).await?;
        }
        Ok(merged)
    }

    async fn illustration_tasks(
        &self,
        id: &ProjectId,
    ) -> Result<IllustrationTasks, FerimentyError> {
        let p = self.inner.load(id).await?;
        let mode = p.ajustes.ia.mode;
        // Las marcas se calculan sin guardar: pedir las tareas es de solo lectura.
        let marks = merge_marks(&p.ajustes.ia.marks, auto_marks(&p.beats), &p.beats);
        let tokens = tokens_for(&p.ajustes.estilo)?;
        let (width, height) = p.ajustes.estilo.size();
        let tasks = p
            .beats
            .iter()
            .enumerate()
            .filter_map(|(index, beat)| {
                let mark = marks.iter().find(|m| m.beat_id == beat.id.as_str());
                // Híbrido: solo lo marcado. Optimizado y detallado: la IA externa ilustra todo.
                if mode == AiMode::Hibrido && mark.is_none() {
                    return None;
                }
                let scene = beat.escena.as_ref();
                let direction = scene.and_then(|s| s.direction.as_ref());
                Some(IllustrationTask {
                    beat_id: beat.id.as_str().to_owned(),
                    scene_id: beat.id.scene_id(),
                    order: index as u32 + 1,
                    reason: mark.map(|m| m.reason),
                    auto: mark.map(|m| m.auto),
                    narration: beat.texto_narracion.clone(),
                    concept: beat.concepto.clone(),
                    subject: direction
                        .and_then(|d| d.subject.as_ref().map(|s| s.name.clone()))
                        .or_else(|| {
                            direction
                                .and_then(|d| d.visual_action.as_ref().map(|a| a.subject.clone()))
                        })
                        .filter(|s| !s.trim().is_empty()),
                    ready: scene.is_some(),
                    current_png: scene.and_then(|s| s.png.as_ref().map(|png| png.ruta.clone())),
                })
            })
            .collect();
        let mut palette: Vec<String> = tokens.colors.keys().cloned().collect();
        palette.sort();
        Ok(IllustrationTasks {
            mode,
            style: p.ajustes.ia.style.clone(),
            width,
            height,
            rules: IllustrationRules {
                viewbox: "0 0 100 100".into(),
                max_bytes: FRAGMENT_MAX_BYTES,
                max_nodes: FRAGMENT_MAX_NODES,
                allowed_elements: fragment_allowed_tags().iter().map(|t| (*t).to_owned()).collect(),
                palette,
                notes: vec![
                    "Dibuja un solo sujeto grande y centrado: es el protagonista de la escena.".into(),
                    "Colores solo como var(--tok-NOMBRE) con un nombre de la paleta; sin texto, scripts, imágenes ni estilos externos.".into(),
                    "Si hay estilo propio, sigue la descripción y las imágenes de referencia (get_style_reference).".into(),
                ],
            },
            tasks,
        })
    }

    async fn submit_illustration(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg_text: String,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        let clean = match sanitize_svg(&svg_text) {
            Ok(clean) => clean,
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
        };
        let p = self.inner.load(id).await?;
        let scene = p
            .beats
            .iter()
            .find(|b| &b.id == beat)
            .ok_or_else(|| FerimentyError::NotFound(format!("beat {beat}")))?
            .escena
            .as_ref()
            .ok_or_else(|| {
                validation(vec![issue(
                    "scene_not_ready",
                    "/scene",
                    "la escena todavía no tiene spec: no hay dónde poner el dibujo",
                    Some("genera las escenas (run_stage scenes) antes de entregar la ilustración"),
                )])
            })?;
        // El dibujo de la IA externa es el protagonista: se compone como el dibujo libre local (un solo sujeto,
        // en primer plano y centrado, sin personajes ni otros objetos).
        let mut spec = scene.spec.clone();
        spec.template = Template::PropFocus;
        spec.cast.clear();
        spec.marks.clear();
        spec.props = vec![PropRef {
            id: DRAWN_PROP_ID.into(),
            slot: "center".into(),
            tint: None,
        }];
        spec.hero = "props.0".into();
        spec.fragment = Some(Fragment {
            slot: "center".into(),
            viewbox: "0 0 100 100".into(),
            svg: clean,
        });
        spec.framing = None;
        spec.motion = None;
        spec.composition = Some(Composition {
            shot: ShotScale::PrimerPlano,
            anchor: Anchor::Center,
            floor: false,
            staging: None,
            rider_look: None,
            note_number: None,
        });
        spec.resolution = Some(SceneResolution {
            resolved_by: ResolvedBy::Free,
            placeholder: None,
        });
        let value = serde_json::to_value(&spec)
            .map_err(|e| FerimentyError::Internal(format!("spec de la ilustración: {e}")))?;
        let report = self
            .submit_scene_spec_with_level(id, beat, value, ValidateLevel::Full, expected_version)
            .await?;
        if report.ok {
            // Entregada: la escena deja de estar marcada.
            let mut p = self.inner.load(id).await?;
            let before = p.ajustes.ia.marks.len();
            clear_mark(&mut p.ajustes.ia.marks, beat.as_str());
            if p.ajustes.ia.marks.len() != before {
                self.inner.save(&mut p).await?;
            }
        }
        Ok(report)
    }

    async fn style_reference(
        &self,
        id: &ProjectId,
        reference_id: &str,
    ) -> Result<(String, Vec<u8>), FerimentyError> {
        let missing = || FerimentyError::NotFound("referencia de estilo".into());
        if !hex32(reference_id) {
            return Err(missing());
        }
        let p = self.inner.load(id).await?;
        let reference = p
            .ajustes
            .ia
            .style
            .as_ref()
            .and_then(|s| s.references.iter().find(|r| r.id == reference_id))
            .ok_or_else(missing)?;
        let ext = match reference.mime.as_str() {
            "image/jpeg" => "jpg",
            "image/webp" => "webp",
            _ => "png",
        };
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, &format!("estilo/{reference_id}.{ext}"))
            .await?;
        let bytes = tokio::fs::read(path).await.map_err(|_| missing())?;
        Ok((reference.mime.clone(), bytes))
    }
}
