//! Modelos y escenarios propios del proyecto: la IA los define, mira su hoja y las escenas los citan.

use super::*;
use ferimenty_scene::models_3d::{Library, expand_with};
use serde_json::Map;

const KINDS: [&str; 2] = ["models", "sets"];

fn file(key: &str) -> String {
    format!("assets/3d/{key}.json")
}

async fn names(inner: &Inner, id: &ProjectId, folder: &str) -> Vec<String> {
    let Ok(dir) = inner.path(id, &format!("assets/3d/{folder}")).await else {
        return Vec::new();
    };
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        if let Some(name) = entry.file_name().to_str().and_then(|n| n.strip_suffix(".json")) {
            out.push(name.to_owned());
        }
    }
    out.sort();
    out
}

/// Lo guardado en el proyecto.
pub(super) async fn library(inner: &Inner, id: &ProjectId) -> Library {
    let mut library = Library::default();
    for folder in KINDS {
        for name in names(inner, id, folder).await {
            let read = read_capped(inner, id, &file(&format!("{folder}/{name}"))).await;
            let Some(Ok(value)) = read.map(|r| r.map(|t| serde_json::from_str::<Value>(&t))) else {
                continue;
            };
            let Ok(value) = value else { continue };
            let target = if folder == "models" {
                &mut library.models
            } else {
                &mut library.sets
            };
            target.insert(name, value);
        }
    }
    library
}

fn hash(value: &Value) -> String {
    sha256_hex(value.to_string().as_bytes())
}

/// Lo que este documento (antes de expandirlo) toma de la biblioteca: `models/x` -> huella.
pub(super) fn references(document: &Value, library: &Library) -> Map<String, Value> {
    let mut out = Map::new();
    for track in document["performance"].as_array().into_iter().flatten() {
        if let Some(name) = track["model"].as_str()
            && document["models"].get(name).is_none()
            && let Some(model) = library.models.get(name)
        {
            out.entry(format!("models/{name}")).or_insert_with(|| json!(hash(model)));
        }
    }
    let set = &document["direct"]["set"];
    if let Some(name) = set.as_str().or_else(|| set["name"].as_str())
        && document["sets"].get(name).is_none()
        && let Some(found) = library.sets.get(name)
    {
        out.insert(format!("sets/{name}"), json!(hash(found)));
    }
    out
}

/// Primer modelo o escenario citado que ya no es el de la entrega.
pub(super) async fn changed(
    inner: &Inner,
    id: &ProjectId,
    source: &Value,
    hashes: &mut BTreeMap<String, Option<String>>,
) -> Option<String> {
    for (key, saved) in source["library"].as_object()? {
        // Scoped to a single project scan. Compare each scene's own revision
        // even when the current model was already read for a different scene.
        let current = match hashes.entry(key.clone()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let value = read_capped(inner, id, &file(key))
                    .await
                    .and_then(Result::ok)
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok());
                entry.insert(value.as_ref().map(hash))
            }
        };
        if current.is_none() || current.as_deref() != saved.as_str() {
            return Some(key.clone());
        }
    }
    None
}

/// Prueba el diseño en una escena mínima, igual que lo haría una entrega.
async fn probe(inner: &Inner, folder: &str, name: &str, library: &Library) -> Result<(), String> {
    let mut doc = if folder == "models" {
        json!({"v":2,"nodes":[{"id":"piso","shape":"box","size":[3,0.02,2],"at":[0,-1.07,0],"color":"#808890"}],
            "performance":[{"id":"Prueba","model":name,"keys":[[0,0,-1.05,0,1,0]]}],
            "direct":{"camera":{"to":{"fit":["Prueba"]}}}})
    } else {
        json!({"v":2,"performance":[{"id":"Prueba","model":"classic","keys":[[0,0,-1.05,0,1,0]]}],
            "direct":{"set":name,"camera":{"to":{"fit":["Prueba"]}}}})
    };
    expand_with(&mut doc, library)?;
    ferimenty_scene::direction_3d::compile(&mut doc)?;
    inner
        .d
        .motion
        .check_scene_3d(&doc.to_string())
        .await
        .map_err(|e| e.to_string())
}

/// `items` es `{kind: "model"|"set", name, document}`; `remove`, `{kind, name}`. No toca el proyecto: puede
/// usarse mientras corre la voz.
pub(crate) async fn design(
    inner: &Inner,
    id: &ProjectId,
    items: Vec<Value>,
    remove: Vec<Value>,
    dry_run: bool,
) -> Result<MotionPreview, FerimentyError> {
    require_3d(inner, id).await?;
    inner.load(id).await?;
    let mut library = library(inner, id).await;
    let (mut results, mut sheets) = (Vec::new(), Vec::new());
    for item in items.iter().chain(&remove) {
        let kind = item["kind"].as_str().unwrap_or_default();
        let name = item["name"].as_str().unwrap_or_default().to_owned();
        let folder = if kind == "set" { "sets" } else { "models" };
        let safe = (1..=40).contains(&name.len())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
        let mut out = json!({"kind":kind,"name":name,"ok":false});
        if !safe || !matches!(kind, "model" | "set") {
            out["errors"] = json!(["kind es model o set; name usa letras, números, _ o - (hasta 40)."]);
        } else if item.get("document").is_none() {
            if !dry_run {
                inner
                    .d
                    .artifacts
                    .remove_file(id, &file(&format!("{folder}/{name}")))
                    .await?;
            }
            out["ok"] = json!(true);
            out["removed"] = json!(true);
        } else if item["document"].to_string().len() > MAX_AUTHORED {
            out["errors"] = json!(["El diseño supera 256 KiB: usa menos piezas o repeat/mirror/radial."]);
        } else {
            let mut candidate = library.clone();
            let target = if folder == "models" {
                &mut candidate.models
            } else {
                &mut candidate.sets
            };
            target.insert(name.clone(), item["document"].clone());
            match probe(inner, folder, &name, &candidate).await {
                Err(e) => out["errors"] = json!([e]),
                Ok(()) => {
                    let request = json!({"models":candidate.models,"sets":candidate.sets,(kind):name});
                    match inner.d.motion.sheet_3d(&request.to_string()).await {
                        Ok((image, warnings)) => {
                            out["image"] = json!(sheets.len());
                            out["warnings"] = json!(warnings);
                            sheets.push(image);
                        }
                        Err(e) => {
                            out["warnings"] = json!([format!(
                                "Sin hoja de revisión ({e}). Míralo con preview_scene_3d en una escena."
                            )]);
                        }
                    }
                    if !dry_run {
                        inner
                            .d
                            .artifacts
                            .put_bytes(
                                id,
                                &file(&format!("{folder}/{name}")),
                                item["document"].to_string().as_bytes(),
                            )
                            .await?;
                    }
                    out["ok"] = json!(true);
                    library = candidate;
                }
            }
        }
        results.push(out);
    }
    let ok = results.iter().all(|r| r["ok"] == true);
    let report = json!({
        "ok": ok,
        "results": results,
        "models": names(inner, id, "models").await,
        "sets": names(inner, id, "sets").await,
        "dry_run": dry_run,
    });
    Ok(MotionPreview {
        frames: sheets,
        report,
    })
}
