//! Informe reproducible sin rutas internas, narraciones ni recursos binarios.
use ferimenty_domain::{Beat, CONTRACT_VERSION, Project};
use serde_json::{Value, json};

fn rig(beat: &Beat) -> Option<&Value> {
    beat.escena
        .as_ref()?
        .spec
        .art
        .as_ref()?
        .motion
        .as_ref()?
        .rig
        .as_ref()
}

fn cut(before: &Value, after: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for current in after["continuity"].as_array().into_iter().flatten() {
        let prev = before["continuity"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == current["id"]);
        if let Some(prev) = prev
            && prev["end"] != current["start"]
        {
            let reason = current["reason"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            out.push(
                json!({"code":if reason.is_some(){"EXPLAINED_CHANGE"}else{"CONTINUITY_BREAK"},
                "id":current["id"],"before":prev["end"],"after":current["start"],"reason":reason}),
            );
        }
    }
    out
}

fn review_key(p: &Project, index: usize) -> String {
    let b = &p.beats[index];
    let durations = p.beats[..=index]
        .iter()
        .map(|b| b.audio.as_ref().map(|a| a.duracion_real_seg))
        .collect::<Vec<_>>();
    ferimenty_domain::logic::hash::hash_json(&json!({
        "audit_format":3,"contract":CONTRACT_VERSION,"spec":b.escena.as_ref().map(|s|&s.spec_hash),"style":p.ajustes.estilo,
        "engine":p.ajustes.render_engine,"durations":durations,"version":env!("CARGO_PKG_VERSION"),
        "split":b.active_split().is_some(),"direction":b.escena.as_ref().and_then(|s|s.direction.as_ref())
    }))
}

pub async fn save(
    store: &dyn ferimenty_ports::ArtifactStore,
    p: &Project,
    index: usize,
    report: &Value,
) -> bool {
    if report["project_revision"] != json!(p.version)
        || report["spec_hash"] != json!(p.beats[index].escena.as_ref().map(|s| &s.spec_hash))
    {
        return false;
    }
    let path = format!("arte/revision-{}.json", p.beats[index].id.scene_id());
    let data = json!({"key":review_key(p,index),"report":report});
    store
        .put_bytes(&p.id, &path, data.to_string().as_bytes())
        .await
        .is_ok()
}

async fn read(
    store: &dyn ferimenty_ports::ArtifactStore,
    p: &Project,
    index: usize,
) -> Option<Value> {
    let path = format!("arte/revision-{}.json", p.beats[index].id.scene_id());
    if !store.exists(&p.id, &path).await {
        return None;
    }
    let file = store.resolve(&p.id, &path).await.ok()?;
    if tokio::fs::metadata(&file).await.ok()?.len() > 256 * 1024 {
        return None;
    }
    let mut data: Value = serde_json::from_slice(&tokio::fs::read(file).await.ok()?).ok()?;
    (data["key"] == review_key(p, index)).then(|| data["report"].take())
}

async fn local_json(
    store: &dyn ferimenty_ports::ArtifactStore,
    p: &Project,
    name: &str,
) -> Option<Value> {
    let path = store.resolve(&p.id, name).await.ok()?;
    if tokio::fs::metadata(&path).await.ok()?.len() > 2 * 1024 * 1024 {
        return None;
    }
    serde_json::from_slice(&tokio::fs::read(path).await.ok()?).ok()
}

pub async fn source(
    store: &dyn ferimenty_ports::ArtifactStore,
    p: &Project,
    b: &Beat,
) -> Option<Value> {
    let hash = &b.escena.as_ref()?.spec_hash;
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let name = format!("arte/origen-{}-{hash}.json", b.id.scene_id());
    let data = local_json(store, p, &name).await?;
    (data["spec_hash"].as_str() == Some(hash.as_str())
        && data["svg"].is_string()
        && data["versions"].is_object())
    .then_some(data)
}

pub async fn manifest(
    p: &Project,
    brand: Option<bool>,
    store: &dyn ferimenty_ports::ArtifactStore,
) -> Value {
    let library = local_json(store, p, "arte/piezas.json")
        .await
        .unwrap_or_default();
    let current: std::collections::BTreeMap<_, _> = library
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| {
            Some((
                k.as_str(),
                ferimenty_domain::logic::hash::sha256_hex(v.as_str()?.as_bytes()),
            ))
        })
        .collect();
    let mut refresh = Vec::new();
    let mut scenes = Vec::new();
    let mut warnings = Vec::new();
    let mut pending = Vec::new();
    let mut flagged = Vec::new();
    for (i, b) in p.beats.iter().enumerate() {
        let scene = b.escena.as_ref();
        let mut original = source(store, p, b).await.unwrap_or_default();
        let versions = original
            .get_mut("versions")
            .map(Value::take)
            .unwrap_or_default();
        for (id, hash) in versions.as_object().into_iter().flatten() {
            let latest = current.get(id.as_str());
            if latest.map(String::as_str) != hash.as_str() {
                refresh.push(json!({"scene_id":b.id.scene_id(),"asset_id":id,"embedded_sha256":hash,"current_sha256":latest,
                    "status":if latest.is_some(){"UPDATE_AVAILABLE"}else{"LIBRARY_MISSING_EMBEDDED_COPY_AVAILABLE"}}));
            }
        }
        let r = rig(b);
        let changes = if i > 0
            && let (Some(before), Some(after)) = (rig(&p.beats[i - 1]), r)
        {
            cut(before, after)
        } else {
            vec![]
        };
        for change in &changes {
            if change["code"] == "CONTINUITY_BREAK" {
                warnings.push(
                    json!({"from":p.beats[i-1].id.scene_id(),"to":b.id.scene_id(),"change":change}),
                );
            }
        }
        let review = read(store, p, i).await;
        if p.ajustes.render_engine == ferimenty_domain::RenderEngine::AnimatedHtml {
            if let Some(check) = &review {
                // Una miniatura sin puntos de control no acredita que se haya medido el gesto.
                if !["actors", "contacts"].iter().any(|field| {
                    check[*field]
                        .as_array()
                        .is_some_and(|rows| !rows.is_empty())
                }) {
                    pending.push(b.id.scene_id());
                }
                let actors = check["actors"].as_array().into_iter().flatten();
                let contacts = check["contacts"].as_array().into_iter().flatten();
                if actors
                    .into_iter()
                    .any(|a| a["warnings"].as_array().is_some_and(|w| !w.is_empty()))
                    || contacts
                        .into_iter()
                        .any(|c| c["code"] != "WITHIN_TOLERANCE")
                {
                    flagged.push(b.id.scene_id());
                }
            } else {
                pending.push(b.id.scene_id());
            }
        }
        scenes.push(json!({"scene_id":b.id.scene_id(),"spec_hash":scene.map(|s|&s.spec_hash),
            "asset_versions":versions,"png_sha256":scene.and_then(|s|s.png.as_ref()).map(|a|&a.sha256),
            "voice_sha256":b.audio.as_ref().map(|a|&a.sha256),"seconds":b.audio.as_ref().map(|a|a.duracion_real_seg),
            "motion_review":review,
            "previous_revisions":scene.map(|s|s.historial.len()),"rig_declared":r.is_some(),
            "titles_hidden":r.is_some_and(|v|v["hide_titles"]==true),
            "states":r.and_then(|v|v.get("continuity")),"changes":changes,
            "validation_warnings":scene.and_then(|s|s.informe.as_ref()).map(|v|&v.warnings)}));
    }
    json!({"project_id":p.id,"project_revision":p.version,"contract":CONTRACT_VERSION,
        "version":env!("CARGO_PKG_VERSION"),"render_engine":p.ajustes.render_engine,
        "canvas":p.ajustes.estilo.size(),"subtitles":p.ajustes.incluir_subtitulos,
        "brand_watermark":brand,"scenes":scenes,"continuity_warnings":warnings,
        "asset_changes":refresh,"unverified_motion":pending,"motion_warnings":flagged,
        "scope":"declared_states_at_adjacent_cuts","visual_review_complete":false})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_change_of_owner_requires_a_reason() {
        let a = json!({"continuity":[{"id":"key","end":"Inés"}]});
        let mut b = json!({"continuity":[{"id":"key","start":"Julián"}]});
        assert_eq!(cut(&a, &b)[0]["code"], "CONTINUITY_BREAK");
        b["continuity"][0]["reason"] = json!("entrega fuera de cuadro");
        assert_eq!(cut(&a, &b)[0]["code"], "EXPLAINED_CHANGE");
        b["continuity"][0]["start"] = json!("Inés");
        assert!(cut(&a, &b).is_empty());
    }
}
