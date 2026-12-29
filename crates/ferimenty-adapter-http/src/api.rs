use crate::{
    HttpState,
    problem::{Payload, Problem},
};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use ferimenty_domain::{
    Beat, BeatId, BeatType, Emotion, FerimentyError, Job, JobId, Phase, PipelineStatus, Project,
    ProjectId, ProjectSummary, SceneDirection, ShotKind, Stage, ValidationReport,
};
use ferimenty_ports::{
    BeatInput, BeatPatch, CreateProject, DirectionCheck, ExportVideos, HealthReport, NarrationEdit,
    ProjectPatch, RedoScene, RegenMode, SceneBriefView, SceneEditOutcome, ScenePromptView,
    SceneSubmitReport, SceneSummary, ValidateLevel,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// `GET /api/proyectos/{id}/variantes`: el mismo video en otros idiomas y su estado.
pub async fn get_variants(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.pipeline.language_variants(&id).await?))
}

/// `POST /api/proyectos/{id}/variantes`: pide el video en otro idioma. Con el modelo local responde enseguida
/// (`estado: traduciendo`) y sigue en segundo plano.
pub async fn create_variant(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(input): Payload<ferimenty_ports::LanguageVariantInput>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.pipeline.create_language_variant(&id, input).await?))
}

/// `GET /api/proyectos/{id}/salidas`: video, idiomas, portada y trabajo en curso, con una `huella` que cambia cuando
/// cambia algo aunque lo haya hecho otro proceso (una IA por MCP).
pub async fn get_outputs(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.pipeline.outputs(&id).await?))
}

/// `GET /api/proyectos/{id}/publicacion`: límites de las redes, tamaño de la portada y la propuesta guardada.
pub async fn get_publication(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.pipeline.publication(&id).await?))
}

/// `PUT /api/proyectos/{id}/publicacion`: guarda título, hashtags y portada (los valida igual que el MCP).
pub async fn put_publication(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(mut input): Payload<ferimenty_ports::PublicationInput>,
) -> Result<Json<Value>, Problem> {
    // Una ruta del disco solo la da quien ya está en este equipo (MCP); por HTTP abriría archivos ajenos.
    input.cover_path = None;
    Ok(Json(s.pipeline.submit_publication(&id, input).await?))
}

/// `POST /api/entrega/abrir`: abre en el Finder (o el explorador) la carpeta donde la app deja los videos.
pub async fn open_delivery(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    let Some(folder) = s.catalog.health().await.carpeta_entrega else {
        return Err(FerimentyError::NotFound("carpeta de entrega".into()).into());
    };
    let opened = s
        .environment
        .reveal_folder(std::path::Path::new(&folder))
        .await;
    Ok(Json(json!({"ruta": folder, "abierta": opened})))
}

pub async fn health(State(s): State<HttpState>) -> Json<HealthReport> {
    Json(s.catalog.health().await)
}

#[derive(serde::Serialize)]
pub struct SystemReport {
    #[serde(flatten)]
    health: HealthReport,
    #[serde(skip_serializing_if = "Option::is_none")]
    llm: Option<ferimenty_ports::LlmDiagnostics>,
}

pub async fn system(State(s): State<HttpState>) -> Json<SystemReport> {
    Json(SystemReport {
        health: s.catalog.health().await,
        llm: s.catalog.llm_diagnostics().await,
    })
}

pub async fn styles(State(s): State<HttpState>) -> Json<Value> {
    Json(json!({"presets": s.catalog.styles().await}))
}

pub async fn tones(State(s): State<HttpState>) -> Json<Value> {
    Json(json!({"tonos": s.catalog.tones().await}))
}

pub async fn restrictions(State(s): State<HttpState>) -> Json<Value> {
    Json(json!({"restricciones": s.catalog.restrictions().await}))
}

pub async fn voices(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    let disponible = s.catalog.voice_cloning_available();
    let motor = s.catalog.voice_engine_status().await;
    // `proximamente`: sin motor de réplica; `modelo_no_descargado`: hay motor pero faltan los pesos.
    let estado = if disponible {
        "disponible"
    } else if motor.clonacion && motor.estado != "no_aplica" {
        "modelo_no_descargado"
    } else {
        "proximamente"
    };
    Ok(Json(json!({
        "voces": s.catalog.voices().await?,
        "clonacion": {"disponible": disponible, "estado": estado},
        "motor": motor,
    })))
}

/// Texto vigente de la atestación y límites de la subida (contrato v14).
pub async fn voice_attestation(State(s): State<HttpState>) -> Json<Value> {
    Json(json!(s.catalog.voice_attestation().await))
}

pub async fn voice_engine(State(s): State<HttpState>) -> Json<Value> {
    Json(json!(s.catalog.voice_engine_status().await))
}

pub async fn voice_engine_install(
    State(s): State<HttpState>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let status = s.catalog.voice_engine_install().await?;
    Ok((StatusCode::ACCEPTED, Json(json!(status))))
}

pub async fn voice_engine_cancel(State(s): State<HttpState>) -> Json<Value> {
    s.catalog.voice_engine_cancel().await;
    ok()
}

#[derive(Debug, Deserialize)]
pub struct CloneQuery {
    nombre: String,
    #[serde(default)]
    idioma: Option<String>,
    #[serde(default)]
    texto_muestra: Option<String>,
    atestacion_version: String,
    atestacion_sha256: String,
    /// `1,2,3,4`
    declaraciones: String,
    #[serde(default)]
    mayor_de_edad: bool,
}

/// `POST /api/voces/propias?nombre=...`: el cuerpo es el archivo de audio tal cual (binario, hasta
/// 25 MiB; el resto de la API sigue en 128 KiB). La validación es del servicio, no de este
/// adaptador: aquí solo se traduce.
pub async fn clone_voice(
    State(s): State<HttpState>,
    query: Result<Query<CloneQuery>, QueryRejection>,
    body: axum::body::Bytes,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let Query(q) = query.map_err(|e| Problem::bad_request(e.body_text()))?;
    let declarations = q
        .declaraciones
        .split(',')
        .filter(|p| !p.trim().is_empty())
        .map(|p| p.trim().parse::<u8>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Problem::bad_request("declaraciones debe ser una lista como 1,2,3,4"))?;
    let voice = s
        .catalog
        .clone_voice(ferimenty_ports::VoiceCloneUpload {
            data: body.to_vec(),
            name: q.nombre,
            language: q.idioma.unwrap_or_else(|| "es".into()),
            ref_text: q.texto_muestra,
            attestation_version: q.atestacion_version,
            attestation_sha256: q.atestacion_sha256,
            declarations,
            adult: q.mayor_de_edad,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(json!(voice))))
}

pub async fn forget_voice(
    State(s): State<HttpState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Problem> {
    s.catalog.forget_voice(&id).await?;
    Ok(ok())
}

#[derive(serde::Deserialize)]
pub struct LibraryQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    limite: Option<usize>,
}

/// `GET /api/biblioteca?q=...&limite=6`: símbolos de la biblioteca que encajan con una palabra.
pub async fn library_search(
    State(s): State<HttpState>,
    axum::extract::Query(q): axum::extract::Query<LibraryQuery>,
) -> Json<Value> {
    let found = s.catalog.library_search(&q.q, q.limite.unwrap_or(6)).await;
    Json(json!({"simbolos": found}))
}

/// `GET /api/biblioteca/{id}/svg`: vista previa del símbolo (ya saneado y con colores fijos).
pub async fn library_symbol(
    State(s): State<HttpState>,
    Path(id): Path<String>,
) -> Result<Response, Problem> {
    let svg = s.catalog.library_symbol_svg(&id).await?;
    Ok(([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response())
}

pub async fn voice_preview(
    State(s): State<HttpState>,
    Path(id): Path<String>,
) -> Result<Response, Problem> {
    let wav = s.catalog.voice_preview(&id).await?;
    Ok(([(header::CONTENT_TYPE, "audio/wav")], wav).into_response())
}

/// Disponibilidad del 3D y cupo del día, para elegir la animación.
pub async fn animation_3d(State(s): State<HttpState>) -> Json<Value> {
    Json(s.illustration.scene3d_availability().await)
}

pub async fn project_animation_3d(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(s.illustration.scene3d_status(&id).await?))
}

pub async fn list_projects(
    State(s): State<HttpState>,
) -> Result<Json<Vec<ProjectSummary>>, Problem> {
    Ok(Json(s.projects.list().await?))
}

pub async fn create_project(
    State(s): State<HttpState>,
    Payload(request): Payload<CreateProject>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let p = s.projects.create(request).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"id": p.id, "estado": p.estado})),
    ))
}

pub async fn get_project(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Project>, Problem> {
    Ok(Json(s.projects.get(&id).await?))
}

pub async fn update_project(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    headers: HeaderMap,
    Payload(patch): Payload<ProjectPatch>,
) -> Result<Json<Project>, Problem> {
    let version = if_match(&headers)?;
    let p = s
        .projects
        .update(&id, patch, version)
        .await
        .map_err(|e| Problem::precondition(e, version.is_some()))?;
    Ok(Json(p))
}

fn if_match(headers: &HeaderMap) -> Result<Option<u64>, Problem> {
    headers
        .get(header::IF_MATCH)
        .map(|header| {
            let value = header
                .to_str()
                .map_err(|_| Problem::bad_request("If-Match inválido"))?;
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            value
                .parse()
                .map_err(|_| Problem::bad_request("If-Match debe contener una versión numérica"))
        })
        .transpose()
}

pub async fn delete_project(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    s.projects.delete(&id).await?;
    Ok(ok())
}

pub async fn project_status(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<PipelineStatus>, Problem> {
    Ok(Json(s.projects.status(&id).await?))
}

pub async fn run_stage(
    State(s): State<HttpState>,
    Path((id, stage)): Path<(ProjectId, String)>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let stage = match stage.as_str() {
        "guion" => Stage::Script,
        "segmentar" => Stage::Segment,
        "audio" => Stage::Voice,
        "imagenes" => Stage::Scenes,
        "ensamblar" => Stage::Assemble,
        _ => return Err(FerimentyError::NotFound(format!("etapa {stage}")).into()),
    };
    crate::control::ensure_free(&s, &id).await?;
    Ok(launch(s.pipeline.run_stage(&id, stage).await?))
}

#[derive(Deserialize)]
pub struct RunAll {
    #[serde(default)]
    force_approve: bool,
}

pub async fn run_all(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<RunAll>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    crate::control::ensure_free(&s, &id).await?;
    Ok(launch(s.pipeline.run_all(&id, body.force_approve).await?))
}

pub async fn export_videos(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(options): Payload<ExportVideos>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(launch(s.pipeline.export_videos(&id, options).await?))
}

pub async fn cancel(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Value>, Problem> {
    s.pipeline.cancel(&id).await?;
    Ok(ok())
}

#[derive(Deserialize)]
pub struct Approval {
    version: u32,
}

pub async fn approve(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<Approval>,
) -> Result<Json<Value>, Problem> {
    let estado = s.pipeline.approve_script(&id, body.version).await?;
    Ok(Json(json!({"estado": estado})))
}

#[derive(Deserialize, Default)]
pub struct MemoryQuery {
    version: Option<u32>,
}

/// `GET .../guion/memoria?version=N`: memoria enriquecida de la versión (vista fusionada, solo
/// lectura) y si quedó obsoleta respecto del texto. Sin `version`: la aprobada o la última.
pub async fn script_memory(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Query(query): Query<MemoryQuery>,
) -> Result<Json<Value>, Problem> {
    let project = s.projects.get(&id).await?;
    let script = &project.guion;
    let version = query
        .version
        .or(script.version_aprobada)
        .or_else(|| script.versiones.last().map(|v| v.version));
    let selected = version
        .and_then(|v| script.versiones.iter().find(|item| item.version == v))
        .ok_or_else(|| FerimentyError::NotFound("versión del guion".into()))?;
    let stale = selected.continuity.as_ref().is_none_or(|c| {
        c.meta.text_sha256 != ferimenty_domain::logic::hash::script_text_hash(&selected.texto)
    });
    Ok(Json(json!({
        "version": selected.version,
        "memoria": ferimenty_domain::merged_memory_view(selected),
        "obsoleta": stale,
    })))
}

#[derive(Deserialize, Default)]
pub struct RefreshMemory {
    #[serde(default)]
    version: Option<u32>,
}

/// `POST .../guion/memoria`: vuelve a extraer la memoria sin tocar el texto (job de la etapa guion).
pub async fn refresh_memory(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<RefreshMemory>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(launch(s.pipeline.refresh_memory(&id, body.version).await?))
}

#[derive(Deserialize)]
pub struct Reopen {
    desde: Stage,
}

pub async fn reopen(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<Reopen>,
) -> Result<Json<Value>, Problem> {
    if body.desde == Stage::Assemble {
        return Err(Problem::bad_request("No se puede reabrir desde assemble"));
    }
    let marks = s.pipeline.reopen_from(&id, body.desde).await?;
    Ok(Json(json!({"obsoletos": marks})))
}

#[derive(Deserialize)]
pub struct AddBeat {
    texto_narracion: String,
    concepto: Option<String>,
    despues_de: Option<BeatId>,
}

pub async fn add_beat(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<AddBeat>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let beat = s
        .scenes
        .add_beat(
            &id,
            body.despues_de,
            BeatInput {
                beat_id: None,
                texto_narracion: body.texto_narracion,
                concepto: body.concepto.unwrap_or_else(|| "Nuevo momento".to_owned()),
                tipo: BeatType::Solo,
                emocion: Emotion::Neutral,
                fase: Phase::Concepto,
                personajes_presentes: Vec::new(),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(json!({"id": beat}))))
}

pub async fn edit_beat(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<BeatPatch>,
) -> Result<Json<Beat>, Problem> {
    Ok(Json(s.scenes.edit_beat(&id, &beat, body).await?))
}

pub async fn delete_beat(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
) -> Result<Json<Value>, Problem> {
    s.scenes.delete_beat(&id, &beat).await?;
    Ok(ok())
}

#[derive(Deserialize)]
pub struct Order {
    orden: Vec<BeatId>,
}

pub async fn reorder_beats(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Payload(body): Payload<Order>,
) -> Result<Json<Value>, Problem> {
    s.scenes
        .reorder_beats(&id, body.orden)
        .await
        .map_err(|error| {
            let mut problem = Problem::from(error);
            if problem.status == StatusCode::UNPROCESSABLE_ENTITY {
                problem.status = StatusCode::BAD_REQUEST;
            }
            problem
        })?;
    Ok(ok())
}

pub async fn list_scenes(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Vec<SceneSummary>>, Problem> {
    Ok(Json(s.scenes.list_scenes(&id).await?))
}

pub async fn get_scene(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
) -> Result<Json<Beat>, Problem> {
    Ok(Json(s.scenes.get_scene(&id, &beat).await?))
}

#[derive(Debug, Deserialize)]
pub struct BriefQuery {
    /// `single`, `before` o `after` (segundo plano). Por omisión, el beat completo.
    #[serde(default)]
    shot: Option<ShotKind>,
}

/// Contexto determinista de la escena (brief) y su dirección vigente, solo lectura (v7).
pub async fn scene_brief(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    query: Result<Query<BriefQuery>, QueryRejection>,
) -> Result<Json<SceneBriefView>, Problem> {
    let Query(q) = query.map_err(|e| Problem::bad_request(e.body_text()))?;
    Ok(Json(
        s.scenes
            .scene_brief(&id, &beat, q.shot.unwrap_or(ShotKind::Single))
            .await?,
    ))
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum SceneLevel {
    #[serde(rename = "esquema", alias = "schema")]
    Schema,
    #[serde(rename = "completo", alias = "full")]
    Full,
}

impl From<SceneLevel> for ValidateLevel {
    fn from(level: SceneLevel) -> Self {
        match level {
            SceneLevel::Schema => Self::Schema,
            SceneLevel::Full => Self::Full,
        }
    }
}

#[derive(Deserialize)]
pub struct SaveLevel {
    nivel: Option<SceneLevel>,
}

pub async fn submit_spec(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    query: Result<Query<SaveLevel>, QueryRejection>,
    headers: HeaderMap,
    Payload(spec): Payload<Value>,
) -> Result<Json<SceneSubmitReport>, Problem> {
    let Query(level) = query.map_err(|e| Problem::bad_request(e.body_text()))?;
    let version = if_match(&headers)?;
    let level = level.nivel.map_or(ValidateLevel::Schema, Into::into);
    let report = s
        .scenes
        .submit_scene_spec_with_level(&id, &beat, spec, level, version)
        .await
        .map_err(|error| Problem::precondition(error, version.is_some()))?;
    Ok(Json(report))
}

#[derive(Deserialize)]
pub struct Validation {
    nivel: SceneLevel,
}

pub async fn validate_scene(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<Validation>,
) -> Result<Json<ValidationReport>, Problem> {
    Ok(Json(
        s.scenes
            .validate_scene(&id, &beat, body.nivel.into())
            .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionPreviewBody {
    /// Instantes de la animación entre 0 y 1. Por defecto cinco fotogramas repartidos.
    tiempos: Option<Vec<f64>>,
    /// Lado mayor de cada fotograma, entre 256 y 1024 px.
    max_px: Option<u32>,
}

/// `POST .../escenas/{beat}/movimiento/vista-previa`: fotogramas de la animación de una escena.
pub async fn preview_motion(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<MotionPreviewBody>,
) -> Result<Json<Value>, Problem> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let times = body
        .tiempos
        .unwrap_or_else(|| vec![0.0, 0.25, 0.5, 0.75, 1.0]);
    if times.is_empty()
        || times.len() > 8
        || times
            .iter()
            .any(|t| !t.is_finite() || !(0.0..=1.0).contains(t))
    {
        return Err(Problem::bad_request(
            "tiempos: de 1 a 8 valores entre 0 y 1",
        ));
    }
    let preview = s
        .illustration
        .preview_motion(
            &id,
            &beat,
            ferimenty_ports::PreviewOptions {
                compare_detail: false,
                times: times.clone(),
                max_px: body.max_px.unwrap_or(640).clamp(256, 1024),
                contacts: Vec::new(),
                actors: Vec::new(),
            },
        )
        .await?;
    let frames: Vec<String> = preview
        .frames
        .iter()
        .map(|f| format!("data:image/jpeg;base64,{}", STANDARD.encode(f)))
        .collect();
    Ok(Json(
        json!({"tiempos": times, "fotogramas": frames, "informe": preview.report}),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneMode {
    Llm,
    Plantilla,
}

#[derive(Deserialize)]
pub struct Regenerate {
    modo: Option<SceneMode>,
}

pub async fn regenerate_scene(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<Regenerate>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let mode = match body.modo {
        Some(SceneMode::Plantilla) => RegenMode::Template,
        _ => RegenMode::Llm,
    };
    Ok(launch(s.scenes.regenerate_scene(&id, &beat, mode).await?))
}

pub async fn regenerate_voice(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(launch(s.scenes.regenerate_voice(&id, &beat).await?))
}

// ---------------------------------------------------------------- contrato v9: edición por escena

/// `GET .../escenas/{beat}/prompt`: brief, dirección, spec, prompts renderizados y revisiones.
pub async fn scene_prompt(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
) -> Result<Json<ScenePromptView>, Problem> {
    Ok(Json(s.scenes.scene_prompt(&id, &beat).await?))
}

#[derive(Deserialize)]
pub struct DirectionBody {
    direction: SceneDirection,
}

/// `POST .../prompt/validar`: normaliza y valida un borrador sin guardarlo (siempre avisos).
pub async fn check_direction(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<DirectionBody>,
) -> Result<Json<DirectionCheck>, Problem> {
    Ok(Json(
        s.scenes.check_direction(&id, &beat, body.direction).await?,
    ))
}

/// Respuesta común: 202 si lanzó un trabajo, 200 si la edición fue síncrona.
fn edit_response(outcome: SceneEditOutcome) -> (StatusCode, Json<Value>) {
    let launched = outcome.job_id.is_some();
    (
        if launched {
            StatusCode::ACCEPTED
        } else {
            StatusCode::OK
        },
        Json(json!({
            "lanzado": launched,
            "job_id": outcome.job_id,
            "warnings": outcome.warnings,
            "obsoletos": outcome.obsoletos,
            "reensamblar": outcome.reensamblar,
            "beat": outcome.beat,
        })),
    )
}

/// `PUT .../prompt`: regenera SOLO la imagen con la dirección editada.
pub async fn regenerate_with_direction(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<DirectionBody>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(edit_response(
        s.scenes
            .regenerate_image_with_direction(&id, &beat, body.direction)
            .await?,
    ))
}

/// `POST .../rehacer`: rehace la escena completa (narración opcional, imagen y voz).
pub async fn redo_scene(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<RedoScene>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(edit_response(s.scenes.redo_scene(&id, &beat, body).await?))
}

/// `PUT .../narracion`: cambia el texto narrado; invalida solo el audio.
pub async fn edit_narration(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<NarrationEdit>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(edit_response(
        s.scenes.edit_narration(&id, &beat, body).await?,
    ))
}

#[derive(Deserialize)]
pub struct VoiceBody {
    /// `null` devuelve la escena a la voz del proyecto.
    voice_id: Option<String>,
    #[serde(default = "yes")]
    regenerar: bool,
}

const fn yes() -> bool {
    true
}

/// `PUT .../voz`: voz propia de la escena (del catálogo vigente) y, por defecto, regenera su audio.
pub async fn set_scene_voice(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<VoiceBody>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(edit_response(
        s.scenes
            .set_scene_voice(&id, &beat, body.voice_id, body.regenerar)
            .await?,
    ))
}

#[derive(Deserialize)]
pub struct RevertBody {
    revision: u32,
}

/// `POST .../imagen/revertir`: restaura una revisión anterior de la imagen (síncrono).
pub async fn revert_image(
    State(s): State<HttpState>,
    Path((id, beat)): Path<(ProjectId, BeatId)>,
    Payload(body): Payload<RevertBody>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    Ok(edit_response(
        s.scenes
            .revert_scene_image(&id, &beat, body.revision)
            .await?,
    ))
}

pub async fn get_job(
    State(s): State<HttpState>,
    Path(id): Path<JobId>,
) -> Result<Json<Job>, Problem> {
    Ok(Json(s.pipeline.get_job(&id).await?))
}

fn launch(job: JobId) -> (StatusCode, Json<Value>) {
    (
        StatusCode::ACCEPTED,
        Json(json!({"lanzado": true, "job_id": job})),
    )
}

fn ok() -> Json<Value> {
    Json(json!({"ok": true}))
}
