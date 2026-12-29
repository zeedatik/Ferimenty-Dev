//! Escenas 3D entregadas por la IA de pago: qué documento corresponde a cada toma, entrega, vista previa y
//! preparación del ensamblado. El cupo diario lo decide la cuenta (`VideoQuota`); aquí solo se consulta.
//! La reserva y su cierre están en `stages::assemble`.

use crate::core::{Ctx, Inner};
use crate::stages::assemble::{cast_names, shot_document, story_script};
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::hash::sha256_hex;
use ferimenty_domain::{
    BeatId, CancelToken, FerimentyError, Project, ProjectId, RenderEngine, Stage,
};
use ferimenty_ports::{MotionPreview, MotionRequest, ProgressSink, Quota3d};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncReadExt;

/// Tope de un documento o diseño 3D.
#[path = "scene3d_audit.rs"]
mod audit;
#[path = "scene3d_cache.rs"]
pub(crate) mod cache;
#[path = "scene3d_progressive.rs"]
pub(crate) mod progressive;
#[path = "scene3d_design.rs"]
mod design;
#[path = "scene3d_gate.rs"]
mod gate;
#[path = "scene3d_montage.rs"]
mod montage;
#[path = "scene3d_mouth.rs"]
pub(crate) mod mouth;
#[path = "scene3d_poster.rs"]
mod poster;
#[path = "scene3d_patch.rs"]
mod patch;
#[path = "scene3d_submit.rs"]
mod submit;
#[path = "scene3d_variant.rs"]
mod variant;
pub(crate) use design::design;
pub(crate) use gate::{
    applies, materialize, readiness, require_flat, require_ready, require_scenes,
};
pub(crate) use submit::{approve, submit_scene, submit_scenes};
pub(crate) use montage::{
    SegmentVoice, attach_segment_voice, compile_document, engine_accepts, preview_document,
    require_engine, scene_document, scene_with_own_voice,
};
pub(crate) use variant::adopt;
const MAX_BYTES: usize = 65536;
/// Tope de lo que escribe el autor: una escena, y cada modelo o escenario propio.
const MAX_AUTHORED: usize = 256 * 1024;
/// Tope del documento de una escena ya expandido con sus modelos.
const MAX_SCENE: usize = ferimenty_scene::models_3d::MAX_EXPANDED_BYTES;
const STORY: &str = "assets/3d/story.json";
/// Segundos de una toma que admite el motor.
const MAX_SHOT_SEG: f32 = 30.0;

fn scene_path(beat: &BeatId) -> String {
    format!("assets/3d/{beat}.json")
}
/// Huella de la narración para la que se entregó el documento de una escena.
fn source_path(beat: &BeatId) -> String {
    format!("assets/3d/{beat}.source.json")
}

fn refuse(code: &str, path: &str, message: impl Into<String>, hint: &str) -> FerimentyError {
    validation(vec![issue(code, path, message, Some(hint))])
}

/// Reparto, número de frases y texto: si cambia, el diseño deja de corresponder.
fn fingerprint(p: &Project) -> String {
    let cast = cast_names(p);
    let beats: Vec<_> = p
        .beats
        .iter()
        .map(|b| (b.id.as_str(), b.texto_narracion.as_str()))
        .collect();
    sha256_hex(json!([cast, beats]).to_string().as_bytes())
}

/// `None` si no existe; `Err` si no se puede leer o supera el tope.
async fn read_capped(inner: &Inner, id: &ProjectId, rel: &str) -> Option<Result<String, String>> {
    if !inner.d.artifacts.exists(id, rel).await {
        return None;
    }
    let read = async {
        let path = inner.path(id, rel).await.map_err(|e| e.to_string())?;
        let file = tokio::fs::File::open(path)
            .await
            .map_err(|_| format!("no se pudo leer {rel}"))?;
        let mut data = String::new();
        file.take(MAX_SCENE as u64 + 1)
            .read_to_string(&mut data)
            .await
            .map_err(|_| format!("no se pudo leer {rel}"))?;
        if data.len() > MAX_SCENE {
            return Err(format!("{rel} supera el tamaño admitido"));
        }
        Ok(data)
    };
    Some(read.await)
}

enum Source {
    /// Documento propio de la escena.
    Scene(String),
    /// Toma de la historia del proyecto.
    Story,
}

#[derive(Default)]
struct Found {
    revisions: BTreeMap<usize,String>,
    /// Receipt from the same metadata read that validated each scene.
    reviewed: BTreeMap<usize, String>,
    /// Aprobación heredada del proyecto original (versión en otro idioma): ver `variant::inherited`.
    inherited: BTreeMap<usize, String>,
    beats: Vec<Option<Source>>,
    design: Option<Value>,
    /// Entregas que ya no corresponden o no se pueden leer: `(beat, motivo)`; beat `None` = la historia.
    stale: Vec<(Option<usize>, String)>,
}

impl Found {
    /// La única regla de aprobación: el token de la vista vigente o, en una versión por idioma, la aprobación
    /// del original mientras su documento no cambie (la voz nueva solo cambia tiempos y articulación).
    /// `data` es el documento guardado y `voiced`, el mismo con la voz articulada.
    fn approved(&self, p: &Project, i: usize, data: &str, voiced: &Value, plan: &Value) -> bool {
        self.inherited
            .get(&i)
            .is_some_and(|key| *key == variant::inherited(p, i, data))
            || self
                .reviewed
                .get(&i)
                .is_some_and(|token| *token == audit::receipt(p, i, voiced, plan))
    }

    fn requested(&self) -> bool {
        !self.stale.is_empty() || self.beats.iter().any(Option::is_some)
    }
}

async fn find(inner: &Inner, p: &Project) -> Found {
    find_scoped(inner, p, None).await
}

// Keep project indices stable while avoiding reads and design checks for unrelated beats.
async fn find_scoped(inner: &Inner, p: &Project, only: Option<usize>) -> Found {
    let mut found = Found::default();
    let mut hashes = BTreeMap::new();
    match read_capped(inner, &p.id, STORY).await {
        None => {}
        Some(Err(e)) => found.stale.push((None, e)),
        Some(Ok(text)) => match serde_json::from_str::<Value>(&text) {
            Ok(mut v) if v["fingerprint"] == fingerprint(p) => {
                found.design = Some(v["design"].take());
            }
            _ => found.stale.push((
                None,
                "la historia 3D ya no corresponde al guion, al reparto o al número de frases: vuelve a entregarla con submit_story_3d".into(),
            )),
        },
    }
    for (i, beat) in p.beats.iter().enumerate() {
        if only.is_some_and(|index| index != i) {
            found.beats.push(None);
            continue;
        }
        let mut own = None;
        match read_capped(inner, &p.id, &scene_path(&beat.id)).await {
            None => {}
            Some(Err(e)) => found.stale.push((Some(i), e)),
            Some(Ok(text)) if text.len() > MAX_SCENE => found.stale.push((
                Some(i),
                format!("el documento 3D de {} supera 2 MiB", beat.id),
            )),
            Some(Ok(text)) => {
                // Sin huella es un archivo puesto a mano: lo acompaña quien lo puso.
                let source = read_capped(inner, &p.id, &source_path(&beat.id)).await;
                let source =
                    source.map(|r| r.ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()));
                // Sin huella es un archivo puesto a mano: lo acompaña quien lo puso.
                if let Some(Some(meta)) = &source
                    && let Some(rev) = meta["revision"].as_str()
                {
                    found.revisions.insert(i, rev.to_owned());
                }
                let reason = match &source {
                    None => None,
                    Some(Some(v)) if v["text_sha256"] == sha256_hex(beat.texto_narracion.as_bytes()) => {
                        design::changed(inner, &p.id, v, &mut hashes).await.map(|key| {
                            format!("{key} cambió después de entregar {}: vuelve a entregar y revisar esa escena", beat.id.scene_id())
                        })
                    }
                    Some(_) => Some(format!("la narración de {} cambió después de entregar su escena 3D: vuelve a entregarla", beat.id)),
                };
                match reason {
                    None => {
                        if let Some(Some(v)) = source {
                            if let Some(token) = v["reviewed"].as_str() {
                                found.reviewed.insert(i, token.to_owned());
                            }
                            if let Some(key) = v["inherited"].as_str() {
                                found.inherited.insert(i, key.to_owned());
                            }
                        }
                        own = Some(Source::Scene(text));
                    }
                    Some(reason) => found.stale.push((Some(i), reason)),
                }
            }
        }
        found
            .beats
            .push(own.or_else(|| found.design.as_ref().map(|_| Source::Story)));
    }
    found
}

/// Índices de los beats con un documento o historia 3D vigentes.
pub(crate) async fn beats_with_documents(inner: &Inner, p: &Project) -> Vec<usize> {
    let found = find(inner, p).await;
    (0..found.beats.len())
        .filter(|i| found.beats[*i].is_some())
        .collect()
}

/// Documentos 3D para el ensamblado, uno por beat (`None` = motor 2D). Sin nada entregado no hace nada.
pub(crate) async fn for_assembly(
    ctx: &Ctx,
    p: &Project,
    wavs: &[PathBuf],
    eligible: &[bool],
) -> Result<Vec<Option<String>>, FerimentyError> {
    let inner = &ctx.inner;
    let found = find(inner, p).await;
    let auto = inner.d.motion.auto_3d() && p.personajes.len() == 2 && p.beats.len() <= 128;
    if !found.requested() && !auto {
        return Ok(Vec::new());
    }
    let warn = async |code: &str, message: String| ctx.warn(Stage::Assemble, code, message).await;
    if !inner.d.motion.supports_3d() {
        if found.requested() {
            warn(
                "3d_engine_missing",
                "Este equipo no tiene el motor 3D: el video se ensambla en 2D y las escenas 3D se conservan.".into(),
            )
            .await;
        }
        return Ok(Vec::new());
    }
    let quota = match inner.quota() {
        Some(q) => Some((q.quota_3d(Some(&p.id)).await, q)),
        None => None,
    };
    let Some((status, quota)) = quota.filter(|(s, _)| !s.resets_at.is_empty()) else {
        if found.requested() {
            warn(
                "3d_unavailable",
                "Las escenas 3D no están disponibles en esta instalación: el video se ensambla en 2D.".into(),
            )
            .await;
        }
        return Ok(Vec::new());
    };
    for (_, reason) in &found.stale {
        warn("3d_stale", format!("Se usa 2D: {reason}.")).await;
    }
    // El diseño automático llama al modelo local: sin cupo no se empieza.
    let explicit = found.beats.iter().any(Option::is_some);
    let mut script = if found.design.is_some() || (auto && !explicit) {
        story_script(p)
    } else {
        None
    };
    if let Some(script) = &mut script {
        match &found.design {
            Some(design) => script["design"] = design.clone(),
            None if found.stale.is_empty() => {
                if !status.allowed {
                    quota.reserve_3d(&p.id).await?;
                }
                crate::design_3d::enrich(ctx, p, script).await?;
            }
            None => {}
        }
    }
    let automatic = auto && !explicit && found.stale.is_empty();
    let mut docs = vec![None; p.beats.len()];
    let plans = audit::plans(inner, p).await?;
    let mut found = found;
    for (i, source) in std::mem::take(&mut found.beats).into_iter().enumerate() {
        if !eligible[i] {
            if source.is_some() {
                warn(
                    "3d_skipped",
                    format!(
                        "{}: escena con corte interno, sin PNG o de más de 30 s; no se usa 3D.",
                        p.beats[i].id
                    ),
                )
                .await;
            }
            continue;
        }
        let mut stored = None;
        let doc = match source {
            Some(Source::Scene(data)) => {
                let doc = voiced_scene(inner, p, i, &data).await?;
                stored = Some(data);
                doc
            }
            Some(Source::Story) => {
                let Some(script) = &script else { continue };
                built(ctx, p, script, i, &wavs[i]).await?
            }
            None => match &script {
                Some(script) if automatic => built(ctx, p, script, i, &wavs[i]).await?,
                _ => continue,
            },
        };
        if let Ok(value) = serde_json::from_str::<Value>(&doc) {
            let plan = &plans[p.beats[i].id.scene_id().to_string()];
            for message in audit::problems(&value, plan, audit::blocks(p)) {
                warn("3d_staging", format!("{}: {message}", p.beats[i].id)).await;
            }
            if value["performance"].is_array() {
                let data = stored.as_deref().unwrap_or(&doc);
                if !found.approved(p, i, data, &value, plan) {
                    return Err(refuse(
                        "3d_preview_required",
                        "/document/reviewed",
                        format!("Falta revisión actual de {}", p.beats[i].id),
                        "Inspecciona preview_scene_3d y reenvía el documento con reviewed igual al review_token si la acción coincide.",
                    ));
                }
            }
        }
        match inner.d.motion.check_scene_3d(&doc).await {
            Ok(()) => docs[i] = Some(doc),
            Err(FerimentyError::Cancelled) => return Err(FerimentyError::Cancelled),
            Err(e) => {
                warn(
                    "3d_invalid",
                    format!(
                        "{}: el motor 3D rechaza la escena ({e}); se usa 2D.",
                        p.beats[i].id
                    ),
                )
                .await;
            }
        }
        if ctx.cancelled() {
            return Err(FerimentyError::Cancelled);
        }
    }
    if let Some(message) = audit::repeated(&docs) {
        warn("3d_repeated", message).await;
    }
    Ok(docs)
}

async fn built(
    ctx: &Ctx,
    p: &Project,
    script: &Value,
    i: usize,
    wav: &Path,
) -> Result<String, FerimentyError> {
    let (doc, warning) = shot_document(&ctx.inner, p, script, i, Some(wav)).await?;
    if let Some(message) = warning {
        ctx.warn(Stage::Assemble, "phones_3d", message).await;
    }
    Ok(doc)
}

/// La disponibilidad vista por un proyecto (su reserva de hoy sigue valiendo) y cuántas escenas 3D tiene.
pub(crate) async fn project_status(inner: &Inner, id: &ProjectId) -> Result<Value, FerimentyError> {
    let p = inner.load(id).await?;
    let mut status = availability(inner, Some(id)).await;
    let scenes = beats_with_documents(inner, &p).await.len();
    let auto = inner.d.motion.auto_3d() && p.personajes.len() == 2 && p.beats.len() <= 128;
    status["scenes"] = json!(scenes);
    status["ready"] = json!(scenes > 0 || auto);
    Ok(status)
}

const SWITCH_HINT: &str = "Pide a tu IA conectada que entregue las escenas 3D (submit_story_3d o submit_scene_3d) o cambia el proyecto a 2D en sus ajustes.";

pub(crate) fn missing(message: &str) -> FerimentyError {
    refuse(
        "3d_scenes_missing",
        "/ajustes/animacion",
        message,
        SWITCH_HINT,
    )
}

async fn quota_status(inner: &Inner, id: Option<&ProjectId>) -> Quota3d {
    match inner.quota() {
        Some(q) => q.quota_3d(id).await,
        None => Quota3d::default(),
    }
}

pub(crate) async fn availability(inner: &Inner, id: Option<&ProjectId>) -> Value {
    let engine = inner.d.motion.supports_3d();
    let quota = quota_status(inner, id).await;
    let known = !quota.resets_at.is_empty();
    let reason = if !engine {
        Some("sin_motor")
    } else if !known {
        Some("sin_cuota_configurada")
    } else if !quota.allowed {
        Some("cupo_agotado")
    } else {
        None
    };
    json!({
        "available": reason.is_none(),
        "reason": reason,
        "engine": engine,
        "limit": known.then_some(quota.limit),
        "unlimited": known && quota.limit.is_none(),
        "used_today": quota.used,
        "resets_at": quota.resets_at,
    })
}

/// Motor y cuenta presentes: condición para recibir o previsualizar (no consume cupo).
async fn require_3d(inner: &Inner, id: &ProjectId) -> Result<Quota3d, FerimentyError> {
    if !inner.d.motion.supports_3d() {
        return Err(refuse(
            "3d_engine_missing",
            "",
            "Este equipo no tiene el motor 3D.",
            "Instala o actualiza Ferimenty con el motor ferimenty-3d, o sigue en 2D.",
        ));
    }
    let quota = quota_status(inner, Some(id)).await;
    if quota.resets_at.is_empty() {
        return Err(refuse(
            "3d_unavailable",
            "",
            "Las escenas 3D no están disponibles en esta instalación.",
            "Revisa la cuenta en la app (Cuenta y plan) o sigue en 2D.",
        ));
    }
    Ok(quota)
}

async fn editable(
    inner: &Inner,
    id: &ProjectId,
    expected: Option<u64>,
    animated: bool,
) -> Result<Project, FerimentyError> {
    inner.ensure_idle(id)?;
    let p = inner.load(id).await?;
    if let Some(e) = expected
        && e != p.version
    {
        return Err(FerimentyError::Conflict {
            expected: e,
            actual: p.version,
        });
    }
    if animated && p.ajustes.render_engine != RenderEngine::AnimatedHtml {
        return Err(refuse(
            "3d_needs_animated",
            "/project_id",
            "El 3D solo se aplica a proyectos con movimiento (render_engine animated_html).",
            "Crea el proyecto con render_engine=animated_html o cambia ese ajuste.",
        ));
    }
    Ok(p)
}

/// Avisos comunes de una entrega para las tomas indicadas.
fn delivery_warnings(p: &Project, beats: &[usize], quota: &Quota3d) -> Vec<String> {
    let mut warnings = Vec::new();
    let ids = |f: &dyn Fn(usize) -> bool| -> Vec<String> {
        beats
            .iter()
            .filter(|i| f(**i))
            .map(|i| p.beats[*i].id.scene_id())
            .collect()
    };
    let long = ids(&|i| {
        p.beats[i]
            .audio
            .as_ref()
            .is_some_and(|a| a.duracion_real_seg / p.ajustes.video_pace() > MAX_SHOT_SEG)
    });
    if !long.is_empty() {
        warnings.push(format!(
            "{} duran más de 30 s y no admiten 3D: divide la narración.",
            long.join(", ")
        ));
    }
    let split = ids(&|i| p.beats[i].active_split().is_some());
    if !split.is_empty() {
        warnings.push(format!(
            "{} tienen corte interno y no admiten 3D.",
            split.join(", ")
        ));
    }
    if !quota.allowed {
        warnings.push(format!(
            "Hoy ya se usó el video 3D gratis: la escena queda guardada y se podrá ensamblar en 3D a partir de {} (antes, con premium o en 2D con use_3d=false).",
            quota.resets_at
        ));
    }
    warnings
}

async fn engine_check(inner: &Inner, doc: &str, path: &str) -> Result<(), FerimentyError> {
    inner
        .d
        .motion
        .check_scene_3d(doc)
        .await
        .map_err(|e| match e {
            FerimentyError::External { message, .. } => refuse(
                "3d_invalid",
                path,
                format!("El motor 3D rechaza el documento: {message}"),
                "Corrige el documento según el mensaje y vuelve a probar con dry_run=true.",
            ),
            other => other,
        })
}

async fn delivered(
    inner: &Inner,
    p: &Project,
    scenes: Vec<String>,
    warnings: Vec<String>,
    quota: Quota3d,
    dry_run: bool,
) -> Value {
    let assembled = inner.last_assembled_version(&p.id).await.is_some();
    json!({
        "ok": true,
        "dry_run": dry_run,
        "scenes": scenes,
        "warnings": warnings,
        "version": p.version,
        "reassemble_needed": !dry_run && assembled,
        "quota_3d": quota,
    })
}

pub(crate) async fn submit_story(
    inner: &Inner,
    id: &ProjectId,
    design: Option<Value>,
    expected: Option<u64>,
    dry_run: bool,
) -> Result<Value, FerimentyError> {
    let Some(design) = design else {
        let mut p = editable(inner, id, expected, false).await?;
        if !dry_run {
            inner.save(&mut p).await?;
            inner.d.artifacts.remove_file(id, STORY).await?;
        }
        let quota = quota_status(inner, Some(id)).await;
        return Ok(delivered(inner, &p, Vec::new(), Vec::new(), quota, dry_run).await);
    };
    let quota = require_3d(inner, id).await?;
    if design.to_string().len() > MAX_BYTES {
        return Err(refuse(
            "3d_too_large",
            "/design",
            "El diseño supera 64 KiB.",
            "Reduce las piezas de actores y lugares.",
        ));
    }
    let mut p = editable(inner, id, expected, true).await?;
    let Some(mut script) = story_script(&p) else {
        return Err(refuse(
            "3d_two_characters",
            "/project_id",
            format!(
                "La historia 3D necesita dos personajes con nombres distintos (los del proyecto o dos de la memoria del guion que se digan en la narración) y de 1 a 128 frases; hay {} personajes y {} frases.",
                cast_names(&p).len(),
                p.beats.len()
            ),
            "Nombra a los dos en la narración y en submit_story_memory, o usa submit_scene_3d para escenas sueltas.",
        ));
    };
    let design = crate::design_3d::checked(&script, design).map_err(|e| {
        refuse(
            "3d_invalid",
            "/design",
            e,
            "Sigue el esquema v3: left, right, sets y cinema con una toma por frase.",
        )
    })?;
    script["design"] = design.clone();
    let advice = audit::problems(&script, &Value::Null, audit::blocks(&p));
    for i in 0..p.beats.len() {
        let (doc, _) = shot_document(inner, &p, &script, i, None).await?;
        engine_check(inner, &doc, "/design").await?;
    }
    let all: Vec<usize> = (0..p.beats.len()).collect();
    let mut warnings = delivery_warnings(&p, &all, &quota);
    let mut own = Vec::new();
    for beat in &p.beats {
        if inner.d.artifacts.exists(id, &scene_path(&beat.id)).await {
            own.push(beat.id.scene_id());
        }
    }
    if !own.is_empty() {
        warnings.push(format!(
            "{} conservan su documento propio, que manda sobre la historia (quítalo con submit_scene_3d remove=true).",
            own.join(", ")
        ));
    }
    let scenes = p.beats.iter().map(|b| b.id.scene_id()).collect();
    if !dry_run {
        let stored = json!({"fingerprint": fingerprint(&p), "design": design});
        inner.save(&mut p).await?;
        inner
            .d
            .artifacts
            .put_bytes(id, STORY, stored.to_string().as_bytes())
            .await?;
        // La imagen del editor sale del 3D; si no se puede ahora, se crea al ensamblar.
        if let Err(e) = materialize(inner, &mut p).await {
            warnings.push(format!("La imagen de editor se creará al ensamblar ({e})."));
        }
    }
    warnings.extend(advice);
    Ok(delivered(inner, &p, scenes, warnings, quota, dry_run).await)
}

// Keep the authored track independent of the audio. Preview, receipt and assembly
// must all see the same derived curve, including any matching timed phones.
async fn voiced_scene(
    inner: &Inner,
    p: &Project,
    i: usize,
    data: &str,
) -> Result<String, FerimentyError> {
    let mut doc: Value =
        serde_json::from_str(data).map_err(|e| FerimentyError::Internal(e.to_string()))?;
    Ok(attach_voice(inner, p, i, &mut doc).await?.unwrap_or_else(|| data.to_owned()))
}

/// Mutate only the in-memory render document. Narration needs no second JSON buffer.
async fn attach_voice(
    inner: &Inner,
    p: &Project,
    i: usize,
    doc: &mut Value,
) -> Result<Option<String>, FerimentyError> {
    use crate::stages::assemble::{attach_phones, dialogue_speaker, voice_bytes};
    let Some(tracks) = doc["performance"].as_array() else {
        return Ok(None);
    };
    if tracks.iter().any(|t| t.get("speech").is_some()) {
        return Err(refuse(
            "3d_voice_managed",
            "/document/performance",
            "Ferimenty calcula speech desde el audio.",
            "Indica dialogue=true solo en la pista que habla.",
        ));
    }
    let Some(index) = tracks.iter().position(|t| t["dialogue"] == true) else {
        return Ok(None);
    };
    let beat = &p.beats[i];
    // Versión en otro idioma sin sincronía pedida: la boca se mueve como en el original.
    if let Some(speech) = mouth::kept(inner, &p.id, &beat.id).await {
        doc["performance"][index]["speech"] = speech;
        return Ok(Some(doc.to_string()));
    }
    let actor = &tracks[index];
    let names = [actor["id"].as_str(), actor["bind"].as_str()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if dialogue_speaker(
        p.ajustes.modo_voz,
        beat.voz.is_some(),
        &beat.texto_narracion,
        &beat.personajes_presentes,
        &names,
    )
    .is_none()
    {
        return Ok(None);
    }
    let Some(audio) = &beat.audio else {
        return Ok(None);
    };
    let wav = inner.path(&p.id, &audio.ruta).await?;
    let Some((curve, _)) = ferimenty_render_plan::voice_curve_3d(
        audio.duracion_real_seg,
        &voice_bytes(&wav).await,
        &audio.palabras,
    ) else {
        return Ok(None);
    };
    let count = curve.len();
    let track = &mut doc["performance"][index];
    track["speech"] = json!({"curve":curve});
    if let Some(Ok(bytes)) =
        read_capped(inner, &p.id, &format!("assets/3d/{}.phones.json", beat.id)).await
    {
        attach_phones(
            track,
            bytes.as_bytes(),
            &audio.sha256,
            audio.duracion_real_seg,
            count,
        );
    }
    let rendered = doc.to_string();
    if rendered.len() > MAX_SCENE {
        return Err(refuse(
            "3d_too_large",
            "/document/performance",
            "La escena con articulación supera 2 MiB.",
            "Reduce las piezas o las claves de esta escena.",
        ));
    }
    Ok(Some(rendered))
}

struct Silent;
impl ProgressSink for Silent {
    fn emit(&self, _: u32, _: u32, _: &str) {}
}

/// Tamaño par del lienzo con el lado mayor reducido a `max_px`.
fn preview_size((w, h): (u32, u32), max_px: u32) -> (u32, u32) {
    let scale = (f64::from(max_px) / f64::from(w.max(h).max(1))).min(1.0);
    let even = |v: u32| ((f64::from(v) * scale).round() as u32 / 2 * 2).max(16);
    (even(w), even(h))
}

/// Edad a partir de la cual una vista previa cancelada o interrumpida ya no está en uso.
const PREVIEW_STALE: Duration = Duration::from_secs(3600);

/// Borra carpetas viejas de vista previa: solo las que contienen únicamente sus fotogramas.
async fn remove_old_previews(root: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(root).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        // `DirEntry::metadata` no sigue enlaces.
        let old = entry.metadata().await.is_ok_and(|m| {
            m.is_dir()
                && m.modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age > PREVIEW_STALE)
        });
        if old && only_frames(&entry.path()).await {
            let _ = tokio::fs::remove_dir_all(entry.path()).await;
        }
    }
}

async fn only_frames(dir: &Path) -> bool {
    let Ok(mut files) = tokio::fs::read_dir(dir).await else {
        return false;
    };
    while let Ok(Some(file)) = files.next_entry().await {
        let name = file.file_name();
        let frame = name.to_str().is_some_and(|n| {
            n.strip_prefix('f')
                .and_then(|n| n.strip_suffix(".jpg"))
                .is_some_and(|n| n.len() == 5 && n.bytes().all(|b| b.is_ascii_digit()))
        });
        if !frame {
            return false;
        }
    }
    true
}

// Match the engine's f32 segment selection, including frames exactly on cuts.
fn shot_review(
    doc: &Value,
    size: (u32, u32),
    count: u32,
    duration: f32,
    words: &[(f32, &str)],
) -> Vec<Value> {
    let Some(shots) = doc["shots"].as_array().filter(|s| !s.is_empty()) else {
        return vec![];
    };
    let weights: Vec<_> = shots
        .iter()
        .map(|s| s["weight"].as_f64().unwrap_or(1.) as f32)
        .collect();
    let total = weights.iter().sum::<f32>();
    let late = ferimenty_scene::direction_3d::late_entries(doc);
    let mut frames = vec![vec![]; shots.len()];
    for i in 0..count {
        let mut pos = i as f32 / (count - 1).max(1) as f32 * total;
        for (j, w) in weights.iter().enumerate() {
            if pos < *w || j + 1 == shots.len() {
                frames[j].push(i + 1);
                break;
            }
            pos -= w;
        }
    }
    let mut sum = 0.;
    weights
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let start = sum / total;
            sum += w;
            let end = sum / total;
            let spoken = words
                .iter()
                .filter(|(sec, _)| {
                    // Millisecond tolerance for voice onsets round-tripped through JSON.
                    let t = *sec + 0.0005;
                    t >= start * duration && (i + 1 == shots.len() || t < end * duration)
                })
                .map(|(_, word)| *word)
                .collect::<Vec<_>>()
                .join(" ");
            let nodes:Vec<_>=shots[i]["changes"].as_array().into_iter().flatten().filter_map(|c|c["id"].as_str()).take(12).collect();
            let entry=late.iter().find(|(j,_)|*j==i).map(|(_,hint)|hint);
            json!({"nodes":nodes,"entry_warning":entry,"shot":i+1,"framing":audit::focus_check(doc,&shots[i],start,end,size),"purpose":shots[i]["purpose"],"focus":shots[i]["focus"],"at":start,"seconds":(duration>0.).then_some(start*duration),
            "words":spoken,"frames":frames[i],"sampled":!frames[i].is_empty()})
        })
        .collect()
}

#[test]
fn review_matches_words_and_marks_unsampled_cuts() {
    let doc = json!({"shots":[{"weight":2},{"weight":1},{"weight":5}]});
    let r = shot_review(
        &doc,
        (360, 640),
        3,
        4.,
        &[(0., "una"), (1., "caja"), (1.5, "voló")],
    );
    assert_eq!(r[1]["sampled"], false);
    assert_eq!(r[1]["words"], "caja");
    assert_eq!(r[2]["frames"], json!([2, 3]));
    assert_eq!(
        shot_review(&doc, (360, 640), 9, 0., &[])[1]["frames"],
        json!([3])
    );
}

fn audio_key(beat: &ferimenty_domain::Beat) -> Option<&str> {
    beat.audio.as_ref().map(|a| a.sha256.as_str())
}

async fn capture_preview(
    inner: &Inner,
    id: &ProjectId,
    doc: String,
    size: (u32, u32),
    count: u32,
) -> Result<Vec<Vec<u8>>, FerimentyError> {
    let dir = inner
        .path(id, &format!("work/preview3d/{}", inner.d.ids.new_id()))
        .await?;
    let _turn = inner.gate(tags::CHROMIUM).await?;
    if let Some(root) = dir.parent() {
        remove_old_previews(root).await;
    }
    let request = MotionRequest {
        scene_3d: Some(doc),
        html: String::new(),
        assets_dir: dir.clone(),
        width: size.0,
        height: size.1,
        fps: 30,
        frames: count,
        out_dir: dir.clone(),
    };
    let result = async {
        inner
            .d
            .motion
            .capture_frames(request, &Silent, &CancelToken::new())
            .await?;
        let mut frames = Vec::new();
        for n in 1..=count {
            frames.push(
                tokio::fs::read(dir.join(format!("f{n:05}.jpg")))
                    .await
                    .map_err(|e| FerimentyError::Internal(format!("vista previa 3D: {e}")))?,
            );
        }
        Ok::<_, FerimentyError>(frames)
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&dir).await;
    result
}

pub(crate) async fn preview(
    inner: &Inner,
    id: &ProjectId,
    beat: &BeatId,
    max_px: u32,
) -> Result<MotionPreview, FerimentyError> {
    require_3d(inner, id).await?;
    let p = editable(inner, id, None, true).await?;
    let i = p
        .beats
        .iter()
        .position(|b| &b.id == beat)
        .ok_or_else(|| FerimentyError::NotFound(beat.to_string()))?;
    let mut found = find_scoped(inner, &p, Some(i)).await;
    let (doc, origin) = match found.beats[i].take() {
        Some(Source::Scene(data)) => (voiced_scene(inner, &p, i, &data).await?, "scene"),
        Some(Source::Story) => {
            let (Some(mut script), Some(design)) = (story_script(&p), found.design) else {
                return Err(refuse(
                    "3d_stale",
                    "/scene_id",
                    "La historia 3D ya no corresponde al proyecto.",
                    "Vuelve a entregarla con submit_story_3d.",
                ));
            };
            script["design"] = design;
            let wav = match &p.beats[i].audio {
                Some(a) => Some(inner.path(id, &a.ruta).await?),
                None => None,
            };
            let (doc, _) = shot_document(inner, &p, &script, i, wav.as_deref()).await?;
            (doc, "story")
        }
        None => {
            let reason = found
                .stale
                .iter()
                .find(|(k, _)| k.is_none_or(|k| k == i))
                .map(|(_, r)| r.clone());
            return Err(refuse(
                "3d_no_scene",
                "/scene_id",
                reason.unwrap_or_else(|| "Esta escena no tiene 3D.".into()),
                "Entrégala con submit_story_3d o submit_scene_3d.",
            ));
        }
    };
    let value: Value =
        serde_json::from_str(&doc).map_err(|e| FerimentyError::Internal(e.to_string()))?;
    let plans = audit::plans(inner, &p).await?;
    let plan = &plans[beat.scene_id().to_string()];
    let receipt = value["performance"]
        .is_array()
        .then(|| audit::receipt(&p, i, &value, plan));
    let size = preview_size(p.ajustes.estilo.size(), max_px.clamp(64, 768));
    let count = if receipt.is_some() { 9 } else { 3 };
    let key = sha256_hex(
        json!([
            "3d-jpeg-30-v1",
            id,
            beat,
            size,
            count,
            sha256_hex(doc.as_bytes()),
            inner.d.motion.engine_3d_version(),
            std::env::var("FERIMENTY_3D_AA").ok(),
            audio_key(&p.beats[i]),
            receipt,
        ])
        .to_string()
        .as_bytes(),
    );
    let cached = inner.previews.get(&key);
    let hit = cached.is_some();
    let frames = if let Some(frames) = cached {
        frames
    } else {
        engine_check(inner, &doc, "/scene_id").await?;
        let frames = capture_preview(inner, id, doc, size, count).await?;
        inner.previews.put(key, &frames);
        frames
    };
    let still = receipt.is_some() && frames.windows(2).all(|w| w[0] == w[1]);

    if let Some(token) = &receipt {
        inner
            .d
            .artifacts
            .put_bytes(id, &format!("assets/3d/{beat}.preview"), token.as_bytes())
            .await?;
    }
    let audio = p.beats[i].audio.as_ref();
    let duration = audio.map_or(0., |a| a.duracion_real_seg);
    let words: Vec<_> = audio
        .into_iter()
        .flat_map(|a| &a.palabras)
        .map(|w| (w.inicio_seg, w.texto.as_str()))
        .collect();
    let mut report = json!({
            "scene_id": beat.scene_id(),
            "staging":audit::measure(&value,plan).unwrap_or_else(|e|json!({"warning":e})),"visibility_hints":audit::visibility(&value,size),"source": origin,"review_token":receipt,"motion_plan":plan,"narration":p.beats[i].texto_narracion,
            "shot_review": shot_review(&value, size, count, duration, &words),
            "times": (0..count).map(|k|k as f32/(count-1) as f32).collect::<Vec<_>>(),
            "size": size, "preview_cache_hit": hit,
            "note": "Secuencia real del motor 3D, sin subtítulos ni audio. No consume el cupo 3D.",
    });
    if still {
        report["warnings"] = json!([
            "Todos los cuadros son iguales: si no es a propósito, revisa visibilidad, amplitud y cámara."
        ]);
    }
    Ok(MotionPreview { frames, report })
}

pub(crate) async fn scenes(
    inner: &Inner,
    id: &ProjectId,
) -> Result<BTreeMap<String, Value>, FerimentyError> {
    let p = inner.load(id).await?;
    let found = find(inner, &p).await;
    let plans = audit::plans(inner, &p).await.unwrap_or_default();
    let mut out = BTreeMap::new();
    for (i, beat) in p.beats.iter().enumerate() {
        let stale = found.stale.iter().any(|(k, _)| *k == Some(i))
            || (found.beats[i].is_none() && found.stale.iter().any(|(k, _)| k.is_none()));
        let source = match &found.beats[i] {
            Some(Source::Scene(_)) => "scene",
            Some(Source::Story) => "story",
            None if stale => "stale",
            None => continue,
        };
        let mut info = json!({"source":source,"stale":stale});
        if let Some(revision) = found.revisions.get(&i) {
            info["revision"] = json!(revision);
        }
        if let Some(Source::Scene(data)) = &found.beats[i]
            && let Ok(mut doc) = serde_json::from_str::<Value>(data)
            && doc["performance"].is_array()
        {
            let plan = &plans[beat.id.scene_id()];
            info["staging"] = audit::measure(&doc, plan).unwrap_or_else(|e| json!({"warning":e}));
            let mut hints = audit::composition(
                &doc,
                plan,
                p.ajustes.estilo.size(),
                p.ajustes.incluir_subtitulos,
            );
            hints.extend(
                ferimenty_scene::direction_3d::late_entries(&doc)
                    .into_iter()
                    .map(|(_, s)| s),
            );
            if !hints.is_empty() {
                info["direction_hints"] = json!(hints);
            }
            let advice = audit::problems(&doc, plan, audit::blocks(&p));
            if !advice.is_empty() {
                info["motion_warning"] = json!(advice.join(" "));
            }
            // A missing receipt cannot be current. Avoid opening audio in that case.
            let current = (found.reviewed.contains_key(&i) || found.inherited.contains_key(&i))
                && !stale
                && attach_voice(inner, &p, i, &mut doc).await.is_ok()
                && found.approved(&p, i, data, &doc, plan);
            info["review_current"] = json!(current);
        }
        out.insert(beat.id.scene_id(), info);
    }
    Ok(out)
}

/// Escenas cuyo 3D vigente sustituye a lo que diga su escena 2D.
pub(crate) async fn covered(inner: &Inner, p: &Project) -> std::collections::BTreeSet<String> {
    if p.ajustes.animacion != Some(ferimenty_domain::Animation::ThreeD) {
        return Default::default();
    }
    beats_with_documents(inner, p)
        .await
        .into_iter()
        .map(|i| p.beats[i].id.to_string())
        .collect()
}

/// Resolve unique spoken words before compiling. Repeated words need explicit numeric timing.
fn word_cues(doc: &mut Value, beat: &ferimenty_domain::Beat) -> Result<(), String> {
    for group in ["actions", "cuts"] {
        let Some(actions) = doc
            .get_mut("direct")
            .and_then(|d| d.get_mut(group))
            .and_then(Value::as_array_mut)
        else {
            continue;
        };
        let normalize = |s: &str| {
            s.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        };
        for a in actions {
            for key in ["from", "until", "grip", "at"] {
                let Some(word) = a[key].as_str().map(normalize) else {
                    continue;
                };
                let audio = beat
                    .audio
                    .as_ref()
                    .filter(|a| a.duracion_real_seg > 0.)
                    .ok_or("Falta la voz para sincronizar acciones")?;
                let mut found = audio
                    .palabras
                    .iter()
                    .filter(|w| normalize(&w.texto) == word);
                let w = found
                    .next()
                    .ok_or_else(|| format!("No se encontró «{word}» en la voz de {}", beat.id))?;
                if word.is_empty() || found.next().is_some() {
                    return Err(format!(
                        "Palabra ambigua «{word}». Indica tiempo numérico para {key}"
                    ));
                }
                let time = if key == "until" {
                    w.fin_seg
                } else {
                    w.inicio_seg
                };
                a[key] = json!((time / audio.duracion_real_seg).clamp(0., 1.));
            }
        }
    }
    Ok(())
}
