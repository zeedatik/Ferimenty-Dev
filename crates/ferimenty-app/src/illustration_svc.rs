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
    IllustrationRules, IllustrationService, IllustrationTask, IllustrationTasks, SceneEditService,
    SceneSubmitReport, StyleLibraryImage, StyleLibraryItem, ValidateLevel,
};
use ferimenty_scene::{
    DRAWN_PROP_ID, FRAGMENT_MAX_BYTES, FRAGMENT_MAX_NODES, fragment_allowed_tags, sanitize_art,
    sanitize_svg,
};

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
        let clean = match sanitize_art(&svg_text, canvas) {
            Ok(clean) => clean,
            Err(errors) => return Ok(rejected(errors)),
        };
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
