//! World-space motion, hand proximity and projected framing on the v2 timeline.
use serde_json::{Value as V, json};
type P = [f64; 3];
fn n(v: &V) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn xyz(v: &V) -> P {
    [n(&v[0]), n(&v[1]), n(&v[2])]
}
fn distance(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}
/// La pose tal como se ve: con el tamaño y la elevación de la pista; oculta vale escala 0.
fn pose(track: &V, t: f64) -> [f64; 12] {
    let mut k = key_pose(track, t);
    if track["visible"] == false {
        k[4] = 0.;
    }
    k[4] *= track["size"].as_f64().unwrap_or(1.);
    k[2] += k[4] * n(&track["lift"]);
    k
}
fn key_pose(track: &V, t: f64) -> [f64; 12] {
    let Some(k) = track["keys"].as_array().filter(|a| !a.is_empty()) else {
        return [0.; 12];
    };
    let j = k.partition_point(|v| n(&v[0]) < t);
    if track["smooth"] == true {
        return std::array::from_fn(|i| {
            ferimenty_scene::direction_3d::flow(t, j, k.len(), |q| (n(&k[q][0]), n(&k[q][i])))
        });
    }
    let (a, b) = (&k[j.saturating_sub(1)], &k[j.min(k.len() - 1)]);
    let u = ((t - n(&a[0])) / (n(&b[0]) - n(&a[0])).max(1e-6)).clamp(0., 1.);
    let u = u * u * (3. - 2. * u);
    std::array::from_fn(|i| n(&a[i]) * (1. - u) + n(&b[i]) * u)
}
fn world(k: &[f64; 12], [x, y, z]: P) -> P {
    let (s, c) = k[6].to_radians().sin_cos();
    let (x, y) = (x * c - y * s, x * s + y * c);
    let (s, c) = k[5].to_radians().sin_cos();
    [
        k[1] + k[4] * (x * c + z * s),
        k[2] + k[4] * y,
        k[3] + k[4] * (z * c - x * s),
    ]
}
/// Caja local de la pista (centro y semiejes), con piernas y brazos dibujados.
fn bounds(t: &V) -> (P, P) {
    let (low, high) = ferimenty_scene::direction_3d::local_bounds(t);
    (
        std::array::from_fn(|a| (low[a] + high[a]) * 0.5),
        std::array::from_fn(|a| (high[a] - low[a]) * 0.5),
    )
}
fn face_point(t: &V) -> P {
    if t["face_at"].is_array() {
        xyz(&t["face_at"])
    } else {
        [0., 1.45, 0.25]
    }
}
fn parts(t: &V) -> Vec<(P, P)> {
    if t["face_at"].is_array() {
        return vec![bounds(t)];
    }
    match t["kind"].as_str() {
        Some("egg") => vec![([0.; 3], [0.15, 0.205, 0.15])],
        Some("bird") => vec![([0., 0.06, 0.], [0.39, 0.45, 0.31])],
        Some("block") => vec![([0., 0.84, 0.], [0.65, 0.86, 0.27])],
        _ => t["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .take(24)
            .map(|p| (xyz(&p["at"]), xyz(&p["size"])))
            .collect(),
    }
}
pub(super) fn camera_pose(v: &V) -> [f64; 5] {
    let [x, y, z] = xyz(&v["target"]);
    [x, y, z, n(&v["yaw"]), v["zoom"].as_f64().unwrap_or(1.)]
}
pub(super) fn camera(doc: &V, t: f64) -> [f64; 5] {
    let shots = doc["shots"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let weight = |s: &V| s["weight"].as_f64().unwrap_or(1.).max(0.01);
    let mut at = t * shots.iter().map(weight).sum::<f64>();
    let read = camera_pose;
    let mut end = read(&V::Null);
    for shot in shots {
        if shot["camera"].is_object() {
            end = read(&shot["camera"])
        }
        if at < weight(shot) {
            let start = shot.get("camera_from").map(read).unwrap_or(end);
            return std::array::from_fn(|i| start[i] + (end[i] - start[i]) * at / weight(shot));
        }
        at -= weight(shot)
    }
    end
}
fn project(cam: [f64; 5], size: [f64; 2], p: P) -> [f64; 2] {
    let (s, c) = cam[3].to_radians().sin_cos();
    let [x, y, z] = std::array::from_fn(|i| p[i] - cam[i]);
    let scale = (size[0] / 4.85).min(size[1] / 3.05) * cam[4];
    [
        0.5 + (x * c + z * s) * scale / size[0],
        0.5 - (y * 0.21f64.cos() - (z * c - x * s) * 0.21f64.sin()) * scale / size[1],
    ]
}
fn visible([x, y]: [f64; 2]) -> bool {
    (0.0..=1.).contains(&x) && (0.0..=1.).contains(&y)
}
fn hand_gap(k: &[f64; 12], hand: P, center: P, half: P) -> f64 {
    let [x, y, z] = std::array::from_fn(|i| (hand[i] - k[i + 1]) / k[4]);
    let (s, c) = k[5].to_radians().sin_cos();
    let (x, z) = (x * c - z * s, x * s + z * c);
    let (s, c) = k[6].to_radians().sin_cos();
    let local = [x * c + y * s, y * c - x * s, z];
    let gap: P = std::array::from_fn(|i| ((local[i] - center[i]).abs() - half[i]).max(0.));
    distance(gap, [0.; 3]) * k[4]
}
/// ¿Alguna parte de alguno de estos personajes entra en cuadro en algún momento?
pub(crate) fn any_visible(doc: &V, cast: &[&V], size: [f64; 2]) -> bool {
    (0..=32).any(|i| {
        let t = i as f64 / 32.;
        let cam = camera(doc, t);
        cast.iter().any(|actor| {
            let k = pose(actor, t);
            let (middle, half) = bounds(actor);
            let corner = |mask: usize| {
                std::array::from_fn(|a| {
                    middle[a]
                        + if mask & (1 << a) == 0 {
                            half[a]
                        } else {
                            -half[a]
                        }
                })
            };
            k[4] > 0.01
                && (0..8)
                    .map(corner)
                    .chain([middle, face_point(actor)])
                    .any(|p| visible(project(cam, size, world(&k, p))))
        })
    })
}
pub(crate) fn measure(doc: &V, plan: &V) -> Result<V, String> {
    let Some(ts) = doc["performance"].as_array() else {
        return Ok(V::Null);
    };
    let stage = &plan["staging"];
    let shot = &plan["visual"]["shot"];
    let size = [
        plan["canvas"][0].as_f64().unwrap_or(1920.).max(1.),
        plan["canvas"][1].as_f64().unwrap_or(1080.).max(1.),
    ];
    let get = |id: &V| {
        ts.iter()
            .find(|t| id.is_string() && (t["id"] == *id || t["bind"] == *id))
            .ok_or_else(|| format!("Falta la pista {id} de staging. Usa su id en performance."))
    };
    let movers = plan["movers"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut travel = stage["travel"].as_array().cloned().unwrap_or_default();
    for m in movers.iter().filter(|m| m["kind"] == "action") {
        if m["what"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase()
            .split(|c: char| !c.is_alphabetic())
            .any(|w| {
                matches!(
                    w,
                    "camina"
                        | "corre"
                        | "atraviesa"
                        | "walks"
                        | "runs"
                        | "cruza"
                        | "avanza"
                        | "retrocede"
                        | "huye"
                )
            })
        {
            travel.push(m["piece"].clone())
        }
    }
    let mut report = json!({"shot":shot,"travel":{},"contacts":[]});
    let mut cast = serde_json::Map::new();
    for actor in ts
        .iter()
        .filter(|a| a["kind"] == "block" || a["face_at"].is_array())
    {
        let Some(id) = actor["id"].as_str() else {
            continue;
        };
        let mut extent = 0f64;
        let mut body = 0;
        let mut face = 0;
        let mut origin = None;
        for i in 0..=16 {
            let time = i as f64 / 16.;
            let k = pose(actor, time);
            if k[4] < 0.01 {
                continue;
            }
            let cam = camera(doc, time);
            let root = world(&k, [0.; 3]);
            extent = extent.max(distance(*origin.get_or_insert(root), root));
            if visible(project(cam, size, world(&k, face_point(actor)))) {
                face += 1;
            }
            let (middle, half) = bounds(actor);
            let head = if actor["face_at"].is_array() {
                middle[1] + half[1]
            } else {
                1.70
            };
            if visible(project(cam, size, root))
                && visible(project(cam, size, world(&k, [0., head, 0.])))
            {
                body += 1;
            }
        }
        if origin.is_some() {
            cast.insert(
                id.into(),
                json!({"root_excursion":extent,"full_body_samples":body,"face_samples":face}),
            );
        }
    }
    if !cast.is_empty()
        && (shot == "full_body" || shot == "wide")
        && !cast.values().any(|v| n(&v["full_body_samples"]) >= 4.)
    {
        report["framing_hint"] = json!(
            "No se ve una figura de pies a cabeza en cuatro muestras. Revisa el zoom y el centro del plano."
        );
    }
    report["cast"] = V::Object(cast);
    for id in travel {
        let actor = get(&id)?;
        let mut points = vec![];
        let mut span = 0f64;
        for i in 0..=32 {
            let t = i as f64 / 32.;
            let k = pose(actor, t);
            let root = world(&k, [0.; 3]);
            if k[4] > 0.01 && visible(project(camera(doc, t), size, world(&k, [0., 0.84, 0.]))) {
                for p in &points {
                    span = span.max(distance(*p, root))
                }
                points.push(root);
            }
        }
        if span < 0.35 {
            return Err(format!(
                "{id} recorre {span:.2} unidades visibles. Mueve la raíz XYZ al menos 0.35 con walk o keys y mantén el torso en cuadro."
            ));
        }
        report["travel"][id.as_str().unwrap()] = json!(span);
    }
    let focus = stage.get("focus").or_else(|| {
        movers
            .iter()
            .find(|m| m["kind"] == "object" && shot == "detail")
            .map(|m| &m["piece"])
    });
    if shot == "detail" && focus.is_none() {
        return Err("El plano detail necesita staging.focus en plan_scene_motion con el id del objeto de performance.".into());
    }
    if let Some(id) = focus {
        let obj = get(id)?;
        let shapes = [bounds(obj)];
        let mut count = 0;
        let mut best = 0f64;
        let minimum = if shot == "detail" { 0.28 } else { 0.07 };
        for i in 0..=16 {
            let t = i as f64 / 16.;
            let k = pose(obj, t);
            if k[4] < 0.01 {
                continue;
            }
            let cam = camera(doc, t);
            let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for (at, h) in &shapes {
                for mask in 0..8 {
                    let p = project(
                        cam,
                        size,
                        world(
                            &k,
                            std::array::from_fn(|a| {
                                at[a] + if mask & (1 << a) == 0 { h[a] } else { -h[a] }
                            }),
                        ),
                    );
                    for q in 0..2 {
                        low[q] = low[q].min(p[q]);
                        high[q] = high[q].max(p[q]);
                    }
                }
            }
            let center: [f64; 2] = std::array::from_fn(|a| (low[a] + high[a]) * 0.5);
            let fraction = |a: usize| (high[a].min(1.) - low[a].max(0.)).max(0.);
            if !visible(center) || fraction(0).min(fraction(1)) < 0.015 {
                continue;
            }
            let span = fraction(0).max(fraction(1));
            best = best.max(span);
            if span >= minimum
                && (shot != "detail" || center.iter().all(|x| (0.20..=0.80).contains(x)))
            {
                count += 1
            }
        }
        if count < 4 {
            return Err(format!(
                "{id} ocupa como máximo {:.0}% del encuadre y cumple {count}/17 muestras. Céntralo con target y zoom para que alcance {:.0}% en al menos 4 muestras.",
                100. * best,
                100. * minimum
            ));
        }
        report["focus"] = json!({"id":id,"max_visible_span":best,"samples_ok":count});
    }
    for link in stage["contacts"].as_array().into_iter().flatten() {
        let (a, b) = (get(&link["actor"])?, get(&link["target"])?);
        if (a["kind"] != "block" && !a["arms"].is_array()) || a["id"] == b["id"] {
            return Err("El contacto necesita un actor con brazos y otra pista.".into());
        }
        let shapes = parts(b);
        let mut best = 1e4f64;
        let mut time = 0.;
        for i in 0..=64 {
            let t = i as f64 / 64.;
            let (ka, kb) = (pose(a, t), pose(b, t));
            if ka[4].min(kb[4]) < 0.01 {
                continue;
            }
            for right in [false, true] {
                let Some(hand) = ferimenty_scene::direction_3d::wrist(a, t, right) else {
                    continue;
                };
                if !visible(project(camera(doc, t), size, hand)) {
                    continue;
                }
                for &(at, h) in &shapes {
                    let gap = hand_gap(&kb, hand, at, h);
                    if gap < best {
                        best = gap;
                        time = t;
                    }
                }
            }
        }
        if best > 0.12 {
            return Err(format!(
                "{} no alcanza {} en cámara. Acerca la mano al objeto a ≤0.12 unidades. Revisa XYZ, brazo y profundidad.",
                a["id"], b["id"]
            ));
        }
        report["contacts"]
            .as_array_mut()
            .unwrap()
            .push(json!({"actor":a["id"],"target":b["id"],"gap":best,"at":time}));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> V {
        json!({"shots":[{"camera":{"zoom":1}}],"performance":[
  {"id":"vera","kind":"block","keys":[[0,-1.02,-1.05,0,1,0,0,0,0],[1,-1.02,-1.05,0,1,0,0,0,90]]},
  {"id":"button","kind":"custom","keys":[[0,0,0.14,0,1]],"parts":[{"at":[0,0,0],"size":[0.2,0.13,0.1]}]}]})
    }
    #[test]
    fn detail_needs_centered_object_with_duration() {
        let p = json!({"visual":{"shot":"detail"},"staging":{"focus":"button"}});
        let mut d = sample();
        assert!(measure(&d, &p).is_err());
        d["shots"][0]["camera"]["zoom"] = json!(5);
        assert_eq!(measure(&d, &p).unwrap()["focus"]["samples_ok"], 17);
        d["shots"][0]["camera"]["target"] = json!([1, 0, 0]);
        assert!(measure(&d, &p).is_err());
        d["shots"] = json!([{"weight":9,"camera":{"zoom":1}},{"weight":1,"camera":{"zoom":5}}]);
        assert!(measure(&d, &p).is_err());
    }
    #[test]
    fn travel_ignores_pan_and_arm_rotation() {
        let mut d = sample();
        let p = json!({"movers":[{"kind":"action","piece":"vera","what":"Vera corre al botón"}]});
        d["shots"][0]["camera_from"] = json!({"target":[-1,0,0]});
        assert!(measure(&d, &p).is_err());
        d["performance"][0]["keys"][0][1] = json!(-2.);
        assert!(measure(&d, &p).is_ok());
        d["shots"][0] = json!({"camera":{"target":[6,0,0]}});
        assert!(measure(&d, &p).is_err());
    }
    #[test]
    fn contact_requires_depth_and_visibility() {
        let p = json!({"staging":{"contacts":[{"actor":"vera","target":"button"}]}});
        let mut d = sample();
        assert_eq!(measure(&d, &p).unwrap()["contacts"][0]["gap"], 0.);
        d["performance"][1]["keys"][0][3] = json!(1);
        assert!(measure(&d, &p).is_err());
        d["performance"][1]["keys"][0][3] = json!(0);
        d["shots"][0]["camera"]["target"] = json!([-6, 0, 0]);
        assert!(measure(&d, &p).is_err());
    }
    #[test]
    #[ignore = "requiere proyecto local"]
    fn staging_project() {
        let dir = std::path::PathBuf::from(std::env::var_os("STAGING_PROJECT").unwrap());
        let load =
            |s: &str| serde_json::from_slice::<V>(&std::fs::read(dir.join(s)).unwrap()).unwrap();
        let mut plan = load("arte/movimiento.json");
        let visual = load("arte/plan.json");
        let mut rejected = vec![];
        for i in 1..=4 {
            let scene = format!("s{i:02}");
            let doc = load(&format!("assets/3d/b{i:02}.json"));
            plan[&scene]["visual"] = visual[&scene].clone();
            let r = measure(&doc, &plan[&scene]);
            println!(
                "{scene} {}",
                r.as_ref().map_or_else(|e| e.clone(), V::to_string)
            );
            if r.is_err() {
                rejected.push(scene)
            }
        }
        assert_eq!(
            rejected.join(","),
            std::env::var("STAGING_REJECT").unwrap_or_default()
        );
    }
}

/// Quick framing check. This does not account for occluders or test the final pixels.
pub(crate) fn focus_check(doc: &V, shot: &V, start: f32, end: f32, size: (u32, u32)) -> V {
    let Some(id) = shot["focus"].as_str() else {
        return V::Null;
    };
    let Some(actor) = doc["performance"]
        .as_array()
        .and_then(|a| a.iter().find(|t| t["id"] == id))
    else {
        return json!("missing");
    };
    let size = [size.0 as f64, size.1 as f64];
    let pieces = parts(actor);
    let samples = [0.0, 0.25, 0.5, 0.75, 0.99].map(|u| {
        let t = start as f64 + (end - start) as f64 * u;
        let k = pose(actor, t);
        if k[4] < 0.002 {
            return false;
        }
        let cam = camera(doc, t);
        let inside = |point| visible(project(cam, size, world(&k, point)));
        if actor["kind"] == "block" && matches!(shot["purpose"].as_str(), Some("look" | "reaction"))
        {
            return inside([0., 1.45, 0.]);
        }
        if actor["face_at"].is_array()
            && matches!(shot["purpose"].as_str(), Some("look" | "reaction"))
        {
            return inside(face_point(actor));
        }
        if pieces.is_empty() {
            inside([0.; 3])
        } else {
            pieces.iter().any(|(pos, _)| inside(*pos))
        }
    });
    let critical = if shot["purpose"] == "effect" { 0 } else { 2 };
    json!({"in_frame":samples.iter().filter(|v|**v).count(),"samples":5,"check_framing":!samples[critical]})
}

#[test]
fn focus_check_detects_a_missed_reveal() {
    let mut d = json!({"performance":[{"id":"toy","kind":"custom","keys":[[0,0,0,0,1]],"parts":[{"at":[0,0,0]}]}],"shots":[{"camera":{"target":[8,0,0]},"purpose":"reveal","focus":"toy"}]});
    assert_eq!(
        focus_check(&d, &d["shots"][0], 0., 1., (360, 640))["check_framing"],
        true
    );
    d["shots"][0]["camera"]["target"] = json!([0, 0, 0]);
    assert_eq!(
        focus_check(&d, &d["shots"][0], 0., 1., (360, 640))["in_frame"],
        5
    );
}

/// Advisory only. Sample each shot independently, including cuts absent from a contact sheet.
pub(crate) fn composition(doc: &V, plan: &V, (w, h): (u32, u32), captions: bool) -> Vec<String> {
    let (Some(tracks), Some(shots)) = (doc["performance"].as_array(), doc["shots"].as_array())
    else {
        return vec![];
    };
    let size = [w as f64, h as f64];
    let line = ferimenty_scene::direction_3d::safe_area(size[0], size[1])[3];
    let weight = |s: &V| s["weight"].as_f64().unwrap_or(1.).max(0.01);
    let total = shots.iter().map(weight).sum::<f64>();
    let mut start = 0.;
    let mut hints = vec![];
    for (i, shot) in shots.iter().enumerate() {
        let duration = weight(shot) / total;
        let focus = shot["focus"]
            .as_str()
            .or_else(|| plan["staging"]["focus"].as_str());
        let mut caption = None;
        let mut cut = None;
        let mut empty = 0;
        for f in [0.12, 0.5, 0.88] {
            let t = start + duration * f;
            let cam = camera(doc, t);
            let mut bottom: f64 = 0.;
            for actor in tracks {
                let Some(id) = actor["id"].as_str() else {
                    continue;
                };
                let subject = focus.is_some_and(|s| s == id || actor["bind"] == s);
                let person = actor["kind"] == "block" || actor["face_at"].is_array();
                let Some(corners) = ferimenty_scene::direction_3d::corners(actor, t) else {
                    continue;
                };
                let mut lo = [f64::INFINITY; 2];
                let mut hi = [f64::NEG_INFINITY; 2];
                for point in corners {
                    let xy = project(cam, size, point);
                    for a in 0..2 {
                        lo[a] = lo[a].min(xy[a]);
                        hi[a] = hi[a].max(xy[a]);
                    }
                }
                if hi[0] < 0. || lo[0] > 1. || hi[1] < 0. || lo[1] > 1. {
                    continue;
                }
                bottom = bottom.max(hi[1]);
                if subject || focus.is_none() && tracks.len() == 1 {
                    let face = project(cam, size, world(&pose(actor, t), face_point(actor)));
                    if person
                        && !visible(face)
                        && !matches!(shot["purpose"].as_str(), Some("reveal" | "effect"))
                    {
                        cut = Some(id)
                    }
                    let overlaps = if person {
                        face[1] >= line && face[1] <= line + 0.11
                    } else {
                        hi[1] >= line && lo[1] <= line + 0.11
                    };
                    if captions && overlaps && hi[0] > 0.1 && lo[0] < 0.9 {
                        caption = Some(id);
                    }
                }
            }
            if bottom > 0. && bottom < 0.54 {
                empty += 1;
            }
        }
        start += duration;
        let num = i + 1;
        if let Some(id) = caption {
            hints.push(format!(
                "Plano {num}: {id} coincide con la franja de subtítulos. Baja target.y o usa fit."
            ));
        }
        if let Some(id) = cut {
            hints.push(format!(
                "Plano {num}: la cara de {id} sale del cuadro. Revisa focus, target o zoom."
            ));
        }
        if w < h && empty == 3 {
            hints.push(format!("Plano {num}: reparto en la mitad superior. Si sobra suelo, sube target.y o añade primer término."));
        }
    }
    hints
}

#[test]
fn composition_warns_before_preview() {
    let mut doc = json!({"shots":[{"focus":"vaso","camera":{"target":[0,2,0]}}],"performance":[{"id":"vaso","kind":"egg","keys":[[0,0,0,0,1]]}]});
    assert_eq!(composition(&doc, &V::Null, (360, 640), true).len(), 1);
    assert!(composition(&doc, &V::Null, (360, 640), false).is_empty());
    doc["shots"][0]["camera"]["target"] = json!([0, -1, 0]);
    assert!(composition(&doc, &V::Null, (360, 640), false)[0].contains("suelo"));
    doc["performance"][0]["kind"] = json!("block");
    doc["shots"][0]["camera"] = json!({"zoom":4});
    assert!(
        composition(&doc, &V::Null, (360, 640), false)
            .iter()
            .any(|m| m.contains("cara"))
    );
}
