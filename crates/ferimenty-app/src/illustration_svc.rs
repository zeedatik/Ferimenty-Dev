//! `IllustrationService`: el trabajo que se le deja a una IA externa (modos híbrido, optimizado y detallado).
//!
//! La app no llama a ninguna IA: calcula qué escenas le tocan, con su motivo y el estilo propio de la persona, y
//! recibe cada dibujo como un SVG. Ese SVG pasa por el mismo saneador que el dibujo local (solo formas básicas y
//! colores de la paleta, sin scripts), se compone como protagonista de la escena y se captura de nuevo.

use crate::core::App;
use crate::stages::scenes::tokens_for;
use crate::stages::{issue, validation};
use async_trait::async_trait;
use ferimenty_domain::logic::hash::sha256_hex;
use ferimenty_domain::logic::marks::{auto_marks, clear_mark, merge_marks};
use ferimenty_domain::{
    AiMode, Anchor, BeatId, Composition, FerimentyError, Fragment, MarkReason, ProjectId, PropRef,
    ResolvedBy, SceneArt, SceneMark, SceneResolution, ShotScale, Template, ValidationReport,
};
use ferimenty_ports::{
    IllustrationRules, IllustrationService, IllustrationTask, IllustrationTasks, PlanRejection,
    PlanReport, SceneEditService, SceneSubmitReport, StyleLibraryImage, StyleLibraryItem,
    ValidateLevel,
};
use ferimenty_scene::{
    DRAWN_PROP_ID, FRAGMENT_MAX_BYTES, FRAGMENT_MAX_NODES, fragment_allowed_tags, sanitize_art,
    sanitize_svg,
};

/// Problemas de una biblioteca de piezas. `body`: además de las manos sueltas, exige que quien tiene cabeza tenga
/// brazos y piernas (se comprueba al dibujar, no al ir definiendo piezas).
fn asset_problems(ids: &[&String], body: bool) -> Vec<ferimenty_domain::ValidationIssue> {
    let low: Vec<String> = ids.iter().map(|i| i.to_lowercase()).collect();
    let has = |keys: &[&str]| low.iter().any(|l| keys.iter().any(|k| l.contains(k)));
    let mut out = Vec::new();
    let loose: Vec<&str> = ids
        .iter()
        .zip(&low)
        .filter(|(_, l)| {
            l.split(['-', '_'])
                .any(|w| matches!(w, "hand" | "hands" | "mano" | "manos"))
                && !(l.contains("arm") || l.contains("brazo"))
        })
        .map(|(i, _)| i.as_str())
        .collect();
    if !loose.is_empty() {
        out.push(issue(
            "art_assets_loose_hand",
            "/svg",
            format!("hay manos sueltas como pieza: {}", loose.join(", ")),
            Some("una mano va unida al brazo (la pieza del brazo ya trae su mano); una mano suelta flota sobre la escena. Si necesitas una mano que agarra algo, haz la pieza del brazo completo"),
        ));
    }
    if body && has(&["head", "cabeza"]) && !(has(&["arm", "brazo"]) && has(&["leg", "pierna"])) {
        out.push(issue(
            "art_assets_incomplete_body",
            "/svg",
            "los personajes tienen cabeza pero faltan brazos o piernas en la biblioteca",
            Some("define cada personaje con cabeza, torso, brazos y piernas como piezas separadas (skill ferimenty-cuerpos); sin ellos solo salen bustos"),
        ));
    }
    out
}

/// Carpeta reservada del almacén de artefactos para la biblioteca de estilos de la persona (no es un proyecto).
const STYLE_STORE: &str = "_estilos";
const STYLE_INDEX: &str = "biblioteca.json";
/// Máximo de estilos guardados.
const STYLE_LIBRARY_MAX: usize = 12;

/// Tipo y extensión por los primeros bytes (nunca por el nombre). SVG, HTML y lo demás quedan fuera.
fn sniff_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

fn ext_of(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    }
}

fn style_invalid(path: &str, message: &str) -> FerimentyError {
    validation(vec![issue("style_library", path, message, None)])
}

fn hex32(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

impl App {
    async fn read_style_index(&self) -> Result<Vec<StyleLibraryItem>, FerimentyError> {
        let d = &self.inner.d;
        let store = ProjectId::new(STYLE_STORE);
        let path = d.artifacts.resolve(&store, STYLE_INDEX).await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| FerimentyError::Internal(format!("biblioteca de estilos: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(FerimentyError::Internal(format!(
                "biblioteca de estilos: {e}"
            ))),
        }
    }

    async fn write_style_index(&self, items: &[StyleLibraryItem]) -> Result<(), FerimentyError> {
        let bytes = serde_json::to_vec_pretty(items)
            .map_err(|e| FerimentyError::Internal(format!("biblioteca de estilos: {e}")))?;
        let store = ProjectId::new(STYLE_STORE);
        self.inner
            .d
            .artifacts
            .put_bytes(&store, STYLE_INDEX, &bytes)
            .await
            .map(|_| ())
    }

    async fn read_art_assets(
        &self,
        id: &ProjectId,
    ) -> Result<std::collections::BTreeMap<String, String>, FerimentyError> {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, "arte/piezas.json")
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| FerimentyError::Internal(format!("piezas del proyecto: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(FerimentyError::Internal(format!(
                "piezas del proyecto: {e}"
            ))),
        }
    }

    /// Plan visual guardado (escena → plan).
    async fn read_plans(
        &self,
        id: &ProjectId,
    ) -> Result<
        std::collections::BTreeMap<String, ferimenty_domain::logic::art_plan::SceneBrief>,
        FerimentyError,
    > {
        let path = self.inner.d.artifacts.resolve(id, "arte/plan.json").await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| FerimentyError::Internal(format!("plan visual: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(FerimentyError::Internal(format!("plan visual: {e}"))),
        }
    }

    /// ¿Está el plan completo y con variedad? Devuelve lo que falta o falla.
    async fn plan_state(&self, id: &ProjectId) -> Result<PlanReport, FerimentyError> {
        let project = self.inner.load(id).await?;
        let plans = self.read_plans(id).await?;
        let order: Vec<String> = project
            .beats
            .iter()
            .map(|b| b.id.scene_id().to_string())
            .collect();
        let missing: Vec<String> = order
            .iter()
            .filter(|s| !plans.contains_key(*s))
            .cloned()
            .collect();
        let ordered: Vec<&ferimenty_domain::logic::art_plan::SceneBrief> =
            order.iter().filter_map(|s| plans.get(s)).collect();
        let problems = if missing.is_empty() {
            ferimenty_domain::logic::art_plan::check_plan(&ordered)
        } else {
            Vec::new()
        };
        let ready = missing.is_empty() && problems.is_empty();
        Ok(PlanReport {
            accepted: ordered.iter().map(|b| b.scene_id.clone()).collect(),
            rejected: Vec::new(),
            missing,
            problems,
            ready,
        })
    }

    async fn style_item(&self, id: &str) -> Result<(Vec<StyleLibraryItem>, usize), FerimentyError> {
        let items = self.read_style_index().await?;
        let at = hex32(id)
            .then(|| items.iter().position(|i| i.id == id))
            .flatten()
            .ok_or_else(|| FerimentyError::NotFound("estilo guardado".into()))?;
        Ok((items, at))
    }
}

#[async_trait]
impl IllustrationService for App {
    async fn plan_scene_visuals(
        &self,
        id: &ProjectId,
        briefs: Vec<ferimenty_domain::logic::art_plan::SceneBrief>,
    ) -> Result<PlanReport, FerimentyError> {
        let project = self.inner.load(id).await?;
        let order: Vec<String> = project
            .beats
            .iter()
            .map(|b| b.id.scene_id().to_string())
            .collect();
        let mut plans = self.read_plans(id).await?;
        let mut rejected = Vec::new();
        let mut accepted = Vec::new();
        for brief in briefs {
            let scene = brief.scene_id.clone();
            let Some(position) = order.iter().position(|s| *s == scene) else {
                rejected.push(PlanRejection {
                    scene_id: scene.clone(),
                    errors: vec![issue(
                        "plan_rejected",
                        &format!("/plans/{scene}"),
                        "esa escena no existe en el proyecto",
                        Some("usa los scene_id de list_scenes"),
                    )],
                });
                continue;
            };
            let previous = position.checked_sub(1).and_then(|p| plans.get(&order[p]));
            let errors = ferimenty_domain::logic::art_plan::check_brief(&brief, previous);
            if errors.is_empty() {
                plans.insert(scene.clone(), brief);
                accepted.push(scene);
            } else {
                rejected.push(PlanRejection {
                    scene_id: scene,
                    errors,
                });
            }
        }
        let bytes = serde_json::to_vec(&plans)
            .map_err(|e| FerimentyError::Internal(format!("plan visual: {e}")))?;
        self.inner
            .d
            .artifacts
            .put_bytes(id, "arte/plan.json", &bytes)
            .await?;
        let mut state = self.plan_state(id).await?;
        state.accepted = accepted;
        state.rejected = rejected;
        state.ready = state.ready && state.rejected.is_empty();
        Ok(state)
    }

    async fn scene_plans(
        &self,
        id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::logic::art_plan::SceneBrief>, FerimentyError> {
        let project = self.inner.load(id).await?;
        let plans = self.read_plans(id).await?;
        Ok(project
            .beats
            .iter()
            .filter_map(|b| plans.get(&b.id.scene_id()).cloned())
            .collect())
    }

    async fn define_art_assets(
        &self,
        id: &ProjectId,
        svg: String,
    ) -> Result<Vec<String>, FerimentyError> {
        self.inner.load(id).await?;
        let clean = ferimenty_scene::sanitize_assets(&svg).map_err(validation)?;
        let incoming = ferimenty_scene::split_assets(&clean);
        if incoming.is_empty() {
            return Err(validation(vec![issue(
                "art_assets_empty",
                "/svg",
                "no encontré ninguna pieza con id",
                Some(
                    "entrega <svg><defs><g id=\"ana-neutral\">…</g>…</defs></svg>: cada pieza lleva su id",
                ),
            )]));
        }
        // Se amplía lo que ya había; una pieza con el mismo id se reemplaza.
        let mut all = self.read_art_assets(id).await?;
        all.extend(incoming);
        let problems = asset_problems(&all.keys().collect::<Vec<_>>(), false);
        if !problems.is_empty() {
            return Err(validation(problems));
        }
        let total: usize = all.values().map(String::len).sum();
        if total > ferimenty_scene::ASSETS_MAX_BYTES {
            return Err(validation(vec![issue(
                "art_assets_too_large",
                "/svg",
                format!(
                    "las piezas del proyecto suman {total} bytes (máximo {})",
                    ferimenty_scene::ASSETS_MAX_BYTES
                ),
                Some("simplifica las piezas o reemplaza las que ya no uses"),
            )]));
        }
        let bytes = serde_json::to_vec(&all)
            .map_err(|e| FerimentyError::Internal(format!("piezas del proyecto: {e}")))?;
        self.inner
            .d
            .artifacts
            .put_bytes(id, "arte/piezas.json", &bytes)
            .await?;
        Ok(all.keys().cloned().collect())
    }

    async fn art_assets(&self, id: &ProjectId) -> Result<Vec<String>, FerimentyError> {
        self.inner.load(id).await?;
        Ok(self.read_art_assets(id).await?.keys().cloned().collect())
    }

    async fn style_library(&self) -> Result<Vec<StyleLibraryItem>, FerimentyError> {
        self.read_style_index().await
    }

    async fn style_library_save(
        &self,
        id: Option<&str>,
        name: &str,
        description: &str,
    ) -> Result<StyleLibraryItem, FerimentyError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(style_invalid(
                "/nombre",
                "el nombre va de 1 a 60 caracteres",
            ));
        }
        let description = description.trim();
        if description.chars().count() > ferimenty_domain::STYLE_DESCRIPTION_MAX
            || description.chars().any(|c| c.is_control() && c != '\n')
        {
            return Err(style_invalid(
                "/descripcion",
                "la descripción admite hasta 800 caracteres",
            ));
        }
        let mut items = self.read_style_index().await?;
        let saved = match id {
            Some(id) => {
                let (_, at) = self.style_item(id).await?;
                items[at].nombre = name.into();
                items[at].descripcion = description.into();
                items[at].clone()
            }
            None => {
                if items.len() >= STYLE_LIBRARY_MAX {
                    return Err(style_invalid(
                        "/nombre",
                        "ya hay 12 estilos guardados: borra uno para crear otro",
                    ));
                }
                let seed = format!("{}{name}", self.inner.d.ids.new_id());
                let item = StyleLibraryItem {
                    id: sha256_hex(seed.as_bytes())[..32].to_owned(),
                    nombre: name.into(),
                    descripcion: description.into(),
                    imagenes: Vec::new(),
                };
                items.push(item.clone());
                item
            }
        };
        self.write_style_index(&items).await?;
        Ok(saved)
    }

    async fn style_library_add_image(
        &self,
        id: &str,
        bytes: Vec<u8>,
    ) -> Result<StyleLibraryItem, FerimentyError> {
        if bytes.is_empty() || bytes.len() > ferimenty_domain::STYLE_REFERENCE_MAX_BYTES as usize {
            return Err(style_invalid("/imagen", "la imagen va de 1 byte a 5 MB"));
        }
        let Some((mime, ext)) = sniff_image(&bytes) else {
            return Err(style_invalid(
                "/imagen",
                "el archivo no es una imagen PNG, JPEG o WebP",
            ));
        };
        let (mut items, at) = self.style_item(id).await?;
        let image_id = sha256_hex(&bytes)[..32].to_owned();
        if items[at].imagenes.iter().any(|i| i.id == image_id) {
            return Ok(items[at].clone());
        }
        if items[at].imagenes.len() >= ferimenty_domain::STYLE_REFERENCES_MAX {
            return Err(style_invalid(
                "/imagen",
                "cada estilo admite hasta 4 imágenes",
            ));
        }
        let store = ProjectId::new(STYLE_STORE);
        self.inner
            .d
            .artifacts
            .put_bytes(&store, &format!("{id}/{image_id}.{ext}"), &bytes)
            .await?;
        items[at].imagenes.push(StyleLibraryImage {
            id: image_id,
            mime: mime.into(),
            bytes: bytes.len() as u32,
        });
        self.write_style_index(&items).await?;
        Ok(items[at].clone())
    }

    async fn style_library_remove_image(
        &self,
        id: &str,
        image_id: &str,
    ) -> Result<StyleLibraryItem, FerimentyError> {
        let (mut items, at) = self.style_item(id).await?;
        let pos = hex32(image_id)
            .then(|| items[at].imagenes.iter().position(|i| i.id == image_id))
            .flatten()
            .ok_or_else(|| FerimentyError::NotFound("imagen de estilo".into()))?;
        let removed = items[at].imagenes.remove(pos);
        let store = ProjectId::new(STYLE_STORE);
        self.inner
            .d
            .artifacts
            .remove_file(
                &store,
                &format!("{id}/{}.{}", removed.id, ext_of(&removed.mime)),
            )
            .await?;
        self.write_style_index(&items).await?;
        Ok(items[at].clone())
    }

    async fn style_library_delete(&self, id: &str) -> Result<(), FerimentyError> {
        let (mut items, at) = self.style_item(id).await?;
        let removed = items.remove(at);
        let store = ProjectId::new(STYLE_STORE);
        for image in &removed.imagenes {
            self.inner
                .d
                .artifacts
                .remove_file(
                    &store,
                    &format!("{id}/{}.{}", image.id, ext_of(&image.mime)),
                )
                .await?;
        }
        self.write_style_index(&items).await
    }

    async fn style_library_image(
        &self,
        id: &str,
        image_id: &str,
    ) -> Result<(String, Vec<u8>), FerimentyError> {
        let missing = || FerimentyError::NotFound("imagen de estilo".into());
        let (items, at) = self.style_item(id).await?;
        let image = hex32(image_id)
            .then(|| items[at].imagenes.iter().find(|i| i.id == image_id))
            .flatten()
            .ok_or_else(missing)?;
        let store = ProjectId::new(STYLE_STORE);
        let path = self
            .inner
            .d
            .artifacts
            .resolve(
                &store,
                &format!("{id}/{}.{}", image.id, ext_of(&image.mime)),
            )
            .await?;
        let bytes = tokio::fs::read(path).await.map_err(|_| missing())?;
        Ok((image.mime.clone(), bytes))
    }

    async fn style_library_apply(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<(), FerimentyError> {
        let (items, at) = self.style_item(id).await?;
        let item = items[at].clone();
        let mut references = Vec::new();
        for image in &item.imagenes {
            let (mime, bytes) = self.style_library_image(id, &image.id).await?;
            self.inner
                .d
                .artifacts
                .put_bytes(
                    project,
                    &format!("estilo/{}.{}", image.id, ext_of(&mime)),
                    &bytes,
                )
                .await?;
            references.push(ferimenty_domain::StyleReference {
                id: image.id.clone(),
                mime,
                bytes: bytes.len() as u32,
                sha256: sha256_hex(&bytes),
                name: item.nombre.clone(),
            });
        }
        let mut p = self.inner.load(project).await?;
        let description = (!item.descripcion.trim().is_empty()).then(|| item.descripcion.clone());
        p.ajustes.ia.style = Some(ferimenty_domain::StyleRequest {
            description,
            references,
        });
        self.inner.save(&mut p).await
    }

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
                    previous: p.beats[index.saturating_sub(2)..index]
                        .iter()
                        .map(|b| b.texto_narracion.clone())
                        .collect(),
                    next: p.beats.get(index + 1).map(|b| b.texto_narracion.clone()),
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

    async fn submit_scene_art(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg_text: String,
        motion: Option<ferimenty_domain::ArtMotion>,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        let p = self.inner.load(id).await?;
        let canvas = p.ajustes.estilo.size();
        let rejected_early = |errors| SceneSubmitReport {
            ok: false,
            validation: ValidationReport {
                ok: false,
                errors,
                ..ValidationReport::default()
            },
            spec_hash: None,
            auto_fixes_applied: Vec::new(),
            png: None,
        };
        // Antes de dibujar, la IA planea TODAS las escenas (qué se ve, plano, quién actúa, qué se mueve) y el plan
        // debe tener variedad: así no sale la misma composición en cada escena.
        let state = self.plan_state(id).await?;
        if !state.ready {
            let detail = if state.missing.is_empty() {
                format!(
                    "el plan visual tiene problemas: {}",
                    state.problems.join("; ")
                )
            } else {
                format!(
                    "faltan por planear {} escenas ({}{})",
                    state.missing.len(),
                    state
                        .missing
                        .iter()
                        .take(8)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", "),
                    if state.missing.len() > 8 { ", …" } else { "" }
                )
            };
            return Ok(rejected_early(vec![issue(
                "plan_needs_work",
                "/plan",
                detail,
                Some(
                    "planea todas las escenas con plan_scene_visuals (qué se ve, plano, quién actúa y qué se mueve en cada una, con variedad) y vuelve a entregar",
                ),
            )]));
        }
        let rejected = |errors| SceneSubmitReport {
            ok: false,
            validation: ValidationReport {
                ok: false,
                errors,
                ..ValidationReport::default()
            },
            spec_hash: None,
            auto_fixes_applied: Vec::new(),
            png: None,
        };
        let mut clean = match sanitize_art(&svg_text, canvas) {
            Ok(clean) => clean,
            Err(errors) => return Ok(rejected(errors)),
        };
        // Las piezas reutilizables del proyecto a las que la escena hace referencia se copian dentro de ella.
        let assets = self.read_art_assets(id).await?;
        let problems = asset_problems(&assets.keys().collect::<Vec<_>>(), true);
        if !problems.is_empty() {
            return Ok(rejected(problems));
        }
        clean.svg = match ferimenty_scene::expand_assets(
            &clean.svg,
            &assets,
            ferimenty_scene::EXPANDED_MAX_BYTES,
        ) {
            Ok(svg) => svg,
            Err(errors) => return Ok(rejected(errors)),
        };
        // Una escena completa tiene fondo en capas, sujeto con detalle y primer plano: con muy pocos elementos
        // es un icono suelto. Se cuenta ya con las piezas expandidas.
        let nodes = ferimenty_scene::count_nodes(&clean.svg);
        if nodes < ferimenty_scene::ART_MIN_NODES {
            return Ok(rejected(vec![issue(
                "art_rejected",
                "/svg",
                format!(
                    "la escena tiene solo {nodes} elementos y se pide un dibujo completo (mínimo {}): fondo en capas, sujeto con detalle y objetos en primer plano",
                    ferimenty_scene::ART_MIN_NODES
                ),
                Some(
                    "compón la escena con piezas de la biblioteca (define_art_assets) y añade fondo, luz y primer plano",
                ),
            )]));
        }
        if let Some(m) = &motion
            && let Err(errors) = ferimenty_scene::check_art_motion(&clean.svg, &clean.viewbox, m)
        {
            return Ok(rejected(errors));
        }
        let found = p
            .beats
            .iter()
            .find(|b| &b.id == beat)
            .ok_or_else(|| FerimentyError::NotFound(format!("beat {beat}")))?;
        // Sin spec previa no se frena a la IA: se parte de una spec mínima válida del beat (título, voz y
        // tiempos) y su dibujo lo sustituye todo. Con spec, se conserva (título, movimiento, cámara).
        let mut spec = match found.escena.as_ref() {
            Some(scene) => scene.spec.clone(),
            None => ferimenty_scene::fallback_spec(found, &p.ajustes.estilo),
        };
        // El dibujo completo sustituye al arte de la plantilla; el título, el movimiento y la voz no cambian.
        spec.art = Some(SceneArt {
            viewbox: clean.viewbox,
            svg: clean.svg,
            motion,
        });
        let value = serde_json::to_value(&spec)
            .map_err(|e| FerimentyError::Internal(format!("spec de la escena: {e}")))?;
        let report = self
            .submit_scene_spec_with_level(id, beat, value, ValidateLevel::Full, expected_version)
            .await?;
        if report.ok {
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
