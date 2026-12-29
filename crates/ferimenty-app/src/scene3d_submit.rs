//! Entrega de escenas 3D (una o en lote) y aprobación por token de vista previa.

use super::gate::{advance, announce};
use super::*;
use ferimenty_domain::ValidationIssue;

/// Qué enviar para aprobar, con los datos de la escena.
fn approval_hint(id: &ProjectId, beat: &BeatId) -> String {
    format!(
        "Envía approve_scenes_3d(project_id=\"{id}\", approvals=[{{\"scene_id\":\"{}\",\"review_token\":\"<review_token que devolvió preview_scene_3d>\"}}]). No hace falta reenviar el documento.",
        beat.scene_id()
    )
}

struct Prepared {
    authored: String,
    revision: String,
    i: usize,
    /// Documento compilado, sin `reviewed`.
    data: String,
    /// Only retain a second document when the editor needs an articulated poster.
    voiced: Option<String>,
    reviewed: Option<String>,
    performance: bool,
    /// Modelos y escenarios propios que cita, con su huella.
    library: serde_json::Map<String, Value>,
    /// Avisos sobre ritmo, saltos, puesta en escena y plan: no impiden entregar.
    lint: Vec<String>,
}

/// `direct` encuadra y mide con la proporción y la duración reales del proyecto si el autor no las dio.
pub(super) fn fill_direct(document: &mut Value, p: &Project, seconds: Option<f64>) {
    let Some(direct) = document.get_mut("direct").and_then(Value::as_object_mut) else {
        return;
    };
    let ratio = p.ajustes.estilo.aspecto.ratio();
    if ["9:16", "16:9", "1:1"].contains(&ratio) {
        direct.entry("aspect").or_insert_with(|| json!(ratio));
    }
    if let Some(seconds) = seconds {
        direct.entry("seconds").or_insert_with(|| json!(seconds));
    }
}

fn errors_of(e: FerimentyError) -> Result<Vec<ValidationIssue>, FerimentyError> {
    match e {
        FerimentyError::Validation(r) => Ok(r.errors),
        other => Err(other),
    }
}

fn one(code: &str, path: &str, message: impl Into<String>, hint: &str) -> ValidationIssue {
    issue(code, path, message, Some(hint))
}

/// Compila y valida un documento reuniendo todos sus errores. `batch` son las escenas ya aceptadas de la
/// misma entrega, para `reuse`.
async fn prepare(
    inner: &Inner,
    p: &Project,
    plans: &Value,
    i: usize,
    mut document: Value,
    batch: &[Prepared],
    library: &ferimenty_scene::models_3d::Library,
) -> Result<Result<Prepared, Vec<ValidationIssue>>, FerimentyError> {
    let beat = &p.beats[i];
    let mut errors = Vec::new();
    let hint = approval_hint(&p.id, &beat.id);
    if document.get("patch").is_some() || document.get("base_revision").is_some() {
        if batch.iter().any(|s| s.i == i) {
            return Ok(Err(vec![one(
                "3d_patch",
                "/document",
                "Escena duplicada en el lote.",
                "Agrupa sus cambios en un solo patch.",
            )]));
        }
        document = match patch::resolve(inner, p, i, &document).await {
            Ok(doc) => doc,
            Err(reason) => {
                return Ok(Err(vec![one(
                    "3d_patch",
                    "/document/patch",
                    reason,
                    "Usa la revisión vigente de list_scenes y rutas del documento original.",
                )]));
            }
        };
    }
    if let Some(map) = document.as_object_mut() {
        let token = map.remove("review_token").is_some();
        if token || map.get("reviewed").is_some_and(|v| !v.is_string()) {
            map.remove("reviewed");
            errors.push(one(
                "3d_review_format",
                "/document/reviewed",
                "Ni reviewed=true ni review_token dentro del documento aprueban una escena.",
                &hint,
            ));
        }
    }
    let direction = |e: String| {
        one(
            "3d_direction",
            "/document/direct",
            e,
            "Revisa reuse, las pistas, los tiempos y el pivote.",
        )
    };
    // Lo que escribe el autor tiene un tope menor que el documento ya expandido.
    // Keep approvals separate so a patch can never inherit or supply one.
    let reviewed = document
        .as_object_mut()
        .and_then(|d| d.remove("reviewed"))
        .and_then(|v| v.as_str().map(str::to_owned));
    let authored = document.to_string();
    if authored.len() > MAX_AUTHORED {
        errors.push(one(
            "3d_too_large",
            "/document",
            "El documento supera 256 KiB.",
            "Define los personajes y escenarios con design_3d y cítalos por nombre.",
        ));
        return Ok(Err(errors));
    }
    let mut refs = design::references(&document, library);
    if let Some(base) = document.get("reuse") {
        let source = match p.beats[..i]
            .iter()
            .position(|b| Some(b.id.scene_id().to_string().as_str()) == base.as_str())
        {
            None => Err("reuse requiere una escena anterior del proyecto".to_string()),
            Some(j) => match batch.iter().rev().find(|s| s.i == j) {
                Some(scene) => {
                    refs.extend(scene.library.clone());
                    Ok(std::borrow::Cow::Borrowed(scene.data.as_str()))
                }
                None => match find_scoped(inner, p, Some(j)).await.beats[j].take() {
                    Some(Source::Scene(data)) => {
                        let saved = read_capped(inner, &p.id, &source_path(&p.beats[j].id)).await;
                        if let Some(Ok(saved)) = saved
                            && let Ok(saved) = serde_json::from_str::<Value>(&saved)
                            && let Some(map) = saved["library"].as_object()
                        {
                            refs.extend(map.clone());
                        }
                        Ok(std::borrow::Cow::Owned(data))
                    }
                    _ => Err("Falta la escena v2 de origen".to_string()),
                },
            },
        };
        let inherited = source.and_then(|data| {
            let previous: Value = serde_json::from_str(&data).map_err(|e| e.to_string())?;
            ferimenty_scene::direction_3d::inherit(&mut document, &previous)
        });
        if let Err(e) = inherited {
            errors.push(direction(e));
            return Ok(Err(errors));
        }
    }
    if let Err(e) = ferimenty_scene::models_3d::expand_with(&mut document, library) {
        errors.push(one(
            "3d_invalid",
            "/document/performance",
            e,
            "Define el modelo o el escenario con design_3d (o usa classic) y cítalo por su nombre.",
        ));
        return Ok(Err(errors));
    }
    let seconds = beat
        .audio
        .as_ref()
        .map(|a| f64::from(a.duracion_real_seg / p.ajustes.video_pace()))
        .filter(|s| *s > 0.);
    // Después de expandir: `direct` puede haberlo puesto la biblioteca.
    fill_direct(&mut document, p, seconds);
    let compiled = word_cues(&mut document, beat)
        .and_then(|()| ferimenty_scene::direction_3d::compile(&mut document));
    if let Err(e) = compiled {
        errors.push(direction(e));
        return Ok(Err(errors));
    }
    let plan = &plans[beat.id.scene_id().to_string()];
    let data = document.to_string();
    let voiced = match attach_voice(inner, p, i, &mut document).await {
        Ok(rendered) => rendered,
        Err(e) => {
            errors.extend(errors_of(e)?);
            return Ok(Err(errors));
        }
    };
    let rendered = voiced.as_deref().unwrap_or(&data);
    if let Some(token) = &reviewed {
        let value =
            serde_json::from_str(rendered).map_err(|e| FerimentyError::Internal(e.to_string()))?;
        let expected = audit::receipt(p, i, &value, plan);
        if token != &expected || last_preview(inner, &p.id, &beat.id).await != Some(expected) {
            errors.push(one(
                "3d_review_stale",
                "/document/reviewed",
                "La vista no corresponde al documento.",
                &format!(
                    "Repite preview_scene_3d, revisa los cambios y {}",
                    approval_hint(&p.id, &beat.id)
                ),
            ));
        }
    }
    if data.len() > MAX_SCENE {
        errors.push(one(
            "3d_too_large",
            "/document",
            "El documento supera 2 MiB.",
            "Reduce nodos, mallas o tomas.",
        ));
    }
    if !matches!(document["v"].as_u64(), Some(1 | 2)) {
        errors.push(one(
            "3d_invalid",
            "/document/v",
            "submit_scene_3d admite documentos v=2 (historia articulada) o v=1.",
            "Para el guion de dos personajes (v3) usa submit_story_3d.",
        ));
    }
    if beat.active_split().is_some() {
        errors.push(one(
            "3d_split",
            "/scene_id",
            "Una escena con corte interno no admite 3D.",
            "Quita el corte interno de la escena.",
        ));
    }
    if data.len() <= MAX_SCENE
        && let Err(e) = engine_check(inner, rendered, "/document").await
    {
        errors.extend(errors_of(e)?);
    }
    let mut lint = seconds.map_or_else(Vec::new, |seconds| {
        ferimenty_scene::direction_3d::lint(&document, seconds, 30.)
    });
    lint.extend(audit::problems(&document, plan, audit::blocks(p)));
    // Un plano de detalle con el reparto fuera de cuadro es legítimo: se avisa.
    lint.extend(audit::unseen_cast(p, &document));
    lint.extend(audit::composition(
        &document,
        plan,
        p.ajustes.estilo.size(),
        p.ajustes.incluir_subtitulos,
    ));
    let lint = lint
        .into_iter()
        .map(|w| format!("{}: {w}", beat.id.scene_id()))
        .collect();
    Ok(if errors.is_empty() {
        Ok(Prepared {
            revision: patch::revision(p, i, &authored, &data),
            authored,
            i,
            performance: document["performance"].is_array(),
            data,
            voiced: if reviewed.is_some() { voiced } else { None },
            reviewed,
            lint,
            library: refs,
        })
    } else {
        Err(errors)
    })
}

async fn last_preview(inner: &Inner, id: &ProjectId, beat: &BeatId) -> Option<String> {
    read_capped(inner, id, &format!("assets/3d/{beat}.preview"))
        .await
        .and_then(Result::ok)
}

/// Guarda las escenas aceptadas con una sola escritura del proyecto.
async fn store(
    inner: &std::sync::Arc<Inner>,
    p: &mut Project,
    ready: &[Prepared],
) -> Result<Vec<String>, FerimentyError> {
    let mut warnings = Vec::new();
    // Lo que no requiere revisión (o ya la trae) tiene desde ahora su imagen de editor.
    for scene in ready {
        if scene.reviewed.is_some() || !scene.performance {
            // Si no se puede ahora (turno ocupado, motor), la entrega vale y se crea al ensamblar.
            let rendered = scene.voiced.as_deref().unwrap_or(&scene.data);
            if let Err(e) = poster::save(inner, p, scene.i, rendered).await {
                warnings.push(format!(
                    "La imagen de editor de {} se creará al ensamblar ({e}).",
                    p.beats[scene.i].id.scene_id()
                ));
            }
        }
    }
    let from = advance(p);
    inner.save(p).await?;
    for scene in ready {
        let beat = &p.beats[scene.i];
        inner
            .d
            .artifacts
            .put_bytes(&p.id, &patch::path(&beat.id), scene.authored.as_bytes())
            .await?;
        let text = sha256_hex(beat.texto_narracion.as_bytes());
        inner
            .d
            .artifacts
            .put_bytes(
                &p.id,
                &source_path(&beat.id),
                json!({"revision": scene.revision, "text_sha256": text, "reviewed": scene.reviewed, "library": scene.library})
                    .to_string()
                    .as_bytes(),
            )
            .await?;
        inner
            .d
            .artifacts
            .put_bytes(&p.id, &scene_path(&beat.id), scene.data.as_bytes())
            .await?;
    }
    announce(inner, p, from).await;
    progressive::enqueue(
        inner,
        p,
        ready.iter().filter(|s| s.reviewed.is_some()).map(|s| s.i),
    );
    Ok(warnings)
}

fn index(p: &Project, beat: &BeatId) -> Result<usize, FerimentyError> {
    p.beats
        .iter()
        .position(|b| &b.id == beat)
        .ok_or_else(|| FerimentyError::NotFound(beat.to_string()))
}

pub(crate) async fn submit_scene(
    inner: &std::sync::Arc<Inner>,
    id: &ProjectId,
    beat: &BeatId,
    document: Option<Value>,
    expected: Option<u64>,
    dry_run: bool,
) -> Result<Value, FerimentyError> {
    let quota = match &document {
        Some(_) => require_3d(inner, id).await?,
        None => quota_status(inner, Some(id)).await,
    };
    let mut p = editable(inner, id, expected, document.is_some()).await?;
    let i = index(&p, beat)?;
    let Some(document) = document else {
        if !dry_run {
            inner.save(&mut p).await?;
            inner.d.artifacts.remove_file(id, &scene_path(beat)).await?;
            if inner.d.artifacts.exists(id, &patch::path(beat)).await {
                inner
                    .d
                    .artifacts
                    .remove_file(id, &patch::path(beat))
                    .await?;
            }
            inner
                .d
                .artifacts
                .remove_file(id, &source_path(beat))
                .await?;
        }
        let mut warnings = Vec::new();
        if find(inner, &p).await.design.is_some() {
            warnings.push(
                "La historia 3D del proyecto sigue cubriendo esta escena (submit_story_3d remove=true la quita).".into(),
            );
        }
        let scenes = vec![beat.scene_id()];
        return Ok(delivered(inner, &p, scenes, warnings, quota, dry_run).await);
    };
    let plans = audit::plans(inner, &p).await?;
    let library = design::library(inner, &p.id).await;
    let ready = prepare(inner, &p, &plans, i, document, &[], &library)
        .await?
        .map_err(validation)?;
    let revision = ready.revision.clone();
    let review_needed = ready.performance && ready.reviewed.is_none();
    let mut stored = Vec::new();
    let lint = ready.lint.clone();
    if !dry_run {
        stored = store(inner, &mut p, &[ready]).await?;
    }
    let mut warnings = delivery_warnings(&p, &[i], &quota);
    warnings.extend(lint);
    warnings.extend(stored);
    let scenes = vec![beat.scene_id()];
    let mut report = delivered(inner, &p, scenes, warnings, quota, dry_run).await;
    if !dry_run {
        report["revision"] = json!(revision);
    }
    if review_needed {
        report["review_required"] = json!(true);
    }
    Ok(report)
}

/// Varias escenas en una llamada: cada una con su resultado; las correctas se guardan.
pub(crate) async fn submit_scenes(
    inner: &std::sync::Arc<Inner>,
    id: &ProjectId,
    scenes: Vec<(BeatId, Value)>,
    expected: Option<u64>,
    dry_run: bool,
) -> Result<Value, FerimentyError> {
    let quota = require_3d(inner, id).await?;
    let mut p = editable(inner, id, expected, true).await?;
    let plans = audit::plans(inner, &p).await?;
    let library = design::library(inner, &p.id).await;
    let (mut ready, mut results) = (Vec::new(), Vec::new());
    for (beat, document) in scenes {
        let outcome = match index(&p, &beat) {
            Ok(i) => prepare(inner, &p, &plans, i, document, &ready, &library).await?,
            Err(_) => Err(vec![one(
                "not_found",
                "/scene_id",
                format!("No existe la escena {}", beat.scene_id()),
                "Usa los scene_id de list_scenes.",
            )]),
        };
        match outcome {
            Ok(scene) => {
                results.push(json!({
                    "scene_id": beat.scene_id(), "ok": true,
                    "review_required": scene.performance && scene.reviewed.is_none(),
                    "warnings": ([delivery_warnings(&p, &[scene.i], &quota), scene.lint.clone()].concat()),
                }));
                if !dry_run {
                    results.last_mut().unwrap()["revision"] = json!(scene.revision);
                }
                ready.push(scene);
            }
            Err(errors) => {
                results.push(json!({"scene_id": beat.scene_id(), "ok": false, "errors": errors}))
            }
        }
    }
    let saved: Vec<String> = ready.iter().map(|s| p.beats[s.i].id.scene_id()).collect();
    let mut warnings = Vec::new();
    if !dry_run && !ready.is_empty() {
        warnings = store(inner, &mut p, &ready).await?;
    }
    let batch: BTreeMap<_, _> = ready.into_iter().map(|s| (s.i, s.data)).collect();
    let docs: Vec<_> = batch.into_values().map(Some).collect();
    warnings.extend(audit::repeated(&docs));
    let failed = results.len() - saved.len();
    let ok = failed == 0;
    let mut report = delivered(inner, &p, saved, warnings, quota, dry_run).await;
    report["ok"] = json!(ok);
    report["failed"] = json!(failed);
    report["results"] = json!(results);
    Ok(report)
}

/// Aprueba vistas ya pedidas sin reenviar documentos.
pub(crate) async fn approve(
    inner: &std::sync::Arc<Inner>,
    id: &ProjectId,
    approvals: Vec<(BeatId, String)>,
) -> Result<Value, FerimentyError> {
    require_3d(inner, id).await?;
    let mut p = editable(inner, id, None, true).await?;
    let plans = audit::plans(inner, &p).await?;
    let found = find(inner, &p).await;
    let mut done: Vec<(usize, String)> = Vec::new();
    let mut results = Vec::new();
    for (beat, token) in approvals {
        let scene = beat.scene_id().to_string();
        let preview_call =
            format!("preview_scene_3d(project_id=\"{id}\", scene_ids=[\"{scene}\"])");
        let outcome: Result<Option<String>, ValidationIssue> = async {
            let i = index(&p, &beat).map_err(|_| {
                one("not_found", "/scene_id", format!("No existe la escena {scene}"), "Usa los scene_id de list_scenes.")
            })?;
            let data = match &found.beats[i] {
                Some(Source::Scene(data)) => data,
                Some(Source::Story) => return Ok(None),
                None => {
                    let reason = found.stale.iter().find(|(k, _)| k.is_none_or(|k| k == i));
                    return Err(one(
                        "3d_no_scene",
                        "/scene_id",
                        reason.map_or_else(|| "Esta escena no tiene 3D.".to_string(), |(_, r)| r.clone()),
                        "Entrégala con submit_scene_3d.",
                    ));
                }
            };
            let rendered = voiced_scene(inner, &p, i, data).await.map_err(|e| {
                one("3d_invalid", "/scene_id", e.to_string(), "Vuelve a entregar la escena.")
            })?;
            let value: Value = serde_json::from_str(&rendered)
                .map_err(|e| one("3d_invalid", "/scene_id", e.to_string(), "Vuelve a entregar la escena."))?;
            if !value["performance"].is_array() {
                return Ok(None);
            }
            let expected = audit::receipt(&p, i, &value, &plans[&scene]);
            let last = last_preview(inner, id, &beat).await;
            if last.is_none() {
                return Err(one("3d_preview_required", "/review_token", "No has pedido la vista previa de esta escena.", &preview_call));
            }
            if token != expected || last.as_deref() != Some(expected.as_str()) {
                return Err(one(
                    "3d_review_stale",
                    "/review_token",
                    "El token no corresponde a la vista vigente: el documento, la narración o el plan cambiaron, o el token es de otra escena.",
                    &format!("Pide {preview_call}, revisa la hoja y envía el review_token nuevo."),
                ));
            }
            // La aprobación vale aunque la imagen no se pueda crear ahora: se crea al ensamblar.
            let _ = poster::save(inner, &mut p, i, &rendered).await;
            done.push((i, token.clone()));
            Ok(None)
        }
        .await;
        results.push(match outcome {
            Ok(_) => json!({"scene_id": scene, "ok": true}),
            Err(error) => json!({"scene_id": scene, "ok": false, "errors": [error]}),
        });
    }
    let from = advance(&mut p);
    if !done.is_empty() {
        inner.save(&mut p).await?;
        for (i, token) in &done {
            let beat = &p.beats[*i];
            let text = sha256_hex(beat.texto_narracion.as_bytes());
            let mut source = read_capped(inner, id, &source_path(&beat.id))
                .await
                .and_then(Result::ok)
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .filter(Value::is_object)
                .unwrap_or_else(|| json!({}));
            source["text_sha256"] = json!(text);
            source["reviewed"] = json!(token);
            inner
                .d
                .artifacts
                .put_bytes(id, &source_path(&beat.id), source.to_string().as_bytes())
                .await?;
        }
        announce(inner, &p, from).await;
    }
    let ok = results.iter().all(|r| r["ok"] == true);
    let pending = gate::readiness(inner, &p).await?;
    let queued = progressive::enqueue(inner, &p, done.iter().map(|(i,_)| *i));
    Ok(json!({
        "background_queued": queued,
        "ok": ok,
        "results": results,
        "version": p.version,
        "state": p.estado,
        "ready_to_assemble": pending.is_empty(),
        "pending": pending,
    }))
}
