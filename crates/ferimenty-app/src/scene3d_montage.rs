//! Tramos 3D de un montaje propio: la escena aprobada de un beat o un documento suelto, con la duración y la voz
//! que diga la línea de tiempo.
use super::*;
use ferimenty_domain::AlignedWord;

/// La voz que suena durante un tramo, con tiempos contados desde su inicio.
pub(crate) struct SegmentVoice<'a> {
    pub seconds: f32,
    pub wav: &'a [u8],
    pub words: &'a [AlignedWord],
}

/// El documento 3D vigente de la escena `i` y si está aprobado. `None` = escena sin 3D propio.
pub(crate) async fn scene_document(
    inner: &Inner,
    p: &Project,
    i: usize,
) -> Result<Option<(String, bool)>, FerimentyError> {
    let mut found = find_scoped(inner, p, Some(i)).await;
    let data = match found.beats[i].take() {
        Some(Source::Scene(data)) => data,
        Some(Source::Story) => {
            let (Some(mut script), Some(design)) = (story_script(p), &found.design) else {
                return Ok(None);
            };
            script["design"] = design.clone();
            return Ok(Some((shot_document(inner, p, &script, i, None).await?.0, true)));
        }
        None => return Ok(None),
    };
    let mut voiced: Value =
        serde_json::from_str(&data).map_err(|e| FerimentyError::Internal(e.to_string()))?;
    if !voiced["performance"].is_array() {
        return Ok(Some((data, true)));
    }
    let plans = audit::plans(inner, p).await?;
    attach_voice(inner, p, i, &mut voiced).await?;
    let approved = found.approved(p, i, &data, &voiced, &plans[p.beats[i].id.scene_id()]);
    Ok(Some((data, approved)))
}

/// La escena tal como sale en el ensamblado normal: su voz completa desde el primer fotograma.
pub(crate) async fn scene_with_own_voice(
    inner: &Inner,
    p: &Project,
    i: usize,
    data: &str,
) -> Result<String, FerimentyError> {
    voiced_scene(inner, p, i, data).await
}

/// Compila un documento suelto: biblioteca del proyecto, proporción y duración reales.
pub(crate) async fn compile_document(
    inner: &Inner,
    p: &Project,
    mut document: Value,
    seconds: f64,
) -> Result<String, String> {
    if let Some(map) = document.as_object_mut() {
        map.remove("reviewed");
    }
    if document.get("reuse").is_some() {
        return Err("Un tramo no admite reuse: escribe el documento completo.".into());
    }
    let library = design::library(inner, &p.id).await;
    ferimenty_scene::models_3d::expand_with(&mut document, &library)?;
    submit::fill_direct(&mut document, p, Some(seconds));
    ferimenty_scene::direction_3d::compile(&mut document)?;
    if !matches!(document["v"].as_u64(), Some(1 | 2)) {
        return Err("El documento usa v=2 (o v=1).".into());
    }
    let data = document.to_string();
    if data.len() > MAX_SCENE {
        return Err("El documento supera 2 MiB.".into());
    }
    Ok(data)
}

/// Pone en la pista con `dialogue: true` la boca de la voz que suena en el tramo. `scene` aplica además la
/// regla del proyecto sobre quién habla en pantalla.
pub(crate) fn attach_segment_voice(
    p: &Project,
    scene: Option<usize>,
    data: String,
    voice: &SegmentVoice,
) -> Result<String, String> {
    use crate::stages::assemble::dialogue_speaker;
    let mut doc: Value = serde_json::from_str(&data).map_err(|e| e.to_string())?;
    let Some(tracks) = doc["performance"].as_array() else {
        return Ok(data);
    };
    let Some(index) = tracks.iter().position(|t| t["dialogue"] == true) else {
        return Ok(data);
    };
    if let Some(i) = scene {
        let names: Vec<&str> = [tracks[index]["id"].as_str(), tracks[index]["bind"].as_str()]
            .into_iter()
            .flatten()
            .collect();
        let beat = &p.beats[i];
        let speaks = dialogue_speaker(
            p.ajustes.modo_voz,
            beat.voz.is_some(),
            &beat.texto_narracion,
            &beat.personajes_presentes,
            &names,
        );
        if speaks.is_none() {
            return Ok(data);
        }
    }
    if voice.words.is_empty() {
        return Ok(data);
    }
    let Some((curve, _)) =
        ferimenty_render_plan::voice_curve_3d(voice.seconds, voice.wav, voice.words)
    else {
        return Ok(data);
    };
    doc["performance"][index]["speech"] = json!({"curve": curve});
    let out = doc.to_string();
    if out.len() > MAX_SCENE {
        return Err("El tramo con articulación supera 2 MiB.".into());
    }
    Ok(out)
}

/// El motor lo acepta tal cual.
pub(crate) async fn engine_accepts(inner: &Inner, doc: &str) -> Result<(), FerimentyError> {
    engine_check(inner, doc, "/segments").await
}

/// Motor, cuenta y animación presentes; no consume cupo.
pub(crate) async fn require_engine(inner: &Inner, id: &ProjectId) -> Result<(), FerimentyError> {
    require_3d(inner, id).await.map(|_| ())
}

/// Fotogramas repartidos por el tramo, a tamaño reducido.
pub(crate) async fn preview_document(
    inner: &Inner,
    p: &Project,
    doc: String,
    max_px: u32,
    count: u32,
) -> Result<Vec<Vec<u8>>, FerimentyError> {
    let size = preview_size(p.ajustes.estilo.size(), max_px.clamp(64, 768));
    capture_preview(inner, &p.id, doc, size, count.clamp(2, 9)).await
}
