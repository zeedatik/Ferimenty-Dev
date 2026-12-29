//! Validate authored motion against project plans, independently of the 2D fallback.
use super::*;

pub(super) async fn plans(inner: &Inner, p: &Project) -> Result<Value, FerimentyError> {
    async fn read(inner: &Inner, p: &Project, file: &str) -> Result<Value, FerimentyError> {
        match read_capped(inner, &p.id, file).await {
            None => Ok(json!({})),
            Some(Ok(s)) => serde_json::from_str::<Value>(&s)
                .ok()
                .filter(Value::is_object)
                .ok_or_else(|| FerimentyError::Internal(format!("Plan inválido en {file}"))),
            Some(Err(e)) => Err(FerimentyError::Internal(e)),
        }
    }
    let mut motion = read(inner, p, "arte/movimiento.json").await?;
    let visual = read(inner, p, "arte/plan.json").await?;
    for beat in &p.beats {
        let id = beat.id.scene_id();
        if !visual[&id].is_object() && !motion[&id].is_object() {
            continue;
        }
        if !motion[&id].is_null() && !motion[&id].is_object() {
            return Err(FerimentyError::Internal(format!("Plan inválido en {id}")));
        }
        let plan = &mut motion[&id];
        plan["visual"] = visual[&id].clone();
        plan["canvas"] = json!(p.ajustes.estilo.size());
    }
    Ok(motion)
}
#[path = "scene3d_staging.rs"]
mod staging;
pub(super) use staging::{composition, focus_check, measure};
pub(super) fn blocks(p: &Project) -> bool {
    let style = p
        .ajustes
        .ia
        .style
        .as_ref()
        .and_then(|s| s.description.as_deref())
        .unwrap_or_default()
        .to_lowercase();
    ferimenty_scene::models_3d::style_requested(&style)
        || ferimenty_scene::models_3d::requested(&p.prompt_inicial)
}
/// Un modelo propio puede tener cara con cualquier silueta.
fn character(t: &Value) -> bool {
    t["kind"] == "block" || t["face_at"].is_array()
}
fn changes(t: &Value) -> bool {
    let Some(keys) = t["keys"].as_array() else {
        return false;
    };
    let max = match t["kind"].as_str() {
        Some("egg") => 7,
        Some("bird") => 9,
        _ => 12,
    };
    // 12 a 15: brazos al frente, inclinación y agache de las acciones.
    let acting = if max == 12 { 16 } else { 12 };
    keys.windows(2)
        .map(|w| (&w[0], &w[1]))
        .chain(keys.iter().skip(1).map(|k| (&keys[0], k)))
        .any(|(a, b)| {
            (a[4]
                .as_f64()
                .unwrap_or_default()
                .max(b[4].as_f64().unwrap_or_default())
                > 0.01)
                && (1..max).chain([11]).chain(12..acting).any(|i| {
                    let delta = (a[i].as_f64().unwrap_or_default()
                        - b[i].as_f64().unwrap_or_default())
                    .abs();
                    delta > if i < 5 || i == 15 { 0.025 } else { 4. }
                        && (i != 11 || matches!(t["kind"].as_str(), Some("block" | "bird")))
                })
        })
}
// A close-up can carry a reaction, but a blink cannot replace a physical action.
fn reacts(t: &Value) -> bool {
    character(t)
        && t["keys"].as_array().is_some_and(|keys| {
            !keys.is_empty()
                && keys
                    .iter()
                    .all(|k| k[4].as_f64().unwrap_or_default() > 0.01)
        })
        && t["face"].as_array().is_some_and(|cues| {
            cues.windows(2).any(|w| {
                w[0]["mood"] != w[1]["mood"]
                    || ["look", "nod"].iter().any(|k| {
                        (w[0][*k].as_f64().unwrap_or_default()
                            - w[1][*k].as_f64().unwrap_or_default())
                        .abs()
                            > 0.35
                    })
            })
        })
}
/// Hay personajes y ninguno llega a verse. En una escena es un aviso; en todo el video, lo rompe.
pub(super) fn has_cast(doc: &Value) -> bool {
    doc["performance"]
        .as_array()
        .is_some_and(|ts| ts.iter().any(|t| character(t) || t["face"].is_array()))
}
pub(super) fn unseen_cast(p: &Project, doc: &Value) -> Option<String> {
    let cast: Vec<&Value> = doc["performance"]
        .as_array()?
        .iter()
        .filter(|t| character(t) || t["face"].is_array())
        .collect();
    let (width, height) = p.ajustes.estilo.size();
    if cast.is_empty() || staging::any_visible(doc, &cast, [width.into(), height.into()]) {
        return None;
    }
    let names: Vec<&str> = cast.iter().filter_map(|t| t["id"].as_str()).collect();
    Some(format!(
        "Ningún personaje ({}) aparece en cuadro en toda la escena.",
        names.join(", ")
    ))
}
fn nonzero(v: &Value) -> bool {
    v.as_array().is_some_and(|a| {
        a.iter()
            .any(|x| x.as_f64().unwrap_or_default().abs() > 1e-6)
    })
}

// Evidence of authored motion, not proof that a subject was visible or a contact worked.
fn moving_nodes(doc: &Value) -> std::collections::BTreeSet<&str> {
    let nodes = doc["nodes"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut moved = std::collections::BTreeSet::new();
    let mut changes = doc["shots"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["changes"].as_array().into_iter().flatten())
        .peekable();
    if changes.peek().is_none() {
        return moved;
    }
    let by_id: BTreeMap<_, _> = nodes
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    for change in changes {
        let Some(id) = change["id"].as_str() else {
            continue;
        };
        let Some(node) = by_id.get(id) else { continue };
        // The first actual displacement must differ from the original local pose.
        let different = |a: &Value, b: &Value, default: f64| {
            a.as_f64()
                .is_some_and(|x| (x - b.as_f64().unwrap_or(default)).abs() > 1e-6)
        };
        if nonzero(&change["swing"])
            || different(&change["jump"], &Value::Null, 0.)
            || different(&change["scale"], &node["scale"], 1.)
            || ["at", "rot"]
                .iter()
                .any(|k| (0..3).any(|i| different(&change[*k][i], &node[*k][i], 0.)))
        {
            moved.insert(id);
        }
    }
    // The renderer requires parents before children.
    for node in nodes {
        if let Some(id) = node["id"].as_str()
            && node["parent"].as_str().is_some_and(|p| moved.contains(p))
        {
            moved.insert(id);
        }
    }
    moved
}

fn animated_parts(t: &Value) -> bool {
    t["parts"].as_array().is_some_and(|ps| {
        ps.iter().any(|part| {
            let swing = &part["swing"];
            nonzero(&swing["turn"]) && swing["speed"].as_f64().unwrap_or_default() != 0.
        })
    })
}

fn camera_changes(doc: &Value) -> bool {
    // Compare resolved camera values, including defaults and inherited shots.
    let pose = |v: &Value| (staging::camera_pose(v), v.get("fit").cloned());
    let mut previous = pose(&Value::Null);
    for (index, shot) in doc["shots"].as_array().into_iter().flatten().enumerate() {
        if let Some(camera) = shot.get("camera") {
            let end = pose(camera);
            if index > 0 && previous != end {
                return true;
            }
            previous = end;
        }
        if shot
            .get("camera_from")
            .is_some_and(|start| pose(start) != previous)
        {
            return true;
        }
    }
    false
}

/// Incumplimientos de reglas y plan: opinión sobre la puesta en escena, así que son avisos.
pub(super) fn problems(doc: &Value, plan: &Value, block: bool) -> Vec<String> {
    let mut out = Vec::new();
    let Some(tracks) = doc["performance"].as_array() else {
        if block {
            return vec!["La referencia de bloques requiere submit_scene_3d v2 con performance y kind block.".into()];
        }
        if let Some(shots) = doc["design"]["cinema"]["shots"].as_array() {
            let weak = shots
                .iter()
                .filter(|s| {
                    s["advance"] == 0 && s["blocking"]["gestures"] == json!(["auto", "auto"])
                })
                .count();
            if shots.len() >= 6
                && weak * 3 >= shots.len() * 2
                && shots.iter().all(|s| s["advance"] == 0)
            {
                out.push(format!(
                    "{weak} tomas automáticas sin desplazamiento. Dirige los gestos o entrega las acciones individuales con v2."
                ));
            }
        }
        return out;
    };
    if block
        && !tracks.iter().any(character)
        && plan["movers"].as_array().is_some_and(|ms| {
            ms.iter()
                .any(|m| matches!(m["kind"].as_str(), Some("action" | "reaction" | "emotion")))
        })
    {
        out.push("El plan indica una actuación. Si corresponde a un personaje humano de bloques, usa model classic.".into());
    }
    for t in tracks {
        if doc["nodes"].as_array().is_some_and(|ns| {
            ns.iter()
                .any(|n| n.get("shape").is_some() && n["id"] == t["id"])
        }) {
            out.push(format!(
                "{} tiene una copia estática en nodes. Conserva solo la pista animada.",
                t["id"]
            ));
        }
        if t["kind"] == "custom"
            && tracks.iter().any(|a| a["kind"] == "block")
            && let Some([part]) = t["parts"].as_array().map(Vec::as_slice)
            && part["shape"] == "box"
            && part["size"].as_array().is_some_and(|v| {
                v.len() == 3 && v.iter().all(|x| x.as_f64().unwrap_or_default() >= 0.9)
            })
            && t["keys"]
                .as_array()
                .is_some_and(|keys| keys.iter().any(|k| k[4].as_f64().unwrap_or_default() >= 1.))
        {
            out.push(format!(
                "{} usa una caja con semiejes de al menos 0.9. Si ocupa más de lo previsto, revisa la escala.",
                t["id"]
            ));
        }
    }
    if let Some(
        kind @ ("push_in" | "pull_back" | "pan_left" | "pan_right" | "tilt_up" | "tilt_down"),
    ) = plan["camera"]["kind"].as_str()
    {
        let matches = doc["shots"].as_array().is_some_and(|shots| {
            shots.iter().enumerate().any(|(i, s)| {
                let a = s
                    .get("camera_from")
                    .or_else(|| i.checked_sub(1).map(|j| &shots[j]["camera"]))
                    .unwrap_or(&Value::Null);
                let b = &s["camera"];
                let delta = |x: &Value, y: &Value, default: f64| {
                    y.as_f64().unwrap_or(default) - x.as_f64().unwrap_or(default)
                };
                let dz = delta(&a["zoom"], &b["zoom"], 1.);
                let dx = delta(&a["target"][0], &b["target"][0], 0.);
                let dy = delta(&a["target"][1], &b["target"][1], 0.);
                !a.is_null()
                    && !b.is_null()
                    && match kind {
                        "push_in" => dz > 0.01,
                        "pull_back" => dz < -0.01,
                        "pan_left" => dx < -0.01,
                        "pan_right" => dx > 0.01,
                        "tilt_up" => dy > 0.01,
                        _ => dy < -0.01,
                    }
            })
        });
        if !matches {
            out.push(format!(
                "La cámara no realiza {kind}. Define direct.camera.from y to con target o zoom."
            ));
        }
    }
    if let Err(e) = measure(doc, plan) {
        out.push(e);
    }
    let nodes = moving_nodes(doc);
    if nodes.is_empty()
        && !camera_changes(doc)
        && !doc["physics"]["balls"]
            .as_array()
            .is_some_and(|b| !b.is_empty())
        && !tracks.iter().any(|t| {
            changes(t)
                || reacts(t)
                || animated_parts(t)
                || t["speech"]["curve"]
                    .as_array()
                    .is_some_and(|c| c.windows(2).any(|w| w[0] != w[1]))
        })
    {
        out.push(
            "Las pistas y la cámara parecen inmóviles. Si buscas una pausa, puedes mantenerla."
                .into(),
        );
    }
    if let Some(movers) = plan["movers"].as_array() {
        for m in movers
            .iter()
            .filter(|m| m["kind"] != "environment" && m["kind"] != "camera")
        {
            let name = m["piece"].as_str().unwrap_or_default();
            if m["kind"] == "object" && nodes.contains(name) {
                continue;
            }
            let bound =
                |t: &&Value| t["id"].as_str() == Some(name) || t["bind"].as_str() == Some(name);
            if !tracks.iter().filter(bound).any(|t| {
                (changes(t)
                    || (m["kind"] == "object" && animated_parts(t))
                    || (matches!(m["kind"].as_str(), Some("emotion" | "reaction")) && reacts(t)))
                    && (!block
                        || !matches!(m["kind"].as_str(), Some("action" | "reaction" | "emotion"))
                        || character(t))
            }) {
                out.push(format!("Falta movimiento de {name} para {}", m["what"]));
            }
        }
    }
    out
}
pub(super) fn receipt(p: &Project, i: usize, doc: &Value, plan: &Value) -> String {
    sha256_hex(
        json!([
            "performance-1",
            p.beats[i].texto_narracion,
            doc,
            plan,
            p.ajustes.estilo.size(),
            blocks(p)
        ])
        .to_string()
        .as_bytes(),
    )
}
pub(super) fn repeated(docs: &[Option<String>]) -> Option<String> {
    let mut seen = BTreeMap::new();
    for (i, data) in docs.iter().enumerate() {
        let Some(mut doc) = data
            .as_ref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
        else {
            continue;
        };
        if !doc["performance"].is_array() {
            continue;
        }
        if let Some(tracks) = doc["performance"].as_array_mut() {
            for track in tracks {
                if let Some(t) = track.as_object_mut() {
                    let swings: Vec<_> = t
                        .get("parts")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|p| p.get("swing").cloned())
                        .collect();
                    t.retain(|k, _| matches!(k.as_str(), "kind" | "keys" | "face" | "smooth"));
                    if !swings.is_empty() {
                        t.insert("swings".into(), Value::Array(swings));
                    }
                }
            }
        }
        if let Some(tracks) = doc["performance"].as_array_mut() {
            tracks.sort_by_cached_key(Value::to_string);
        }
        // Different labels alone do not change a rendered shot.
        for shot in doc
            .get_mut("shots")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(s) = shot.as_object_mut() {
                s.remove("purpose");
                s.remove("focus");
            }
        }
        let signature = sha256_hex(
            &serde_json::to_vec(&(&doc["performance"], &doc["shots"], &doc["physics"])).ok()?,
        );
        let hits = seen.entry(signature).or_insert(Vec::new());
        hits.push(i + 1);
        if hits.len() >= 3 {
            return Some(format!(
                "Las tomas {hits:?} comparten claves y planos. Comprueba si la repetición es intencional."
            ));
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn facial_reaction_does_not_replace_an_action() {
        let mut doc = json!({"performance":[{"id":"Ada","kind":"block","keys":[[0,0,0,0,1]],"face":[{"at":0,"mood":"happy"},{"at":1,"mood":"worried"}]}]});
        let mut plan = json!({"movers":[{"piece":"Ada","kind":"reaction"}]});
        assert!(problems(&doc, &plan, true).is_empty());
        plan["movers"][0]["kind"] = json!("action");
        assert!(!problems(&doc, &plan, true).is_empty());
        doc["performance"][0]["face"][1] = json!({"at":1,"mood":"happy","blink":1});
        assert!(!problems(&doc, &Value::Null, true).is_empty());
    }
    #[test]
    fn tracks_match_plans() {
        let plan = json!({"movers":[{"piece":"Ada","kind":"action","what":"corre"}]});
        let mut d =
            json!({"performance":[{"kind":"block","id":"Ada","keys":[[0,0,0,0,1],[1,0,0,0,1]]}]});
        assert!(!problems(&d, &plan, true).is_empty());
        d["performance"][0]["keys"][1][1] = json!(1);
        assert!(problems(&d, &plan, true).is_empty());
        d["performance"][0]["id"] = json!("otro");
        assert!(!problems(&d, &plan, true).is_empty());
        assert!(repeated(&vec![Some(d.to_string()); 3]).is_some());
    }
    #[test]
    fn moving_environment_counts_for_its_own_objects_only() {
        let mut doc = json!({"performance":[], "nodes":[{"id":"axis"},{"id":"panel","parent":"axis"}],
            "shots":[{"changes":[{"id":"axis","rot":[0,90,0]}]}]});
        let mut plan = json!({"movers":[{"piece":"panel","kind":"object"}]});
        assert!(problems(&doc, &plan, true).is_empty());
        plan["movers"][0]["piece"] = json!("other");
        assert!(
            problems(&doc, &plan, false)
                .iter()
                .any(|w| w.contains("other"))
        );
        doc["shots"][0]["changes"][0]["rot"] = json!([0, 0, 0]);
        assert!(!problems(&doc, &Value::Null, false).is_empty());
        doc["shots"][0]["changes"][0]["jump"] = json!(0.2);
        assert!(problems(&doc, &Value::Null, false).is_empty());
    }
    #[test]
    fn camera_and_part_motion_do_not_stand_in_for_planned_actions() {
        let mut doc = json!({"performance":[{"id":"A","kind":"custom","keys":[[0,0,0,0,1]]}],
            "shots":[{"camera_from":{"zoom":1},"camera":{"zoom":2}}]});
        let plan = json!({"movers":[{"piece":"A","kind":"action"}]});
        assert!(problems(&doc, &Value::Null, false).is_empty());
        assert!(
            problems(&doc, &plan, false)
                .iter()
                .any(|w| w.contains("Falta movimiento"))
        );
        let variants = [2, 3, 4].map(|z| {
            doc["shots"][0]["camera"]["zoom"] = json!(z);
            Some(doc.to_string())
        });
        assert!(repeated(&variants).is_none());
        doc["shots"] = json!([{}]);
        doc["performance"][0]["parts"] = json!([{"swing":{"turn":[0,10,0],"speed":2}}]);
        assert!(problems(&doc, &Value::Null, false).is_empty());
        assert!(!problems(&doc, &plan, false).is_empty());
    }
    #[test]
    fn defaults_and_repeated_cuts_do_not_invent_movement() {
        let mut doc = json!({"performance":[],"shots":[{"camera_from":{},"camera":{"zoom":1}}, {}, {"camera":{"yaw":0}}]});
        assert!(!camera_changes(&doc));
        doc["shots"][2]["camera"]["yaw"] = json!(25);
        assert!(camera_changes(&doc));
    }
    #[test]
    fn reject_loop() {
        let s = json!({"advance":0,"blocking":{"gestures":["auto","auto"]}});
        let story = json!({"design":{"cinema":{"shots":vec![s;8]}}});
        assert!(!problems(&story, &Value::Null, false).is_empty());
    }
}

#[cfg(test)]
mod direction_tests {
    use super::*;
    #[test]
    fn catches_templates_and_wrong_cameras() {
        let d =
            json!({"performance":[{"id":"actor","kind":"block","keys":[[0,0,0,0,1],[1,1,0,0,1]]}]});
        assert!(problems(&d, &Value::Null, true).is_empty());
        assert!(!problems(&d, &json!({"camera":{"kind":"pan_left"}}), true).is_empty());
        let mut dup = d.clone();
        dup["nodes"] = json!([{"id":"actor","shape":"box"}]);
        assert!(!problems(&dup, &Value::Null, true).is_empty());
        dup["shots"] = json!([{"camera":{"target":[0,1,0]}}]);
        dup["nodes"] = json!([{"id":"wall","shape":"box","size":[1,1,0.1],"at":[0,1.45,1]}]);
        assert_eq!(
            visibility(&dup, (640, 360))[0]["reason"],
            "possible_face_cover"
        );
        dup["shots"][0]["camera"]["target"] = json!([8, 1, 0]);
        assert_eq!(visibility(&dup, (640, 360))[0]["reason"], "face_outside");
        let variants = ["uno", "dos", "tres"].map(|id| Some(d.to_string().replace("actor", id)));
        assert!(repeated(&variants).is_some());
    }
    #[test]
    #[ignore = "requiere proyecto y muestras locales"]
    fn palanca_regression() {
        let read = |p: std::path::PathBuf| {
            serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap()
        };
        let root = std::path::PathBuf::from(std::env::var_os("PALANCA").unwrap());
        let pilot = std::path::PathBuf::from(std::env::var_os("PILOTO").unwrap());
        let plans = read(root.join("arte/movimiento.json"));
        let mut rejected = 0;
        for i in 1..=25 {
            let file = format!("b{i:02}.json");
            let plan = &plans[format!("s{i:02}")];
            if !problems(&read(root.join("assets/3d").join(&file)), plan, true).is_empty() {
                rejected += 1
            }
            if (16..=19).contains(&i) {
                assert!(problems(&read(pilot.join(file)), plan, true).is_empty());
            }
        }
        println!("Rechazadas {rejected}/25 originales. Aceptadas 4/4 nuevas");
        assert!(rejected >= 23);
    }
}

// Approximate screen-space checks, never reject intentional cutaways or foregrounds.
pub(super) fn visibility(doc: &Value, size: (u32, u32)) -> Vec<Value> {
    let mut issues = vec![];

    let Some(tracks) = doc["performance"].as_array() else {
        return issues;
    };
    let ease = |t: f64| t * t * (3. - 2. * t);
    let number = |x: &Value| x.as_f64().unwrap_or_default();
    for i in 0..9 {
        let t = i as f64 / 8.;
        let cam = staging::camera(doc, t);
        let aim = |axis: usize| cam[axis];
        let (s, c) = cam[3].to_radians().sin_cos();
        let (sp, cp) = 0.21_f64.sin_cos();
        let scale = (size.0 as f64 / 4.85).min(size.1 as f64 / 3.05) * cam[4];
        let project = |x: f64, y: f64, z: f64| {
            let (x, y, z) = (x - aim(0), y - aim(1), z - aim(2));
            let depth = z * c - x * s;
            (x * c + z * s, y * cp - depth * sp, depth * cp + y * sp)
        };
        let pose = |track: &Value| {
            if track["visible"] == false {
                return None;
            }
            let k = track["keys"].as_array().filter(|v| !v.is_empty())?;
            let j = k.partition_point(|a| number(&a[0]) < t);
            let (a, b) = (&k[j.saturating_sub(1)], &k[j.min(k.len() - 1)]);
            let v = ease(
                ((t - number(&a[0])) / (number(&b[0]) - number(&a[0])).max(1e-6)).clamp(0., 1.),
            );
            let f = |n: usize| number(&a[n]) * (1. - v) + number(&b[n]) * v;
            (f(4) > 0.01).then(|| (f(1), f(2), f(3), f(4)))
        };
        for actor in tracks.iter().filter(|a| a["kind"] == "block") {
            let Some((x, y, z, k)) = pose(actor) else {
                continue;
            };
            let (px, py, pz) = project(x, y + 1.45 * k, z + 0.25 * k);
            let issue = |reason: &str, id: &Value| json!({"actor":actor["id"],"frame":i+1,"time":t,"reason":reason,"object":id});
            if px.abs() * scale > size.0 as f64 * 0.5 || py.abs() * scale > size.1 as f64 * 0.5 {
                issues.push(issue("face_outside", &Value::Null));
                continue;
            }
            let covers = |part: &Value, (x, y, z, k): (f64, f64, f64, f64)| {
                if part["shape"] != "box" {
                    return false;
                }
                let at = |n: usize| number(&part["at"][n]) * k;
                let h = |n: usize| number(&part["size"][n]) * k;
                let (a, b, d) = project(x + at(0), y + at(1), z + at(2));
                d > pz
                    && (a - px).abs() < h(0) * c.abs() + h(2) * s.abs()
                    && (b - py).abs() < h(1) * cp + h(2) * sp
            };
            if let Some(n) = doc["nodes"]
                .as_array()
                .and_then(|ns| ns.iter().find(|n| covers(n, (0., 0., 0., 1.))))
            {
                issues.push(issue("possible_face_cover", &n["id"]));
            }
            for prop in tracks.iter().filter(|a| a["kind"] == "custom") {
                if let Some(p) = pose(prop)
                    && prop["parts"]
                        .as_array()
                        .is_some_and(|ps| ps.iter().any(|part| covers(part, p)))
                {
                    issues.push(issue("possible_face_cover", &prop["id"]));
                    break;
                }
            }
        }
    }
    issues
}
