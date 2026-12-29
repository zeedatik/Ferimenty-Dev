//! Un proyecto 3D no pide ni genera respaldo 2D: lo que falta para ensamblar se dice junto, con la llamada
//! que lo resuelve, y la imagen del editor sale del propio 3D.

use super::*;
use crate::edit_svc::scenes_ready;
use ferimenty_domain::logic::hash::audio_is_stale;
use ferimenty_domain::logic::state::rank;
use ferimenty_domain::{Animation, EventKind, PipelineState, ValidationIssue};

/// Proyecto que eligió 3D y no depende del diseño automático local (opción de desarrollo).
pub(crate) fn applies(inner: &Inner, p: &Project) -> bool {
    p.ajustes.animacion == Some(Animation::ThreeD)
        && !(inner.d.motion.auto_3d() && p.personajes.len() == 2 && p.beats.len() <= 128)
}

fn list(ids: &[String]) -> String {
    ids.join(", ")
}

fn quoted(ids: &[String]) -> String {
    let items: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    format!("[{}]", items.join(","))
}

fn submit_call(p: &Project, ids: &[String]) -> String {
    format!(
        "submit_scene_3d(project_id=\"{}\", scenes=[{{\"scene_id\":\"{}\",\"document\":{{...}}}}, ...]) para {}",
        p.id,
        ids[0],
        list(ids)
    )
}

#[derive(Default)]
struct Gaps {
    /// Sin ningún documento 3D en el proyecto.
    none: bool,
    missing: Vec<String>,
    stale: Vec<String>,
    stale_reasons: Vec<String>,
    audio: Vec<String>,
    unsupported: Vec<String>,
    unreviewed: Vec<String>,
    unseen: Vec<(String, String)>,
    with_cast: usize,
}

async fn gaps(inner: &Inner, p: &Project) -> Result<Gaps, FerimentyError> {
    let found = find(inner, p).await;
    let plans = audit::plans(inner, p).await?;
    let tts = inner.d.tts.version();
    let mut out = Gaps {
        none: found.beats.iter().all(Option::is_none),
        ..Default::default()
    };
    let pace = p.ajustes.video_pace();
    for (i, beat) in p.beats.iter().enumerate() {
        let id = beat.id.scene_id().to_string();
        if beat.audio.is_none() || audio_is_stale(beat, &p.ajustes, &tts) {
            out.audio.push(id.clone());
        }
        let long = beat
            .audio
            .as_ref()
            .is_some_and(|a| a.duracion_real_seg / pace > MAX_SHOT_SEG);
        let hand = poster::hand_current(p, i);
        let Some(source) = &found.beats[i] else {
            if !hand {
                match found.stale.iter().find(|(k, _)| k.is_none_or(|k| k == i)) {
                    Some((_, reason)) => {
                        out.stale.push(id);
                        if !out.stale_reasons.contains(reason) {
                            out.stale_reasons.push(reason.clone());
                        }
                    }
                    None => out.missing.push(id),
                }
            }
            continue;
        };
        if (beat.active_split().is_some() || long) && !hand {
            out.unsupported.push(id);
            continue;
        }
        let Source::Scene(data) = source else {
            continue;
        };
        let Ok(mut value) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if !value["performance"].is_array() {
            continue;
        }
        let plan = &plans[&id];
        attach_voice(inner, p, i, &mut value).await?;
        out.with_cast += usize::from(audit::has_cast(&value));
        if let Some(problem) = audit::unseen_cast(p, &value) {
            out.unseen.push((id.clone(), problem));
        }
        if !found.approved(p, i, data, &value, plan) {
            out.unreviewed.push(id);
        }
    }
    Ok(out)
}

/// Todo lo que impide ensamblar en 3D, junto. Vacío = listo.
pub(crate) async fn readiness(
    inner: &Inner,
    p: &Project,
) -> Result<Vec<ValidationIssue>, FerimentyError> {
    let g = gaps(inner, p).await?;
    let mut out = Vec::new();
    let pid = &p.id;
    if g.none {
        let ids: Vec<String> = p.beats.iter().map(|b| b.id.scene_id().to_string()).collect();
        let why: String = g.stale_reasons.iter().map(|r| format!(" {r}.")).collect();
        out.push(issue(
            "3d_scenes_missing",
            "/ajustes/animacion",
            format!(
                "El proyecto está en Animado 3D y no tiene escenas 3D entregadas ({}): no se ensambla en 2D sin tu permiso.{why}",
                list(&ids)
            ),
            Some(&format!(
                "Entrégalas con {} (o submit_story_3d). Para salir en 2D cambia el proyecto a 2D en sus ajustes.",
                submit_call(p, &ids)
            )),
        ));
    } else if !g.missing.is_empty() {
        out.push(issue(
            "3d_scenes_missing",
            "/beats",
            format!("Faltan las escenas 3D de {}.", list(&g.missing)),
            Some(&submit_call(p, &g.missing)),
        ));
    }
    if !g.none && !g.stale.is_empty() {
        out.push(issue(
            "3d_stale",
            "/beats",
            format!(
                "Escenas 3D desfasadas: {}. {}",
                list(&g.stale),
                g.stale_reasons.join(". ")
            ),
            Some(&submit_call(p, &g.stale)),
        ));
    }
    if !g.audio.is_empty() {
        out.push(issue(
            "missing_audio",
            "/beats",
            format!("Falta audio vigente en {}.", list(&g.audio)),
            Some(&format!("generate_voice(project_id=\"{pid}\") y espera con get_job(job_id, wait_seconds=50)")),
        ));
    }
    if !g.unsupported.is_empty() {
        out.push(issue(
            "3d_unsupported",
            "/beats",
            format!(
                "{} tienen corte interno o duran más de 30 s y no admiten 3D.",
                list(&g.unsupported)
            ),
            Some(&format!(
                "Divide la narración con define_beats (project_id=\"{pid}\") o quita el corte interno; el 3D no lleva respaldo 2D."
            )),
        ));
    }
    // El reparto no aparece nunca en ninguna de las escenas que lo tienen.
    if !g.unseen.is_empty() && g.unseen.len() == g.with_cast {
        let detail: Vec<String> = g.unseen.iter().map(|(s, m)| format!("{s}: {m}")).collect();
        let ids: Vec<String> = g.unseen.iter().map(|(s, _)| s.clone()).collect();
        out.push(issue(
            "3d_cast_unseen",
            "/beats",
            detail.join(" | "),
            Some(&format!(
                "Encuadra al reparto (direct.camera.to.fit) con {}.",
                submit_call(p, &ids)
            )),
        ));
    }
    if !g.unreviewed.is_empty() {
        out.push(issue(
            "3d_preview_required",
            "/beats",
            format!("Falta aprobar la vista vigente de {}.", list(&g.unreviewed)),
            Some(&format!(
                "preview_scene_3d(project_id=\"{pid}\", scene_ids={}) (hasta 12 por llamada), mira cada hoja y luego approve_scenes_3d(project_id=\"{pid}\", approvals=[{{\"scene_id\":\"{}\",\"review_token\":\"<review_token de su vista>\"}}, ...])",
                quoted(&g.unreviewed[..g.unreviewed.len().min(12)]),
                g.unreviewed[0]
            )),
        ));
    }
    Ok(out)
}

/// Escenas sin 3D vigente ni imagen 2D propia: lo que `run_stage scenes` tiene que reclamar.
pub(crate) async fn require_scenes(inner: &Inner, p: &Project) -> Result<(), FerimentyError> {
    require_3d(inner, &p.id).await?;
    let found = find(inner, p).await;
    let ids: Vec<String> = (0..p.beats.len())
        .filter(|i| found.beats[*i].is_none() && !poster::hand_current(p, *i))
        .map(|i| p.beats[i].id.scene_id().to_string())
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    Err(refuse(
        "3d_scenes_missing",
        "/beats",
        format!(
            "Proyecto 3D: no se dibuja respaldo 2D. Faltan las escenas 3D de {}.",
            list(&ids)
        ),
        &submit_call(p, &ids),
    ))
}

pub(crate) async fn require_ready(inner: &Inner, p: &Project) -> Result<(), FerimentyError> {
    require_3d(inner, &p.id).await?;
    let issues = readiness(inner, p).await?;
    if issues.is_empty() {
        Ok(())
    } else {
        Err(validation(issues))
    }
}

/// Ensamblar en 2D un proyecto 3D sí necesita escenas 2D propias.
pub(crate) fn require_flat(p: &Project) -> Result<(), FerimentyError> {
    let ids: Vec<String> = (0..p.beats.len())
        .filter(|i| !poster::hand_current(p, *i))
        .map(|i| p.beats[i].id.scene_id().to_string())
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    Err(refuse(
        "3d_flat_needs_2d",
        "/use_3d",
        format!(
            "use_3d=false ensambla en 2D y este proyecto es 3D: faltan las escenas 2D de {} (la imagen tomada del 3D no cuenta).",
            list(&ids)
        ),
        "Omite use_3d para ensamblar en 3D. Si la persona quiere 2D, entrega cada escena con submit_scene_spec level=full o cambia el proyecto a 2D en sus ajustes y ejecuta run_stage stage=scenes.",
    ))
}

/// Pasa a imágenes listas si cada escena ya tiene la suya. Devuelve el estado anterior si cambió.
pub(super) fn advance(p: &mut Project) -> Option<PipelineState> {
    if p.estado == PipelineState::AudioListo
        && p.beats.iter().all(|b| b.audio.is_some())
        && scenes_ready(p)
    {
        p.estado = PipelineState::ImagenesListas;
        return Some(PipelineState::AudioListo);
    }
    None
}

pub(super) async fn announce(inner: &Inner, p: &Project, from: Option<PipelineState>) {
    if let Some(from) = from {
        inner
            .bus
            .emit(&p.id, None, EventKind::StateChanged { from, to: p.estado })
            .await;
    }
}

/// Antes de ensamblar: crea las imágenes de editor que falten y avanza el estado. Devuelve cuántas creó.
pub(crate) async fn materialize(inner: &Inner, p: &mut Project) -> Result<usize, FerimentyError> {
    if !applies(inner, p) || rank(p.estado) < rank(PipelineState::AudioListo) {
        return Ok(0);
    }
    let found = find(inner, p).await;
    let script = found.design.as_ref().and_then(|design| {
        let mut script = story_script(p)?;
        script["design"] = design.clone();
        Some(script)
    });
    let mut made = 0;
    for (i, source) in found.beats.iter().enumerate() {
        if poster::hand_current(p, i) || poster::current(p, i) || p.beats[i].active_split().is_some() {
            continue;
        }
        let doc = match source {
            Some(Source::Scene(data)) => voiced_scene(inner, p, i, data).await?,
            Some(Source::Story) => {
                let (Some(script), Some(audio)) = (&script, &p.beats[i].audio) else {
                    continue;
                };
                let wav = inner.path(&p.id, &audio.ruta).await?;
                shot_document(inner, p, script, i, Some(&wav)).await?.0
            }
            None => continue,
        };
        // Un documento que el motor rechaza no tiene imagen: el ensamblado lo dirá.
        if inner.d.motion.check_scene_3d(&doc).await.is_err() {
            continue;
        }
        poster::save(inner, p, i, &doc).await?;
        made += 1;
    }
    let from = advance(p);
    if made > 0 || from.is_some() {
        inner.save(p).await?;
        announce(inner, p, from).await;
    }
    Ok(made)
}
