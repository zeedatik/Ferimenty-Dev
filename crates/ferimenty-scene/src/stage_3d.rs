//! Staging shared by the engine and the app: bounds, automatic framing,
//! per-scene initial state and checks for flashes at the start of a shot.
use super::{num, xyz};
use serde_json::{Value as V, json};

type P = [f64; 3];
const PITCH: f64 = 0.21;
/// Shots shorter than this flash on screen.
pub const MIN_FRAMES: f64 = 5.;

/// Screen area left free for characters: [x0, x1, y0, y1] as canvas fractions.
/// The bottom band is reserved for subtitles.
pub fn safe_area(w: f64, h: f64) -> [f64; 4] {
    let aspect = w / h.max(1.);
    let side = if aspect < 0.8 { 0.045 } else { 0.07 };
    // Vertical captions sit at 70-76 % of the height.
    let bottom = if aspect < 0.8 {
        0.695
    } else if aspect < 1.25 {
        0.76
    } else {
        0.80
    };
    [side, 1. - side, 0.10, bottom]
}

/// Target and zoom that keep a box of half extents `half` (screen aligned, in
/// scene units) centred on `center` inside the safe area of a `w`x`h` canvas.
pub fn frame_box(center: P, half: [f64; 2], yaw: f64, [w, h]: [f64; 2]) -> (P, f64) {
    let base = (w / 4.85).min(h / 3.05);
    let [x0, x1, y0, y1] = safe_area(w, h);
    let zoom = ((x1 - x0) * w / (2. * half[0].max(0.05) * base))
        .min((y1 - y0) * h / (2. * half[1].max(0.05) * base))
        .clamp(0.2, 4.);
    // Spare height goes above: feet rest just over the subtitles and the set shows.
    let middle = h * (y0 + y1) * 0.5;
    let low = h * y1 - half[1] * base * zoom;
    let lift = (h * 0.5 - middle.max(low)) / (base * zoom);
    let (s, c) = yaw.to_radians().sin_cos();
    let (ps, pc) = PITCH.sin_cos();
    (
        [
            center[0] - lift * ps * s,
            center[1] - lift * pc,
            center[2] + lift * ps * c,
        ],
        zoom,
    )
}

/// Pose channels of a track at time `t`: the key layout without the time.
fn pose(t: &V, time: f64) -> Option<[f64; 7]> {
    sample(t, time)
}
pub(super) fn sample<const N: usize>(t: &V, time: f64) -> Option<[f64; N]> {
    let keys = t["keys"].as_array().filter(|k| !k.is_empty())?;
    let j = keys.partition_point(|k| k[0].as_f64().unwrap_or(0.) < time);
    let get = |k: &V, i: usize| k[i].as_f64().unwrap_or(0.);
    Some(std::array::from_fn(|i| {
        let point = |q: usize| (get(&keys[q], 0), get(&keys[q], i));
        if t["smooth"] == true {
            return super::flow(time, j, keys.len(), point);
        }
        let (a, x) = point(j.saturating_sub(1));
        let (b, y) = point(j.min(keys.len() - 1));
        let u = ((time - a) / (b - a).max(1e-6)).clamp(0., 1.);
        x + (y - x) * u * u * (3. - 2. * u)
    }))
}

fn grow(b: &mut (P, P), lo: P, hi: P) {
    for i in 0..3 {
        b.0[i] = b.0[i].min(lo[i]);
        b.1[i] = b.1[i].max(hi[i]);
    }
}
const EMPTY: (P, P) = ([f64::MAX; 3], [f64::MIN; 3]);

/// Local box of a performance track at scale 1, feet at the origin.
pub fn local_bounds(t: &V) -> (P, P) {
    match t["kind"].as_str() {
        Some("block") => ([-0.68, 0., -0.3], [0.68, 1.76, 0.3]),
        Some("egg") => ([-0.15, -0.21, -0.15], [0.15, 0.21, 0.15]),
        Some("bird") => ([-0.4, -0.34, -0.3], [0.4, 0.55, 0.33]),
        _ => {
            let mut b = EMPTY;
            for p in t["parts"].as_array().into_iter().flatten() {
                let (Ok(mut at), Ok(mut size)) = (xyz(&p["at"]), xyz(&p["size"])) else {
                    continue;
                };
                match p["anchor"].as_str() {
                    Some("left" | "right") => continue,
                    Some("head") => at[1] += 1.45,
                    _ => {}
                }
                if p["rot"].is_array() {
                    size = [size.into_iter().fold(0., f64::max); 3];
                }
                grow(
                    &mut b,
                    std::array::from_fn(|i| at[i] - size[i]),
                    std::array::from_fn(|i| at[i] + size[i]),
                );
            }
            if t["stride"].is_array() {
                let width = t["stride"][1].as_f64().unwrap_or(0.2);
                let floor =
                    t["stride"][0].as_f64().unwrap_or(0.) - t["stride"][2].as_f64().unwrap_or(0.);
                grow(&mut b, [-width, floor, -0.1], [width, floor, 0.1]);
            }
            if let Ok([y, w, len]) = xyz(&t["arms"]) {
                let reach = w + len * 0.65;
                grow(&mut b, [-reach, y - len, -0.1], [reach, y, 0.1]);
            }
            if b.0[0] > b.1[0] {
                b = ([-0.2; 3], [0.2; 3]);
            }
            b
        }
    }
}

/// World corners of a track at time `t`. None when it is hidden.
pub fn corners(t: &V, time: f64) -> Option<Vec<P>> {
    if t["visible"] == false {
        return None;
    }
    let k = pose(t, time)?;
    let scale = k[4] * t["size"].as_f64().unwrap_or(1.);
    if scale < 0.002 {
        return None;
    }
    let lift = t["lift"].as_f64().unwrap_or(0.);
    let (lo, hi) = local_bounds(t);
    let (ys, yc) = k[5].to_radians().sin_cos();
    let (rs, rc) = k[6].to_radians().sin_cos();
    Some(
        (0..8)
            .map(|i| {
                let p: P = std::array::from_fn(|a| if i >> a & 1 == 0 { lo[a] } else { hi[a] });
                let y = p[1] + lift;
                let (x, y) = (p[0] * rc - y * rs, p[0] * rs + y * rc);
                [
                    k[1] + scale * (x * yc + p[2] * ys),
                    k[2] + scale * y,
                    k[3] + scale * (p[2] * yc - x * ys),
                ]
            })
            .collect(),
    )
}

/// Corners of a static node and its children. Rotations are approximated.
fn node_corners(nodes: &[V], id: &str) -> Vec<P> {
    let mut world: std::collections::HashMap<&str, (P, f64, bool, bool)> = Default::default();
    let mut out = vec![];
    for n in nodes {
        let name = n["id"].as_str().unwrap_or_default();
        let parent = n["parent"]
            .as_str()
            .and_then(|p| world.get(p))
            .copied()
            .unwrap_or(([0.; 3], 1., false, false));
        let at = xyz(&n["at"]).unwrap_or([0.; 3]);
        let at: P = std::array::from_fn(|i| parent.0[i] + at[i] * parent.1);
        let scale = parent.1 * n["scale"].as_f64().unwrap_or(1.);
        let hidden = parent.2 || n["visible"] == false;
        let inside = parent.3 || name == id;
        world.insert(name, (at, scale, hidden, inside));
        if inside
            && !hidden
            && let Ok(size) = xyz(&n["size"])
        {
            for i in 0..8 {
                out.push(std::array::from_fn(|a| {
                    at[a] + size[a] * scale * if i >> a & 1 == 0 { -1. } else { 1. }
                }));
            }
        }
    }
    out
}

/// Replaces `camera.fit: [ids]` with a target, a zoom and the box the engine
/// uses to redo the calculation for the real canvas.
pub(super) fn fit(
    doc: &V,
    camera: &mut V,
    from: f64,
    until: f64,
    canvas: [f64; 2],
) -> Result<(), String> {
    let Some(names) = camera.get("fit").and_then(V::as_array).cloned() else {
        return Ok(());
    };
    if names.first().is_some_and(V::is_number) {
        return Ok(());
    }
    let help = r#"Escribe "fit":["id1","id2"] con ids visibles de performance o nodes"#;
    if names.is_empty() {
        return Err(help.into());
    }
    let empty = vec![];
    let tracks = doc["performance"].as_array().unwrap_or(&empty);
    let nodes = doc["nodes"].as_array().unwrap_or(&empty);
    let mut points = vec![];
    for name in &names {
        let name = name.as_str().ok_or(help)?;
        let before = points.len();
        if let Some(t) = tracks.iter().find(|t| t["id"] == name) {
            for i in 0..=16 {
                let time = from + (until - from) * f64::from(i) / 16.;
                points.extend(corners(t, time).into_iter().flatten());
            }
        } else if nodes.iter().any(|n| n["id"] == name) {
            points.extend(node_corners(nodes, name));
        } else {
            return Err(format!("fit: no existe «{name}». {help}"));
        }
        if points.len() == before {
            return Err(format!(
                "fit: «{name}» está oculto en ese plano. Quítalo de fit o hazlo visible"
            ));
        }
    }
    let mut b = EMPTY;
    for &p in &points {
        grow(&mut b, p, p);
    }
    let center: P = std::array::from_fn(|i| (b.0[i] + b.1[i]) * 0.5);
    let yaw = camera["yaw"].as_f64().unwrap_or(0.);
    let (s, c) = yaw.to_radians().sin_cos();
    let (ps, pc) = PITCH.sin_cos();
    let mut half = [0.05f64; 2];
    for p in &points {
        let [x, y, z] = std::array::from_fn(|i| p[i] - center[i]);
        half[0] = half[0].max((x * c + z * s).abs());
        half[1] = half[1].max((y * pc - (z * c - x * s) * ps).abs());
    }
    let round = |v: f64| (v * 1000.).round() / 1000.;
    let (target, zoom) = frame_box(center, half, yaw, canvas);
    camera["target"] = json!(target.map(round));
    camera["zoom"] = json!(round(zoom));
    camera["fit"] = json!([
        round(half[0].min(40.)),
        round(half[1].min(40.)),
        round(center[0]),
        round(center[1]),
        round(center[2])
    ]);
    Ok(())
}

/// Both ends use `fit`: the camera follows the group from its first to its last
/// pose. If the group leaves that path midway (a jump, a dodge) both ends frame
/// the whole span instead, so nobody gets cut off.
pub(super) fn fit_pair(
    doc: &V,
    from: &mut V,
    to: &mut V,
    start: f64,
    end: f64,
    canvas: [f64; 2],
) -> Result<(), String> {
    let requested = (from.clone(), to.clone());
    fit(doc, from, start, start, canvas)?;
    fit(doc, to, end, end, canvas)?;
    let value = |camera: &V, i: usize| camera["fit"][i].as_f64().unwrap_or(0.);
    let mut inside = true;
    for step in 1..16 {
        let u = f64::from(step) / 16.;
        let time = start + (end - start) * u;
        let mut now = requested.1.clone();
        fit(doc, &mut now, time, time, canvas)?;
        let eased = u * u * (3. - 2. * u);
        let mix = |i| value(from, i) * (1. - eased) + value(to, i) * eased;
        let yaw = now["yaw"].as_f64().unwrap_or(0.).to_radians();
        let across = (value(&now, 2) - mix(2)) * yaw.cos() + (value(&now, 4) - mix(4)) * yaw.sin();
        let above = value(&now, 3) - mix(3);
        inside &= across.abs() + value(&now, 0) <= mix(0) * 1.08 + 0.05
            && above.abs() + value(&now, 1) <= mix(1) * 1.08 + 0.05;
    }
    if !inside {
        (*from, *to) = requested;
        fit(doc, from, start, end, canvas)?;
        fit(doc, to, start, end, canvas)?;
    }
    Ok(())
}

/// `direct.initial`: state applied from frame 0, also to inherited tracks and nodes.
pub(super) fn initial(doc: &mut V, list: &V) -> Result<(), String> {
    const HELP: &str =
        r#"Escribe "initial":{"id":{"at":[x,y,z],"yaw":0,"scale":1,"visible":false}}"#;
    for (id, state) in list.as_object().ok_or(HELP)? {
        let state = state.as_object().ok_or(HELP)?;
        let mut found = false;
        if let Some(t) = doc["performance"]
            .as_array_mut()
            .and_then(|ts| ts.iter_mut().find(|t| t["id"] == id.as_str()))
        {
            found = true;
            for (name, value) in state {
                if name == "visible" {
                    t["visible"] = json!(value.as_bool().ok_or(HELP)?);
                    continue;
                }
                let key = t["keys"][0]
                    .as_array_mut()
                    .filter(|k| k.len() >= 5)
                    .ok_or_else(|| format!("{id}: falta su pose en keys"))?;
                match name.as_str() {
                    "at" => {
                        for (i, v) in xyz(value)?.into_iter().enumerate() {
                            key[i + 1] = json!(v);
                        }
                    }
                    "scale" => key[4] = json!(num(value)?),
                    "yaw" | "roll" => {
                        let i = if name == "yaw" { 5 } else { 6 };
                        if key.len() <= i {
                            key.resize(i + 1, json!(0));
                        }
                        key[i] = json!(num(value)?);
                    }
                    _ => return Err(format!("{id}: «{name}» no vale en una pista. {HELP}")),
                }
            }
        }
        if let Some(n) = doc["nodes"]
            .as_array_mut()
            .and_then(|ns| ns.iter_mut().find(|n| n["id"] == id.as_str()))
        {
            found = true;
            for (name, value) in state {
                if !matches!(name.as_str(), "at" | "rot" | "scale" | "visible") {
                    return Err(format!("{id}: un nodo admite at, rot, scale y visible"));
                }
                n[name] = value.clone();
            }
        }
        if !found {
            return Err(format!(
                "initial: no existe «{id}» en performance ni en nodes. {HELP}"
            ));
        }
    }
    Ok(())
}

fn weights(shots: &[V]) -> Vec<f64> {
    let w: Vec<f64> = shots
        .iter()
        .map(|s| s["weight"].as_f64().unwrap_or(1.))
        .collect();
    let total: f64 = w.iter().sum::<f64>().max(1e-9);
    w.into_iter().map(|w| w / total).collect()
}

/// Reject an opening shot so short that it only serves to move things into place.
pub(super) fn reject_flashes(doc: &V, seconds: Option<f64>, cuts: bool) -> Result<(), String> {
    let Some(shots) = doc["shots"].as_array().filter(|s| s.len() > 1) else {
        return Ok(());
    };
    // Without the real duration only reject what flashes in shots of up to 6 s.
    let frames = seconds.map_or(200., |s| s * 30.);
    for (i, share) in weights(shots).into_iter().enumerate() {
        let moves = shots[i]["changes"]
            .as_array()
            .is_some_and(|c| !c.is_empty());
        if (cuts || i == 0 && moves) && share * frames < MIN_FRAMES - 0.01 {
            return Err(format!(
                "El plano {} dura menos de {MIN_FRAMES} cuadros ({:.1}% de la escena). \
                 Para colocar u ocultar objetos desde el cuadro 0 escribe \
                 \"direct\":{{\"initial\":{{\"id\":{{\"at\":[x,y,z],\"visible\":false}}}}}} y borra ese plano",
                i + 1,
                share * 100.
            ));
        }
    }
    Ok(())
}

/// Problems worth telling the author, for a scene of `seconds` at `fps`.
/// Root props animated from underground often miss the word they should illustrate.
/// Keep this advisory: a character breaking through the ground can be intentional.
pub fn late_entries(doc: &V) -> Vec<(usize, String)> {
    let mut height = std::collections::HashMap::new();
    for node in doc["nodes"].as_array().into_iter().flatten() {
        if node["parent"].is_null()
            && node["visible"] != false
            && let Some(id) = node["id"].as_str()
        {
            height.insert(id, node["at"][1].as_f64().unwrap_or(0.));
        }
    }
    let mut hints = vec![];
    for (i, shot) in doc["shots"].as_array().into_iter().flatten().enumerate() {
        let mut late = vec![];
        for change in shot["changes"].as_array().into_iter().flatten() {
            let (Some(id), Some(y)) = (change["id"].as_str(), change["at"][1].as_f64()) else {
                continue;
            };
            let Some(previous) = height.get_mut(id) else {
                continue;
            };
            let middle = (*previous + y) * 0.5 + change["jump"].as_f64().unwrap_or_default();
            if *previous < -1.05 && middle < -1.05 && y > -1.05 && late.len() < 5 {
                late.push(id);
            }
            *previous = y;
        }
        if !late.is_empty() {
            hints.push((i,format!("Plano {}: el centro de {} sigue bajo el suelo a mitad de plano. Si debe verse antes, revisa su posición inicial y el tiempo de entrada.",i+1,late.join(", "))));
        }
    }
    hints
}

pub fn lint(doc: &V, seconds: f64, fps: f64) -> Vec<String> {
    let frames = (seconds * fps).max(1.);
    let mut out: Vec<_> = late_entries(doc)
        .into_iter()
        .map(|(_, hint)| hint)
        .collect();
    let empty = vec![];
    let shots = doc["shots"].as_array().unwrap_or(&empty);
    let mut start = 0.;
    for (i, share) in weights(shots).into_iter().enumerate() {
        if share * frames < MIN_FRAMES - 0.01 {
            out.push(format!(
                "shots[{i}] dura {:.0} cuadros (mínimo {MIN_FRAMES}). Une el plano o usa direct.initial",
                share * frames
            ));
        }
        if start * frames < MIN_FRAMES {
            for change in shots[i]["changes"].as_array().into_iter().flatten() {
                let id = &change["id"];
                let node = doc["nodes"]
                    .as_array()
                    .and_then(|n| n.iter().find(|n| n["id"] == *id));
                let hidden = node.is_some_and(|n| n["visible"] == false);
                let from = node.and_then(|n| xyz(&n["at"]).ok()).unwrap_or([0.; 3]);
                let jumps = xyz(&change["at"]).is_ok_and(|to| {
                    let d: f64 = (0..3).map(|a| (to[a] - from[a]).powi(2)).sum();
                    d.sqrt() > 0.3 && share * frames < MIN_FRAMES * 2.
                });
                if jumps && !hidden {
                    out.push(format!(
                        "shots[{i}]: {id} salta al inicio. Pon su posición en direct.initial"
                    ));
                }
            }
        }
        start += share;
    }
    for t in doc["performance"].as_array().into_iter().flatten() {
        let (Some(first), Some(keys)) = (pose(t, 0.), t["keys"].as_array()) else {
            continue;
        };
        if t["visible"] == false || first[4] < 0.002 {
            continue;
        }
        let jumps = keys.iter().any(|k| {
            let time = k[0].as_f64().unwrap_or(0.);
            time > 0.
                && time * frames < MIN_FRAMES
                && (1..4)
                    .map(|i| (k[i].as_f64().unwrap_or(0.) - first[i]).powi(2))
                    .sum::<f64>()
                    .sqrt()
                    > 0.5
        });
        if jumps {
            out.push(format!(
                "{} salta en los primeros {MIN_FRAMES} cuadros. Pon su posición en keys[0] o direct.initial",
                t["id"]
            ));
        }
    }
    out
}
