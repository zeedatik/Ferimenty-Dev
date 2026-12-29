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
    DRAWN_PROP_ID, FRAGMENT_MAX_BYTES, FRAGMENT_MAX_NODES, fragment_allowed_tags, sanitize_svg,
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
    if body
        && has(&["head", "cabeza"])
        && has(&["arm", "brazo"])
        && has(&["leg", "pierna"])
        && !has(&["neck", "cuello"])
    {
        out.push(issue(
            "art_assets_floating_head",
            "/svg",
            "los personajes tienen cabeza, torso, brazos y piernas pero ninguna pieza de cuello: la cabeza queda flotando sobre el cuerpo",
            Some("define una pieza de cuello por personaje (ana-cuello) que se meta 10 a 14 unidades dentro de la cabeza y llegue hasta debajo del cuello de la ropa; se dibuja ANTES del torso y de la cabeza (skill ferimenty-cuerpos)"),
        ));
    }
    out
}

/// Cuántas escenas tiene el proyecto (cada imagen planeada cuenta).
fn project_scene_count(p: &ferimenty_domain::Project) -> usize {
    p.planned_image_count().max(p.beats.len())
}

/// Huella de una pista de movimiento: la pieza (sin números) y sus claves redondeadas. Dos escenas con la misma pista
/// de plantilla (el mismo barrido de luz, la misma inclinación de cabeza) comparten la huella.
fn track_signature(t: &ferimenty_domain::MotionTrack) -> String {
    let stem = t
        .target
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '_');
    let keys: Vec<String> = t
        .keys
        .iter()
        .map(|k| {
            format!(
                "{:.0},{:.0},{:.0},{:.0},{:.0}",
                k.t * 10.0,
                k.x / 10.0,
                k.y / 10.0,
                k.r / 5.0,
                (k.s - 1.0) * 20.0
            )
        })
        .collect();
    let text = format!(
        "{stem}|{}|{:?}|{}|{}",
        keys.join(";"),
        t.ease,
        t.repeat,
        t.yoyo
    );
    sha256_hex(text.as_bytes())[..12].to_string()
}

/// ¿La pieza es un fondo o un decorado? Por su id.
fn is_background_id(id: &str) -> bool {
    let l = id.to_lowercase();
    [
        "fondo",
        "bg-",
        "bg_",
        "background",
        "escenario",
        "decorado",
        "set-",
    ]
    .iter()
    .any(|k| l.contains(k))
        || l.starts_with("bg")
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

    /// La investigación que entregó la IA con `submit_story_memory` (None si aún no la hay).
    async fn read_research(
        &self,
        id: &ProjectId,
    ) -> Result<Option<crate::research::Research>, FerimentyError> {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, crate::research::ARTIFACT)
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .and_then(|v| crate::research::Research::from_value(&v))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(FerimentyError::Internal(format!("investigación: {e}"))),
        }
    }

    /// Estado de la muestra visual: (aprobada, escenas ya dibujadas).
    async fn read_sample(&self, id: &ProjectId) -> Result<(bool, Vec<String>), FerimentyError> {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, crate::research::SAMPLE_ARTIFACT)
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => {
                let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
                let drawn = v["drawn"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                Ok((v["approved"].as_bool().unwrap_or(false), drawn))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((false, Vec::new())),
            Err(e) => Err(FerimentyError::Internal(format!("muestra visual: {e}"))),
        }
    }

    async fn write_sample(
        &self,
        id: &ProjectId,
        approved: bool,
        drawn: &[String],
    ) -> Result<(), FerimentyError> {
        let bytes = serde_json::to_vec(&serde_json::json!({"approved": approved, "drawn": drawn}))
            .map_err(|e| FerimentyError::Internal(format!("muestra visual: {e}")))?;
        self.inner
            .d
            .artifacts
            .put_bytes(id, crate::research::SAMPLE_ARTIFACT, &bytes)
            .await?;
        Ok(())
    }

    /// Qué escena (y en qué lugar del plan) usa cada pieza de fondo: pieza -> (escena -> lugar).
    async fn read_backgrounds(
        &self,
        id: &ProjectId,
    ) -> Result<
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
        FerimentyError,
    > {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, "arte/fondos.json")
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(FerimentyError::Internal(format!("fondos: {e}"))),
        }
    }

    async fn read_motion_plans(
        &self,
        id: &ProjectId,
    ) -> Result<
        std::collections::BTreeMap<String, ferimenty_domain::logic::motion_plan::MotionBrief>,
        FerimentyError,
    > {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, "arte/movimiento.json")
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| FerimentyError::Internal(format!("plan de movimiento: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(FerimentyError::Internal(format!("plan de movimiento: {e}"))),
        }
    }

    /// ¿Está el plan de movimiento completo? Solo se exige con el motor animado (en el estático nada se mueve).
    async fn motion_state(&self, id: &ProjectId) -> Result<PlanReport, FerimentyError> {
        let project = self.inner.load(id).await?;
        let plans = self.read_motion_plans(id).await?;
        let order: Vec<String> = project
            .beats
            .iter()
            .map(|b| b.id.scene_id().to_string())
            .collect();
        let animated =
            project.ajustes.render_engine == ferimenty_domain::RenderEngine::AnimatedHtml;
        let missing: Vec<String> = if animated {
            order
                .iter()
                .filter(|s| !plans.contains_key(*s))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let ordered: Vec<&ferimenty_domain::logic::motion_plan::MotionBrief> =
            order.iter().filter_map(|s| plans.get(s)).collect();
        let problems = if animated && missing.is_empty() {
            ferimenty_domain::logic::motion_plan::check_motion_set(&ordered)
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

    /// Huella de cada pista de movimiento por escena: escena -> huellas.
    async fn read_track_signatures(
        &self,
        id: &ProjectId,
    ) -> Result<std::collections::BTreeMap<String, Vec<String>>, FerimentyError> {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, "arte/pistas.json")
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(FerimentyError::Internal(format!(
                "huellas de movimiento: {e}"
            ))),
        }
    }

    /// Huella del fondo y lugar del plan de cada escena ya dibujada: escena -> (lugar, huella).
    async fn read_signatures(
        &self,
        id: &ProjectId,
    ) -> Result<std::collections::BTreeMap<String, (String, Vec<u64>)>, FerimentyError> {
        let path = self
            .inner
            .d
            .artifacts
            .resolve(id, "arte/firmas.json")
            .await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(FerimentyError::Internal(format!("firmas de fondo: {e}"))),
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
        let mut problems = if missing.is_empty() {
            ferimenty_domain::logic::art_plan::check_plan(&ordered)
        } else {
            Vec::new()
        };
        // Obra existente con nivel de detalle pedido: cuántos hechos importantes marcó la IA como momento clave.
        if missing.is_empty()
            && let Some(level) = project.ajustes.detalle_obra
        {
            let marked = ordered.iter().filter(|b| b.key_moment.is_some()).count();
            problems.extend(ferimenty_domain::logic::detail::check_key_moments(
                level, marked,
            ));
        }
        let ready = missing.is_empty() && problems.is_empty();
        Ok(PlanReport {
            accepted: ordered.iter().map(|b| b.scene_id.clone()).collect(),
            rejected: Vec::new(),
            missing,
            problems,
            ready,
        })
    }

    /// Personajes y frases (plan y narración) de un beat, para los avisos de su dibujo.
    fn review_scene<'a>(
        beat: &ferimenty_domain::Beat,
        plan: Option<&ferimenty_domain::logic::art_plan::SceneBrief>,
        viewbox: &'a str,
        svg: &'a str,
        motion: Option<&'a ferimenty_domain::ArtMotion>,
    ) -> ferimenty_scene::ReviewScene<'a> {
        let mut context: Vec<&str> = vec![&beat.texto_narracion];
        let mut posed = Vec::new();
        if let Some(plan) = plan {
            context.extend([
                plan.what_happens.as_str(),
                &plan.different_from_previous,
                &plan.mood_and_light,
            ]);
            context.extend(plan.metaphor.as_deref());
            context.extend(plan.motion.iter().map(|m| m.action.as_str()));
            posed.extend(
                plan.characters
                    .iter()
                    .map(|c| format!("{}: {} {}", c.who, c.pose, c.expression)),
            );
        }
        let mut context: Vec<String> = context
            .iter()
            .flat_map(|t| t.split(['.', ';', '\n']))
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .collect();
        context.extend(posed);
        ferimenty_scene::ReviewScene {
            scene_id: beat.id.scene_id().to_string(),
            viewbox,
            svg,
            motion,
            names: plan
                .into_iter()
                .flat_map(|b| b.characters.iter().map(|c| c.who.clone()))
                .collect(),
            context,
        }
    }

    /// Añade al HTML lo que el navegador necesita para avisar de caras tapadas. Solo en escenas de `submit_scene_art`.
    pub(crate) async fn with_face_review(
        &self,
        p: &ferimenty_domain::Project,
        beat: &ferimenty_domain::Beat,
        spec: &ferimenty_domain::SceneSpec,
        html: String,
    ) -> String {
        let Some(art) = &spec.art else {
            return html;
        };
        let plans = self.read_plans(&p.id).await.unwrap_or_default();
        let scene = Self::review_scene(
            beat,
            plans.get(&beat.id.scene_id().to_string()),
            &art.viewbox,
            &art.svg,
            art.motion.as_ref(),
        );
        ferimenty_scene::with_face_probes(html, &ferimenty_scene::face_probes(&scene))
    }

    /// Proporciones frente a las escenas anteriores ya dibujadas del proyecto.
    async fn size_review(
        &self,
        p: &ferimenty_domain::Project,
        beat: &BeatId,
        viewbox: &str,
        svg: &str,
        motion: Option<&ferimenty_domain::ArtMotion>,
    ) -> Result<Vec<ferimenty_domain::ValidationIssue>, FerimentyError> {
        let plans = self.read_plans(&p.id).await?;
        let Some(at) = p.beats.iter().position(|b| &b.id == beat) else {
            return Ok(Vec::new());
        };
        let previous: Vec<_> = p.beats[..at]
            .iter()
            .filter_map(|b| {
                let art = b.escena.as_ref()?.spec.art.as_ref()?;
                let plan = plans.get(&b.id.scene_id().to_string());
                Some(Self::review_scene(
                    b,
                    plan,
                    &art.viewbox,
                    &art.svg,
                    art.motion.as_ref(),
                ))
            })
            .collect();
        let b = &p.beats[at];
        let plan = plans.get(&b.id.scene_id().to_string());
        let current = Self::review_scene(b, plan, viewbox, svg, motion);
        Ok(ferimenty_scene::size_warnings(&previous, &current))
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
    async fn inspect_art(
        &self,
        id: &ProjectId,
        svg: Option<String>,
        motion: Option<ferimenty_domain::ArtMotion>,
    ) -> Result<serde_json::Value, FerimentyError> {
        use ferimenty_scene as scene;
        use serde_json::json;
        let p = self.inner.load(id).await?;
        let cine = p.ajustes.cinematic();
        let canvas = p.ajustes.estilo.size();
        let assets = self.read_art_assets(id).await?;
        let mut report = json!({
            "visual_tier":if cine {"cinematic"}else{"standard"},
            "render_engine":p.ajustes.render_engine,"canvas":canvas,
            "limits":{
                "svg_bytes":if cine {scene::CINE_ART_MAX_BYTES}else{scene::ART_MAX_BYTES},
                "svg_nodes":if cine {scene::CINE_ART_MAX_NODES}else{scene::ART_MAX_NODES},
                "expanded_bytes":if cine {scene::CINE_EXPANDED_MAX_BYTES}else{scene::EXPANDED_MAX_BYTES},
                "expanded_nodes":if cine {scene::CINE_EXPANDED_MAX_NODES}else{scene::EXPANDED_MAX_NODES},
                "library_bytes":if cine {scene::CINE_ASSETS_MAX_BYTES}else{scene::ASSETS_MAX_BYTES},
                "library_nodes":if cine {scene::CINE_ASSETS_MAX_NODES}else{scene::ASSETS_MAX_NODES},
                "tracks":if cine {scene::CINE_MOTION_MAX_TRACKS}else{scene::MOTION_MAX_TRACKS},
                "keys_per_track":if cine {scene::CINE_MOTION_MAX_KEYS}else{scene::MOTION_MAX_KEYS},
                "png_layers":if cine {scene::MAX_PNG_LAYERS}else{0},
                "png_edge":if cine {scene::MAX_PNG_EDGE}else{0},
                "filters_and_patterns":cine,"minimum_nodes":scene::ART_MIN_NODES
            },
            "library":{"bytes":assets.values().map(String::len).sum::<usize>(),"nodes":assets.values().map(|a|scene::count_nodes(a)).sum::<usize>()}
        });
        if let Some(raw) = svg {
            let clean = scene::sanitize_art_for(&raw, canvas, cine).map_err(validation)?;
            let expanded = scene::expand_assets(
                &clean.svg,
                &assets,
                if cine {
                    scene::CINE_EXPANDED_MAX_BYTES
                } else {
                    scene::EXPANDED_MAX_BYTES
                },
            )
            .map_err(validation)?;
            let wrapped = format!("<svg viewBox=\"{}\">{expanded}</svg>", clean.viewbox);
            let stored =
                scene::sanitize_art_stored_for(&wrapped, canvas, cine).map_err(validation)?;
            if let Some(m) = &motion {
                scene::check_art_motion_for(&stored.svg, &stored.viewbox, m, cine)
                    .map_err(validation)?;
            }
            let nodes = scene::count_nodes(&stored.svg);
            let minimum = scene::art_minimum(&stored.svg, cine);
            report["usage"] = json!({"svg_bytes":raw.len(),"svg_nodes":scene::count_nodes(&clean.svg),
                "expanded_bytes":wrapped.len(),"expanded_nodes":nodes,"minimum_nodes":minimum,"meets_minimum":nodes>=minimum,
                "png_layers":stored.svg.matches("<image ").count(),"tracks":motion.as_ref().map_or(0,|m|m.tracks.len()),
                "max_keys":motion.as_ref().and_then(|m|m.tracks.iter().map(|t|t.keys.len()).max()).unwrap_or_default()});
            report["scope"] = json!("svg_assets_and_tracks_only");
            report["visual_review_complete"] = json!(false);
        }
        Ok(report)
    }

    async fn art_warnings(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg: String,
        motion: Option<ferimenty_domain::ArtMotion>,
    ) -> Result<Vec<ferimenty_domain::ValidationIssue>, FerimentyError> {
        let p = self.inner.load(id).await?;
        let cine = p.ajustes.cinematic();
        let canvas = p.ajustes.estilo.size();
        let clean = ferimenty_scene::sanitize_art_for(&svg, canvas, cine).map_err(validation)?;
        let expanded = ferimenty_scene::expand_assets(
            &clean.svg,
            &self.read_art_assets(id).await?,
            if cine {
                ferimenty_scene::CINE_EXPANDED_MAX_BYTES
            } else {
                ferimenty_scene::EXPANDED_MAX_BYTES
            },
        )
        .map_err(validation)?;
        let mut out = self
            .size_review(&p, beat, &clean.viewbox, &expanded, motion.as_ref())
            .await?;
        // Sin navegador solo queda la comprobación geométrica (la misma que rechaza al guardar).
        let actors: Vec<String> = self
            .read_plans(id)
            .await?
            .get(&beat.scene_id().to_string())
            .into_iter()
            .flat_map(|b| b.characters.iter().map(|c| c.who.clone()))
            .collect();
        if let Some(message) = ferimenty_scene::covered_actor(&clean.svg, &actors, canvas) {
            out.push(issue(
                "art_layer_occlusion",
                "/svg",
                message,
                Some("Pon el decorado antes del reparto o aparta la pieza del rostro."),
            ));
        }
        Ok(out)
    }

    async fn preview_motion(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        options: ferimenty_ports::PreviewOptions,
    ) -> Result<ferimenty_ports::MotionPreview, FerimentyError> {
        crate::stages::assemble::preview_motion(self, id, beat, options).await
    }

    async fn plan_scene_visuals(
        &self,
        id: &ProjectId,
        briefs: Vec<ferimenty_domain::logic::art_plan::SceneBrief>,
    ) -> Result<PlanReport, FerimentyError> {
        let project = self.inner.load(id).await?;
        let research = self.read_research(id).await?;
        crate::research::require(research.clone())?;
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
            let mut errors = ferimenty_domain::logic::art_plan::check_brief(&brief, previous);
            if let Some(beat) = project.beats.iter().find(|b| b.id.scene_id() == scene) {
                errors.extend(ferimenty_domain::logic::art_plan::check_narration(
                    &beat.texto_narracion,
                    &brief,
                ));
            }
            if let Some(research) = &research {
                for who in crate::research::unknown_actors(
                    research,
                    brief.characters.iter().map(|c| c.who.as_str()),
                ) {
                    errors.push(issue(
                        "plan_rejected",
                        &format!("/plans/{scene}/characters"),
                        format!("«{who}» actúa en la escena pero no tiene ficha visual verificada"),
                        Some(
                            "usa el nombre de un personaje con ficha (submit_story_memory research.subjects) o agrega su ficha; la multitud puede ser genérica",
                        ),
                    ));
                }
            }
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

    async fn plan_scene_motion(
        &self,
        id: &ProjectId,
        briefs: Vec<ferimenty_domain::logic::motion_plan::MotionBrief>,
    ) -> Result<PlanReport, FerimentyError> {
        let project = self.inner.load(id).await?;
        let order: Vec<String> = project
            .beats
            .iter()
            .map(|b| b.id.scene_id().to_string())
            .collect();
        let visuals = self.read_plans(id).await?;
        let mut plans = self.read_motion_plans(id).await?;
        let mut accepted = Vec::new();
        let mut rejected = Vec::new();
        for brief in briefs {
            let scene = brief.scene_id.clone();
            let reject = |errors| PlanRejection {
                scene_id: scene.clone(),
                errors,
            };
            let Some(position) = order.iter().position(|s| *s == scene) else {
                rejected.push(reject(vec![issue(
                    "motion_plan_rejected",
                    &format!("/plans/{scene}"),
                    "esa escena no existe en el proyecto",
                    Some("usa los scene_id de list_scenes"),
                )]));
                continue;
            };
            let Some(visual) = visuals.get(&scene) else {
                rejected.push(reject(vec![issue(
                    "motion_plan_rejected",
                    &format!("/plans/{scene}"),
                    "esa escena aún no tiene plan visual",
                    Some("primero planea qué se ve con plan_scene_visuals y luego qué se mueve"),
                )]));
                continue;
            };
            let narration = project.beats[position].texto_narracion.clone();
            let previous = position.checked_sub(1).and_then(|p| plans.get(&order[p]));
            let errors = ferimenty_domain::logic::motion_plan::check_motion_brief(
                &brief, visual, &narration, previous,
            );
            if errors.is_empty() {
                plans.insert(scene.clone(), brief);
                accepted.push(scene);
            } else {
                rejected.push(reject(errors));
            }
        }
        let bytes = serde_json::to_vec(&plans)
            .map_err(|e| FerimentyError::Internal(format!("plan de movimiento: {e}")))?;
        self.inner
            .d
            .artifacts
            .put_bytes(id, "arte/movimiento.json", &bytes)
            .await?;
        let mut state = self.motion_state(id).await?;
        state.accepted = accepted;
        state.rejected = rejected;
        state.ready = state.ready && state.rejected.is_empty();
        Ok(state)
    }

    async fn scene_motion_plans(
        &self,
        id: &ProjectId,
    ) -> Result<Vec<ferimenty_domain::logic::motion_plan::MotionBrief>, FerimentyError> {
        let project = self.inner.load(id).await?;
        let plans = self.read_motion_plans(id).await?;
        Ok(project
            .beats
            .iter()
            .filter_map(|b| plans.get(&b.id.scene_id().to_string()).cloned())
            .collect())
    }

    async fn approve_visual_sample(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        self.inner.load(id).await?;
        let (_, drawn) = self.read_sample(id).await?;
        if drawn.is_empty() {
            return Err(validation(vec![issue(
                "visual_sample_missing",
                "/sample",
                "aún no hay escenas de muestra dibujadas",
                Some(
                    "dibuja primero 2 o 3 escenas clave con submit_scene_art y enséñaselas a la persona",
                ),
            )]));
        }
        self.write_sample(id, true, &drawn).await
    }

    async fn visual_sample_gate(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        let real = self
            .read_research(id)
            .await?
            .is_some_and(|r| r.real_subject);
        let (approved, _) = self.read_sample(id).await?;
        if real && !approved {
            return Err(validation(vec![issue(
                "visual_sample_pending",
                "/sample",
                "la persona no aprobó la muestra visual de los personajes",
                Some(
                    "enséñale la hoja de contacto y llama approve_visual_sample cuando ella lo apruebe",
                ),
            )]));
        }
        Ok(())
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
        let cine = self.inner.load(id).await?.ajustes.cinematic();
        crate::research::require(self.read_research(id).await?)?;
        let clean = ferimenty_scene::sanitize_assets_for(&svg, cine).map_err(validation)?;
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
        let assets_max = if cine {
            ferimenty_scene::CINE_ASSETS_MAX_BYTES
        } else {
            ferimenty_scene::ASSETS_MAX_BYTES
        };
        let max_nodes = if cine {
            ferimenty_scene::CINE_ASSETS_MAX_NODES
        } else {
            ferimenty_scene::ASSETS_MAX_NODES
        };
        let nodes: usize = all.values().map(|v| ferimenty_scene::count_nodes(v)).sum();
        if nodes > max_nodes {
            return Err(validation(vec![issue(
                "art_assets_too_large",
                "/svg",
                format!("la biblioteca suma {nodes} nodos (máximo {max_nodes})"),
                Some("simplifica las piezas reutilizadas"),
            )]));
        }
        if total > assets_max {
            return Err(validation(vec![issue(
                "art_assets_too_large",
                "/svg",
                format!("las piezas del proyecto suman {total} bytes (máximo {assets_max})"),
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

    async fn import_art_assets(
        &self,
        id: &ProjectId,
        mut pieces: Vec<String>,
    ) -> Result<Vec<String>, FerimentyError> {
        let fail = |message: &str| {
            validation(vec![issue(
                "art_import",
                "/from_cast",
                message,
                Some("Revisa los ids del reparto original y del proyecto actual."),
            )])
        };
        if pieces.is_empty() || pieces.len() > 64 {
            return Err(fail("Elige entre una y 64 piezas."));
        }
        let source = self
            .inner
            .load(id)
            .await?
            .ajustes
            .ia
            .cast_from_project
            .ok_or_else(|| fail("Este proyecto no tiene reparto de origen."))?;
        self.inner.load(&source).await?;
        let originals = self.read_art_assets(&source).await?;
        let current = self.read_art_assets(id).await?;
        let mut selected = std::collections::BTreeSet::new();
        while let Some(key) = pieces.pop() {
            if !selected.insert(key.clone()) {
                continue;
            }
            let part = originals
                .get(&key)
                .ok_or_else(|| fail(&format!("Falta la pieza {key} en el origen.")))?;
            if current.get(&key).is_some_and(|other| other != part) {
                return Err(fail(&format!(
                    "Ya existe una pieza distinta con el id {key}."
                )));
            }
            pieces.extend(ferimenty_scene::used_assets(part));
        }
        let mut svg = String::from("<svg><defs>");
        for key in selected {
            svg.push_str(&originals[&key]);
        }
        svg.push_str("</defs></svg>");
        // Volver a sanear con el nivel y los límites del destino antes de guardar.
        self.define_art_assets(id, svg).await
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

    async fn scene3d_availability(&self) -> serde_json::Value {
        crate::scene3d::availability(&self.inner, None).await
    }

    async fn scene3d_status(&self, id: &ProjectId) -> Result<serde_json::Value, FerimentyError> {
        crate::scene3d::project_status(&self.inner, id).await
    }

    async fn submit_story_3d(
        &self,
        id: &ProjectId,
        design: Option<serde_json::Value>,
        expected_version: Option<u64>,
        dry_run: bool,
    ) -> Result<serde_json::Value, FerimentyError> {
        crate::scene3d::submit_story(&self.inner, id, design, expected_version, dry_run).await
    }

    async fn submit_scenes_3d(
        &self,
        id: &ProjectId,
        scenes: Vec<(BeatId, serde_json::Value)>,
        expected_version: Option<u64>,
        dry_run: bool,
    ) -> Result<serde_json::Value, FerimentyError> {
        crate::scene3d::submit_scenes(&self.inner, id, scenes, expected_version, dry_run).await
    }

    async fn design_3d(
        &self,
        id: &ProjectId,
        items: Vec<serde_json::Value>,
        remove: Vec<serde_json::Value>,
        dry_run: bool,
    ) -> Result<ferimenty_ports::MotionPreview, FerimentyError> {
        crate::scene3d::design(&self.inner, id, items, remove, dry_run).await
    }

    async fn approve_scenes_3d(
        &self,
        id: &ProjectId,
        approvals: Vec<(BeatId, String)>,
    ) -> Result<serde_json::Value, FerimentyError> {
        crate::scene3d::approve(&self.inner, id, approvals).await
    }

    async fn submit_scene_3d(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        document: Option<serde_json::Value>,
        expected_version: Option<u64>,
        dry_run: bool,
    ) -> Result<serde_json::Value, FerimentyError> {
        crate::scene3d::submit_scene(&self.inner, id, beat, document, expected_version, dry_run)
            .await
    }

    async fn preview_scene_3d(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        max_px: u32,
    ) -> Result<ferimenty_ports::MotionPreview, FerimentyError> {
        crate::scene3d::preview(&self.inner, id, beat, max_px).await
    }

    async fn scenes_3d(
        &self,
        id: &ProjectId,
    ) -> Result<std::collections::BTreeMap<String, serde_json::Value>, FerimentyError> {
        crate::scene3d::scenes(&self.inner, id).await
    }

    async fn refresh_marks(&self, id: &ProjectId) -> Result<Vec<SceneMark>, FerimentyError> {
        let inner = &self.inner;
        // Solo lectura: la interfaz la llama al repintar, también mientras otro proceso tiene un trabajo en
        // marcha, y guardar aquí le hacía fallar con CONFLICT.
        let p = inner.load(id).await?;
        let covered = crate::scene3d::covered(inner, &p).await;
        let mut merged = merge_marks(&p.ajustes.ia.marks, auto_marks(&p.beats), &p.beats);
        merged.retain(|m| !m.auto || !covered.contains(&m.beat_id));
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
        spec.art = None;
        spec.bg.assistance = None;
        spec.template = Template::PropFocus;
        spec.cast.clear();
        spec.marks.clear();
        spec.props = vec![PropRef {
            id: DRAWN_PROP_ID.into(),
            slot: "center".into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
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

    async fn submit_scene_art_with_background(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        svg_text: String,
        motion: Option<ferimenty_domain::ArtMotion>,
        background: Option<ferimenty_domain::ArtBackdrop>,
        expected_version: Option<u64>,
    ) -> Result<SceneSubmitReport, FerimentyError> {
        let p = self.inner.load(id).await?;
        if let Some(e) = expected_version
            && e != p.version
        {
            return Err(FerimentyError::Conflict {
                expected: e,
                actual: p.version,
            });
        }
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
        if let Err(FerimentyError::Validation(report)) =
            crate::research::require(self.read_research(id).await?)
        {
            return Ok(rejected_early(report.errors));
        }
        let real = self
            .read_research(id)
            .await?
            .is_some_and(|r| r.real_subject);
        let (approved, mut drawn) = self.read_sample(id).await?;
        if real
            && !approved
            && !drawn.contains(&beat.scene_id().to_string())
            && drawn.len() >= crate::research::SAMPLE_SCENES
        {
            return Ok(rejected_early(vec![issue(
                "visual_sample_pending",
                "/beat",
                format!(
                    "ya hay {} escenas de muestra y la persona no las aprobó",
                    drawn.len()
                ),
                Some(
                    "muéstrale get_contact_sheet de la muestra (un primer plano, un plano con vestuario y uno con movimiento); cuando diga que sí, llama approve_visual_sample y sigue con el resto. Si rechaza algo, corrige las fichas y rehaz solo la muestra",
                ),
            )]));
        }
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
        // Con el motor animado, después de planear qué se ve hay que planear qué se mueve y por qué.
        let animated = p.ajustes.render_engine == ferimenty_domain::RenderEngine::AnimatedHtml;
        if animated {
            let motion_state = self.motion_state(id).await?;
            if !motion_state.ready {
                let detail = if motion_state.missing.is_empty() {
                    format!(
                        "el plan de movimiento tiene problemas: {}",
                        motion_state.problems.join("; ")
                    )
                } else {
                    format!(
                        "faltan por planear el movimiento {} escenas ({}{})",
                        motion_state.missing.len(),
                        motion_state
                            .missing
                            .iter()
                            .take(8)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", "),
                        if motion_state.missing.len() > 8 {
                            ", …"
                        } else {
                            ""
                        }
                    )
                };
                return Ok(rejected_early(vec![issue(
                    "motion_plan_needs_work",
                    "/motion_plan",
                    detail,
                    Some(
                        "planea el movimiento de todas las escenas con plan_scene_motion (qué se mueve, cómo y por qué según la historia, y la cámara) y vuelve a entregar",
                    ),
                )]));
            }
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
        let cine = p.ajustes.cinematic();
        // Un fondo sirve a un lugar (y a otro parecido como mucho): usar la misma pieza para lugares distintos es lo
        // que hace que todo el video parezca la misma habitación.
        let bg_ids: Vec<String> = ferimenty_scene::used_assets(&svg_text)
            .into_iter()
            .filter(|a| is_background_id(a))
            .collect();
        let plans = self.read_plans(id).await?;
        let plan = plans.get(&beat.scene_id().to_string());
        let my_place = plan.map(|b| b.place.clone()).unwrap_or_default();
        let actors = plan
            .into_iter()
            .flat_map(|b| b.characters.iter().map(|c| c.who.clone()))
            .collect::<Vec<_>>();
        let mut backgrounds = self.read_backgrounds(id).await?;
        for bg in &bg_ids {
            let others = backgrounds.get(bg).cloned().unwrap_or_default();
            let mine = beat.scene_id().to_string();
            let places = others
                .iter()
                .filter(|(s, _)| **s != mine)
                .map(|(_, p)| p.as_str())
                .chain(std::iter::once(my_place.as_str()));
            let clusters = ferimenty_domain::logic::art_plan::place_clusters(places);
            if clusters.len() > 2 {
                let list: Vec<String> = clusters.iter().map(|(p, _)| format!("«{p}»")).collect();
                return Ok(rejected_early(vec![issue(
                    "background_reused",
                    "/svg",
                    format!(
                        "el fondo «{bg}» ya sirve a otros lugares ({}) y esta escena es en «{my_place}»: todo el video parece la misma habitación",
                        list.join(", ")
                    ),
                    Some(
                        "define un fondo propio para este lugar con define_art_assets (su arquitectura, paleta, hora y objetos; no el ventanal con skyline y suelo en perspectiva de siempre) y úsalo aquí; el mismo lugar sí puede repetir su fondo con otro encuadre o luz",
                    ),
                )]));
            }
        }
        let mut clean = match ferimenty_scene::sanitize_art_for(&svg_text, canvas, cine) {
            Ok(clean) => clean,
            Err(errors) => return Ok(rejected(errors)),
        };
        // Las piezas reutilizables del proyecto a las que la escena hace referencia se copian dentro de ella.
        let assets = self.read_art_assets(id).await?;
        let problems = asset_problems(&assets.keys().collect::<Vec<_>>(), true);
        if !problems.is_empty() {
            return Ok(rejected(problems));
        }
        if let Some(message) = ferimenty_scene::covered_actor(&clean.svg, &actors, canvas) {
            return Ok(rejected(vec![issue(
                "art_layer_occlusion",
                "/svg",
                message,
                Some("Pon el decorado antes del reparto o aparta la pieza del rostro."),
            )]));
        }
        let source_len = clean.svg.len();
        clean.svg = match ferimenty_scene::expand_assets(
            &clean.svg,
            &assets,
            if cine {
                ferimenty_scene::CINE_EXPANDED_MAX_BYTES
            } else {
                ferimenty_scene::EXPANDED_MAX_BYTES
            },
        ) {
            Ok(svg) => svg,
            Err(errors) => return Ok(rejected(errors)),
        };
        // expand_assets antepone solo las dependencias transitivas, respetando ids locales.
        let prefix = &clean.svg[..clean.svg.len() - source_len];
        let versions: std::collections::BTreeMap<_, _> = ferimenty_scene::split_assets(prefix)
            .into_iter()
            .map(|(id, xml)| {
                (
                    id,
                    ferimenty_domain::logic::hash::sha256_hex(xml.as_bytes()),
                )
            })
            .collect();
        // El mismo dibujo de fondo (ventanal, skyline, suelo) en tres lugares distintos del plan: todo el video
        // parece la misma habitación aunque cada escena diga otro sitio.
        let signature = ferimenty_scene::bg_signature::background_signature(&clean.svg);
        let mut signatures = self.read_signatures(id).await?;
        let me = beat.scene_id().to_string();
        let similar: Vec<(&String, &String)> = signatures
            .iter()
            .filter(|(scene, (_, other))| {
                **scene != me
                    && ferimenty_scene::bg_signature::signature_similarity(&signature, other)
                        >= ferimenty_scene::bg_signature::SAME_BACKGROUND
            })
            .map(|(scene, (place, _))| (scene, place))
            .collect();
        let places = similar
            .iter()
            .map(|(_, p)| p.as_str())
            .chain(std::iter::once(my_place.as_str()));
        let clusters = ferimenty_domain::logic::art_plan::place_clusters(places);
        if clusters.len() > 2 {
            let scenes: Vec<&str> = similar.iter().map(|(s, _)| s.as_str()).take(8).collect();
            let list: Vec<String> = clusters.iter().map(|(p, _)| format!("«{p}»")).collect();
            return Ok(rejected(vec![issue(
                "background_reused",
                "/svg",
                format!(
                    "el fondo de esta escena es el mismo dibujo que el de {} ({}) y sirve a {} lugares distintos: {}; el plan dice que aquí es «{my_place}»",
                    scenes.join(", "),
                    "mismos ventanales, edificios y suelo",
                    clusters.len(),
                    list.join(", ")
                ),
                Some(
                    "dibuja un fondo NUEVO para este lugar: su arquitectura, su paleta, su hora y sus objetos propios, no el ventanal con skyline de siempre; el mismo lugar sí puede repetir su fondo con otro encuadre o luz",
                ),
            )]));
        }
        // Una escena completa tiene fondo en capas, sujeto con detalle y primer plano: con muy pocos elementos
        // es un icono suelto. Se cuenta ya con las piezas expandidas.
        let nodes = ferimenty_scene::count_nodes(&clean.svg);
        let minimum = ferimenty_scene::art_minimum(&clean.svg, cine);
        if nodes < minimum {
            if background.is_some() {
                return Ok(rejected(vec![issue(
                    "art_rejected",
                    "/svg",
                    format!(
                        "El primer plano tiene {nodes} elementos y requiere al menos {minimum}."
                    ),
                    Some(
                        "Detalla el sujeto, los gestos y los objetos del primer plano. Mantén la transparencia.",
                    ),
                )]));
            }
            return Ok(rejected(vec![issue(
                "art_rejected",
                "/svg",
                format!(
                    "la escena tiene solo {nodes} elementos y se pide un dibujo completo (mínimo {}): fondo en capas, sujeto con detalle y objetos en primer plano",
                    minimum
                ),
                Some(
                    "compón la escena con piezas de la biblioteca (define_art_assets) y añade fondo, luz y primer plano",
                ),
            )]));
        }
        if let Some(m) = &motion
            && let Err(errors) =
                ferimenty_scene::check_art_motion_for(&clean.svg, &clean.viewbox, m, cine)
        {
            return Ok(rejected(errors));
        }
        // El movimiento del dibujo tiene que cumplir el plan de movimiento (qué se mueve y con cuánta fuerza) y no
        // ser el mismo de plantilla de siempre.
        let mut track_signatures = self.read_track_signatures(id).await?;
        let mut mine: Vec<String> = Vec::new();
        if animated {
            let motion_plans = self.read_motion_plans(id).await?;
            if let Some(plan) = motion_plans.get(&me) {
                let ids: std::collections::BTreeSet<String> = clean
                    .svg
                    .split("id=\"")
                    .skip(1)
                    .filter_map(|r| r.split('"').next().map(str::to_string))
                    .collect();
                let width: f32 = clean
                    .viewbox
                    .split(' ')
                    .nth(2)
                    .and_then(|w| w.parse().ok())
                    .unwrap_or(1920.0);
                let errors = ferimenty_domain::logic::motion_plan::check_tracks(
                    plan,
                    motion.as_ref(),
                    &ids,
                    width,
                );
                if !errors.is_empty() {
                    return Ok(rejected(errors));
                }
            }
            if let Some(m) = &motion {
                let total = project_scene_count(&p);
                let limit = (total / 5).max(5);
                for t in &m.tracks {
                    let sig = track_signature(t);
                    let repeats = track_signatures
                        .iter()
                        .filter(|(scene, sigs)| **scene != me && sigs.contains(&sig))
                        .count();
                    if repeats + 1 > limit {
                        return Ok(rejected(vec![issue(
                            "motion_boilerplate",
                            "/motion/tracks",
                            format!(
                                "la pista de «{}» es idéntica a la de otras {repeats} escenas: es movimiento de plantilla",
                                t.target
                            ),
                            Some(
                                "cada escena se mueve por una razón propia: cambia qué pieza se mueve, hacia dónde y con qué fuerza según lo que pasa en la historia (plan_scene_motion)",
                            ),
                        )]));
                    }
                    mine.push(sig);
                }
            }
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
        let size_warnings = self
            .size_review(&p, beat, &clean.viewbox, &clean.svg, motion.as_ref())
            .await?;
        // El dibujo completo sustituye al arte de la plantilla; el título, el movimiento y la voz no cambian.
        spec.art = Some(SceneArt {
            viewbox: clean.viewbox,
            svg: clean.svg,
            motion,
        });
        // La ayuda es explícita. Una entrega completa nunca hereda un paisaje previo.
        spec.bg.local_png = None;
        spec.bg.assistance = background;
        if spec
            .resolution
            .as_ref()
            .is_some_and(|r| r.resolved_by == ResolvedBy::Placeholder)
        {
            spec.resolution = None;
        }
        let mut fallback = None;
        if let Some(help) = &spec.bg.assistance {
            use crate::stages::scenes::diffusion;
            self.inner.ensure_idle(id)?;
            spec.bg.scene = Some(help.place.clone());
            let tokens = tokens_for(&p.ajustes.estilo)?;
            if let Some(token) = tokens.scene_bg.get(&help.place) {
                spec.bg.token.clone_from(token);
            }
            let check = ferimenty_scene::validate_spec(&serde_json::json!(spec), &p.ajustes.estilo);
            if !check.ok {
                return Ok(rejected(check.errors));
            }
            // En MCP cada plano es una llamada. Reutilizar el PNG del proyecto, incluso al refrescar piezas.
            spec.bg.local_png = p
                .beats
                .iter()
                .filter_map(|b| b.escena.as_ref())
                .map(|s| &s.spec)
                .filter(|s| {
                    s.style_ref == spec.style_ref
                        && s.aspect == spec.aspect
                        && s.bg.scene == spec.bg.scene
                })
                .filter_map(|s| s.bg.local_png.as_ref())
                .find(|png| ferimenty_scene::local_backdrop_uri(png).is_some())
                .cloned();
            // La petición explícita de fondo asistido ya es un opt-in por llamada: no depende de `difusion_local`.
            if let Some(engine) = &self.inner.d.illustrator
                && let Some(description) = diffusion::prompt(&spec)
            {
                match diffusion::generate(
                    &self.inner,
                    engine.as_ref(),
                    &description,
                    spec.aspect,
                    &ferimenty_domain::CancelToken::new(),
                )
                .await?
                {
                    Ok(png) => spec.bg.local_png = Some(png),
                    Err(reason) => fallback = Some(reason),
                }
            }
        }
        let value = serde_json::to_value(&spec)
            .map_err(|e| FerimentyError::Internal(format!("spec de la escena: {e}")))?;
        let mut report = self
            .submit_scene_spec_with_level(id, beat, value, ValidateLevel::Full, Some(p.version))
            .await?;
        if let Some(reason) = fallback {
            report.validation.warnings.push(issue(
                "diffusion_unavailable",
                "/bg",
                format!("Se conservó el fondo vectorial porque {reason}."),
                None,
            ));
        }
        if report.ok {
            if !versions.is_empty()
                && let Some(hash) = &report.spec_hash
            {
                let source =
                    serde_json::json!({"spec_hash":hash,"versions":versions,"svg":svg_text});
                let name = format!("arte/origen-{}-{hash}.json", beat.scene_id());
                self.inner
                    .d
                    .artifacts
                    .put_bytes(id, &name, source.to_string().as_bytes())
                    .await?;
            }
            if !bg_ids.is_empty() {
                for bg in &bg_ids {
                    backgrounds
                        .entry(bg.clone())
                        .or_default()
                        .insert(beat.scene_id().to_string(), my_place.clone());
                }
                let bytes = serde_json::to_vec(&backgrounds)
                    .map_err(|e| FerimentyError::Internal(format!("fondos: {e}")))?;
                self.inner
                    .d
                    .artifacts
                    .put_bytes(id, "arte/fondos.json", &bytes)
                    .await?;
            }
            if animated {
                track_signatures.insert(me.clone(), mine);
                let bytes = serde_json::to_vec(&track_signatures)
                    .map_err(|e| FerimentyError::Internal(format!("huellas de movimiento: {e}")))?;
                self.inner
                    .d
                    .artifacts
                    .put_bytes(id, "arte/pistas.json", &bytes)
                    .await?;
            }
            signatures.insert(beat.scene_id().to_string(), (my_place.clone(), signature));
            let bytes = serde_json::to_vec(&signatures)
                .map_err(|e| FerimentyError::Internal(format!("firmas de fondo: {e}")))?;
            self.inner
                .d
                .artifacts
                .put_bytes(id, "arte/firmas.json", &bytes)
                .await?;
            let key = beat.scene_id().to_string();
            if real && !approved && !drawn.contains(&key) {
                drawn.push(key);
                self.write_sample(id, false, &drawn).await?;
            }
            let mut p = self.inner.load(id).await?;
            let before = p.ajustes.ia.marks.len();
            clear_mark(&mut p.ajustes.ia.marks, beat.as_str());
            let mut changed = p.ajustes.ia.marks.len() != before;
            // Los avisos de tamaño quedan también en el informe de la escena.
            if !size_warnings.is_empty() {
                report.validation.warnings.extend(size_warnings.clone());
                if let Some(scene) = p
                    .beats
                    .iter_mut()
                    .find(|b| &b.id == beat)
                    .and_then(|b| b.escena.as_mut())
                    && let Some(saved) = scene.informe.as_mut()
                {
                    saved.warnings.extend(size_warnings);
                    scene.estado = ferimenty_domain::SceneStatus::ConAdvertencias;
                    changed = true;
                }
            }
            if changed {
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
