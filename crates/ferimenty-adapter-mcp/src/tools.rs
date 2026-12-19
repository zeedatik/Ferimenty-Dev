//! Traducción de argumentos MCP a los puertos de entrada y proyección de sus resultados.

use crate::{McpServer, failure, invalid, success};
use base64::{Engine, engine::general_purpose::STANDARD};
use ferimenty_domain::*;
use ferimenty_ports::*;
use rmcp::model::{CallToolResult, ContentBlock};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::io::Cursor;
use std::path::PathBuf;

#[derive(Deserialize)]
struct McpBeat {
    beat_id: Option<BeatId>,
    narration: String,
    concept: String,
    #[serde(rename = "type")]
    kind: BeatType,
    emotion: Emotion,
    phase: Phase,
    #[serde(default)]
    characters: Vec<String>,
}

/// La voz que quedó en el proyecto, para que quien llama sepa qué sonará (y no solo qué pidió).
fn voice_summary(voz: &VoiceRef, requested: Option<&str>) -> Value {
    let resolved = match voz {
        VoiceRef::Builtin(id) => id.clone(),
        other => format!("{other:?}"),
    };
    json!({"requested_voice_id": requested, "resolved_voice_id": resolved,
        "substituted": requested.is_some_and(|r| r != resolved)})
}

fn work_detail_option(level: ferimenty_domain::WorkDetail) -> Value {
    let p = ferimenty_domain::logic::detail::DetailPolicy::for_level(level);
    json!({"value": level, "name": p.name, "key_moments": [p.key_moments.0, p.key_moments.1],
        "named_characters": p.named_characters, "instructions": p.instructions()})
}

/// The client can pass the intended video language explicitly. Older MCP clients
/// that only pass the request still get a conservative English/Spanish default.
fn requested_language(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    let explicit = [
        ("in english", "en"),
        ("en inglés", "en"),
        ("en ingles", "en"),
        ("english video", "en"),
        ("english voiceover", "en"),
        ("in spanish", "es"),
        ("en español", "es"),
        ("spanish video", "es"),
        ("spanish voiceover", "es"),
    ]
    .into_iter()
    .filter_map(|(phrase, language)| lower.rfind(phrase).map(|index| (index, language)))
    .max_by_key(|(index, _)| *index);
    if let Some((_, language)) = explicit {
        return language;
    }
    let mut english = 0;
    let mut spanish = 0;
    for word in lower.split(|c: char| !c.is_alphabetic()) {
        match word {
            "about" | "the" | "with" | "make" | "tell" | "please" | "how" | "would" | "a"
            | "an" | "of" | "to" | "and" | "for" | "story" | "explain" | "create" | "why"
            | "voiceover" => english += 1,
            "de" | "del" | "con" | "haz" | "hazme" | "una" | "que" | "sobre" | "para" | "cómo"
            | "historia" | "crea" | "explica" | "quiero" => spanish += 1,
            _ => {}
        }
    }
    if english >= 2 && english > spanish {
        "en"
    } else {
        "es"
    }
}

fn video_language(args: &Value, text: &str) -> String {
    args["language"]
        .as_str()
        .unwrap_or_else(|| requested_language(text))
        .to_owned()
}

fn same_language(a: &str, b: &str) -> bool {
    a.split(['-', '_'])
        .next()
        .zip(b.split(['-', '_']).next())
        .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
}

const REQUIRED_QUESTIONS: [&str; 8] = [
    "topic",
    "duration",
    "aspect",
    "voice",
    "style",
    "scenes",
    "subtitles",
    "ai_mode",
];

impl From<McpBeat> for BeatInput {
    fn from(beat: McpBeat) -> Self {
        Self {
            beat_id: beat.beat_id,
            texto_narracion: beat.narration,
            concepto: beat.concept,
            tipo: beat.kind,
            emocion: beat.emotion,
            fase: beat.phase,
            personajes_presentes: beat.characters,
        }
    }
}

#[derive(Deserialize)]
struct McpResolution {
    width: u32,
    height: u32,
}

impl From<McpResolution> for FrameSize {
    fn from(value: McpResolution) -> Self {
        Self {
            ancho: value.width,
            alto: value.height,
        }
    }
}

#[derive(Deserialize)]
struct McpFormat {
    aspect: Aspect,
    resolution: Option<McpResolution>,
}

impl From<McpFormat> for ExportFormat {
    fn from(value: McpFormat) -> Self {
        Self {
            aspecto: value.aspect,
            resolucion: value.resolution.map(Into::into),
        }
    }
}

fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, FerimentyError> {
    serde_json::from_value(args[key].clone()).map_err(|_| {
        invalid(
            "schema",
            &format!("/{key}"),
            "Argumento inválido.",
            "Consulta inputSchema de la herramienta.",
        )
    })
}

pub(crate) fn beat_id(scene: &str) -> Result<BeatId, FerimentyError> {
    scene
        .strip_prefix('s')
        .filter(|s| !s.is_empty() && s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit()))
        .map(|s| BeatId::new(format!("b{s}")))
        .ok_or_else(|| {
            invalid(
                "scene_id",
                "/scene_id",
                "Identificador de escena inválido.",
                "Usa el scene_id de list_scenes.",
            )
        })
}

pub(crate) fn scene_uri(id: &ProjectId, beat: &BeatId, resource: &str) -> String {
    format!(
        "ferimenty://projects/{id}/scenes/{}/{resource}",
        beat.scene_id()
    )
}

fn check_spec(args: &Value, beat: &BeatId) -> Result<(), FerimentyError> {
    let spec = &args["spec"];
    if spec.to_string().len() > 32 * 1024 {
        return Err(invalid(
            "spec_limit",
            "/spec",
            "La spec supera 32 KiB.",
            "Simplifica la escena o usa una plantilla.",
        ));
    }
    if spec["scene_id"]
        .as_str()
        .is_some_and(|id| id != beat.scene_id())
    {
        return Err(invalid(
            "bad_scene",
            "/spec/scene_id",
            "scene_id debe coincidir con la escena solicitada.",
            "Usa el scene_id de list_scenes en la spec.",
        ));
    }
    Ok(())
}

fn explicit_duration(idea: &str) -> Option<f32> {
    let mut words = idea
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| c.is_ascii_punctuation()))
        .peekable();
    let mut result = None;
    while let Some(word) = words.next() {
        let n = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let Ok(v) = n.replace(',', ".").parse::<f32>() else {
            continue;
        };
        let unit = if word == n {
            words.peek().copied().unwrap_or("")
        } else {
            &word[n.len()..]
        };
        let secs = match unit {
            "s" | "seg" | "segundos" | "seconds" | "secs" => v,
            "min" | "minutes" | "minuto" | "minutos" | "minute" => v * 60.0,
            _ => continue,
        };
        if result.is_some() {
            return None;
        }
        result = Some(secs);
    }
    result.filter(|v| (30.0..=600.0).contains(v))
}

fn stage_job(job: JobId) -> Value {
    json!({"job_id":job, "status":"queued", "next_steps":["Consulta get_job hasta que termine."]})
}

/// Resultado común de las ediciones por escena (contrato v9).
fn edit_view(beat: &BeatId, out: SceneEditOutcome) -> Value {
    let mut steps = Vec::new();
    if out.job_id.is_some() {
        steps.push("Consulta get_job hasta que termine.");
    }
    if out.reensamblar {
        steps.push("Reensambla con assemble_video: solo se recalculan las escenas que cambiaron.");
    }
    json!({
        "scene_id": beat.scene_id(),
        "job_id": out.job_id,
        "status": if out.job_id.is_some() { "queued" } else { "done" },
        "warnings": out.warnings,
        "stale": out.obsoletos,
        "reassemble_needed": out.reensamblar,
        "next_steps": steps,
    })
}

fn prompt_view(id: &ProjectId, beat: &BeatId, view: &ScenePromptView) -> Value {
    json!({
        "scene_id": beat.scene_id(),
        "scene_authoring": view.scene_authoring,
        "direction": view.direction,
        "direction_stale": view.direction_stale,
        "brief_hash": view.brief.hash,
        "brief_resource": scene_uri(id, beat, "brief"),
        "spec": view.spec,
        // Los textos renderizados que recibe el LLM interno (`director_prompt` y `author_prompt`) NO salen por MCP:
        // enseñan cómo se alimenta al modelo. Quien ilustra usa el brief y la dirección estructurados; el dueño los
        // ve en su interfaz local.
        "png_sha256": view.png.as_ref().map(|p| &p.sha256),
        "png_resource": scene_uri(id, beat, "png"),
        "warnings": view.warnings,
        "revisions": view.revisions.iter().map(|r| json!({
            "revision": r.n, "reason": r.motivo, "archived_at": r.archivada_en,
            "spec_hash": r.spec_hash, "title": r.titulo,
            "png_sha256": r.png.as_ref().map(|p| &p.sha256),
        })).collect::<Vec<_>>(),
    })
}

pub(crate) fn script_view(
    project: &Project,
    version: Option<u32>,
) -> Result<Value, FerimentyError> {
    let script = &project.guion;
    let selected = match version {
        Some(v) => script.versiones.iter().find(|item| item.version == v),
        None => script.versiones.last(),
    }
    .ok_or_else(|| FerimentyError::NotFound("versión de guion".into()))?;
    let paragraphs: Vec<_> = selected
        .texto
        .split("\n\n")
        .map(|text| json!({"text":text}))
        .collect();
    let approved = script
        .approved_version()
        .is_some_and(|version| version.version == selected.version);
    let mut result = json!({"script_version":selected.version, "paragraphs":paragraphs, "approved":approved,
            "user_approved": approved, "user_approved_version": script.approved_version().map(|v| v.version),
            "reviewed_by_client": selected.feedback.is_some(),
            "text_sha256": ferimenty_domain::logic::hash::script_text_hash(&selected.texto),
            "approval_note": "approved y user_approved significan que la PERSONA aprobó esta versión (approve_script); lo que devuelve review_script (rubric_passed) es solo tu revisión con la rúbrica."});
    // Memoria enriquecida (contrato v8): vista fusionada con `memory_schema` y aviso de obsolescencia.
    if let Some(view) = merged_memory_view(selected) {
        result["memory"] = view;
        result["memory_stale"] = json!(selected.continuity.as_ref().is_none_or(|c| {
            c.meta.text_sha256 != ferimenty_domain::logic::hash::script_text_hash(&selected.texto)
        }));
    }
    if approved && let Some(memory) = &selected.story_memory {
        let mut context = json!(memory);
        if memory.style.preset != project.ajustes.estilo.preset
            && let Some(fields) = context.as_object_mut()
        {
            fields.remove("style");
        }
        result["story_memory"] = context;
    }
    Ok(result)
}

pub(crate) fn status_view(status: PipelineStatus) -> Value {
    use PipelineState::*;
    let next = if let Some(job) = &status.job_activo {
        vec![format!(
            "Consulta get_job con job_id {} y espera que termine.",
            job.id
        )]
    } else {
        let step = match status.estado {
            Borrador => "Escribe el guion con write_script o ejecuta run_stage con stage=script.",
            GuionGenerado => "Lee read_script y solicita revisión humana antes de approve_script.",
            GuionAprobado => {
                "Entrega los beats con define_beats o ejecuta run_stage con stage=segment."
            }
            Segmentado => {
                "Lanza generate_voice y espera el trabajo. Usa list_scenes y submit_scene_spec con level=full para preparar los PNG."
            }
            AudioListo => {
                "Consulta list_scenes. Prepara los PNG con submit_scene_spec y level=full o ejecuta run_stage con stage=scenes."
            }
            ImagenesListas => "Ejecuta assemble_video y espera el trabajo.",
            Ensamblado | Editado => {
                "Revisa el video e invoca export_project para copiar los artefactos."
            }
        };
        vec![step.into()]
    };
    let mut body = json!(status);
    body["next_steps"] = json!(next);
    body
}

pub(crate) fn scene_state(beat: &Beat) -> Result<&SceneState, FerimentyError> {
    beat.escena
        .as_ref()
        .ok_or_else(|| FerimentyError::NotFound("escena guardada".into()))
}

fn captured_png(beat: &Beat) -> Result<&PngArtifact, FerimentyError> {
    scene_state(beat)?
        .png
        .as_ref()
        .ok_or_else(|| FerimentyError::NotFound("PNG capturado".into()))
}

impl<T> McpServer<T>
where
    T: ProjectService + PipelineService + SceneEditService + CatalogService + IllustrationService,
{
    pub(crate) async fn run_tool(
        &self,
        name: &str,
        args: &Value,
    ) -> Result<CallToolResult, FerimentyError> {
        let project = || arg::<ProjectId>(args, "project_id");
        // Cada acción de la IA que cambia algo renueva su marca de control (15 min): la interfaz no lanza etapas
        // por su cuenta mientras tanto, para no empalmarse con ella.
        if !crate::schema::is_read_only(name)
            && args["dry_run"] != true
            && args["preview_only"] != true
            && let Ok(id) = project()
        {
            self.touch_ai_lease(&id).await;
        }
        let scene = || {
            args["scene_id"]
                .as_str()
                .map(beat_id)
                .transpose()?
                .ok_or_else(|| FerimentyError::Internal("falta scene_id validado".into()))
        };
        let (body, summary) = match name {
            "create_project" => (
                self.create_project(args).await?,
                "Proyecto creado o recuperado.",
            ),
            "plan_scene_visuals" => {
                let id = project()?;
                let plans: Vec<ferimenty_domain::logic::art_plan::SceneBrief> = arg(args, "plans")?;
                let report = self.app.plan_scene_visuals(&id, plans).await?;
                let next = if report.ready {
                    "Plan completo y con variedad. Ahora define las piezas con define_art_assets y dibuja cada escena con submit_scene_art siguiendo su plan."
                } else if !report.rejected.is_empty() {
                    "Corrige solo las escenas rechazadas según sus motivos y vuelve a entregarlas."
                } else if !report.missing.is_empty() {
                    "Faltan escenas por planear (missing): entrégalas por tandas."
                } else {
                    "El conjunto necesita más variedad (problems): ajusta el plano o la acción de las escenas indicadas."
                };
                (
                    json!({"report": report, "next": next}),
                    "Plan visual recibido.",
                )
            }
            "plan_scene_motion" => {
                let id = project()?;
                let plans: Vec<ferimenty_domain::logic::motion_plan::MotionBrief> =
                    arg(args, "plans")?;
                let report = self.app.plan_scene_motion(&id, plans).await?;
                let next = if report.ready {
                    "Plan de movimiento completo. Define las piezas con define_art_assets y dibuja cada escena con submit_scene_art: una pista de motion.tracks por pieza planeada (target = su id) con la amplitud planeada, y la cámara sobre un grupo con id camera."
                } else if !report.rejected.is_empty() {
                    "Corrige solo las escenas rechazadas según sus motivos y vuelve a entregarlas."
                } else if !report.missing.is_empty() {
                    "Faltan escenas por planear (missing): entrégalas por tandas."
                } else {
                    "El conjunto necesita más variedad de movimiento (problems): cambia lo indicado en las escenas señaladas."
                };
                (
                    json!({"report": report, "next": next}),
                    "Plan de movimiento recibido.",
                )
            }
            "get_scene_plans" => {
                let id = project()?;
                let plans = self.app.scene_plans(&id).await?;
                let motion = self.app.scene_motion_plans(&id).await?;
                (
                    json!({"plans": plans, "motion_plans": motion}),
                    "Planes visual y de movimiento guardados.",
                )
            }
            "generate_art_asset" => {
                let id = project()?;
                if !self.app.get(&id).await?.ajustes.cinematic() {
                    return Err(invalid(
                        "cinematic_required",
                        "/project_id",
                        "las capas PNG requieren cinematic",
                        "usa un proyecto cinematográfico",
                    ));
                }
                let key: String = arg(args, "asset_id")?;
                let preview_only = args["preview_only"] == true;
                if !preview_only
                    && args["replace"] != true
                    && self.app.art_assets(&id).await?.contains(&key)
                {
                    return Err(invalid(
                        "asset_exists",
                        "/asset_id",
                        "ya existe la pieza",
                        "elige otro id o usa replace=true si procede",
                    ));
                }
                let reference = if args["kind"] == "reference" {
                    let reference: String = arg(args, "reference_id")?;
                    let (mime, bytes) = self.app.style_reference(&id, &reference).await?;
                    if mime != "image/png" {
                        return Err(invalid(
                            "invalid_reference",
                            "/reference_id",
                            "solo se admite PNG para capas",
                            "usa una referencia PNG del proyecto",
                        ));
                    }
                    Some(bytes)
                } else {
                    None
                };
                let (layer, meta) = crate::photo::layer(args, reference).await?;
                if preview_only {
                    let mut result = success(
                        json!({"asset":meta,"saved":false}),
                        "Muestra PNG sin guardar. Revisa detalle y transparencia antes de incorporarla.",
                    );
                    result
                        .content
                        .push(ContentBlock::image(layer.png, "image/png"));
                    return Ok(result);
                }
                self.app.define_art_assets(&id, layer.markup).await?;
                (
                    json!({"asset":meta,"saved":true,"href":format!("#{key}")}),
                    "Pieza local guardada. Colócala con use dentro de un grupo.",
                )
            }
            "define_art_assets" => {
                let id = project()?;
                let ids = if let Some(pieces) = arg::<Option<Vec<String>>>(args, "from_cast")? {
                    self.app.import_art_assets(&id, pieces).await?
                } else {
                    self.app.define_art_assets(&id, arg(args, "svg")?).await?
                };
                (
                    json!({"ok": true, "asset_ids": ids, "next": "Compón cada escena con submit_scene_art usando <use href=\"#id\"> de estas piezas."}),
                    "Piezas reutilizables guardadas.",
                )
            }
            "list_art_assets" => {
                let ids = self.app.art_assets(&project()?).await?;
                (
                    json!({"asset_ids": ids}),
                    "Piezas reutilizables del proyecto.",
                )
            }
            "list_my_styles" => {
                let styles = self.app.style_library().await?;
                (
                    json!({"styles": styles, "note": "Para ver una imagen: get_my_style_image. Para usar un estilo: create_project con my_style_id."}),
                    "Estilos que la persona guardó en Ferimenty.",
                )
            }
            "get_my_style_image" => {
                let style: String = arg(args, "style_id")?;
                let image: String = arg(args, "image_id")?;
                let (mime, bytes) = self.app.style_library_image(&style, &image).await?;
                let mut result = success(
                    json!({"style_id":style,"image_id":image,"mime":mime,"bytes":bytes.len()}),
                    "Imagen de referencia de un estilo guardado.",
                );
                result
                    .content
                    .push(ContentBlock::image(STANDARD.encode(bytes), mime));
                return Ok(result);
            }
            "list_projects" => {
                let projects: Vec<_> = self.app.list().await?.into_iter().map(|p| json!({
                    "project_id": p.id, "title":p.nombre, "state":p.estado, "updated_at":p.actualizado_en,
                })).collect();
                (json!({"projects":projects}), "Lista de proyectos.")
            }
            "get_project_status" => (
                status_view(self.app.status(&project()?).await?),
                "Estado y próximos pasos.",
            ),
            "delete_project" => {
                let id = project()?;
                let mut requests = self.create_requests.lock().await;
                self.app.delete(&id).await?;
                requests.retain(|_, (_, response)| {
                    response["project_id"].as_str() != Some(id.as_str())
                });
                (json!({"ok":true}), "Proyecto eliminado.")
            }
            "reopen_from" => {
                let id = project()?;
                let marks = self.app.reopen_from(&id, arg(args, "stage")?).await?;
                let status = status_view(self.app.status(&id).await?);
                (
                    json!({"invalidated":marks,"state":status["estado"],"next_steps":status["next_steps"]}),
                    "Etapa reabierta.",
                )
            }
            "run_stage" => {
                let stage: Stage = arg(args, "stage")?;
                if args["memory_only"].as_bool().unwrap_or(false) {
                    if stage != Stage::Script {
                        return Err(invalid(
                            "memory_only_needs_script",
                            "/memory_only",
                            "memory_only solo se combina con stage=script.",
                            "Usa stage=script o quita memory_only.",
                        ));
                    }
                    (
                        stage_job(self.app.refresh_memory(&project()?, None).await?),
                        "Extracción de memoria encolada.",
                    )
                } else {
                    (
                        stage_job(self.app.run_stage(&project()?, stage).await?),
                        "Etapa encolada.",
                    )
                }
            }
            "run_all" => (
                stage_job(
                    self.app
                        .run_all(
                            &project()?,
                            args["force_approve"].as_bool().unwrap_or(false),
                        )
                        .await?,
                ),
                "Pipeline encolado.",
            ),
            "get_job" => {
                let job = self.app.get_job(&arg(args, "job_id")?).await?;
                (
                    json!({"job_id":job.id, "project_id":job.project_id, "status":job.status,
                    "progress":{"stage":job.stage,"pct":job.percent,"message":job.message},
                    "result":job.result,"error":job.error}),
                    "Estado del trabajo.",
                )
            }
            "cancel_job" => {
                let job_id: ferimenty_domain::JobId = arg(args, "job_id")?;
                self.app.cancel_job(&job_id).await?;
                // Una solicitud aceptada no es un trabajo cancelado: el estado terminal llega después.
                let job = self.app.get_job(&job_id).await?;
                let canceled = format!("{:?}", job.status)
                    .to_lowercase()
                    .contains("cancel");
                (
                    json!({"ok":true, "cancel_requested": true, "canceled": canceled, "status": job.status,
                        "next": "Consulta get_job hasta que status sea terminal (canceled): la solicitud puede tardar en detener el trabajo."}),
                    "Solicitud de cancelación procesada.",
                )
            }
            "write_script" => return self.write_script(&project()?, args).await,
            "read_script" => {
                let p = self.app.get(&project()?).await?;
                (
                    script_view(&p, arg(args, "version")?)?,
                    "Versión del guion.",
                )
            }
            "review_script" => {
                let id = project()?;
                let report = self
                    .app
                    .review_script(
                        &id,
                        args["criteria"].clone(),
                        arg(args, "weaknesses")?,
                        arg::<Option<String>>(args, "comments")?.unwrap_or_default(),
                    )
                    .await?;
                let next = if report.approved {
                    "Entrega la memoria de la historia con submit_story_memory y muéstrale el guion a la persona para su aprobación."
                } else {
                    "Reescribe con write_script atendiendo tus debilidades y vuelve a revisar con review_script."
                };
                (
                    json!({"review": report, "rubric_passed": report.approved, "reviewed_by": "client_model",
                        "user_approved": false, "version": report.version,
                        "note": "Es TU revisión con la rúbrica, no una evaluación independiente ni la aprobación de la persona: esa se da con approve_script después de que ella lea el guion.",
                        "next": next}),
                    "Revisión del guion guardada.",
                )
            }
            "submit_story_memory" => {
                let id = project()?;
                let memory = json!({
                    "protagonist": args["protagonist"],
                    "characters": args.get("characters").cloned().unwrap_or(json!([])),
                    "locations": args.get("locations").cloned().unwrap_or(json!([])),
                    "recurring_props": args.get("recurring_props").cloned().unwrap_or(json!([])),
                    "tone": args.get("tone").cloned().unwrap_or(json!("")),
                    "motifs": args.get("motifs").cloned().unwrap_or(json!([])),
                    "research": args.get("research").cloned().unwrap_or(json!(null)),
                });
                self.app.submit_story_memory(&id, memory).await?;
                (
                    json!({"ok": true, "next": "Con el guion aprobado, define los beats con define_beats."}),
                    "Memoria de la historia guardada.",
                )
            }
            "approve_script" => {
                // La IA debe haber revisado SU guion antes de pedir la aprobación de la persona.
                let current = self.app.get(&project()?).await?;
                let wanted: u32 = arg(args, "script_version")?;
                let reviewed = current
                    .guion
                    .versiones
                    .iter()
                    .find(|v| v.version == wanted)
                    .is_some_and(|v| v.feedback.is_some());
                if !reviewed {
                    return Ok(failure(
                        json!({"ok": false, "code": "script_not_reviewed"}),
                        "Antes de pedir la aprobación, revisa tu guion con review_script (rúbrica del crítico) y reescribe si no pasa.",
                    ));
                }
                let state = self
                    .app
                    .approve_script(&project()?, arg(args, "script_version")?)
                    .await?;
                (
                    json!({"state":state,"next_steps":["Entrega los beats con define_beats."]}),
                    "Guion aprobado.",
                )
            }
            "approve_visual_sample" => {
                self.app.approve_visual_sample(&project()?).await?;
                (
                    json!({"ok": true, "next": "Dibuja el resto de las escenas con las mismas fichas y piezas; revisa todo con get_contact_sheet."}),
                    "Muestra visual aprobada.",
                )
            }
            "define_beats" => {
                let id = project()?;
                let beats: Vec<McpBeat> = arg(args, "beats")?;
                let report = self
                    .app
                    .submit_beats(
                        &id,
                        beats.into_iter().map(Into::into).collect(),
                        arg(args, "expected_version")?,
                    )
                    .await?;
                if !report.ok {
                    return Ok(failure(
                        json!({"ok":false,"report":report,"errors":report.errors}),
                        "Corrige los beats indicados.",
                    ));
                }
                (
                    json!({"ok":true,"report":report,"next_steps":["Usa list_scenes para conocer los scene_id."]}),
                    "Beats guardados.",
                )
            }
            "list_scene_templates" => (
                json!({"templates":self.app.templates(args["style_preset"].as_str()).await}),
                "Plantillas disponibles.",
            ),
            "submit_scene_spec" => return self.submit_spec(&project()?, &scene()?, args).await,
            "validate_scene" => {
                let report = self
                    .app
                    .validate_scene(&project()?, &scene()?, arg(args, "level")?)
                    .await?;
                if !report.ok {
                    return Ok(failure(
                        json!(report),
                        "Corrige la escena según los errores de validación.",
                    ));
                }
                (json!(report), "Escena válida.")
            }
            "capture_scene_png" => {
                let id = project()?;
                let beat = scene()?;
                let scale = arg::<Option<u32>>(args, "scale")?.unwrap_or(1);
                let (png, report) = self
                    .app
                    .capture_scene_with_report(&id, &beat, scale)
                    .await?;
                if !report.ok {
                    return Ok(failure(
                        json!(report),
                        "Corrige la escena antes de capturar.",
                    ));
                }
                (
                    json!({"ok":true,"png_resource": scene_uri(&id,&beat,if scale==1 { "png" } else { "png/2" }),
                    "width":png.ancho,"height":png.alto,"sha256":png.sha256,"metrics":report.metrics}),
                    "PNG capturado.",
                )
            }
            "get_illustration_tasks" => {
                let id = project()?;
                let tasks = self.app.illustration_tasks(&id).await?;
                let mut body = json!(tasks);
                body["interaction_guide"] = json!({
                    "spec":"En simple-eficaz y comic-warm usa composition.staging.kind con facing, conversation, embrace o handoff, dos personajes de pie (body=parado), primero a la izquierda y segundo a la derecha. El primero habla u ofrece. Solo handoff lleva un objeto portátil en props. Para mostrarlo usa presenting y hero=cast.0.",
                    "perspective":"Con una figura local de pie sin staging en simple-eficaz o comic-warm usa viewpoint profile-left, profile-right, back, turn-left, turn-right o turn-away. elevation high o low inclina el plano. atmosphere acepta una lista sin repetir de vegetation, wind, rain, water y smoke según el fondo.",
                    "environment":"Para un personaje frontal con body=parado y hero=cast.0 usa composition.staging.kind. Usa open-door, sit-down, climb-stairs o hammer con props vacío. Para pick-up coloca un solo objeto portátil en props. En cast[0].expression usa happy, surprised, sad o scared.",
                    "motion":"Con animated_html y especificación local, conversation usa la voz y alterna los turnos. Para una figura sola usa marcha, corre o entrando en plano general. Los objetos del plano guían los desvíos. embrace acerca a la pareja y handoff transfiere una pieza de izquierda a derecha. Comprueba el inicio, el contacto a mitad de escena y el final con get_scene_preview. En SVG propio declara tus pistas y controles.",
                    "svg":"En arte propio orienta las miradas hacia el interlocutor. Une hombro, codo y muñeca. En un abrazo cruza los brazos por delante de los torsos. En una entrega dibuja el objeto una vez y apóyalo en ambas palmas. Comprueba el contacto en la vista previa."
                });
                body["background_guide"] = json!({
                    "how": "En submit_scene_art usa assisted_background con un SVG de primer plano transparente. Conserva tus grupos, expresiones y movimientos. Revisa el PNG con get_scene_preview. Para un fondo propio omite el campo.",
                    "places": ["bosque","biblioteca","calle","parque","montana","mar-abierto","bajo-agua"],
                    "example": {"place":"bosque","contacts":[{"x":50,"y":82,"width":18}]},
                    "units": "porcentaje entero del lienzo. Solo pies fijos en tierra. Se usa un fondo vectorial si no hay difusión."
                });
                body["art_budget"] = self.app.inspect_art(&id, None, None).await?;
                // La memoria de la historia (personajes con su aspecto, lugares, época y tono) llega junto a las
                // escenas: es contexto para ilustrar con coherencia, no un límite.
                let project = self.app.get(&id).await?;
                body["visual_cast"] = json!(project.ajustes.ia.visual_cast);
                if let Some(source) = &project.ajustes.ia.cast_from_project
                    && let Ok(ids) = self.app.art_assets(source).await
                {
                    body["cast_assets"] = json!(ids);
                }
                if let Ok(script) = script_view(&project, None)
                    && let Some(memory) =
                        script.get("story_memory").or_else(|| script.get("memory"))
                {
                    body["story_memory"] = memory.clone();
                }
                (
                    body,
                    "Escenas que debe ilustrar la IA externa, con el estilo propio y las reglas del dibujo.",
                )
            }
            "mark_scenes" => {
                let id = project()?;
                let ids: Vec<String> = arg(args, "scene_ids")?;
                let beats = ids
                    .iter()
                    .map(|s| beat_id(s))
                    .collect::<Result<Vec<_>, _>>()?;
                let marks = self.app.set_manual_marks(&id, beats).await?;
                (
                    json!({"marks": marks}),
                    "Marcas actualizadas: las escenas marcadas son las que la IA externa debe mejorar.",
                )
            }
            "submit_scene_art" => {
                let (id, beat) = (project()?, scene()?);
                let mut refreshed;
                let args = if args["refresh_assets"] == true {
                    let p = self.app.get(&id).await?;
                    if args["expected_version"] != json!(p.version) {
                        return Err(invalid(
                            "preview_conflict",
                            "/expected_version",
                            "la versión del proyecto cambió",
                            "consulta list_scenes con audit=true",
                        ));
                    }
                    let b = p
                        .beats
                        .iter()
                        .find(|b| b.id == beat)
                        .ok_or_else(|| FerimentyError::NotFound(beat.to_string()))?;
                    let mut original = crate::audit::source(self.artifacts.as_ref(), &p, b)
                        .await
                        .ok_or_else(|| {
                        invalid(
                            "source_unavailable",
                            "/refresh_assets",
                            "no hay SVG fuente vinculado a esta revisión",
                            "conserva la copia incrustada o entrega svg y motion",
                        )
                    })?;
                    refreshed = args.clone();
                    refreshed["svg"] = original["svg"].take();
                    if refreshed.get("assisted_background").is_none() {
                        refreshed["assisted_background"] = json!(
                            b.escena
                                .as_ref()
                                .and_then(|s| s.spec.bg.assistance.as_ref())
                        );
                    }
                    refreshed["motion"] = json!(
                        b.escena
                            .as_ref()
                            .and_then(|s| s.spec.art.as_ref())
                            .and_then(|a| a.motion.as_ref())
                    );
                    &refreshed
                } else {
                    args
                };
                if let Some(help) = args.get("assisted_background")
                    && matches!(help["place"].as_str(), Some("mar-abierto" | "bajo-agua"))
                    && help["contacts"].as_array().is_some_and(|c| !c.is_empty())
                {
                    return Err(invalid(
                        "invalid_assistance",
                        "/assisted_background/contacts",
                        "No hay suelo para estos apoyos en el agua",
                        "Omite contacts en escenas acuáticas",
                    ));
                }
                if args["dry_run"].as_bool().unwrap_or(false) {
                    let report = self
                        .app
                        .inspect_art(&id, Some(arg(args, "svg")?), arg(args, "motion")?)
                        .await?;
                    return Ok(success(
                        report,
                        "Presupuesto y validación técnica. Sin guardar, verificar el plan ni renderizar.",
                    ));
                }
                let report = self
                    .app
                    .submit_scene_art_with_background(
                        &id,
                        &beat,
                        arg(args, "svg")?,
                        arg::<Option<ferimenty_domain::ArtMotion>>(args, "motion")?,
                        arg(args, "assisted_background")?,
                        arg(args, "expected_version")?,
                    )
                    .await?;
                let mut body = json!({"ok":report.ok,"validation":report.validation,"spec_hash":report.spec_hash});
                if !report.ok {
                    body["errors"] = body["validation"]["errors"].clone();
                    return Ok(failure(
                        body,
                        "Corrige el dibujo según los errores y vuelve a entregarlo.",
                    ));
                }
                body["png_resource"] = json!(scene_uri(&id, &beat, "png"));
                body["visual_review_complete"] = json!(false);
                body["review"] = json!("static_png");
                let rig = &args["motion"]["rig"];
                let auto = [
                    "actors",
                    "contacts",
                    "arms",
                    "eyes",
                    "parallax",
                    "poses",
                    "landmarks",
                ]
                .iter()
                .any(|k| rig.get(*k).is_some());
                if args["review_motion"].as_bool().unwrap_or(auto) {
                    // El dibujo ya quedó guardado. Una captura fallida se informa aparte.
                    let mut result_frames = Vec::new();
                    body["review"] = json!("UNVERIFIED_MOTION");
                    if let Ok(p) = self.app.get(&id).await
                        && p.ajustes.render_engine == RenderEngine::AnimatedHtml
                        && let Some(i) = p.beats.iter().position(|b| b.id == beat)
                    {
                        let options = PreviewOptions {
                            compare_detail: false,
                            times: vec![0.0, 0.5, 1.0],
                            max_px: 384,
                            actors: vec![],
                            contacts: vec![],
                        };
                        match self.app.preview_motion(&id, &beat, options).await {
                            Ok(preview) if preview.report["spec_hash"] == body["spec_hash"] => {
                                body["review_saved"] = json!(
                                    crate::audit::save(
                                        self.artifacts.as_ref(),
                                        &p,
                                        i,
                                        &preview.report
                                    )
                                    .await
                                );
                                body["review"] = preview.report;
                                result_frames = preview.frames;
                            }
                            Ok(_) => {
                                body["review_error"] = json!("La escena cambió durante la captura.")
                            }
                            Err(e) => body["review_error"] = json!(e.to_string()),
                        }
                    }
                    let mut reply = success(
                        body,
                        "Dibujo guardado. Consulta review y comprueba visualmente los gestos antes del montaje.",
                    );
                    for frame in result_frames {
                        reply
                            .content
                            .push(ContentBlock::image(STANDARD.encode(frame), "image/jpeg"));
                    }
                    return Ok(reply);
                }
                (
                    body,
                    "PNG estático capturado. En animated_html revisa get_scene_preview con times=[0,0.5,1] y contacts para agarres o gestos.",
                )
            }
            "submit_scene_illustration" => {
                let (id, beat) = (project()?, scene()?);
                let report = self
                    .app
                    .submit_illustration(
                        &id,
                        &beat,
                        arg(args, "svg")?,
                        arg(args, "expected_version")?,
                    )
                    .await?;
                let mut body = json!({"ok":report.ok,"validation":report.validation,"spec_hash":report.spec_hash,
                    "auto_fixes_applied":report.auto_fixes_applied});
                if !report.ok {
                    body["errors"] = body["validation"]["errors"].clone();
                    return Ok(failure(
                        body,
                        "Corrige el dibujo según los errores y vuelve a entregarlo.",
                    ));
                }
                body["png_resource"] = json!(scene_uri(&id, &beat, "png"));
                (body, "Ilustración guardada y escena capturada de nuevo.")
            }
            "get_style_reference" => {
                let id = project()?;
                let reference: String = arg(args, "reference_id")?;
                let (mime, bytes) = self.app.style_reference(&id, &reference).await?;
                let mut result = success(
                    json!({"reference_id":reference,"mime":mime,"bytes":bytes.len()}),
                    "Imagen de referencia del estilo.",
                );
                result
                    .content
                    .push(ContentBlock::image(STANDARD.encode(bytes), mime));
                return Ok(result);
            }
            "get_contact_sheet" => {
                let id = project()?;
                return self
                    .contact_sheet(
                        &id,
                        arg::<Option<u32>>(args, "from")?,
                        arg::<Option<u32>>(args, "to")?,
                    )
                    .await;
            }
            "get_scene_preview" => {
                let id = project()?;
                let beat = scene()?;
                let max_px = arg::<Option<u32>>(args, "max_px")?.unwrap_or(768);
                let revision = arg::<Option<u32>>(args, "revision")?;
                if args["cut_before"] == true {
                    if ["revision", "times", "actors", "contacts"]
                        .iter()
                        .any(|k| args.get(*k).is_some())
                        || args["compare_detail"] == true
                    {
                        return Err(invalid(
                            "preview_conflict",
                            "/cut_before",
                            "el corte usa dos instantes fijos",
                            "envía solo proyecto, escena y max_px",
                        ));
                    }
                    let p = self.app.get(&id).await?;
                    let i = p
                        .beats
                        .iter()
                        .position(|b| b.id == beat)
                        .filter(|i| *i > 0)
                        .ok_or_else(|| {
                            invalid(
                                "no_previous_scene",
                                "/scene_id",
                                "no hay escena previa",
                                "elige la segunda escena o una posterior",
                            )
                        })?;
                    let mut frames = Vec::new();
                    let mut reports = Vec::new();
                    for (j, time) in [(i - 1, 1.0), (i, 0.0)] {
                        let preview = self
                            .app
                            .preview_motion(
                                &id,
                                &p.beats[j].id,
                                PreviewOptions {
                                    compare_detail: false,
                                    times: vec![time],
                                    max_px,
                                    actors: vec![],
                                    contacts: vec![],
                                },
                            )
                            .await?;
                        if preview.report["project_revision"] != json!(p.version) {
                            return Err(invalid(
                                "preview_conflict",
                                "/scene_id",
                                "el proyecto cambió durante la captura",
                                "consulta de nuevo el corte",
                            ));
                        }
                        frames.extend(preview.frames);
                        reports.push(preview.report);
                    }
                    let mut reply = success(
                        json!({"from":p.beats[i-1].id.scene_id(),"to":beat.scene_id(),
                        "reports":reports,"visual_review_complete":false}),
                        "Último cuadro anterior y primer cuadro actual.",
                    );
                    for bytes in frames {
                        reply
                            .content
                            .push(ContentBlock::image(STANDARD.encode(bytes), "image/jpeg"));
                    }
                    return Ok(reply);
                }
                let compare_detail = args["compare_detail"] == true;
                if compare_detail
                    || args.get("times").is_some()
                    || args.get("contacts").is_some()
                    || args.get("actors").is_some()
                {
                    if revision.is_some() {
                        return Err(invalid(
                            "preview_conflict",
                            "/revision",
                            "la revisión histórica solo conserva el PNG",
                            "omite revision para evaluar el movimiento vigente",
                        ));
                    }
                    let times = arg::<Option<Vec<f64>>>(args, "times")?
                        .unwrap_or_else(|| vec![0.0, 0.5, 1.0]);
                    let contacts =
                        arg::<Option<Vec<ContactProbe>>>(args, "contacts")?.unwrap_or_default();
                    let actors =
                        arg::<Option<Vec<ActorProbe>>>(args, "actors")?.unwrap_or_default();
                    let preview = self
                        .app
                        .preview_motion(
                            &id,
                            &beat,
                            PreviewOptions {
                                compare_detail,
                                times,
                                max_px,
                                contacts,
                                actors,
                            },
                        )
                        .await?;
                    let mut result = success(
                        preview.report,
                        "Fotogramas de la escena en orden de consulta. Revisa visualmente los apoyos y las oclusiones.",
                    );
                    for bytes in preview.frames {
                        result
                            .content
                            .push(ContentBlock::image(STANDARD.encode(bytes), "image/jpeg"));
                    }
                    return Ok(result);
                }
                return self.preview(&id, &beat, max_px, revision).await;
            }
            "get_scene_prompt" => {
                let (id, beat) = (project()?, scene()?);
                let view = self.app.scene_prompt(&id, &beat).await?;
                (
                    prompt_view(&id, &beat, &view),
                    "Prompt y revisiones de la escena.",
                )
            }
            "edit_scene_prompt" => {
                let (id, beat) = (project()?, scene()?);
                let direction: SceneDirection = arg(args, "direction")?;
                if args["dry_run"].as_bool().unwrap_or(false) {
                    let check = self.app.check_direction(&id, &beat, direction).await?;
                    (
                        json!({"scene_id":beat.scene_id(),"direction":check.direction,
                        "warnings":check.warnings,
                        "next_steps":["Repite sin dry_run para regenerar la imagen con esta dirección."]}),
                        "Dirección normalizada y validada; no se guardó.",
                    )
                } else {
                    let out = self
                        .app
                        .regenerate_image_with_direction(&id, &beat, direction)
                        .await?;
                    (edit_view(&beat, out), "Regeneración de la imagen encolada.")
                }
            }
            "edit_scene_narration" => {
                let (id, beat) = (project()?, scene()?);
                let edit = NarrationEdit {
                    texto: arg(args, "text")?,
                    regenerar_voz: args["regenerate_voice"].as_bool().unwrap_or(true),
                    regenerar_imagen: args["regenerate_image"].as_bool().unwrap_or(false),
                };
                let out = self.app.edit_narration(&id, &beat, edit).await?;
                (edit_view(&beat, out), "Narración guardada.")
            }
            "set_scene_voice" => {
                let (id, beat) = (project()?, scene()?);
                let voice: Option<String> = arg(args, "voice_id")?;
                let regenerate = args["regenerate"].as_bool().unwrap_or(true);
                let out = self
                    .app
                    .set_scene_voice(&id, &beat, voice, regenerate)
                    .await?;
                (edit_view(&beat, out), "Voz de la escena actualizada.")
            }
            "redo_scene" => {
                let (id, beat) = (project()?, scene()?);
                let what = RedoScene {
                    narracion: args["narration"].as_bool().unwrap_or(false),
                    imagen: args["image"].as_bool().unwrap_or(true),
                    voz: args["voice"].as_bool().unwrap_or(true),
                };
                let out = self.app.redo_scene(&id, &beat, what).await?;
                (edit_view(&beat, out), "Escena rehecha en cola.")
            }
            "revert_scene_image" => {
                let (id, beat) = (project()?, scene()?);
                let out = self
                    .app
                    .revert_scene_image(&id, &beat, arg(args, "revision")?)
                    .await?;
                (edit_view(&beat, out), "Imagen restaurada.")
            }
            "regenerate_scene" => {
                let id = project()?;
                let beat = scene()?;
                let mode = match args["mode"].as_str() {
                    Some("llm") if args.get("spec").is_none() => RegenMode::Llm,
                    Some("template") if args.get("spec").is_none() => RegenMode::Template,
                    Some("apply_spec") if args.get("spec").is_some() => {
                        check_spec(args, &beat)?;
                        RegenMode::ApplySpec(args["spec"].clone())
                    }
                    _ => {
                        return Err(invalid(
                            "schema",
                            "/spec",
                            "spec es obligatoria para apply_spec y se omite en los otros modos.",
                            "Elige llm, template o apply_spec con su spec.",
                        ));
                    }
                };
                (
                    stage_job(self.app.regenerate_scene(&id, &beat, mode).await?),
                    "Regeneración encolada.",
                )
            }
            "list_scenes" => {
                if args["audit"] == true {
                    let p = self.app.get(&project()?).await?;
                    return Ok(success(
                        crate::audit::manifest(
                            &p,
                            self.app.brand_watermark(),
                            self.artifacts.as_ref(),
                        )
                        .await,
                        "Manifiesto y continuidad declarada por toma.",
                    ));
                }
                let scenes: Vec<_> = self.app.list_scenes(&project()?).await?.into_iter().map(|s| json!({
                    "scene_id":s.scene_id,"beat_id":s.beat_id,"status":s.estado,"stale":s.obsoleta,
                    "spec_hash":s.spec_hash,"png_hash":s.png_hash,
                })).collect();
                (json!(scenes), "Lista de escenas.")
            }
            "list_voices" => {
                let voices: Vec<_> = self
                    .app
                    .voices()
                    .await?
                    .into_iter()
                    .map(|v| {
                        json!({
                            "voice_id":v.id,"name":v.nombre,"language":v.idioma,
                            "kind":v.tipo,"quality":v.calidad,"gender":v.genero,
                            "requires_model":v.requiere_modelo,
                        })
                    })
                    .collect();
                (json!(voices), "Voces disponibles.")
            }
            "get_video_options" => (
                self.video_options(args).await?,
                "Propuesta de video lista para confirmar con la persona.",
            ),
            "get_voice_engine" => (
                json!(self.app.voice_engine_status().await),
                "Estado del motor de voz.",
            ),
            "forget_voice" => {
                let voice: String = arg(args, "voice_id")?;
                self.app.forget_voice(&voice).await?;
                (json!({"ok":true}), "Voz olvidada.")
            }
            "generate_voice" => {
                let id = project()?;
                if let Some(voice) = args["voice_id"].as_str() {
                    if !self.app.voices().await?.iter().any(|v| v.id == voice) {
                        return Err(invalid(
                            "voice_unknown",
                            "/voice_id",
                            "Voz desconocida.",
                            "Selecciona una voz de list_voices.",
                        ));
                    }
                    let p = self.app.get(&id).await?;
                    let mut settings = p.ajustes;
                    let selected = VoiceRef::Builtin(voice.into());
                    if settings.voz != selected {
                        let current = voice_summary(&settings.voz, None);
                        settings.voz = selected;
                        if self.save_settings(&id, settings, p.version).await.is_err() {
                            return Err(invalid(
                                "voice_locked",
                                "/voice_id",
                                &format!(
                                    "La voz del proyecto ya está fijada ({}) y no se puede cambiar después de aprobar el guion.",
                                    current["resolved_voice_id"].as_str().unwrap_or("?")
                                ),
                                "Fija la voz al crear el proyecto con create_project.voice_id, o reabre desde la etapa de guion para cambiarla.",
                            ));
                        }
                    }
                }
                (
                    stage_job(self.app.run_stage(&id, Stage::Voice).await?),
                    "Síntesis de voz encolada.",
                )
            }
            "assemble_video" => {
                let id = project()?;
                self.app.visual_sample_gate(&id).await?;
                if let Some(formats) = arg::<Option<Vec<McpFormat>>>(args, "formats")? {
                    if args.get("parts").is_some() {
                        return Err(invalid(
                            "schema",
                            "/parts",
                            "Cada formato derivado produce un MP4 completo.",
                            "Usa parts solo para el ensamblado maestro.",
                        ));
                    }
                    let request = ExportVideos {
                        formatos: formats.into_iter().map(Into::into).collect(),
                        incluir_subtitulos: args["subtitles"]
                            .as_str()
                            .map(|value| value == "karaoke"),
                    };
                    let job = self.app.export_videos(&id, request).await?;
                    let mut reply = stage_job(job);
                    reply["output_kind"] = json!("derived_formats");
                    return Ok(success(
                        reply,
                        "Formatos derivados encolados. Consulta get_job para verificar cada salida.",
                    ));
                }
                if args.get("subtitles").is_some() || args.get("parts").is_some() {
                    let p = self.app.get(&id).await?;
                    let mut settings = p.ajustes.clone();
                    if let Some(subs) = args["subtitles"].as_str() {
                        settings.incluir_subtitulos = subs == "karaoke";
                    }
                    if let Some(parts) = arg(args, "parts")? {
                        settings.partes_video = parts;
                    }
                    if settings != p.ajustes {
                        self.save_settings(&id, settings, p.version).await?;
                    }
                }
                let snapshot = self.app.get(&id).await?;
                let mut reply = stage_job(self.app.run_stage(&id, Stage::Assemble).await?);
                reply["output_kind"] = json!("master");
                let mut audit = crate::audit::manifest(
                    &snapshot,
                    self.app.brand_watermark(),
                    self.artifacts.as_ref(),
                )
                .await;
                for field in [
                    "continuity_warnings",
                    "asset_changes",
                    "unverified_motion",
                    "motion_warnings",
                ] {
                    reply[field] = audit[field].take();
                }
                (
                    reply,
                    "Montaje principal encolado. Verifica get_job y get_project_status antes de darlo por terminado.",
                )
            }
            "export_project" => {
                let include = args["include"].as_str().unwrap_or_default();
                (
                    json!({"path":self.export_project(&project()?, include).await?}),
                    "Archivos exportados.",
                )
            }
            _ => {
                return Err(FerimentyError::Internal(
                    "herramienta sin implementación".into(),
                ));
            }
        };
        Ok(success(body, summary))
    }

    /// Propuesta completa para que la IA pregunte UNA sola vez, con lo que de verdad hay disponible.
    async fn video_options(&self, args: &Value) -> Result<Value, FerimentyError> {
        let idea = args["idea"].as_str().unwrap_or("").to_lowercase();
        let language = video_language(args, &idea);
        let has = |words: &[&str]| words.iter().any(|w| idea.contains(w));
        let (aspect, aspect_why) = if has(&[
            "tiktok",
            "reels",
            "shorts",
            "vertical",
            "stories",
            "historia de instagram",
        ]) {
            ("9:16", "la idea suena a redes verticales")
        } else {
            ("16:9", "horizontal es lo más compatible")
        };
        // La duración la decide la historia, no un número fijo: un cuento o una leyenda necesita más tiempo
        // que un anuncio. Un guion corto no «se corrige» después: se queda corto.
        let (target_seconds, target_why) = if has(&[
            "segundos", "tiktok", "reels", "shorts", "rápido", "rapido", "corto",
        ]) {
            (45.0_f32, "suena a un video corto")
        } else if has(&[
            "story",
            "fairy tale",
            "cuento",
            "historia",
            "fábula",
            "fabula",
            "leyenda",
            "relato",
            "cuéntame",
            "cuentame",
        ]) {
            (
                150.0,
                "una historia con inicio, nudo y final necesita tiempo para respirar",
            )
        } else if has(&[
            "explica",
            "tutorial",
            "cómo",
            "como funciona",
            "documental",
            "explain",
            "documentary",
            "how it works",
        ]) {
            (120.0, "explicar algo con ejemplos pide un par de minutos")
        } else {
            (60.0, "un minuto es un punto medio razonable")
        };
        let duration = args["target_seconds"]
            .as_u64()
            .map(|v| v as f32)
            .or_else(|| explicit_duration(&idea));
        let (target_seconds, target_why) = duration.map_or((target_seconds, target_why), |v| {
            (v, "duración indicada por la persona")
        });
        let aspect_arg = args["aspect"].as_str().or_else(|| {
            ["9:16", "16:9", "1:1", "4:5"]
                .into_iter()
                .find(|a| idea.contains(a))
        });
        let (aspect, aspect_why) = aspect_arg.map_or((aspect, aspect_why), |a| {
            (a, "formato indicado por la persona")
        });
        let band = ferimenty_domain::logic::script_checks::words_band(target_seconds);
        // Una imagen cada ~5 s mantiene el video vivo; el máximo del proyecto lo marca la app.
        let recommended_scenes = ((target_seconds / 5.0).round() as u32).clamp(3, 60);
        let voices = self.app.voices().await?;
        let matching: Vec<_> = voices
            .iter()
            .filter(|voice| same_language(&voice.idioma, &language))
            .collect();
        let usable: Vec<_> = matching
            .iter()
            .copied()
            .filter(|v| !v.requiere_modelo)
            .collect();
        let best = usable
            .iter()
            .find(|v| v.calidad.as_deref() == Some("alta"))
            .or_else(|| usable.first());
        let high_quality = usable.iter().any(|v| v.calidad.as_deref() == Some("alta"));
        let engine = self.app.voice_engine_status().await;
        let local = self.app.health().await;
        let account_quota = self.app.video_quota_status().await;
        let mut warnings = Vec::new();
        if let Some(q) = &account_quota
            && q["aplicada"] == true
            && q["restan"] == 0
        {
            warnings.push(
                "A la persona ya no le quedan videos hoy en su plan: dile que se renueva a medianoche UTC (cuota.reinicia_en) y que puede ver sus planes desde la app; create_project y run_all fallarán con quota_exceeded.",
            );
        }
        if usable.is_empty() {
            warnings.push("No hay una voz lista para el idioma pedido. Ofrece instalar la voz de calidad en la app o pide elegir explícitamente otra voz compatible.");
        } else if !high_quality {
            warnings.push(
                "Solo hay voces de calidad baja (voz del sistema). La voz de alta calidad no está instalada y no puede instalarse desde aquí: dile a la persona que se instala desde la pantalla Voz de la app, y ofrécele seguir con la voz disponible.",
            );
        }
        let voice_mode = if has(&[
            "dialogue",
            "conversation",
            "character voices",
            "diálogo",
            "dialogo",
            "conversación",
            "conversacion",
            "entre dos",
            "personajes",
        ]) {
            "personajes"
        } else {
            "narrador"
        };
        let styles: Vec<Value> = self
            .app
            .styles()
            .await
            .into_iter()
            .map(|s| json!({"style_preset": s.id, "name": s.nombre}))
            .collect();
        Ok(json!({
            "proposal": {
                "language": language,
                "target_seconds": target_seconds,
                "target_reason": target_why,
                "sources":{"aspect":if aspect_arg.is_some(){"user"}else{"recommendation"},"target_seconds":if duration.is_some(){"user"}else{"recommendation"}},
                "direction":"Ofrece una muestra de grupo, contacto y rostro. Divide una acción clave en preparación, gesto y reacción sin repetir la voz. La persona puede delegar o revisar la coreografía.",
                "limits": {
                    "script_total_chars": ferimenty_domain::logic::input::InputLimits::DEFAULT.script_total_chars,
                    "paragraph_chars": ferimenty_domain::logic::input::InputLimits::DEFAULT.paragraph_chars,
                    "paragraphs_max": ferimenty_domain::logic::input::InputLimits::DEFAULT.paragraphs_max,
                    "beat_narration_chars": ferimenty_domain::logic::input::InputLimits::DEFAULT.beat_narration_chars,
                    "beats_max": ferimenty_domain::logic::input::InputLimits::DEFAULT.beats_max,
                    "scenes_max": ferimenty_domain::logic::density::MAX_NODES,
                    "how_counted": "caracteres Unicode tras normalizar; el servidor informa lo medido y el máximo si algo lo excede",
                    "duration_note": "la duración objetivo es lo que pide la persona; la estimada sale del texto a unas 2,5 palabras por segundo y puede diferir un poco de la real de la voz",
                },
                "script_words": {"target": band.target, "min": band.min, "max": band.max,
                    "note": "el guion se mide a unas 2,5 palabras por segundo; si se queda corto o largo, la app lo rechaza"},
                "aspect": aspect,
                "aspect_reason": aspect_why,
                "voice_mode": voice_mode,
                "dialogue_markers": if same_language(&language, "en") {
                    ["[female voice: NAME]", "[male voice: NAME]"]
                } else {
                    ["[voz femenina: NOMBRE]", "[voz masculina: NOMBRE]"]
                },
                "voice_id": best.map(|v| v.id.clone()),
                "voice_name": best.map(|v| v.nombre.clone()),
                "voice_quality": best.and_then(|v| v.calidad.clone()),
                "ai_mode": null,
                "ai_mode_note": "No lo decidas por la persona: es la primera pregunta de la propuesta (ver ai_mode_question). Solo si dijo «decide tú» o «adelante», elige tú y cuéntaselo.",
                "subtitles": "karaoke",
                "render_engine": "animated_html",
                "scenes": {"recommended": recommended_scenes, "every_seconds": 5, "max": 200,
                    "note": "una escena por momento visual de la historia, a razón de una cada 4 a 6 s; si la historia tiene más momentos, usa más (hasta el máximo) en vez de comprimirla"},
                "style": "elígelo tú según el tono de la historia y varíalo entre videos; la persona puede pedir otro o dar una imagen de referencia",
            },
            "options": {
                "art_generation":crate::photo::capabilities(),
                "aspect": {"16:9": "horizontal (YouTube, presentaciones)", "9:16": "vertical (TikTok, Reels, Shorts)", "1:1": "cuadrado", "4:5": "retrato (Instagram)"},
                "voice_mode": {"narrador": "una voz en off, como un cuentacuentos, que también cuenta lo que dicen los personajes", "personajes": "una voz distinta por personaje"},
                "target_seconds": "cualquiera entre 30 y 600; sugeridos 45 (corto), 60, 120, 150 (cuento), 180, 300",
                "ai_mode": {
                    "detallado": "solo IA de pago: tú escribes el guion y haces los dibujos; el más rápido de punta a punta y el de mejor calidad, y el que más usa tu IA",
                    "optimizado": "ambas, para ahorrar: la IA local escribe el guion y tú solo haces los dibujos; ahorra uso de tu IA y es más lento porque el guion sale de un modelo pequeño",
                    "hibrido": "solo IA local (gratis): todo con la IA local y tú mejoras solo las escenas que la persona marque",
                },
                "ai_mode_question": "¿Quién hace el video? 1) Solo mi IA de pago (la más rápida y la de mejor calidad, gasta más de tu plan). 2) Ambas, para ahorrar (la IA local escribe el guion y la de pago hace los dibujos). 3) Solo la IA local (gratis, más simple). O dime «decide tú» y elijo yo.",
                "brand_watermark": self.app.brand_watermark(),
                "editorial_titles": "Los títulos y rótulos dependen de cada escena. La marca depende de la instalación. Quitar los subtítulos solo elimina el karaoke.",
                "subtitles": {"karaoke": "con subtítulos palabra por palabra", "none": "sin subtítulos"},
                "styles": styles,
                "voices": matching.iter().map(|v| json!({"voice_id":v.id,"name":v.nombre,"language":v.idioma,"quality":v.calidad,"kind":v.tipo,"requires_model":v.requiere_modelo})).collect::<Vec<_>>(),
                "my_styles": self.app.style_library().await.unwrap_or_default().into_iter().map(|m| json!({"my_style_id": m.id, "name": m.nombre, "description": m.descripcion, "images": m.imagenes.len()})).collect::<Vec<_>>(),
                "visual_cast": "Para una continuación usa cast_from_project al crear el proyecto, solo con el origen elegido por la persona. Consulta visual_cast en get_illustration_tasks y conserva la apariencia de cada nombre.",
                "visual_reference": "Puedes diseñar un estilo propio (style_description) en vez de usar uno de los de Ferimenty. Si la persona tiene una imagen de referencia, pídele que la suba a este chat: mírala, descríbela en style_description (hasta 800 caracteres) y dibuja siguiéndola. Si tiene estilos guardados en la app (my_styles), ofrécelos y usa my_style_id.",
            },
            "questions": [
                {"id":"topic","ask":"¿De qué quieres que trate el video?","recommend": null},
                {"id":"duration","ask":"¿Cuánto debe durar?","recommend": format!("{} segundos ({})", target_seconds, target_why)},
                {"id":"aspect","ask":"¿Para dónde es? Horizontal 16:9 (YouTube), vertical 9:16 (TikTok, Reels), cuadrado 1:1 o retrato 4:5","recommend": aspect},
                {"id":"voice","ask":"¿Qué voz quieres? Dile cuáles hay, con su calidad, y si prefiere una sola voz o una por personaje","recommend": best.map(|v| v.nombre.clone())},
                {"id":"style","ask":"¿Qué estilo visual? Ofrece los de options.styles y, si hay, sus estilos guardados (options.my_styles); o que describa el suyo, o que suba una imagen de referencia a este chat (tú la analizas)","recommend": "elígelo según el tono"},
                {"id":"scenes","ask":"¿Cuántas imágenes o escenas? Por cantidad, una cada cierto tiempo, o que decida el guion","recommend": format!("unas {recommended_scenes} (una cada ~5 s)")},
                {"id":"subtitles","ask":"¿Quieres subtítulos palabra por palabra? Los rótulos de escena y la marca se gestionan por separado.","recommend": "sí"},
                {"id":"ai_mode","ask": "¿Quién hace el video? 1) Solo tu IA de pago, 2) Ambas para ahorrar, 3) Solo la IA local","recommend": "solo tu IA de pago, la más rápida y de mejor calidad"},
                {"id":"visual_tier","only_if":"modo optimizado o detallado (IA de pago dibujando)","ask":"¿Qué techo visual? 1) Estándar: formas y degradados, rápido y gasta menos de tu plan. 2) Cinematográfico: luz, brillo, profundidad de campo, grano, lluvia, reflejos y capas PNG con transparencia. Ofrece más detalle, pero tarda más y gasta más de tu plan.","recommend":"estándar; cinematográfico si pidió máximo detalle visual o una obra con atmósfera fuerte"},
                {"id":"work_detail","only_if":"el video cuenta una obra o hecho que ya existe (película, serie, libro, juego, suceso)","ask":"¿Cuánto detalle? 1) Bajo: solo lo esencial. 2) Medio: la historia completa con sus causas. 3) Alto: a fondo, con todos los personajes y la cadena de hechos.","recommend": "medio; alto si la persona pidió detallar momentos concretos","levels": [work_detail_option(ferimenty_domain::WorkDetail::Low), work_detail_option(ferimenty_domain::WorkDetail::Medium), work_detail_option(ferimenty_domain::WorkDetail::High)]}
            ],
            "readiness": {
                "voice_engine": engine,
                "quota": account_quota,
                "high_quality_voice": high_quality,
                "local_vision": local.vision_local_disponible,
                "local_diffusion": local.difusion_local_disponible,
                "warnings": warnings,
            },
            "how_to_ask": [
                "Reply to the user in the language they use in the conversation. Preserve proposal.language when calling create_project, and write and narrate the script, dialogue, captions, and visible scene labels in that video language. If the user asked for a different video language, pass it explicitly as language. Confirm it without asking again when already stated.",
                "OBLIGATORIO: hazle a la persona TODAS las preguntas de `questions` salvo `work_detail`, que solo va si cuenta una obra o hecho que ya existe (tema, duración, formato, voz, estilo, escenas, subtítulos y quién hace el video; y visual_tier solo con modo optimizado o detallado) en UN solo mensaje numerado, cada una con tu recomendación ya adaptada a su idea, para que pueda contestar «todo así» o cambiar solo lo que quiera. Lo que ya dijo no se vuelve a preguntar: dalo por respondido y confírmalo en esa lista. No decidas por ella ni presentes tu propuesta como si ya estuviera aceptada: una propuesta con una sola pregunta pendiente no cumple esto. Esa lista va en tu RESPUESTA FINAL (el mensaje con el que terminas el turno), nunca en un mensaje intermedio o de progreso, porque muchos clientes los ocultan y la persona solo vería un «quedo pendiente». Después termina el turno: su respuesta llega en su siguiente mensaje; no uses sleep ni herramientas para esperarla. Incluye en asked solo lo que de verdad contestó o confirmó.",
                "La duración propuesta (proposal.target_seconds) depende de la historia: dila en segundos y minutos y ofrece cambiarla; escribe el guion con proposal.script_words (palabras) y no lo acortes por tu cuenta. Un cuento con inicio, nudo y final no cabe bien en menos de dos minutos.",
                "Si la idea menciona algo real (personas, películas, series, marcas, lugares, hechos), dilo en una línea («voy a verificar cómo se ve X antes de dibujarlo») y busca sus rasgos reales antes de ilustrar; arma una ficha visual y úsala en todas las escenas. Si no puedes verificarlos, pregunta.",
                "Si eres una IA grande no leas plantillas, ejemplos ni E3: dibuja cada escena con submit_scene_art. Esas lecturas te hacen repetir el resultado del modelo pequeño.",
                "Muestra las voces disponibles con su calidad y los estilos de options.styles cuando preguntes por voz y estilo. Para el modo de IA usa options.ai_mode_question. No lo des por hecho: nadie sabe qué uso quiere hacer de su plan hasta que se lo preguntas.",
                "Espera su respuesta. Si dijo «decide tú» o «adelante con lo que recomiendas», crea el proyecto con decisions=delegated_by_user y cuéntale después qué elegiste. Si respondió, usa decisions=confirmed_by_user y asked con todos los ids de `questions`.",
                "Si usas modo optimizado o detallado, di qué IA eres (tu proveedor) y pide el visto bueno para que tu proveedor procese el texto del proyecto al ilustrar. Es la única pregunta que no se puede omitir.",
                "Si hay avisos en readiness.warnings, dilos en una frase, sin bloquear.",
            ],
            "next": "create_project con los valores aceptados (language, voice_id, ai_mode, voice_mode, style_description, subtitles, aspect, target_seconds) y luego sigue el prompt make_story_video.",
        }))
    }

    async fn create_project(&self, args: &Value) -> Result<Value, FerimentyError> {
        // Las preguntas iniciales no son opcionales: sin ellas se pierde lo que Ferimenty ofrece (voz, estilo,
        // formato, escenas, quién escribe). Si la persona delegó, la IA decide y lo cuenta; si respondió, las hizo todas.
        if args["decisions"].as_str() == Some("confirmed_by_user") {
            let asked: Vec<&str> = args["asked"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let missing: Vec<&str> = REQUIRED_QUESTIONS
                .iter()
                .copied()
                .filter(|q| !asked.contains(q))
                .collect();
            if !missing.is_empty() {
                return Err(invalid(
                    "questions_missing",
                    "/asked",
                    &format!("Faltó preguntar: {}.", missing.join(", ")),
                    "Confirma lo que ya indicó la persona, pregunta lo que falte y enumera las decisiones cubiertas en asked. Si te dijo que decidas tú, usa decisions=delegated_by_user.",
                ));
            }
        }
        let title: String = arg(args, "title")?;
        let topic = arg::<Option<String>>(args, "topic")?.unwrap_or_else(|| title.clone());
        let mut settings = ProjectSettings {
            idioma: video_language(args, &topic),
            profundidad_historia: arg::<Option<StoryDepth>>(args, "story_depth")?,
            ..ProjectSettings::default()
        };
        settings.detalle_obra = arg::<Option<ferimenty_domain::WorkDetail>>(args, "work_detail")?;
        settings.calidad_visual = arg::<Option<ferimenty_domain::VisualTier>>(args, "visual_tier")?;
        settings.vision_local = arg::<Option<bool>>(args, "local_vision")?.unwrap_or(false);
        settings.difusion_local = arg::<Option<bool>>(args, "local_diffusion")?.unwrap_or(false);
        if let Some(voice) = args["voice_id"].as_str() {
            if !self.app.voices().await?.iter().any(|v| v.id == voice) {
                return Err(invalid(
                    "voice_unknown",
                    "/voice_id",
                    "Voz desconocida.",
                    "Elige un voice_id de list_voices o de get_video_options.",
                ));
            }
            settings.voz = VoiceRef::Builtin(voice.into());
        }
        settings.estilo.aspecto = arg(args, "aspect")?;
        settings.estilo.resolucion =
            arg::<Option<McpResolution>>(args, "resolution")?.map(Into::into);
        if let Some(subtitles) = args["subtitles"].as_str() {
            settings.incluir_subtitulos = subtitles == "karaoke";
        }
        // `effort` manda; el alias heredado `script_mode` se traduce (fast = low, thinking = medium).
        if let Some(effort) = arg::<Option<ScriptEffort>>(args, "effort")? {
            settings.esfuerzo = Some(effort);
        } else if let Some(mode) = arg::<Option<ScriptMode>>(args, "script_mode")? {
            settings.esfuerzo = Some(ScriptEffort::from_mode(mode));
        }
        settings.sync_legacy_mode();
        if let Some(mode) = arg::<Option<SceneAuthoring>>(args, "scene_authoring")? {
            settings.scene_authoring = mode;
        }
        if let Some(engine) = arg::<Option<RenderEngine>>(args, "render_engine")? {
            settings.render_engine = engine;
        }
        let beats: Option<u32> = arg(args, "target_beats")?;
        let rhythm: Option<f32> = arg(args, "rhythm_seconds")?;
        let auto = arg::<Option<bool>>(args, "auto_scenes")?.unwrap_or(false);
        if usize::from(beats.is_some()) + usize::from(rhythm.is_some()) + usize::from(auto) > 1 {
            return Err(invalid(
                "density_conflict",
                "/target_beats",
                "elige solo uno de target_beats, rhythm_seconds y auto_scenes",
                "envía un solo modo de densidad de escenas",
            ));
        }
        if let Some(target) = beats {
            settings.nodos_objetivo = target;
        }
        if auto {
            settings.densidad = Some(SceneDensity::Automatico);
        } else if let Some(segundos) = rhythm {
            settings.densidad = Some(SceneDensity::Ritmo { segundos });
        }
        if let Some(style) = args["style_preset"].as_str() {
            settings.estilo.preset = style.into();
        }
        if let Some(mode) = arg::<Option<ferimenty_domain::VoiceMode>>(args, "voice_mode")? {
            settings.modo_voz = Some(mode);
        }
        if let Some(mode) = arg::<Option<ferimenty_domain::AiMode>>(args, "ai_mode")? {
            settings.ia.mode = mode;
        }
        settings.ia.cast_from_project = arg(args, "cast_from_project")?;
        if let Some(description) = args["style_description"].as_str() {
            settings.ia.style = Some(ferimenty_domain::StyleRequest {
                description: Some(description.into()),
                references: Vec::new(),
            });
        }
        // El tono es libre: si está en el catálogo se usa tal cual; si no (p. ej. «tierno»), pasa como
        // indicación al escritor en vez de rechazar el proyecto. Una IA grande no debe verse limitada por la lista.
        if let Some(tone) = args["tone"].as_str() {
            if ferimenty_domain::logic::catalog::unknown_tones(&[tone]).is_empty() {
                settings.tonos_guion.push(tone.into());
            } else {
                let note = format!("Tono: {tone}.");
                settings.restricciones_guion = if settings.restricciones_guion.is_empty() {
                    note
                } else {
                    format!("{} {note}", settings.restricciones_guion)
                };
            }
        }

        let request = CreateProject {
            prompt_inicial: topic,
            nombre: title,
            duracion_objetivo_seg: arg(args, "target_seconds")?,
            ajustes: settings,
        };
        let key = args["client_request_id"].as_str();
        let mut requests = match key {
            Some(_) => Some(self.create_requests.lock().await),
            None => None,
        };
        if let Some((prior, response)) = requests
            .as_ref()
            .and_then(|cache| cache.get(key.unwrap_or_default()))
        {
            if prior != &request {
                return Err(invalid(
                    "client_request_conflict",
                    "/client_request_id",
                    "El identificador ya se usó con otros parámetros.",
                    "Reenvía los argumentos originales o usa un identificador nuevo.",
                ));
            }
            return Ok(response.clone());
        }
        let p = self.app.create(request.clone()).await?;
        // Un estilo guardado por la persona pasa al proyecto con su descripción y sus imágenes de referencia.
        if let Some(style) = args["my_style_id"].as_str() {
            self.app.style_library_apply(&p.id, style).await?;
        }
        // Lo que quedó decidido, para que quien llama se lo cuente a la persona (sobre todo si delegó).
        let chosen = json!({
            "language": request.ajustes.idioma,
            "aspect": request.ajustes.estilo.aspecto,
            "voice_mode": request.ajustes.modo_voz,
            "ai_mode": request.ajustes.ia.mode,
            "subtitles": request.ajustes.incluir_subtitulos,
            "render_engine": request.ajustes.render_engine,
            "canvas": request.ajustes.estilo.size(),
            "brand_watermark": self.app.brand_watermark(),
            "editorial_titles": "scene_dependent",
            "target_seconds": request.duracion_objetivo_seg,
            "decisions": args["decisions"],
            "voice": voice_summary(&request.ajustes.voz, args["voice_id"].as_str()),
            "work_detail": request.ajustes.detalle_obra,
            "visual_tier": request.ajustes.calidad_visual.unwrap_or(VisualTier::Standard),
            "work_detail_instructions": request.ajustes.detalle_obra.map(|l| ferimenty_domain::logic::detail::DetailPolicy::for_level(l).instructions()),
        });
        let response = json!({"project_id":p.id,"state":p.estado,"state_version":1,"settings":chosen,
            "next_steps":["Lee ferimenty://playbook/e1 y escribe el guion con write_script."]});
        if let (Some(requests), Some(key)) = (requests.as_mut(), key) {
            requests.insert(key.into(), (request, response.clone()));
        }
        Ok(response)
    }

    async fn write_script(
        &self,
        id: &ProjectId,
        args: &Value,
    ) -> Result<CallToolResult, FerimentyError> {
        let paragraphs: Vec<ScriptParagraph> = arg(args, "paragraphs")?;
        let report = self
            .app
            .submit_script(id, paragraphs, arg(args, "expected_version")?)
            .await?;
        let mut body = json!({"ok":report.ok,"script_version":report.script_version,"report":{
            "words":report.words,"est_seconds":report.est_seconds,"errors":report.errors,"warnings":report.warnings,
        }});
        if !report.ok {
            body["errors"] = json!(report.errors);
            return Ok(failure(body, "Corrige el guion según el informe."));
        }
        body["next_steps"] =
            json!(["Revisa el guion con el usuario y usa approve_script con script_version."]);
        Ok(success(body, "Guion guardado."))
    }

    async fn submit_spec(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        args: &Value,
    ) -> Result<CallToolResult, FerimentyError> {
        check_spec(args, beat)?;
        let level = arg::<Option<ValidateLevel>>(args, "level")?.unwrap_or(ValidateLevel::Schema);
        let report = self
            .app
            .submit_scene_spec_with_level(
                id,
                beat,
                args["spec"].clone(),
                level,
                arg(args, "expected_version")?,
            )
            .await?;
        let stage =
            if level == ValidateLevel::Full && report.validation.metrics.get("dom").is_some() {
                "full"
            } else {
                "schema"
            };
        let mut validation = json!(report.validation);
        validation["stage"] = json!(stage);
        let mut body = json!({"ok":report.ok,"validation":validation,"spec_hash":report.spec_hash,
            "auto_fixes_applied":report.auto_fixes_applied});
        if !report.ok {
            body["errors"] = validation["errors"].clone();
            return Ok(failure(body, "Corrige la escena y vuelve a enviarla."));
        }
        if report.png.is_some() {
            body["png_resource"] = json!(scene_uri(id, beat, "png"));
        } else {
            body["next_steps"] = json!(["Usa capture_scene_png para preparar el PNG de ensamble."]);
        }
        Ok(success(body, "Escena guardada."))
    }

    async fn save_settings(
        &self,
        id: &ProjectId,
        settings: ProjectSettings,
        version: u64,
    ) -> Result<(), FerimentyError> {
        self.app
            .update(
                id,
                ProjectPatch {
                    ajustes: Some(settings),
                    ..Default::default()
                },
                Some(version),
            )
            .await?;
        Ok(())
    }

    pub(crate) async fn artifact_path(
        &self,
        id: &ProjectId,
        relative: &str,
    ) -> Result<PathBuf, FerimentyError> {
        let path = self.artifacts.resolve(id, relative).await?;
        let path = tokio::fs::canonicalize(path)
            .await
            .map_err(|_| FerimentyError::NotFound("archivo del proyecto".into()))?;
        let root = tokio::fs::canonicalize(&self.data_dir)
            .await
            .map_err(fs_error)?
            .join("proyectos")
            .join(id.as_str());
        if !path.starts_with(root) {
            return Err(FerimentyError::PathDenied(
                "artefacto fuera del proyecto".into(),
            ));
        }
        if !tokio::fs::metadata(&path)
            .await
            .map_err(fs_error)?
            .is_file()
        {
            return Err(FerimentyError::PathDenied("artefacto no regular".into()));
        }
        Ok(path)
    }

    async fn touch_ai_lease(&self, id: &ProjectId) {
        let until = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
            + 15 * 60;
        let _ = self
            .artifacts
            .put_bytes(
                id,
                "ia-control.json",
                json!({"hasta": until}).to_string().as_bytes(),
            )
            .await;
    }

    pub(crate) async fn png_bytes(
        &self,
        id: &ProjectId,
        relative: &str,
    ) -> Result<Vec<u8>, FerimentyError> {
        use tokio::io::AsyncReadExt;
        const MAX_PNG: u64 = 64 * 1024 * 1024;
        let path = self.artifact_path(id, relative).await?;
        let file = tokio::fs::File::open(path).await.map_err(fs_error)?;
        let mut buffer = Vec::new();
        file.take(MAX_PNG + 1)
            .read_to_end(&mut buffer)
            .await
            .map_err(fs_error)?;
        if buffer.len() as u64 > MAX_PNG {
            return Err(FerimentyError::PathDenied(
                "PNG supera el límite de lectura".into(),
            ));
        }
        Ok(buffer)
    }

    async fn preview(
        &self,
        id: &ProjectId,
        beat: &BeatId,
        max_px: u32,
        revision: Option<u32>,
    ) -> Result<CallToolResult, FerimentyError> {
        let stored = self.app.get_scene(id, beat).await?;
        let png = match revision {
            None => captured_png(&stored)?,
            Some(n) => scene_state(&stored)?
                .historial
                .iter()
                .find(|r| r.n == n)
                .and_then(|r| r.png.as_ref())
                .ok_or_else(|| FerimentyError::NotFound(format!("PNG de la revisión {n}")))?,
        };
        let bytes = self.png_bytes(id, &png.ruta).await?;
        let (width, height, png) = tokio::task::spawn_blocking(move || {
            let mut decoder =
                image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(3840);
            limits.max_image_height = Some(3840);
            decoder.limits(limits);
            let image = decoder
                .decode()
                .map_err(|e| FerimentyError::Internal(e.to_string()))?;
            let thumbnail = image.thumbnail(max_px, max_px);
            let mut buffer = Cursor::new(Vec::new());
            thumbnail
                .write_to(&mut buffer, image::ImageFormat::Png)
                .map_err(|e| FerimentyError::Internal(e.to_string()))?;
            Ok::<_, FerimentyError>((
                thumbnail.width(),
                thumbnail.height(),
                STANDARD.encode(buffer.into_inner()),
            ))
        })
        .await
        .map_err(|e| FerimentyError::Internal(e.to_string()))??;
        let mut result = success(
            json!({"width":width,"height":height,"png_resource":scene_uri(id, beat, "png")}),
            "Vista previa PNG.",
        );
        result.content.push(ContentBlock::image(png, "image/png"));
        Ok(result)
    }

    /// Una sola imagen con las escenas capturadas (hasta 24 por hoja), numeradas: la forma barata de revisar un
    /// video entero. Una vista previa por escena cuesta decenas de imágenes; esta, una.
    async fn contact_sheet(
        &self,
        id: &ProjectId,
        from: Option<u32>,
        to: Option<u32>,
    ) -> Result<CallToolResult, FerimentyError> {
        const PER_SHEET: usize = 24;
        const COLUMNS: u32 = 6;
        const CELL: u32 = 240;
        const GAP: u32 = 6;
        let project = self.app.get(id).await?;
        let total = project.beats.len();
        let first = from.map_or(1, |n| n.max(1) as usize);
        let last = to.map_or(first + PER_SHEET - 1, |n| n as usize).min(total);
        if first > last || last - first + 1 > PER_SHEET {
            return Err(invalid(
                "contact_sheet_range",
                "/from",
                &format!("pide hasta {PER_SHEET} escenas por hoja y dentro de 1 a {total}"),
                "usa from y to para pedir la siguiente hoja",
            ));
        }
        let mut cells = Vec::new();
        let mut index = Vec::new();
        for (offset, beat) in project.beats[first - 1..last].iter().enumerate() {
            let n = first + offset;
            index.push(json!({"n": n, "scene_id": beat.id.scene_id(), "captured": captured_png(beat).is_ok()}));
            let bytes = match captured_png(beat) {
                Ok(png) => Some(self.png_bytes(id, &png.ruta).await?),
                Err(_) => None,
            };
            cells.push((n as u32, bytes));
        }
        let (width, height, png) = tokio::task::spawn_blocking(move || {
            let columns = COLUMNS.min(cells.len().max(1) as u32);
            let rows = (cells.len() as u32).div_ceil(columns);
            let (w, h) = (columns * (CELL + GAP) + GAP, rows * (CELL + GAP) + GAP);
            let mut sheet = image::RgbaImage::from_pixel(w, h, image::Rgba([16, 18, 24, 255]));
            for (k, (n, bytes)) in cells.into_iter().enumerate() {
                let (cx, cy) = (
                    GAP + (k as u32 % columns) * (CELL + GAP),
                    GAP + (k as u32 / columns) * (CELL + GAP),
                );
                if let Some(bytes) = bytes {
                    let mut decoder = image::ImageReader::with_format(
                        Cursor::new(bytes),
                        image::ImageFormat::Png,
                    );
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(3840);
                    limits.max_image_height = Some(3840);
                    decoder.limits(limits);
                    let thumb = decoder
                        .decode()
                        .map_err(|e| FerimentyError::Internal(e.to_string()))?
                        .thumbnail(CELL, CELL)
                        .to_rgba8();
                    let (ox, oy) = (
                        cx + (CELL - thumb.width()) / 2,
                        cy + (CELL - thumb.height()) / 2,
                    );
                    image::imageops::overlay(&mut sheet, &thumb, i64::from(ox), i64::from(oy));
                }
                draw_number(&mut sheet, cx + 4, cy + 4, n);
            }
            let mut buffer = Cursor::new(Vec::new());
            sheet
                .write_to(&mut buffer, image::ImageFormat::Png)
                .map_err(|e| FerimentyError::Internal(e.to_string()))?;
            Ok::<_, FerimentyError>((w, h, STANDARD.encode(buffer.into_inner())))
        })
        .await
        .map_err(|e| FerimentyError::Internal(e.to_string()))??;
        let mut result = success(
            json!({"width": width, "height": height, "columns": COLUMNS, "scenes": index, "total_scenes": total,
                   "next": if last < total { json!(format!("hay más: from={} to={}", last + 1, (last + PER_SHEET).min(total))) } else { Value::Null }}),
            "Hoja de contacto: el número de cada celda es su posición (n) en la lista scenes. Revisa aquí todo el video y corrige solo las escenas que de verdad lo necesiten.",
        );
        result.content.push(ContentBlock::image(png, "image/png"));
        Ok(result)
    }

    async fn export_project(
        &self,
        id: &ProjectId,
        include: &str,
    ) -> Result<PathBuf, FerimentyError> {
        let project = self.app.get(id).await?;
        let mut files = Vec::new();
        if matches!(include, "png" | "all") {
            for beat in &project.beats {
                if let Ok(png) = captured_png(beat) {
                    let path = self.artifact_path(id, &png.ruta).await?;
                    files.push((path, format!("{}.png", beat.id.scene_id())));
                }
                if let Some((split, _)) = beat.active_split()
                    && let Some(png) = split
                        .scene_after
                        .as_ref()
                        .and_then(|scene| scene.png.as_ref())
                {
                    let path = self.artifact_path(id, &png.ruta).await?;
                    files.push((path, format!("{}-after.png", beat.id.scene_id())));
                }
            }
        }
        if matches!(include, "mp4" | "all") {
            for render in self.artifacts.list_renders(id).await? {
                if safe_filename(&render.nombre, ".mp4") {
                    let path = self
                        .artifact_path(id, &format!("renders/{}", render.nombre))
                        .await?;
                    files.push((path, render.nombre));
                }
            }
        }
        if files.is_empty() {
            return Err(FerimentyError::NotFound("artefactos para exportar".into()));
        }
        let data_root = tokio::fs::canonicalize(&self.data_dir)
            .await
            .map_err(fs_error)?;
        let root = data_root.join("exports");
        tokio::fs::create_dir_all(&root).await.map_err(fs_error)?;
        if tokio::fs::canonicalize(&root).await.map_err(fs_error)? != root {
            return Err(FerimentyError::PathDenied(
                "carpeta de exportación fuera de data".into(),
            ));
        }
        let directory = tempfile::Builder::new()
            .prefix("proyecto-")
            .tempdir_in(root)
            .map_err(fs_error)?;
        for (source, name) in files {
            if !safe_filename(&name, ".png") && !safe_filename(&name, ".mp4") {
                return Err(FerimentyError::PathDenied(
                    "nombre de artefacto inválido".into(),
                ));
            }
            tokio::fs::copy(source, directory.path().join(name))
                .await
                .map_err(fs_error)?;
        }
        let manifest = crate::audit::manifest(
            &project,
            self.app.brand_watermark(),
            self.artifacts.as_ref(),
        )
        .await;
        let bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| FerimentyError::Internal(e.to_string()))?;
        tokio::fs::write(directory.path().join("manifest.json"), bytes)
            .await
            .map_err(fs_error)?;
        Ok(directory.keep())
    }

    pub(crate) async fn latest_video(&self, id: &ProjectId) -> Result<PathBuf, FerimentyError> {
        let render = self
            .artifacts
            .list_renders(id)
            .await?
            .into_iter()
            .find(|r| r.nombre.starts_with("video_v") && safe_filename(&r.nombre, ".mp4"))
            .ok_or_else(|| FerimentyError::NotFound("video ensamblado".into()))?;
        self.artifact_path(id, &format!("renders/{}", render.nombre))
            .await
    }
}

fn safe_filename(name: &str, extension: &str) -> bool {
    name.strip_suffix(extension).is_some_and(|stem| {
        !stem.is_empty()
            && stem
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    })
}

fn fs_error(error: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(error.to_string())
}

/// Número en una esquina de la celda (fuente de 3×5 píxeles ampliada), para identificar cada escena sin texto.
fn draw_number(sheet: &mut image::RgbaImage, x: u32, y: u32, n: u32) {
    const DIGITS: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b111, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b010, 0b010, 0b010],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
    ];
    const SCALE: u32 = 3;
    let text = n.to_string();
    let (w, h) = (text.len() as u32 * 4 * SCALE + SCALE, 5 * SCALE + 2 * SCALE);
    for dy in 0..h {
        for dx in 0..w {
            if x + dx < sheet.width() && y + dy < sheet.height() {
                sheet.put_pixel(x + dx, y + dy, image::Rgba([0, 0, 0, 200]));
            }
        }
    }
    for (i, c) in text.chars().enumerate() {
        let glyph = DIGITS[c.to_digit(10).unwrap_or(0) as usize];
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3u32 {
                if bits >> (2 - col) & 1 == 1 {
                    for sy in 0..SCALE {
                        for sx in 0..SCALE {
                            let px = x + SCALE + i as u32 * 4 * SCALE + col * SCALE + sx;
                            let py = y + SCALE + row as u32 * SCALE + sy;
                            if px < sheet.width() && py < sheet.height() {
                                sheet.put_pixel(px, py, image::Rgba([255, 255, 255, 255]));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod language_tests {
    use super::{requested_language, same_language, video_language};
    use serde_json::json;

    #[test]
    fn explicit_language_precedes_the_conversation_language() {
        assert_eq!(requested_language("Make a video"), "en");
        assert_eq!(requested_language("Hazme un video de la aurora"), "es");
        assert_eq!(
            requested_language("Can you make a Spanish video about the moon?"),
            "es"
        );
        assert_eq!(requested_language("Explica la luna en inglés"), "en");
        assert_eq!(
            video_language(&json!({"language": "en-US"}), "Hazme un video"),
            "en-US"
        );
        assert!(same_language("en_US", "en-GB"));
        assert!(!same_language("en", "es-MX"));
    }
}

/// Quien pide un video debe recibir TODAS las preguntas de configuración. Se rompió una vez al reescribir
/// la redacción a «pregunta solo lo pendiente», y la IA dejó de preguntar voz, estilo y escenas.
#[cfg(test)]
mod question_policy_tests {
    #[test]
    fn instructions_require_asking_every_question_in_one_message() {
        let server = include_str!("lib.rs");
        let tools = include_str!("tools.rs");
        for (name, text) in [
            ("instrucciones del servidor", server),
            ("how_to_ask", tools),
        ] {
            assert!(text.contains("TODAS las preguntas"), "{name}");
        }
        assert!(server.contains("no las decidas por ella"));
        assert!(tools.contains("una propuesta con una sola pregunta pendiente no cumple esto"));
        // La lista debe ir en la respuesta final: los clientes ocultan los mensajes intermedios.
        for (name, text) in [
            ("instrucciones del servidor", server),
            ("how_to_ask", tools),
        ] {
            assert!(text.contains("RESPUESTA FINAL"), "{name}");
            assert!(text.contains("no uses sleep"), "{name}");
        }
    }
}
