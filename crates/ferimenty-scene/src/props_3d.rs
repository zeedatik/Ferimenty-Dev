//! Compile prop gestures after body motion, before camera fits and continuity.
use super::{num, span, stage, xyz};
use serde_json::{Value as V, json};
use std::collections::HashSet;

pub(super) fn handles(c: &V) -> bool {
    matches!(c["op"].as_str(), Some("hold" | "give" | "pour"))
}
fn n(v: &V) -> f64 {
    v.as_f64().unwrap_or_default()
}
type P = [f64; 3];

fn rotate([x, y, z]: P, yaw: f64, roll: f64) -> P {
    let (s, c) = roll.to_radians().sin_cos();
    let (x, y) = (x * c - y * s, x * s + y * c);
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, y, z * c - x * s]
}

/// Same joint order and angular channels as performance::Track::draw.
pub fn wrist(actor: &V, time: f64, right: bool) -> Option<P> {
    let k = stage::sample::<16>(actor, time)?;
    let scale = k[4] * actor["size"].as_f64().unwrap_or(1.);
    if actor["visible"] == false || scale < 0.002 {
        return None;
    }
    let i = usize::from(right);
    let side = if right { 1. } else { -1. };
    let (height, width, length, rest) = if actor["arms"].is_array() {
        let [h, w, l] = xyz(&actor["arms"]).ok()?;
        (h, w, l, 24.)
    } else if actor["kind"] == "block" {
        let under = if side * k[6] < 0. {
            ((k[6].abs() - 45.) / 45.).clamp(0., 1.)
        } else {
            0.
        };
        (1.19, 0.49 * (1. - 0.44 * under), 0.53, 0.)
    } else {
        return None;
    };
    let walk =
        actor["gait"].is_array() && time >= n(&actor["gait"][0]) && time <= n(&actor["gait"][1]);
    let forward = k[12 + i];
    let length = length * (1. - (-forward).clamp(0., 60.) * 0.005);
    let (sp, cp) = (forward + if walk { k[9 + i] } else { 0. })
        .to_radians()
        .sin_cos();
    let (sr, cr) = (side * (rest + k[7 + i])).to_radians().sin_cos();
    let hip = actor["stride"][0]
        .as_f64()
        .unwrap_or(if actor["kind"] == "block" { 0.65 } else { 0. });
    let y = height - length * cp * cr - hip;
    let z = length * sp;
    let (s, c) = k[14].to_radians().sin_cos();
    let p = rotate(
        [
            side * width + length * cp * sr,
            hip + y * c - z * s - k[15] + n(&actor["lift"]),
            z * c + y * s,
        ],
        k[5],
        k[6],
    );
    Some(std::array::from_fn(|j| k[1 + j] + p[j] * scale))
}

fn side(v: &V, default: bool) -> Result<bool, String> {
    match v.as_str() {
        Some("left") => Ok(false),
        Some("right") => Ok(true),
        None if v.is_null() => Ok(default),
        _ => Err("Usa left o right para la mano".into()),
    }
}
fn ease(t: f64) -> f64 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn sort(times: &mut Vec<f64>) {
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
}

// Raise the chosen arm, pause for the exchange, then restore authored poses.
fn reach(actor: &mut V, right: bool, a: f64, b: f64, pour: bool) -> Result<(), String> {
    let i = usize::from(right);
    if actor["gait"].is_array() && a < n(&actor["gait"][1]) && b > n(&actor["gait"][0]) {
        return Err(
            "Termina la marcha antes de give o pour, o usa manual:true con los brazos ya animados"
                .into(),
        );
    }
    let mut times = vec![a, a + (b - a) * 0.4, a + (b - a) * 0.6, b];
    for k in actor["keys"].as_array().ok_or("Faltan keys")? {
        times.push(num(&k[0])?);
    }
    sort(&mut times);
    if times.len() > 128 {
        return Err("Reduce las claves del brazo".into());
    }
    let mut keys = vec![];
    for t in times {
        let mut k = stage::sample::<16>(actor, t).ok_or("Faltan poses")?;
        k[0] = t;
        let u = (t - a) / (b - a);
        let blend = ease(u.min(1. - u) / 0.4);
        let rest = if actor["arms"].is_array() { 24. } else { 0. };
        let angle = if pour { 68. } else { 90. };
        k[7 + i] += (angle - rest - k[7 + i]) * blend;
        k[12 + i] *= 1. - blend;
        keys.push(json!(k));
    }
    actor["keys"] = V::Array(keys);
    Ok(())
}

pub(super) fn compile(
    tracks: &mut [V],
    actions: &[V],
    used: &std::collections::HashMap<String, f64>,
) -> Result<(), String> {
    let mut occupied = HashSet::new();
    let mut targets = HashSet::new();
    for c in actions.iter().filter(|a| handles(a)) {
        let (a, b) = span(c)?;
        let get = |key: &str| {
            tracks
                .iter()
                .position(|t| c[key].is_string() && t["id"] == c[key])
                .ok_or_else(|| format!("Falta pista {key} para {}", c["op"]))
        };
        let actor = get("id")?;
        let obj = get("target")?;
        let give = c["op"] == "give";
        let pour = c["op"] == "pour";
        let other = if give { get("recipient")? } else { actor };
        let right = side(&c["arm"], true)?;
        let receiving = if give {
            side(&c["receive_arm"], !right)?
        } else {
            right
        };
        if obj == actor
            || obj == other
            || give && actor == other
            || !targets.insert(obj)
            || used.contains_key(c["target"].as_str().unwrap())
        {
            return Err(
                "Usa un objeto independiente y una sola acción por objeto en cada escena".into(),
            );
        }
        if !occupied.insert((actor, right)) || give && !occupied.insert((other, receiving)) {
            return Err("Una misma mano no puede sujetar dos objetos".into());
        }
        if tracks[obj]["kind"] == "block"
            || tracks[obj]["arms"].is_array()
            || tracks[obj]["visible"] == false
        {
            return Err("target requiere un objeto visible sin brazos".into());
        }
        let initial = super::start(&tracks[obj])?;
        if tracks[obj]["keys"].as_array().unwrap().len() != 1 {
            return Err("El objeto necesita solo su pose inicial. Conserva las keys manuales quitando la acción".into());
        }
        let scale = num(&initial[4])?;
        if scale <= 0. {
            return Err("Objeto invisible".into());
        }
        let grip = c.get("offset").map(xyz).transpose()?.unwrap_or([0.; 3]);
        let yaw = initial.get(5).map_or(0., n);
        let roll = initial.get(6).map_or(0., n);
        let angle =
            c.get("angle")
                .map(num)
                .transpose()?
                .unwrap_or(if right { -100. } else { 100. });
        if (give || pour) && c["manual"] != true {
            reach(&mut tracks[actor], right, a, b, pour)?;
            if give {
                reach(&mut tracks[other], receiving, a, b, false)?;
            }
        }
        let hand = |id: usize, side: bool, time: f64| {
            wrist(&tracks[id], time, side)
                .ok_or_else(|| format!("{} necesita brazos visibles", tracks[id]["id"]))
        };
        let mid = (a + b) * 0.5;
        if give {
            let p = hand(actor, right, mid)?;
            let q = hand(other, receiving, mid)?;
            let gap = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt();
            if gap > 0.18 {
                return Err(format!(
                    "give: las manos quedan a {gap:.2} unidades. Acerca las muñecas en el punto medio, cambia arm/receive_arm o usa manual:true"
                ));
            }
        }
        let mut times = vec![a, b, mid];
        for id in [actor, other] {
            for k in tracks[id]["keys"].as_array().ok_or("Falta pose")? {
                times.push(num(&k[0])?);
            }
        }
        if give || pour {
            times.extend((0..=16).map(|i| a + (b - a) * i as f64 / 16.));
        }
        sort(&mut times);
        if times.len() > 128 {
            return Err("Reduce las claves del personaje o divide la escena".into());
        }
        // Densify long intervals, retaining the exact keys of walking and contact.
        let mut gaps: Vec<_> = times
            .windows(2)
            .map(|w| (w[1] - w[0], (w[0] + w[1]) * 0.5))
            .collect();
        gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
        times.extend(gaps.into_iter().take(128 - times.len()).map(|v| v.1));
        sort(&mut times);
        let mut keys = vec![];
        for time in times {
            let u = (time - a) / (b - a);
            let mix = if give { ease((u - 0.45) / 0.1) } else { 0. };
            let mut point = if mix >= 1. {
                hand(other, receiving, time)?
            } else {
                hand(actor, right, time)?
            };
            if mix > 0. && mix < 1. {
                let end = hand(other, receiving, time)?;
                for i in 0..3 {
                    point[i] += (end[i] - point[i]) * mix;
                }
            }
            let tilt = roll
                + if pour {
                    angle * ease((u.min(1. - u) - 0.15) / 0.30)
                } else {
                    0.
                };
            let mut local = grip;
            local[1] += n(&tracks[obj]["lift"]);
            let off = rotate(local, yaw, tilt);
            for i in 0..3 {
                point[i] -= off[i] * scale * tracks[obj]["size"].as_f64().unwrap_or(1.);
            }
            keys.push(json!([
                time, point[0], point[1], point[2], scale, yaw, tilt
            ]));
        }
        tracks[obj]["keys"] = V::Array(keys);
        tracks[obj]["smooth"] = json!(true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo(op: &str) -> V {
        json!({"v":2,"performance":[
            {"id":"ana","kind":"block","keys":[[0,-1.02,-1.05,0,1]]},
            {"id":"sol","kind":"block","keys":[[0,1.02,-1.05,0,1]]},
            {"id":"cup","kind":"custom","keys":[[0,0,0,0,1]]}],
            "direct":{"actions":[{"id":"ana","op":op,"target":"cup","recipient":"sol"}]}})
    }
    #[test]
    fn exchange_and_bad_distance() {
        let mut d = demo("give");
        super::super::compile(&mut d).unwrap();
        let p = &d["performance"];
        for i in 0..=100 {
            let t = i as f64 / 100.;
            let hand = wrist(&p[usize::from(t > 0.5)], t, t <= 0.5).unwrap();
            let k = stage::sample::<5>(&p[2], t).unwrap();
            for j in 0..3 {
                assert!((hand[j] - k[j + 1]).abs() < 0.012, "{i} {j}");
            }
        }
        let mut bad = demo("give");
        bad["performance"][1]["keys"][0][1] = json!(4.);
        assert!(
            super::super::compile(&mut bad)
                .unwrap_err()
                .contains("manos")
        );
    }
    #[test]
    fn pour_pivots_on_grip() {
        let mut d = demo("pour");
        d["direct"]["actions"][0]["offset"] = json!([-0.2, 0., 0.]);
        super::super::compile(&mut d).unwrap();
        let p = &d["performance"];
        let k = stage::sample::<7>(&p[2], 0.5).unwrap();
        assert!((k[6] + 100.).abs() < 0.001);
        let off = rotate([-0.2, 0., 0.], k[5], k[6]);
        let hand = wrist(&p[0], 0.5, true).unwrap();
        for i in 0..3 {
            assert!((off[i] + k[i + 1] - hand[i]).abs() < 1e-6)
        }
    }
    #[test]
    fn artist_rig_and_walk() {
        let mut d = demo("hold");
        d["performance"][0]["kind"] = json!("custom");
        d["performance"][0]["arms"] = json!([1.15, 0.35, 0.41]);
        d["performance"][0]["stride"] = json!([0.4, 0.2, 0.4]);
        d["direct"]["actions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"ana","op":"walk","to":[1.,-1.05,0.]}));
        super::super::compile(&mut d).unwrap();
        let p = &d["performance"];
        for k in p[2]["keys"].as_array().unwrap() {
            let hand = wrist(&p[0], n(&k[0]), true).unwrap();
            for i in 0..3 {
                assert!((n(&k[i + 1]) - hand[i]).abs() < 1e-6)
            }
        }
    }
}
