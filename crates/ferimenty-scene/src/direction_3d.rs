//! Compile high-level cues into the same seekable v2 tracks used by hand-authored shots.
use serde_json::{Value as V, json};

#[path = "actions_3d.rs"]
mod actions;
#[path = "props_3d.rs"]
mod props;
#[allow(unused_imports)]
pub use props::wrist;
#[path = "stage_3d.rs"]
mod stage;
#[allow(unused_imports)] // the standalone engine only needs part of this API
pub use stage::{MIN_FRAMES, corners, frame_box, late_entries, lint, local_bounds, safe_area};

fn num(x: &V) -> Result<f64, String> {
    x.as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "Falta un número en la dirección".into())
}
fn xyz(x: &V) -> Result<[f64; 3], String> {
    Ok([num(&x[0])?, num(&x[1])?, num(&x[2])?])
}
fn span(c: &V) -> Result<(f64, f64), String> {
    let get = |key: &str, default| c.get(key).map_or(Ok(default), num);
    let (a, b) = (get("from", 0.)?, get("until", 1.)?);
    if a < 0. || b > 1. || b - a < 0.01 {
        return Err("Usa 0 ≤ from < until ≤ 1".into());
    }
    Ok((a, b))
}
fn track<'a>(tracks: &'a mut [V], id: &V) -> Result<&'a mut V, String> {
    tracks
        .iter_mut()
        .find(|t| id.is_string() && t["id"] == *id)
        .ok_or_else(|| format!("Pista inexistente {id}"))
}
fn start(t: &V) -> Result<Vec<V>, String> {
    t["keys"][0]
        .as_array()
        .filter(|a| a.len() >= 5)
        .cloned()
        .ok_or_else(|| format!("Falta la pose inicial de {}", t["id"]))
}
/// Merge by stable id. Freeze the last pose, never replay old gestures or speech.
pub fn inherit(doc: &mut V, base: &V) -> Result<(), String> {
    if base["v"] != 2 || doc["v"] != 2 {
        return Err("reuse requiere dos escenas v2".into());
    }
    let inherit_nodes = doc.get("nodes").is_none();
    for field in [
        "background",
        "ground",
        "effects",
        "lighting",
        "nodes",
        "meshes",
    ] {
        if doc.get(field).is_none() && base.get(field).is_some() {
            doc[field] = base[field].clone();
        }
    }
    // Changes are local to the parent. Persist their endpoints, not transient jump/swing.
    if inherit_nodes && let Some(nodes) = doc["nodes"].as_array_mut() {
        let mut by_id: std::collections::HashMap<_, _> = nodes
            .iter_mut()
            .filter_map(|n| Some((n["id"].as_str()?.to_owned(), n)))
            .collect();
        for (index, shot) in base["shots"].as_array().into_iter().flatten().enumerate() {
            if base["shot"].as_u64().is_some_and(|k| index as u64 > k) {
                break;
            }
            for change in shot["changes"].as_array().into_iter().flatten() {
                if let Some(node) = change["id"].as_str().and_then(|id| by_id.get_mut(id)) {
                    for key in ["at", "rot", "scale"] {
                        if let Some(v) = change.get(key) {
                            node[key] = v.clone();
                        }
                    }
                }
            }
        }
    }
    let mut cast = base["performance"].as_array().cloned().unwrap_or_default();
    for t in &mut cast {
        let mut key = t["keys"]
            .as_array()
            .and_then(|v| v.last())
            .cloned()
            .ok_or("Falta pose previa")?;
        if !key.is_array() || key.as_array().unwrap().is_empty() {
            return Err("Pose previa inválida".into());
        }
        key[0] = json!(0);
        t["keys"] = json!([key]);
        if let Some(mut face) = t["face"]
            .as_array()
            .and_then(|v| v.last())
            .cloned()
            .filter(V::is_object)
        {
            face["at"] = json!(0);
            t["face"] = json!([face]);
        }
        if let Some(m) = t.as_object_mut() {
            m.remove("dialogue");
            m.remove("gait");
            m.remove("smooth");
            m.remove("speech");
        }
    }
    if let Some(ids) = doc.get("omit").and_then(V::as_array) {
        cast.retain(|t| !ids.contains(&t["id"]))
    }
    if let Some(items) = doc.get("performance").and_then(V::as_array) {
        for patch in items {
            if let Some(t) = cast.iter_mut().find(|v| v["id"] == patch["id"]) {
                t.as_object_mut()
                    .ok_or("Pista inválida")?
                    .extend(patch.as_object().ok_or("Revisión inválida")?.clone());
            } else {
                cast.push(patch.clone())
            }
        }
    }
    doc["performance"] = V::Array(cast);
    if let Some(m) = doc.as_object_mut() {
        m.remove("reuse");
        m.remove("omit");
    }
    Ok(())
}
// Monotone Hermite interpolation. Limit tangents at extrema, holds and cuts.
pub fn flow(t: f64, j: usize, len: usize, point: impl Fn(usize) -> (f64, f64)) -> f64 {
    if j == 0 || j >= len {
        return point(j.min(len - 1)).1;
    }
    let (a, x) = point(j - 1);
    let (b, y) = point(j);
    let dt = (b - a).max(1e-9);
    let u = ((t - a) / dt).clamp(0., 1.);
    let slope = (y - x) / dt;
    let tangent = |i: usize| {
        let (c, z) = point(i);
        let s = if c < a {
            (x - z) / (a - c)
        } else {
            (z - y) / (c - b).max(1e-9)
        };
        if s * slope <= 0. {
            0.
        } else {
            2. * s * slope / (s + slope)
        }
    };
    let left = if j > 1 { tangent(j - 2) } else { 0. };
    let right = if j + 1 < len { tangent(j + 1) } else { 0. };
    x + (y - x) * u * u * (3. - 2. * u) + dt * u * (1. - u) * ((1. - u) * left - u * right)
}

/// `direct.place`: stand next to another actor and, optionally, look at one.
fn place(doc: &mut V, list: &V) -> Result<(), String> {
    const HELP: &str = r#"Escribe "place":[{"id":"B","right_of":"A","gap":0.15,"facing":"A"}] (near, left_of, right_of)"#;
    let tracks = doc["performance"].as_array_mut().ok_or(HELP)?;
    for item in list.as_array().ok_or(HELP)? {
        let find = |tracks: &[V], id: &V| {
            tracks
                .iter()
                .position(|t| t["id"] == *id)
                .ok_or_else(|| format!("place: {id} no es una pista. {HELP}"))
        };
        let own = find(tracks, &item["id"])?;
        let width = |t: &V| {
            let (lo, hi) = local_bounds(t);
            let k = t["keys"][0][4].as_f64().unwrap_or(1.) * t["size"].as_f64().unwrap_or(1.);
            (hi[0] - lo[0]) * 0.5 * k
        };
        let gap = item.get("gap").map_or(Ok(0.15), num)?;
        for (key, side) in [("near", 0.), ("left_of", -1.), ("right_of", 1.)] {
            let Some(other) = item.get(key) else { continue };
            let other = find(tracks, other)?;
            let x = num(&tracks[other]["keys"][0][1])?;
            let side: f64 = match side {
                0. if num(&tracks[own]["keys"][0][1])? < x => -1.,
                0. => 1.,
                s => s,
            };
            let x = x + side * (width(&tracks[own]) + width(&tracks[other]) + gap);
            let z = tracks[other]["keys"][0][3].clone();
            for k in tracks[own]["keys"].as_array_mut().ok_or(HELP)? {
                k[1] = json!(x);
                k[3] = z.clone();
            }
        }
        if let Some(target) = item.get("facing") {
            let target = find(tracks, target)?;
            let dx = num(&tracks[target]["keys"][0][1])? - num(&tracks[own]["keys"][0][1])?;
            let dz = num(&tracks[target]["keys"][0][3])? - num(&tracks[own]["keys"][0][3])?;
            let yaw = dx.atan2(dz).to_degrees().clamp(-75., 75.);
            for k in tracks[own]["keys"].as_array_mut().ok_or(HELP)? {
                let k = k.as_array_mut().ok_or(HELP)?;
                if k.len() < 6 {
                    k.resize(6, json!(0));
                }
                k[5] = json!(yaw);
            }
        }
    }
    Ok(())
}

fn garden(doc: &mut V, g: &V) -> Result<(), String> {
    let [x, y, z] = xyz(&g["at"])?;
    let width = num(&g["width"])?;
    let count = g["count"]
        .as_u64()
        .filter(|n| (1..=24).contains(n))
        .ok_or("garden.count 1..24")?;
    if !(0.1..=20.).contains(&width) {
        return Err("garden.width 0.1..20".into());
    }
    let nodes = doc["nodes"].as_array_mut().ok_or("garden necesita nodes")?;
    if nodes.len() + 5 * count as usize > MAX_NODES {
        return Err("garden añade cinco nodos por grupo. Reduce count para no superar 384".into());
    }
    for i in 0..count {
        let phase = (i as f64 + 1.) * 2.39996;
        let h = 0.13 + 0.055 * phase.cos();
        let px = x + width * ((i as f64 + 0.5 + 0.22 * phase.sin()) / count as f64 - 0.5);
        let pz = z + 0.06 * phase.cos();
        let mut leaf = |j, at: [f64; 3], size: [f64; 3], angle: f64, color: &str| {
            nodes.push(json!({"id":format!("garden_{i}_{j}"),"shape":"ball","at":at,"size":size,"rot":[0,0,angle],"color":color}))
        };
        for (j, c) in ["#267A56", "#7CBF45", "#409854"].iter().enumerate() {
            let dir = j as f64 - 1.;
            leaf(
                j,
                [px + dir * h * 0.65, y + h * 0.54, pz + dir * 0.04],
                [0.046, h, 0.042],
                -dir * 54. + phase.sin() * 9.,
                c,
            );
        }
        leaf(
            3,
            [px, y + h * 1.6, pz + 0.04],
            [0.077, 0.074, 0.045],
            0.,
            ["#F46B53", "#FFF3BF", "#FFB62D"][i as usize % 3],
        );
        leaf(4, [px, y + h * 1.62, pz + 0.083], [0.031; 3], 0., "#FFCF40");
    }
    Ok(())
}

fn street(doc: &mut V, s: &V) -> Result<(), String> {
    let [x, y, z] = xyz(&s["at"])?;
    let count = s["count"]
        .as_u64()
        .filter(|n| (1..=6).contains(n))
        .ok_or("street.count 1..6")?;
    let nodes = doc["nodes"].as_array_mut().ok_or("street necesita nodes")?;
    let detail = s["detail"] == true;
    if nodes.len() + count as usize * (if detail { 36 } else { 24 }) > MAX_NODES {
        return Err("street añade 24 nodos por casa o 36 con detail. Reduce count".into());
    }
    for i in 0..count {
        let cx = x + (i as f64 - (count - 1) as f64 / 2.) * 3.2;
        let mut j = 0;
        let mut add = |a: f64, b: f64, c: f64, w: f64, h: f64, d: f64, color: &str| {
            nodes.push(json!({"id":format!("street_{i}_{j}"),"shape":"brick","at":[cx+a,y+b,z+c],"size":[w,h,d],"color":color}));
            j += 1;
        };
        let h = 4.6 + [0., 0.7, 0.28][i as usize % 3];
        add(
            0.,
            h / 2.,
            0.,
            1.58,
            h / 2.,
            0.8,
            ["#F4A366", "#69CABF", "#D57DA0", "#97A1DC"][i as usize % 4],
        );
        add(0., h, 0., 1.6, 0.1, 0.91, "#FFF1C9");
        add(0.85, h + 0.28, 0., 0.22, 0.26, 0.24, "#A85443");
        add(0., 0.85, 0.82, 0.47, 0.85, 0.04, "#603D50");
        add(0.31, 0.79, 0.89, 0.05, 0.05, 0.04, "#FFBE43");
        for side in [-0.8, 0.8] {
            for floor in [2.49, 3.87] {
                add(side, floor, 0.82, 0.49, 0.55, 0.04, "#FFF1C9");
                add(
                    side,
                    floor,
                    0.87,
                    0.42,
                    0.48,
                    0.02,
                    if floor > 3. && i % 2 == 0 {
                        "#FFD67C"
                    } else {
                        "#386283"
                    },
                );
                add(side, floor, 0.91, 0.025, 0.49, 0.02, "#FFECCA");
                add(side, floor - 0.55, 0.91, 0.55, 0.06, 0.14, "#FFF1C9");
            }
        }
        for n in -1..=1 {
            add(
                n as f64 * 0.5,
                1.75,
                1.03,
                0.25,
                0.09,
                0.27,
                if n == 0 { "#FFF6D2" } else { "#DB4653" },
            );
        }
        if detail {
            // Lower façade, tiled pavement, lantern and a window box.
            add(0., 0.035, 1.33, 1.59, 0.035, 0.55, "#DABDA8");
            add(0., 0.075, 1.87, 1.59, 0.055, 0.07, "#FFF0D1");
            add(0., 0.115, 1.02, 0.59, 0.06, 0.23, "#BA7862");
            add(-1.12, 1.16, 0.84, 0.34, 0.44, 0.055, "#324C68");
            add(-1.12, 1.16, 0.91, 0.025, 0.44, 0.025, "#FFDBB0");
            add(-1.12, 0.72, 1.0, 0.4, 0.1, 0.16, "#AE5546");
            for n in -1..=1 {
                add(
                    -1.12 + n as f64 * 0.22,
                    0.89,
                    1.02,
                    0.12,
                    0.10,
                    0.11,
                    if n == 0 { "#FBD452" } else { "#469D73" },
                );
            }
            add(0.87, 1.43, 0.96, 0.12, 0.04, 0.14, "#423447");
            add(0.87, 1.27, 0.98, 0.09, 0.13, 0.09, "#FFE38B");
            add(0.87, 1.11, 0.98, 0.11, 0.04, 0.11, "#423447");
        }
    }
    Ok(())
}

fn focus_point(t: &V, time: f64, offset: [f64; 3]) -> Result<([f64; 3], f64), String> {
    let keys = t["keys"]
        .as_array()
        .filter(|k| !k.is_empty())
        .ok_or("focus requiere keys")?;
    for k in keys {
        for a in 0..5 {
            num(&k[a])?;
        }
    }
    let j = keys.partition_point(|k| k[0].as_f64().unwrap() < time);
    let at = |n: usize| {
        let p = |i: usize| (keys[i][0].as_f64().unwrap(), keys[i][n].as_f64().unwrap());
        if t["smooth"] == true {
            return flow(time, j, keys.len(), p);
        }
        let (a, x) = p(j.saturating_sub(1));
        let (b, y) = p(j.min(keys.len() - 1));
        let u = ((time - a) / (b - a).max(1e-6)).clamp(0., 1.);
        x + (y - x) * u * u * (3. - 2. * u)
    };
    let scale = at(4);
    Ok((
        std::array::from_fn(|i| at(i + 1) + offset[i] * scale),
        scale,
    ))
}

const MAX_NODES: usize = 1024;

pub fn compile(doc: &mut V) -> Result<(), String> {
    let Some(d) = doc.as_object_mut().and_then(|m| m.remove("direct")) else {
        return stage::reject_flashes(doc, None, false);
    };
    if doc["v"] != 2 || !d.is_object() {
        return Err("direct requiere v2".into());
    }
    if let Some(g) = d.get("garden") {
        garden(doc, g)?;
    }
    if let Some(s) = d.get("street") {
        street(doc, s)?;
    }
    if let Some(list) = d.get("initial") {
        stage::initial(doc, list)?;
    }
    if let Some(list) = d.get("place") {
        place(doc, list)?;
    }
    let seconds = d.get("seconds").map(num).transpose()?;
    // Canvas used to precompute automatic framing. The engine redoes it at render time.
    let canvas = match d.get("aspect").and_then(V::as_str) {
        None | Some("9:16") => [1080., 1920.],
        Some("16:9") => [1920., 1080.],
        Some("1:1") => [1080., 1080.],
        _ => return Err(r#"direct.aspect admite "9:16", "16:9" o "1:1""#.into()),
    };
    let empty = json!([]);
    if d.get("actions").is_some() && !doc["performance"].is_array() {
        return Err("Faltan pistas".into());
    }
    if !doc["performance"].is_array() {
        doc["performance"] = json!([]);
    }
    let tracks = doc["performance"].as_array_mut().ok_or("Faltan pistas")?;
    let actions = d.get("actions").unwrap_or(&empty);
    let actions = actions
        .as_array()
        .filter(|a| a.len() <= 48)
        .ok_or("Máximo 48 acciones")?;
    // End of the last move of each track, so that moves can be chained in order.
    let mut used = std::collections::HashMap::<String, f64>::new();
    for c in actions.iter().filter(|c| !props::handles(c)) {
        let (a, b) = span(c)?;
        let id = &c["id"];
        let name = id.as_str().unwrap_or_default().to_string();
        let previous = used.insert(name, b);
        let op = c["op"].as_str().unwrap_or_default();
        // Aimed actions need only the target's keys, never its mesh or the full cast.
        let aim = if actions::OPS.contains(&op) && c.get("target").is_some() {
            tracks
                .iter()
                .find(|o| o["id"] == c["target"])
                .map(|t| t["keys"].clone())
        } else {
            None
        };
        let t = track(tracks, id)?;
        // Keys of earlier moves, which the new one extends.
        let mut head = vec![];
        let mut k = start(t)?;
        if let Some(end) = previous {
            if a < end - 1e-9 || op == "pull" {
                return Err(format!(
                    "Acciones duplicadas para {id}: se encadenan si cada from empieza en el until anterior o después"
                ));
            }
            head = t["keys"].as_array().cloned().unwrap_or_default();
            k = head
                .last()
                .and_then(V::as_array)
                .cloned()
                .ok_or("Falta la pose anterior")?;
            if matches!(op, "walk" | "run") && t["gait"].is_array() {
                return Err(format!("{id}: solo un walk o run por pista y escena"));
            }
        } else if actions::OPS.contains(&op) && a > 0. {
            head = vec![V::Array(k.clone())];
        }
        k[0] = json!(a);
        let join = |mut head: Vec<V>, keys: Vec<V>| {
            let last = head.last().and_then(|k| k[0].as_f64()).unwrap_or(-1.);
            head.extend(
                keys.into_iter()
                    .filter(|k| k[0].as_f64().unwrap_or(0.) > last + 1e-6),
            );
            if head.len() > 128 {
                return Err("Demasiadas claves en una pista. Reduce acciones".to_string());
            }
            Ok(V::Array(head))
        };
        let pos = [num(&k[1])?, num(&k[2])?, num(&k[3])?];
        match c["op"].as_str() {
            Some(op) if actions::OPS.contains(&op) => {
                let keys = actions::keys(aim.as_ref(), t, c, &k, a, b)?;
                t["keys"] = join(head, keys)?;
                t["smooth"] = json!(true);
            }
            Some("run" | "walk") => {
                let creature = t["kind"] == "custom" && t["stride"].is_array();
                if t["kind"] != "block" && !creature {
                    return Err("run y walk requieren block o custom con stride".into());
                }
                let end = xyz(&c["to"])?;
                let (dx, dz) = (end[0] - pos[0], end[2] - pos[2]);
                let dist = dx.hypot(dz);
                if dist < 0.01 {
                    return Err("Falta avance horizontal".into());
                }
                let running = c["op"] == "run";
                let step_len = if creature {
                    num(&t["stride"][2])? * num(&k[4])? * if running { 0.9 } else { 0.64 }
                } else if running {
                    0.54
                } else {
                    0.36
                };
                let steps = (dist / step_len).round().clamp(2., 14.) as usize;
                let mut keys = vec![];
                let lead = c["lead"] != false;
                let through = c["through"] == true;
                let yaw = c.get("yaw").map(num).transpose()?.unwrap_or_else(|| {
                    let heading = dx.atan2(dz).to_degrees();
                    // A drawn character keeps its face towards the camera.
                    if t["face_at"].is_array() {
                        heading.clamp(-58., 58.)
                    } else {
                        heading
                    }
                });
                let scale = num(&k[4])?;
                if lead {
                    keys.push(V::Array(k.clone()));
                    keys.push(json!([
                        a + (b - a) * 0.09,
                        pos[0] - 0.06 * dx / dist,
                        pos[1] - 0.04,
                        pos[2] - 0.06 * dz / dist,
                        scale,
                        yaw,
                        -6,
                        22,
                        16,
                        11,
                        -10,
                        -7
                    ]));
                }
                for i in 0..=steps * 4 {
                    let u = i as f64 / (steps * 4) as f64;
                    let phase = u * steps as f64 * std::f64::consts::PI;
                    let amp = (if through {
                        1.
                    } else {
                        ((1. - u) * steps as f64).min(1.)
                    }) * (if lead {
                        (u * steps as f64 + 0.25).min(1.)
                    } else {
                        1.
                    });
                    let leg = phase.cos() * amp * if running { 32. } else { 20. };
                    let lift =
                        phase.sin().powi(2) * amp * scale * if running { 0.082 } else { 0.024 };
                    let time = a + (b - a) * if lead { 0.15 + 0.85 * u } else { u };
                    keys.push(json!([
                        time,
                        pos[0] + dx * u,
                        pos[1] + (end[1] - pos[1]) * u + lift,
                        pos[2] + dz * u,
                        scale,
                        yaw,
                        -amp * (if running { 6. } else { 2. }) * yaw.to_radians().sin()
                            + phase.cos() * amp * 1.7,
                        10.,
                        10.,
                        leg,
                        -leg,
                        amp * phase.sin() * 3.
                    ]));
                }
                if let Some(after) = c.get("after") {
                    for key in after.as_array().ok_or("after requiere claves")? {
                        if num(&key[0])? <= b {
                            return Err("after debe ir después de until".into());
                        }
                        keys.push(key.clone());
                    }
                }
                t["gait"] = json!([a, b]);
                t["smooth"] = json!(true);
                t["keys"] = join(head, keys)?;
            }
            Some("drop") => {
                let end = xyz(&c["to"])?;
                let h = pos[1] - end[1];
                if h <= 0. {
                    return Err("drop requiere destino más bajo".into());
                }
                let mut keys = vec![];
                for (u, v) in [
                    (0., 0.),
                    (0.16, -0.035),
                    (0.3, 0.),
                    (0.48, 0.21),
                    (0.65, 0.65),
                    (0.75, 1.),
                    (0.83, 0.94),
                    (0.92, 1.),
                    (0.96, 0.99),
                    (1., 1.),
                ] {
                    k[0] = json!(a + u * (b - a));
                    for j in 0..3 {
                        k[j + 1] = json!(pos[j] + v * (end[j] - pos[j]));
                    }
                    keys.push(V::Array(k.clone()));
                }
                t["smooth"] = json!(true);
                t["keys"] = join(head, keys)?;
            }
            Some("move") => {
                let end = xyz(&c["to"])?;
                let first = k.clone();
                k[0] = json!(b);
                for j in 0..3 {
                    k[j + 1] = json!(end[j]);
                }
                t["keys"] = join(head, vec![V::Array(first), V::Array(k)])?;
            }
            Some("pull") => {
                // Unit avatar, right arm, handle centered on local +Y around a Z hinge.
                if t["kind"] != "block" || num(&k[4])? != 1. {
                    return Err("pull requiere block a escala 1".into());
                }
                let target = &c["target"];
                let taken = target.as_str().unwrap_or_default().to_string();
                if used.insert(taken, 1.).is_some() {
                    return Err("El mecanismo ya tiene una acción".into());
                }
                let lever = track(tracks, target)?;
                let pivot = start(lever)?;
                let (x, y, z) = (num(&pivot[1])?, num(&pivot[2])?, num(&pivot[3])?);
                let handle = lever["parts"]
                    .as_array()
                    .and_then(|ps| ps.iter().find(|p| p["shape"] == "ball"))
                    .ok_or("Falta empuñadura esférica")?;
                let [hx, r, hz] = xyz(&handle["at"])?;
                if hx != 0.
                    || hz != 0.
                    || r <= 0.
                    || num(&pivot[4])? != 1.
                    || lever["kind"] != "custom"
                {
                    return Err("Pivote de escala 1 y empuñadura en +Y".into());
                }
                let angle = num(&c["angle"])?;
                let initial = pivot.get(6).and_then(V::as_f64).unwrap_or(0.);
                if (angle - initial).abs() > 150. || (angle - initial).abs() < 5. {
                    return Err("Giro fuera de 5..150 grados".into());
                }
                let mut actor = vec![];
                let mut hinge = vec![];
                if a > 0. {
                    k[0] = json!(0);
                    actor.push(V::Array(k));
                }
                for i in 0..=24 {
                    let u = i as f64 / 24.;
                    let time = a + (b - a) * u;
                    let deg = initial + (angle - initial) * u * u * (3. - 2. * u);
                    let theta = deg.to_radians();
                    let dy = y + r * theta.cos() - 0.14;
                    if dy.abs() > 0.51 {
                        return Err(format!(
                            "{} no alcanza {} en t={time:.2}. Ajusta el pivote.",
                            id, target
                        ));
                    }
                    let arm = (-dy / 0.53).acos();
                    let foot = x - r * theta.sin() - 0.49 - 0.53 * arm.sin();
                    actor.push(json!([
                        time,
                        foot,
                        -1.05,
                        z,
                        1,
                        0,
                        0,
                        18. + 25. * u,
                        arm.to_degrees(),
                        0,
                        0,
                        -7. * u
                    ]));
                    hinge.push(json!([time, x, y, z, 1, 0, deg]));
                }
                if let Some(grip) = c.get("grip") {
                    let time = num(grip)?;
                    if time <= 0. || time >= a {
                        return Err("grip debe preceder al tirón".into());
                    }
                    let mut pose = actor[1].clone();
                    pose[0] = json!(time);
                    actor.insert(1, pose);
                }
                lever["keys"] = V::Array(hinge);
                track(tracks, id)?["keys"] = V::Array(actor);
                if let Some(links) = c.get("links") {
                    for link in links
                        .as_array()
                        .filter(|v| v.len() <= 16)
                        .ok_or("Máximo 16 enlaces")?
                    {
                        let name = &link["id"];
                        let taken = name.as_str().unwrap_or_default().to_string();
                        if used.insert(taken, 1.).is_some() {
                            return Err("Un enlace ya tiene acción".into());
                        }
                        let part = track(tracks, name)?;
                        let p = start(part)?;
                        let delta = xyz(&link["delta"])?;
                        let turn = link.get("turn").map(num).transpose()?.unwrap_or(0.);
                        let roll = p.get(6).and_then(V::as_f64).unwrap_or(0.);
                        let lag = link["lag"].as_f64().unwrap_or(0.);
                        if !(0.0..=1.).contains(&lag) || b + lag > 1. {
                            return Err("El enlace termina fuera de la toma".into());
                        }
                        let mut keys = vec![];
                        for i in 0..=24 {
                            let u = i as f64 / 24.;
                            let mut q = p.clone();
                            q[0] = json!(a + lag + (b - a) * u);
                            for j in 0..3 {
                                q[j + 1] =
                                    json!(num(&p[j + 1])? + delta[j] * u * u * (3. - 2. * u));
                            }
                            if turn != 0. {
                                if q.len() < 7 {
                                    q.resize(7, json!(0));
                                }
                                q[6] = json!(roll + turn * u * u * (3. - 2. * u));
                            }
                            keys.push(V::Array(q));
                        }
                        part["keys"] = V::Array(keys);
                    }
                }
            }
            _ => {
                return Err(
                    "Usa walk, run, drop, move, pull, punch, kick, jump, dodge, shake, fall o spin"
                        .into(),
                );
            }
        }
    }
    props::compile(tracks, actions, &used)?;
    if let Some(list) = d.get("cuts") {
        if doc.get("shots").is_some() || d.get("camera").is_some() {
            return Err("Elige solo una dirección de cámara: cuts, shots o camera".into());
        }
        let cuts = list
            .as_array()
            .filter(|a| (1..=12).contains(&a.len()))
            .ok_or("cuts requiere 1..12 planos")?;
        let mut shots = vec![];
        for (i, c) in cuts.iter().enumerate() {
            let at = num(&c["at"])?;
            let next = if let Some(v) = cuts.get(i + 1) {
                num(&v["at"])?
            } else {
                1.
            };
            if (i == 0 && at != 0.) || next - at < 0.01 || !c["to"].is_object() {
                return Err(format!(
                    "Plano {} inválido. Empieza en 0, usa at crecientes y cámara to",
                    i + 1
                ));
            }
            let mut to = c["to"].clone();
            let mut from = c.get("from").unwrap_or(&to).clone();
            if c.get("from").is_some() && from["fit"].is_array() && to["fit"].is_array() {
                stage::fit_pair(doc, &mut from, &mut to, at, next, canvas)?;
            } else {
                for camera in [&mut from, &mut to] {
                    stage::fit(doc, camera, at, next, canvas)?;
                }
            }
            let role = match c.get("purpose") {
                Some(v) => v.as_str().ok_or("purpose debe ser texto")?,
                None => "action",
            };
            if !matches!(role, "effect" | "look" | "reveal" | "reaction" | "action") {
                return Err("purpose inválido".into());
            }
            if let Some(id) = c.get("focus") {
                let t = track(
                    doc["performance"].as_array_mut().ok_or("Faltan pistas")?,
                    id,
                )?;
                let off = if let Some(v) = c.get("offset") {
                    xyz(v)?
                } else if t["kind"] == "block" {
                    [0., 1.45, 0.]
                } else {
                    [0.; 3]
                };
                if t["visible"] == false {
                    return Err(format!(
                        "Plano {}: {id} invisible en {role}, está oculto",
                        i + 1
                    ));
                }
                if matches!(role, "effect" | "reveal")
                    && focus_point(
                        t,
                        if role == "effect" {
                            at
                        } else {
                            (at + next) * 0.5
                        },
                        off,
                    )?
                    .1 < 0.002
                {
                    return Err(format!("Plano {}: {id} invisible en {role}", i + 1));
                }
                for (cam, time) in [(&mut from, at), (&mut to, next)] {
                    if !cam.is_object() {
                        return Err("focus requiere cámaras válidas".into());
                    }
                    if cam.get("target").is_none() {
                        cam["target"] = json!(focus_point(t, time, off)?.0);
                    }
                }
            } else if matches!(role, "effect" | "reveal") {
                return Err("effect y reveal requieren focus de performance".into());
            }
            let mut shot = json!({"weight":next-at,"camera_from":from,"camera":to});
            for key in ["focus", "purpose", "changes", "linear"] {
                if let Some(v) = c.get(key) {
                    shot[key] = v.clone();
                }
            }
            shots.push(shot);
        }
        doc["shots"] = V::Array(shots);
        stage::reject_flashes(doc, seconds, true)?;
    }
    if let Some(camera) = d.get("camera") {
        if doc.get("shots").is_some() {
            return Err("Elige shots o direct.camera".into());
        }
        let mut to = camera["to"].clone();
        let mut from = camera.get("from").unwrap_or(&to).clone();
        if !from.is_object() || !to.is_object() {
            return Err("Cámara sin origen o destino".into());
        }
        if camera.get("from").is_some() && from["fit"].is_array() && to["fit"].is_array() {
            stage::fit_pair(doc, &mut from, &mut to, 0., 1., canvas)?;
        } else {
            for camera in [&mut from, &mut to] {
                stage::fit(doc, camera, 0., 1., canvas)?;
            }
        }
        doc["shots"] = json!([{"camera_from":from,"camera":to}]);
    }
    stage::reject_flashes(doc, seconds, false)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pull_tracks_hand_links_and_rejects_unreachable_grips() {
        let mut doc = json!({"v":2,"performance":[
            {"id":"a","kind":"block","keys":[[0,-1,-1.05,0,1]]},
            {"id":"b","kind":"custom","keys":[[0,0,0,0,1]],"parts":[{"shape":"ball","at":[0,0.4,0]}]},
            {"id":"c","kind":"custom","keys":[[0,0,0,0,1]]}],
            "direct":{"actions":[{"op":"pull","id":"a","target":"b","from":0.4,"grip":0.2,"until":0.8,"angle":90,"links":[{"id":"c","lag":0.1,"delta":[0,1,0]}]}]}});
        let mut far = doc.clone();
        far["performance"][1]["keys"][0][2] = json!(2);
        assert!(compile(&mut far).is_err());
        compile(&mut doc).unwrap();
        let t = &doc["performance"];
        assert_eq!(t[2]["keys"][0][0], 0.5);
        for i in 0..24 {
            for j in 0..100 {
                let interp = |track: usize, k: usize, col: usize| {
                    let keys = &t[track]["keys"];
                    let a = num(&keys[k][col]).unwrap();
                    a + (num(&keys[k + 1][col]).unwrap() - a) * j as f64 / 100.
                };
                let x = interp(0, i + 2, 1);
                let arm = interp(0, i + 2, 8).to_radians();
                let angle = interp(1, i, 6).to_radians();
                assert!(
                    (x + 0.49 + 0.53 * arm.sin() + 0.4 * angle.sin())
                        .hypot(0.14 - 0.53 * arm.cos() - 0.4 * angle.cos())
                        < 0.002
                );
            }
        }
    }
    #[test]
    fn reuse_freezes_final_state_and_silences_dialogue() {
        let base = json!({"v":2,"nodes":[],"performance":[{"id":"a","keys":[[0,0,0,0,1],[1,2,0,0,1]],"dialogue":true,"face":[{"at":1,"mood":"happy"}]},{"id":"b","keys":[[0,0,0,0,1]]}]});
        let mut d = json!({"v":2,"reuse":"s01","omit":["b"]});
        inherit(&mut d, &base).unwrap();
        assert_eq!(
            d["performance"],
            json!([{"id":"a","keys":[[0,2,0,0,1]],"face":[{"at":0,"mood":"happy"}]}])
        );
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;
    #[test]
    fn cuts_hold_and_preserve_the_performance_clock() {
        let mut doc = json!({"v":2,"performance":[],"direct":{"cuts":[{"at":0,"to":{"zoom":1}},{"at":0.375,"from":{"zoom":3},"to":{"zoom":4}}]}});
        let mut bad = doc.clone();
        bad["direct"]["cuts"][1]["at"] = json!(0);
        assert!(compile(&mut bad).is_err());
        compile(&mut doc).unwrap();
        assert_eq!(doc["shots"][0]["weight"], 0.375);
        assert_eq!(doc["shots"][1]["weight"], 0.625);
        assert_eq!(doc["shots"][1]["camera_from"]["zoom"], 3);
    }
    #[test]
    fn curve_is_bounded_and_keeps_speed_at_pass_through_keys() {
        let p = [
            (0., 0.),
            (0.2, 2.),
            (0.4, 4.),
            (0.6, 4.),
            (0.8, 2.),
            (1., 0.),
        ];
        let sample = |t| flow(t, p.partition_point(|x| x.0 < t), p.len(), |q| p[q]);
        for w in p.windows(2) {
            for i in 0..1000 {
                let v = sample(w[0].0 + 0.2 * i as f64 / 1000.);
                assert!(v >= w[0].1.min(w[1].1) - 1e-9 && v <= w[0].1.max(w[1].1) + 1e-9);
            }
        }
        assert!((sample(0.2001) - sample(0.1999)) > 0.0019);
    }
    #[test]
    fn locomotion_lands_at_target_and_prepares_first_step() {
        let mut d = json!({"v":2,"nodes":[],"performance":[{"kind":"block","id":"a","keys":[[0,0,0,0,1]]}],"direct":{"garden":{"at":[0,0,-1],"width":5,"count":3},"actions":[{"op":"run","id":"a","from":0,"until":1,"to":[3,0,0]}]}});
        compile(&mut d).unwrap();
        let k = d["performance"][0]["keys"].as_array().unwrap();
        assert!(k[1][1].as_f64().unwrap() < 0.);
        assert_eq!(k.last().unwrap()[1], 3.);
        assert_eq!(d["nodes"].as_array().unwrap().len(), 15);
        let mut next = json!({"v":2,"reuse":"s01"});
        inherit(&mut next, &d).unwrap();
        assert!(next["performance"][0].get("gait").is_none());
        assert_eq!(next["nodes"], d["nodes"]);
    }
    #[test]
    fn drop_preloads_and_rebounds() {
        let mut d = json!({"v":2,"performance":[{"id":"a","keys":[[0,0,1,0,1]]}],"direct":{"actions":[{"op":"drop","id":"a","from":0,"until":1,"to":[0,-1,0]}]}});
        compile(&mut d).unwrap();
        let k = &d["performance"][0]["keys"];
        assert!(n(&k[1][2]) > 1. && n(&k[6][2]) > n(&k[5][2]));
        assert_eq!(k[9][2], -1.);
        fn n(x: &V) -> f64 {
            x.as_f64().unwrap()
        }
    }
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    #[test]
    fn camera_follows_generated_motion_and_places_the_face() {
        let mut doc = json!({"v":2,"nodes":[],"performance":[{"id":"hero","kind":"block","keys":[[0,0,0,0,1]]}],
        "direct":{"actions":[{"op":"run","id":"hero","from":0,"until":1,"to":[3,0,0]}],
        "street":{"at":[0,0,-3],"count":3},"cuts":[{"at":0,"purpose":"effect","focus":"hero","to":{"zoom":2}}]}});
        compile(&mut doc).unwrap();
        assert_eq!(doc["nodes"].as_array().unwrap().len(), 72);
        let shot = &doc["shots"][0];
        assert_eq!(shot["camera_from"]["target"][1], 1.45);
        assert_eq!(shot["camera"]["target"][0].as_f64(), Some(3.));
        assert_eq!(shot["purpose"], "effect");
    }
    #[test]
    fn hidden_opening_and_missing_subject_are_rejected() {
        let d = json!({"v":2,"performance":[{"id":"toy","kind":"custom","keys":[[0,0,0,0,0],[0.5,0,0,0,1]]}],
         "direct":{"cuts":[{"at":0,"purpose":"effect","focus":"toy","to":{}}]}});
        assert!(compile(&mut d.clone()).unwrap_err().contains("invisible"));
        let mut reveal = d;
        reveal["direct"]["cuts"][0]["purpose"] = json!("reveal");
        let mut bad = reveal.clone();
        bad["direct"]["cuts"][0]["focus"] = json!("missing");
        assert!(compile(&mut bad).is_err());
        compile(&mut reveal).unwrap();
    }
}

#[cfg(test)]
mod prop_continuity {
    use super::*;
    #[test]
    fn cuts_move_nodes_and_reuse_keeps_final_local_pose() {
        let mut doc = json!({"v":2,"nodes":[{"id":"lid","at":[0,-3,1]}],"direct":{"cuts":[
            {"at":0,"to":{},"changes":[{"id":"lid","at":[0,0,1],"swing":[0,10,0]}]},
            {"at":0.6,"to":{},"linear":true,"changes":[{"id":"lid","rot":[90,0,0]}]}]}});
        compile(&mut doc).unwrap();
        assert_eq!(doc["shots"][1]["linear"], true);
        assert!(
            lint(&doc, 5., 30.)
                .iter()
                .any(|w| w.contains("lid") && w.contains("suelo"))
        );
        let mut next = json!({"v":2});
        inherit(&mut next, &doc).unwrap();
        assert_eq!(
            next["nodes"][0],
            json!({"id":"lid","at":[0,0,1],"rot":[90,0,0]})
        );
        let mut replace = json!({"v":2,"nodes":[]});
        inherit(&mut replace, &doc).unwrap();
        assert_eq!(replace["nodes"], json!([]));
    }
}
