//! Apply edits to the original author document, never to the expanded scene or review metadata.
use super::*;

pub(super) fn path(beat: &BeatId) -> String {
    format!("assets/3d/{beat}.authored.json")
}

pub(super) fn revision(p: &Project, i: usize, authored: &str, compiled: &str) -> String {
    let b = &p.beats[i];
    sha256_hex(
        json!([
            p.id,
            b.id,
            b.texto_narracion,
            sha256_hex(authored.as_bytes()),
            sha256_hex(compiled.as_bytes())
        ])
        .to_string()
        .as_bytes(),
    )
}

fn index(items: &[Value], part: &str, append: bool) -> Result<usize, String> {
    if let Some(id) = part.strip_prefix('@') {
        let mut matches = items
            .iter()
            .enumerate()
            .filter(|(_, v)| v["id"].as_str() == Some(id));
        let (i, _) = matches
            .next()
            .ok_or_else(|| format!("No existe el id {id}"))?;
        if matches.next().is_some() {
            return Err(format!("Id ambiguo {id}"));
        }
        return Ok(i);
    }
    if append && part == "-" {
        return Ok(items.len());
    }
    part.parse::<usize>()
        .ok()
        .filter(|&n| n < items.len() || (append && n == items.len()))
        .ok_or_else(|| format!("Índice inválido {part}"))
}

fn apply(doc: &mut Value, change: &Value) -> Result<(), String> {
    let op = change["op"].as_str().unwrap_or_default();
    if !matches!(op, "replace" | "add" | "remove")
        || (op == "remove") == change.get("value").is_some()
        || !change.as_object().is_some_and(|m| {
            m.keys()
                .all(|k| matches!(k.as_str(), "op" | "path" | "value"))
        })
    {
        return Err("Usa add o replace con value, o remove sin value.".into());
    }
    let path = change["path"]
        .as_str()
        .and_then(|v| v.strip_prefix('/'))
        .ok_or("path debe empezar por /")?;
    let parts: Vec<_> = path
        .split('/')
        .take(33)
        .map(|k| k.replace("~1", "/").replace("~0", "~"))
        .collect();
    if parts.len() > 32
        || parts.iter().any(String::is_empty)
        || matches!(
            parts[0].as_str(),
            "reviewed" | "review_token" | "patch" | "base_revision" | "v"
        )
    {
        return Err("Ruta reservada o inválida.".into());
    }
    let (last, parents) = parts.split_last().unwrap();
    let mut target = doc;
    for part in parents {
        target = match target {
            Value::Array(a) => {
                let i = index(a, part, false)?;
                &mut a[i]
            }
            _ => target
                .get_mut(part.as_str())
                .ok_or_else(|| format!("Falta {part} en /{path}"))?,
        };
    }
    match target {
        Value::Object(m) => {
            if op != "add" && !m.contains_key(last) {
                return Err(format!("No existe /{path}"));
            }
            if op == "remove" {
                m.remove(last);
            } else {
                m.insert(last.clone(), change["value"].clone());
            }
        }
        Value::Array(a) => {
            if op == "add" && last.starts_with('@') {
                return Err("Para insertar usa un índice o -".into());
            }
            let i = index(a, last, op == "add")?;
            match op {
                "remove" => {
                    a.remove(i);
                }
                "add" => a.insert(i, change["value"].clone()),
                _ => a[i] = change["value"].clone(),
            }
        }
        _ => return Err(format!("El destino de /{path} no admite cambios.")),
    }
    Ok(())
}

pub(super) async fn resolve(
    inner: &Inner,
    p: &Project,
    i: usize,
    request: &Value,
) -> Result<Value, String> {
    let beat = &p.beats[i].id;
    let rev = request["base_revision"]
        .as_str()
        .ok_or("Falta base_revision de la entrega anterior.")?;
    let changes = request["patch"]
        .as_array()
        .filter(|v| (1..=64).contains(&v.len()))
        .ok_or("patch requiere de 1 a 64 cambios.")?;
    if request.as_object().map(|o| o.len()) != Some(2) || request.to_string().len() > MAX_AUTHORED {
        return Err("Envía únicamente base_revision y patch dentro de 256 KiB.".into());
    }
    let stale = "La revisión no coincide o falta el original. Consulta list_scenes o entrega el documento completo.";
    let source = read_capped(inner, &p.id, &source_path(beat))
        .await
        .and_then(Result::ok)
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .ok_or(stale)?;
    if source["revision"] != rev {
        return Err(stale.into());
    }
    let authored = read_capped(inner, &p.id, &path(beat))
        .await
        .and_then(Result::ok)
        .ok_or(stale)?;
    let data = read_capped(inner, &p.id, &scene_path(beat))
        .await
        .and_then(Result::ok)
        .ok_or(stale)?;
    if revision(p, i, &authored, &data) != rev {
        return Err(stale.into());
    }
    let mut doc: Value = serde_json::from_str(&authored).map_err(|_| stale)?;
    for (n, change) in changes.iter().enumerate() {
        apply(&mut doc, change).map_err(|why| format!("patch[{n}] {why}"))?;
    }
    Ok(doc)
}

#[test]
fn edit_by_id_append_remove_and_protect_receipts() {
    let mut doc = json!({"nodes":[{"id":"a"},{"id":"b","color":"red"}]});
    apply(
        &mut doc,
        &json!({"op":"replace","path":"/nodes/@b/color","value":"blue"}),
    )
    .unwrap();
    apply(
        &mut doc,
        &json!({"op":"add","path":"/nodes/-","value":{"id":"c"}}),
    )
    .unwrap();
    apply(&mut doc, &json!({"op":"remove","path":"/nodes/@a"})).unwrap();
    assert_eq!(doc["nodes"], json!([{"id":"b","color":"blue"},{"id":"c"}]));
    for path in [
        "/reviewed",
        "/review_token",
        "/nodes/@unknown/x",
        "/nodes/9",
        "/v",
    ] {
        assert!(apply(&mut doc, &json!({"op":"add","path":path,"value":1})).is_err());
    }
}
