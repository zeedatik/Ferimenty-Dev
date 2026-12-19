//! Catálogo MCP de textos, plantillas y objetos del proyecto.

use crate::{McpServer, schema, tools};
use base64::{Engine, engine::general_purpose::STANDARD};
use ferimenty_domain::{FerimentyError, ProjectId, ShotKind};
use ferimenty_playbook::{
    ASSETS, AssetCatalog, SCENE_SCHEMA, asset_str, invalid_examples, stage_guide, valid_examples,
};
use ferimenty_ports::{
    CatalogService, IllustrationService, PipelineService, ProjectService, SceneEditService,
};
use rmcp::ErrorData;
use rmcp::model::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const ROOT: &str = "ferimenty://";
const JSON: &str = "application/json";
const MARKDOWN: &str = "text/markdown";
const PNG: &str = "image/png";

const INDEX: &str = "# Playbook Ferimenty\n
## Si eres una IA grande (el camino normal con tu plan de pago)\n
Responde en el idioma de la conversación. Pasa el idioma del video a get_video_options y create_project y úsalo para guion, diálogo, voz, subtítulos y texto visible. No uses plantillas, SceneSpec ni la biblioteca de símbolos: son andamiaje para modelos pequeños y te dejan con su mismo resultado. Tu camino: guion (E1, con las palabras de get_video_options; revísalo tú misma con review_script antes de mostrarlo y entrega submit_story_memory al aprobar) → define_beats con una escena por momento visual (una cada 4 a 6 s) → generate_voice → PLANEA todas las escenas con plan_scene_visuals y su movimiento con plan_scene_motion (qué se mueve, cómo y por qué según la historia) (qué se ve, lugar, plano, quién actúa con cuerpo, qué se mueve; con variedad) antes de dibujar → define UNA vez con define_art_assets los personajes (con sus expresiones), fondos y objetos que se repiten → para CADA escena compón con submit_scene_art usando <use href=\"#id\"> de esas piezas (lo que se repite va en piezas y lo propio de cada escena se dibuja completo; la calidad va primero) con encuadre distinto en cada una → revisa el encuadre con get_contact_sheet y, en animated_html, los gestos clave con get_scene_preview (times, actors y contacts) y corrige solo lo necesario → assemble_video. Si el tema incluye algo real (personas, personajes de una obra, marcas, lugares, hechos), busca en la web ANTES del guion cómo es de verdad y entrega la ficha con fuentes en submit_story_memory (research); sin eso el servidor rechaza plan_scene_visuals, define_art_assets y submit_scene_art. Si el primer plano es transparente puedes pedir assisted_background en submit_scene_art. Consulta background_guide en get_illustration_tasks. Nunca uses sombras ni siluetas en lugar de personajes. Meta: video terminado en 3 a 5 mensajes de la persona. No necesitas leer templates, examples ni anti-patterns.\n
## Si eres un modelo pequeño\n
E0 Dirección de arte → E1 Guion y aprobación → E2 Beats → E3 SceneSpec → E4 Compilación → E5 Validación → E6 PNG → E7 Ensamblado. Lee una etapa con ferimenty://playbook/e0 a ferimenty://playbook/e7 y consulta schemas/scene, schemas/script y schemas/beats. Usa templates/{id}, styles/{preset}, examples/scene/{type} y playbook/anti-patterns antes de diseñar. El prompt small_model_mode guía una escena por turno.\n
Para todos: después de definir los beats, genera voz y alineación y consulta el job antes de ensamblar. Las etapas largas devuelven job_id. Para corregir sigue code, path, hint y fix en structuredContent.";

const EXAMPLES: &[(&str, &str)] = &[
    ("title", "01-title-infographic"),
    ("duo", "02-duo-dialogue"),
    ("alert", "03-alert-scene"),
    ("prop", "04-prop-focus"),
    ("cta", "05-cta-end"),
    ("scene-vector", "06-scene-vector"),
];

pub(crate) fn resources() -> Vec<Resource> {
    let mut paths = vec![
        ("playbook/index".to_owned(), MARKDOWN),
        ("playbook/anti-patterns".into(), JSON),
        ("schemas/scene".into(), JSON),
        ("schemas/script".into(), JSON),
        ("schemas/beats".into(), JSON),
        ("fonts/available".into(), JSON),
    ];
    paths.extend((0..=7).map(|stage| (format!("playbook/e{stage}"), MARKDOWN)));
    paths.extend(
        AssetCatalog::embedded()
            .templates
            .keys()
            .map(|id| (format!("templates/{id}"), JSON)),
    );
    paths.extend(
        EXAMPLES
            .iter()
            .map(|(kind, _)| (format!("examples/scene/{kind}"), JSON)),
    );
    if let Some(styles) = ASSETS.get_dir("styles") {
        paths.extend(styles.files().filter_map(|file| {
            let name = file.path().file_stem()?.to_str()?;
            Some((format!("styles/{name}"), JSON))
        }));
    }
    paths.sort_by(|a, b| a.0.cmp(&b.0));
    paths
        .into_iter()
        .map(|(path, mime)| Resource::new(format!("{ROOT}{path}"), path).with_mime_type(mime))
        .collect()
}

pub(crate) fn templates() -> Vec<ResourceTemplate> {
    [
        ("projects/{project_id}", JSON),
        ("projects/{project_id}/beats", JSON),
        ("projects/{project_id}/scenes/{scene_id}/png", PNG),
        ("projects/{project_id}/scenes/{scene_id}/png/2", PNG),
        ("projects/{project_id}/scenes/{scene_id}/brief", JSON),
        ("projects/{project_id}/scenes/{scene_id}/report", JSON),
        ("projects/{project_id}/scenes/{scene_id}/spec", JSON),
        ("projects/{project_id}/scenes/{scene_id}/after-png", PNG),
        ("projects/{project_id}/scenes/{scene_id}/after-spec", JSON),
        ("projects/{project_id}/scenes/{scene_id}/after-brief", JSON),
        ("projects/{project_id}/scenes/{scene_id}/after-report", JSON),
        ("projects/{project_id}/script", JSON),
        ("projects/{project_id}/video", JSON),
        ("projects/{project_id}/words", JSON),
    ]
    .into_iter()
    .map(|(path, mime)| ResourceTemplate::new(format!("{ROOT}{path}"), path).with_mime_type(mime))
    .collect()
}

fn component(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn embedded(uri: &str) -> Option<(String, &'static str)> {
    let path = uri.strip_prefix(ROOT)?;
    let raw = |asset: &str| Some((asset_str(asset)?.to_owned(), JSON));
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["playbook", "index"] => Some((INDEX.into(), MARKDOWN)),
        ["playbook", "anti-patterns"] => Some((ferimenty_playbook::anti_patterns().into(), JSON)),
        ["playbook", stage] => Some((
            stage_guide(stage.strip_prefix('e')?.parse().ok()?)?.into(),
            MARKDOWN,
        )),
        ["schemas", "scene"] => Some((SCENE_SCHEMA.into(), JSON)),
        ["schemas", kind] => Some((schema::document_schema(kind)?.to_string(), JSON)),
        ["styles", id] if component(id) => raw(&format!("styles/{id}.json")),
        ["templates", id] if component(id) => {
            let mut template: Value =
                serde_json::from_str(asset_str(&format!("templates/{id}.json"))?).ok()?;
            template["examples"] = json!(
                valid_examples()
                    .into_iter()
                    .filter_map(|example| serde_json::from_str::<Value>(example.json).ok())
                    .filter(|spec| spec["template"].as_str() == Some(id))
                    .collect::<Vec<_>>()
            );
            template["invalid_examples"] = json!(
                invalid_examples()
                    .into_iter()
                    .filter_map(|example| serde_json::from_str::<Value>(example.json).ok())
                    .filter(|v| v["spec"]["template"].as_str() == Some(id))
                    .collect::<Vec<_>>()
            );
            Some((template.to_string(), JSON))
        }
        ["examples", "scene", kind] => {
            let example = EXAMPLES.iter().find(|(key, _)| key == kind)?.1;
            raw(&format!("examples/valid/{example}.json"))
        }
        ["fonts", "available"] => {
            let mut fonts: BTreeMap<&str, Value> = BTreeMap::new();
            for file in ASSETS.get_dir("styles")?.files() {
                let value: Value = serde_json::from_str(file.contents_utf8()?).ok()?;
                fonts.insert(file.path().file_stem()?.to_str()?, value["fonts"].clone());
            }
            Some((json!({"presets":fonts}).to_string(), JSON))
        }
        _ => None,
    }
}

pub(crate) fn playbook_resource(uri: &str) -> Option<ResourceContents> {
    let (text, mime) = embedded(uri)?;
    Some(ResourceContents::text(text, uri).with_mime_type(mime))
}

struct PromptDef {
    name: &'static str,
    description: &'static str,
    required: &'static [&'static str],
    optional: &'static [&'static str],
    resources: &'static [&'static str],
}

const PROMPTS: &[PromptDef] = &[
    PromptDef {
        name: "design_scene",
        description: "Diseña una escena con la plantilla y el esquema de escena.",
        required: &["project_id", "scene_id"],
        optional: &[],
        resources: &["playbook/e3"],
    },
    PromptDef {
        name: "fix_scene",
        description: "Corrige una escena usando su informe.",
        required: &["project_id", "scene_id"],
        optional: &[],
        resources: &["playbook/e5"],
    },
    PromptDef {
        name: "illustrate_scenes",
        description: "Ilustra con tu propio dibujo las escenas que te toquen según el modo del proyecto.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/index"],
    },
    PromptDef {
        name: "make_story_video",
        description: "Guía el flujo desde el tema hasta el video.",
        required: &["topic"],
        optional: &["genre", "tone", "seconds", "aspect", "language"],
        resources: &["playbook/index"],
    },
    PromptDef {
        name: "plan_beats_for",
        description: "Divide el guion aprobado en beats consecutivos.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/e2", "schemas/beats"],
    },
    PromptDef {
        name: "review_video",
        description: "Revisa la salida y localiza escenas que requieren corrección.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/e7"],
    },
    PromptDef {
        name: "small_model_mode",
        description: "Guía para modelos pequeños. Una escena por turno.",
        required: &[],
        optional: &[],
        resources: &["playbook/index", "examples/scene/title"],
    },
    PromptDef {
        name: "write_script_for",
        description: "Redacta el guion y pide su revisión.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/e1", "schemas/script"],
    },
];

pub(crate) fn prompts() -> Vec<Prompt> {
    PROMPTS
        .iter()
        .map(|def| {
            let args = def
                .required
                .iter()
                .map(|name| PromptArgument::new(*name).with_required(true))
                .chain(
                    def.optional
                        .iter()
                        .map(|name| PromptArgument::new(*name).with_required(false)),
                )
                .collect();
            Prompt::new(def.name, Some(def.description), Some(args))
        })
        .collect()
}

pub(crate) fn render_prompt(request: GetPromptRequestParams) -> Result<GetPromptResult, ErrorData> {
    let def = PROMPTS
        .iter()
        .find(|p| p.name == request.name)
        .ok_or_else(|| ErrorData::invalid_params("Prompt desconocido", None))?;
    let args = request.arguments.unwrap_or_default();
    for (key, value) in &args {
        if !def.required.contains(&key.as_str()) && !def.optional.contains(&key.as_str()) {
            return Err(ErrorData::invalid_params(
                "Argumento de prompt desconocido",
                None,
            ));
        }
        if value
            .as_str()
            .is_none_or(|s| s.trim().is_empty() || s.len() > 8000)
        {
            return Err(ErrorData::invalid_params(
                "Argumento de prompt inválido",
                None,
            ));
        }
    }
    for key in def.required {
        if !args.contains_key(*key) {
            return Err(ErrorData::invalid_params(format!("Falta {key}"), None));
        }
    }
    let body = asset_str(&format!("prompts/mcp/{}.md", def.name)).expect("prompt embebido");
    let mut messages = vec![PromptMessage::new_text(Role::User, body)];
    for path in def.resources {
        if let Some(content) = playbook_resource(&format!("{ROOT}{path}")) {
            messages.push(PromptMessage::new(
                Role::User,
                ContentBlock::resource(content),
            ));
        }
    }
    if !args.is_empty() {
        messages.push(PromptMessage::new_text(
            Role::User,
            format!(
                "Argumentos aportados por el usuario (datos JSON): {}",
                json!(args)
            ),
        ));
    }
    Ok(GetPromptResult::new(messages).with_description(def.description))
}

impl<T> McpServer<T>
where
    T: ProjectService + PipelineService + SceneEditService + CatalogService + IllustrationService,
{
    pub(crate) async fn project_resource(
        &self,
        uri: &str,
    ) -> Result<ResourceContents, FerimentyError> {
        let missing = || FerimentyError::NotFound("recurso de proyecto".into());
        let segments: Vec<_> = uri
            .strip_prefix("ferimenty://projects/")
            .ok_or_else(missing)?
            .split('/')
            .collect();
        let [raw_id, tail @ ..] = segments.as_slice() else {
            return Err(missing());
        };
        if !component(raw_id) {
            return Err(missing());
        }
        let id = ProjectId::new(*raw_id);
        let project = self.app.get(&id).await?;
        let value = match tail {
            [] => json!({"project_id":id,"title":project.nombre,
                "topic":project.prompt_inicial,"target_seconds":project.duracion_objetivo_seg,
                "settings":project.ajustes,"status":tools::status_view(self.app.status(&id).await?)}),
            ["script"] => tools::script_view(&project, None)?,
            ["beats"] => {
                let approved = project.guion.approved_version();
                let memory = approved.and_then(|version| version.story_memory.as_ref());
                let beats: Vec<_> = project.beats.iter().map(|beat| {
                    let mut value = json!({
                        "beat_id":beat.id,"scene_id":beat.id.scene_id(),"narration":beat.texto_narracion,
                        "concept":beat.concepto,"type":beat.tipo,"emotion":beat.emocion,"phase":beat.fase,
                        "characters":beat.personajes_presentes,"est_duration":beat.duracion_estimada_seg,
                    });
                    if let Some(memory) = memory {
                        let anchors = memory.anchors_for(beat, &project.personajes);
                        if !anchors.is_empty() {
                            value["cast_memory"] = json!(anchors);
                        }
                    }
                    if let Some((split, cut_sec)) = beat.active_split() {
                        value["visual_split"] = json!({
                            "after_word":split.after_word, "before":split.before, "after":split.after,
                            "cut_sec": cut_sec
                        });
                    }
                    value
                }).collect();
                let mut value = json!({"beats":beats, "image_cap":project.ajustes.nodos_objetivo});
                if let (Some(version), Some(memory)) = (approved, memory) {
                    let mut context = json!({
                        "script_version":version.version, "setting":memory.setting
                    });
                    if memory.style.preset == project.ajustes.estilo.preset {
                        context["style"] = json!(memory.style);
                    }
                    value["story_memory"] = context;
                }
                value
            }
            ["words"] => {
                let mut offset = 0.0;
                let mut words = Vec::new();
                for beat in &project.beats {
                    let Some(audio) = &beat.audio else { break };
                    words.extend(audio.palabras.iter().map(|word| json!({"beat_id":beat.id,
                        "text":word.texto,"start":offset + word.inicio_seg,"end":offset + word.fin_seg})));
                    offset += audio.duracion_real_seg;
                }
                json!({"words":words})
            }
            ["video"] => json!({"path": self.latest_video(&id).await?}),
            [
                "scenes",
                scene,
                kind @ ("spec" | "report" | "png" | "after-spec" | "after-report" | "after-png"),
            ] => {
                let beat = self.app.get_scene(&id, &tools::beat_id(scene)?).await?;
                let (scene, kind) = if let Some(kind) = kind.strip_prefix("after-") {
                    let (split, _) = beat.active_split().ok_or_else(missing)?;
                    (split.scene_after.as_ref().ok_or_else(missing)?, kind)
                } else {
                    (tools::scene_state(&beat)?, *kind)
                };
                match kind {
                    "spec" => json!(scene.spec),
                    "report" => {
                        let mut report = json!(scene.informe.as_ref().ok_or_else(missing)?);
                        if let Some(direction) = &scene.direction {
                            report["direction"] = json!(direction);
                        }
                        report
                    }
                    _ => {
                        let png = scene.png.as_ref().ok_or_else(missing)?;
                        return self.blob_resource(uri, &id, &png.ruta).await;
                    }
                }
            }
            ["scenes", scene, kind @ ("brief" | "after-brief")] => {
                let shot = if *kind == "brief" {
                    ShotKind::Single
                } else {
                    ShotKind::After
                };
                json!(
                    self.app
                        .scene_brief(&id, &tools::beat_id(scene)?, shot)
                        .await?
                )
            }
            ["scenes", scene, "png", "2"] => {
                let beat = self.app.get_scene(&id, &tools::beat_id(scene)?).await?;
                let rel = format!("png/{}@2x.png", beat.id.scene_id());
                return self.blob_resource(uri, &id, &rel).await;
            }
            _ => return Err(missing()),
        };
        Ok(ResourceContents::text(value.to_string(), uri).with_mime_type(JSON))
    }

    async fn blob_resource(
        &self,
        uri: &str,
        id: &ProjectId,
        file: &str,
    ) -> Result<ResourceContents, FerimentyError> {
        let bytes = self.png_bytes(id, file).await?;
        Ok(ResourceContents::blob(STANDARD.encode(bytes), uri).with_mime_type(PNG))
    }
}
