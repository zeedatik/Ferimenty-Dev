//! Fighting and acting moves compiled to ordinary keys: anticipation, strike and recovery.
use super::{num, xyz};
use serde_json::{Value as V, json};

pub(super) const OPS: [&str; 7] = ["punch", "kick", "jump", "dodge", "shake", "fall", "spin"];

// Key channels.
const X: usize = 1;
const Y: usize = 2;
const Z: usize = 3;
const YAW: usize = 5;
const ROLL: usize = 6;
const ARM: [usize; 2] = [7, 8];
const LEG: [usize; 2] = [9, 10];
const HEAD: usize = 11;
const FORWARD: [usize; 2] = [12, 13];
const LEAN: usize = 14;
const CROUCH: usize = 15;

fn pose(key: &[V]) -> [f64; 16] {
    std::array::from_fn(|i| key.get(i).and_then(V::as_f64).unwrap_or(0.))
}

/// Keys for a move that starts at `key` and runs from `a` to `b`.
pub(super) fn keys(
    target_keys: Option<&V>,
    t: &V,
    c: &V,
    key: &[V],
    a: f64,
    b: f64,
) -> Result<Vec<V>, String> {
    let op = c["op"].as_str().unwrap_or_default();
    let base = pose(key);
    let size = t["size"].as_f64().unwrap_or(1.);
    let scale = base[4] * size;
    let block = t["kind"] == "block";
    if !block && !t["stride"].is_array() {
        return Err(format!(
            "{op} requiere un personaje con piernas: block o un modelo propio con legs. Para uno sin piernas anima sus keys o usa move"
        ));
    }
    let legs = if block { 0.585 } else { num(&t["stride"][2])? };
    // Where the move points: another track, a position or the middle of the stage.
    let aim = if let Some(id) = c.get("target") {
        let last = target_keys
            .ok_or_else(|| format!("{op}: target {id} no es una pista de performance"))?
            .as_array()
            .and_then(|keys| {
                keys.iter()
                    .rfind(|k| k[0].as_f64().unwrap_or(0.) <= a)
                    .or(keys.first())
            })
            .ok_or_else(|| format!("{op}: target {id} no tiene keys"))?;
        Some([num(&last[1])?, num(&last[2])?, num(&last[3])?])
    } else {
        c.get("to").map(xyz).transpose()?
    };
    let towards = aim.map(|p| [p[0] - base[X], p[2] - base[Z]]);
    let (dx, dz) = match towards {
        Some([x, z]) if x.hypot(z) > 0.01 => (x / x.hypot(z), z / x.hypot(z)),
        _ => (if base[X] > 0. { -1. } else { 1. }, 0.),
    };
    // Drawn characters have short arms and a flat face: turn less and strike sideways.
    let drawn = t["arms"].is_array();
    let turn = if drawn { 36. } else { 72. };
    // Never turn the face fully away from the camera.
    let face = match c.get("yaw") {
        Some(v) => num(v)?,
        None => dx.atan2(dz).to_degrees().clamp(-turn, turn),
    };
    // The limb on the camera side reads best.
    let near = match c["arm"].as_str() {
        Some("left") => 0,
        Some("right") => 1,
        _ => usize::from(if drawn { face > 0. } else { face <= 0. }),
    };
    let far = 1 - near;
    let mut out = vec![];
    let mut add = |u: f64, set: &[(usize, f64)]| {
        let mut k = base;
        for &(i, v) in set {
            k[i] = v;
        }
        k[0] = a + (b - a) * u;
        for v in &mut k {
            *v = (*v * 10000.).round() / 10000.;
        }
        out.push(json!(k));
    };
    // Position `d` units forward along the aim.
    let step = |d: f64| [(X, base[X] + dx * d * scale), (Z, base[Z] + dz * d * scale)];
    let rise = |d: f64| (Y, base[Y] + d * scale);
    let low = |part: f64| (CROUCH, part * legs);
    match op {
        "punch" => {
            // The strike: forward for a block, out to the side for a drawn character.
            let (reach, out_to) = if drawn { (30., 100.) } else { (112., 4.) };
            add(0., &[]);
            let [x, z] = step(-0.09);
            add(
                0.28,
                &[
                    x,
                    z,
                    (YAW, face),
                    (LEAN, -12.),
                    low(0.14),
                    (FORWARD[near], -55.),
                    (ARM[near], 14.),
                    (FORWARD[far], 45.),
                    (HEAD, -5.),
                ],
            );
            for (u, d) in [(0.44, 0.26), (0.66, 0.30)] {
                let [x, z] = step(d);
                add(
                    u,
                    &[
                        x,
                        z,
                        (YAW, face),
                        (LEAN, 13.),
                        low(0.07),
                        (FORWARD[near], reach),
                        (ARM[near], out_to),
                        (FORWARD[far], -30.),
                        (ARM[far], 26.),
                        (LEG[near], -16.),
                        (LEG[far], 18.),
                    ],
                );
            }
            add(1., &[(YAW, face)]);
        }
        "kick" => {
            add(0., &[]);
            add(
                0.28,
                &[
                    (YAW, face),
                    (LEAN, 7.),
                    low(0.16),
                    (LEG[near], 32.),
                    (ARM[near], 32.),
                    (ARM[far], 32.),
                ],
            );
            for (u, d) in [(0.46, 0.18), (0.68, 0.22)] {
                let [x, z] = step(d);
                add(
                    u,
                    &[
                        x,
                        z,
                        (YAW, face),
                        (LEAN, -20.),
                        (LEG[near], -98.),
                        (ARM[near], 68.),
                        (ARM[far], 58.),
                        rise(if drawn { 0.14 } else { 0.04 }),
                    ],
                );
            }
            add(
                0.86,
                &[(YAW, face), low(0.1), (ARM[near], 20.), (ARM[far], 20.)],
            );
            add(1., &[(YAW, face)]);
        }
        "jump" => {
            let height = c.get("height").map(num).transpose()?.unwrap_or(0.65);
            if !(0.05..=4.).contains(&height) {
                return Err("jump.height 0.05..4".into());
            }
            let end = c
                .get("to")
                .map(xyz)
                .transpose()?
                .unwrap_or([base[X], base[Y], base[Z]]);
            let at = |u: f64, h: f64| {
                [
                    (X, base[X] + (end[0] - base[X]) * u),
                    (Y, base[Y] + (end[1] - base[Y]) * u + h * height),
                    (Z, base[Z] + (end[2] - base[Z]) * u),
                ]
            };
            add(0., &[]);
            add(
                0.2,
                &[
                    low(0.34),
                    (LEAN, 9.),
                    (FORWARD[0], -38.),
                    (FORWARD[1], -38.),
                    (HEAD, -6.),
                ],
            );
            for (time, u, h, crouch, arms, leg) in [
                (0.32, 0.08, 0.45, 0., 105., 0.),
                (0.54, 0.5, 1., 0.18, 148., 24.),
                (0.74, 0.88, 0.45, 0.04, 100., 6.),
            ] {
                let [x, y, z] = at(u, h);
                add(
                    time,
                    &[
                        x,
                        y,
                        z,
                        low(crouch),
                        (ARM[0], arms),
                        (ARM[1], arms),
                        (LEG[0], -leg),
                        (LEG[1], leg),
                    ],
                );
            }
            let [x, y, z] = at(1., 0.);
            add(
                0.84,
                &[
                    x,
                    y,
                    z,
                    low(0.36),
                    (LEAN, 12.),
                    (ARM[0], 52.),
                    (ARM[1], 52.),
                ],
            );
            add(1., &[x, y, z]);
        }
        "dodge" => {
            // Away from the target; `to` is where to end up.
            let end = if c.get("target").is_some() {
                None
            } else {
                c.get("to").map(xyz).transpose()?
            };
            let [ex, ez] = end.map_or(
                [base[X] - dx * 0.45 * scale, base[Z] - dz * 0.45 * scale],
                |p| [p[0], p[2]],
            );
            let tip = if ex > base[X] { -17. } else { 17. };
            add(0., &[]);
            add(0.14, &[low(0.12), (ROLL, -tip * 0.4)]);
            for (u, part) in [(0.4, 1.), (0.62, 1.05)] {
                add(
                    u,
                    &[
                        (X, base[X] + (ex - base[X]) * part),
                        (Z, base[Z] + (ez - base[Z]) * part),
                        low(0.28),
                        (ROLL, tip),
                        (LEAN, -14.),
                        (ARM[0], 58.),
                        (ARM[1], 58.),
                    ],
                );
            }
            if end.is_some() {
                add(1., &[(X, ex), (Z, ez)]);
            } else {
                add(1., &[]);
            }
        }
        "shake" => {
            add(0., &[]);
            for i in 1..12 {
                let side = if i % 2 == 0 { -1. } else { 1. };
                add(
                    f64::from(i) / 12.,
                    &[
                        (X, base[X] + side * 0.05 * scale),
                        (ROLL, side * 5.),
                        low(0.08),
                        (ARM[0], 30. + side * 9.),
                        (ARM[1], 30. - side * 9.),
                        (HEAD, side * 7.),
                    ],
                );
            }
            add(1., &[]);
        }
        "fall" => {
            // Fall away from the target, sideways so the camera sees it.
            let side = if dx >= 0. { 1. } else { -1. };
            // Height of the root once lying down, and the arm that ends underneath.
            let half = t["sockets"][5].as_f64().map_or(0.345, |w| w * 0.9);
            let low = usize::from(side < 0.);
            // It stretches along the floor past the head, the other rests on top.
            let along = if drawn { 156. } else { 176. };
            let resting = |under: f64, over: f64| [(ARM[low], under), (ARM[1 - low], over)];
            let x = |d: f64| (X, base[X] - side * d * scale);
            let arms = |v: f64| [(ARM[0], v), (ARM[1], v)];
            add(0., &[(YAW, 0.)]);
            let [l, r] = arms(95.);
            add(
                0.2,
                &[
                    (YAW, 0.),
                    x(0.06),
                    (ROLL, side * 13.),
                    l,
                    r,
                    (LEG[0], -10.),
                    (HEAD, -9.),
                ],
            );
            let [l, r] = resting(along - 6., 140.);
            add(
                0.5,
                &[
                    (YAW, 0.),
                    x(0.25),
                    rise(half * 0.9),
                    (ROLL, side * 62.),
                    l,
                    r,
                    (LEG[0], -24.),
                    (LEG[1], 14.),
                ],
            );
            let [l, r] = resting(along, 75.);
            add(
                0.66,
                &[
                    (YAW, 0.),
                    x(0.34),
                    rise(half),
                    (ROLL, side * 90.),
                    l,
                    r,
                    (LEG[0], -12.),
                ],
            );
            add(
                0.79,
                &[
                    (YAW, 0.),
                    x(0.37),
                    rise(half + 0.13),
                    (ROLL, side * 82.),
                    l,
                    r,
                    (LEG[0], -30.),
                    (LEG[1], 8.),
                ],
            );
            let [l, r] = resting(along, if drawn { -6. } else { 14. });
            add(
                0.9,
                &[(YAW, 0.), x(0.39), rise(half), (ROLL, side * 90.), l, r],
            );
            add(
                1.,
                &[(YAW, 0.), x(0.39), rise(half), (ROLL, side * 90.), l, r],
            );
        }
        _ => {
            let turns = c.get("turns").map(num).transpose()?.unwrap_or(1.);
            if !(-3.0..=3.).contains(&turns) || turns == 0. {
                return Err("spin.turns entre -3 y 3".into());
            }
            add(0., &[]);
            add(0.14, &[low(0.2), (YAW, base[YAW] - 14. * turns.signum())]);
            for i in 1..=4 {
                let u = f64::from(i) / 5.;
                let hop = (std::f64::consts::PI * u).sin();
                add(
                    0.14 + 0.7 * u,
                    &[
                        (YAW, base[YAW] + 360. * turns * u),
                        rise(0.3 * hop),
                        (ARM[0], 82.),
                        (ARM[1], 82.),
                    ],
                );
            }
            add(
                0.86,
                &[
                    (YAW, base[YAW] + 360. * turns),
                    low(0.22),
                    (ARM[0], 45.),
                    (ARM[1], 45.),
                ],
            );
            add(1., &[(YAW, base[YAW] + 360. * turns)]);
        }
    }
    Ok(out)
}
