//! Explicit world tracks. All joints are sampled from normalized shot time.
use crate::scene::{
    Shape::{self, *},
    Solid, ease, rgb,
};
use glam::{Quat as Q, Vec3 as V};
use serde::Deserialize;
mod face;
mod limbs;
mod support;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    #[serde(default)]
    smooth: bool,
    stride: Option<[f32; 3]>,
    gait: Option<[f32; 2]>,
    pub bind: Option<String>,
    pub kind: String,
    pub color: String,
    #[serde(default)]
    face: Vec<face::Cue>,
    #[serde(default)]
    dialogue: bool,
    speech: Option<crate::script::acting::Speech>,
    skin: Option<String>,
    hair: Option<String>,
    legs: Option<String>,
    pub keys: Vec<Vec<f32>>,
    #[serde(default)]
    parts: Vec<Part>,
    /// Drawn articulated arms: [shoulder height, half width, length].
    arms: Option<[f32; 3]>,
    /// Cartoon face on a custom body: [x, y, surface z, scale, curve radius].
    face_at: Option<[f32; 5]>,
    hands: Option<String>,
    shoes: Option<String>,
    /// Uniform size multiplier, kept separate from the keys.
    size: Option<f32>,
    /// Raises the body above its root, e.g. to stand on a skateboard.
    #[serde(default)]
    lift: f32,
    visible: Option<bool>,
    /// Where accessories attach. Only the compiler reads it.
    #[serde(rename = "sockets")]
    _sockets: Option<[f32; 7]>,
    /// Named points of an authored model. Only the compiler reads them.
    #[serde(rename = "anchors")]
    _anchors: Option<serde_json::Value>,
    /// Upper arm colour of a drawn arm. Defaults to `legs`.
    sleeves: Option<String>,
    /// 2 draws a second pair of legs, `depth` apart, for four legged bodies.
    pairs: Option<u8>,
    #[serde(default)]
    depth: f32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    shape: Shape,
    at: V,
    size: V,
    color: String,
    anchor: Option<String>,
    rot: Option<V>,
    #[serde(skip)]
    local_rotation: std::sync::OnceLock<Q>,
    swing: Option<Swing>,
}
/// A piece that waves around a pivot: wings, tails, tentacles.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Swing {
    pivot: V,
    /// Rotation axis, its length the amplitude in degrees.
    turn: V,
    speed: f32,
    phase: f32,
}
impl Swing {
    fn at(&self, t: f32, at: V, rot: Q) -> (V, Q) {
        let degrees = self.turn.length();
        if degrees < 0.01 {
            return (at, rot);
        }
        let wave = (std::f32::consts::TAU * (self.speed * t + self.phase)).sin();
        let turn = Q::from_axis_angle(self.turn / degrees, (degrees * wave).to_radians());
        (self.pivot + turn * (at - self.pivot), turn * rot)
    }
}
impl Track {
    pub(crate) fn timed_voice(&self) -> bool {
        self.speech.as_ref().is_some_and(|s| s.timed())
    }
    pub fn validate_all(list: &[Self]) -> Result<(), String> {
        let mut names = std::collections::HashSet::new();
        if list.len() > 48 {
            return Err("máximo 48 pistas".into());
        }
        if list.iter().filter(|a| a.dialogue).count() > 1 {
            return Err("solo un hablante por toma".into());
        }
        for a in list {
            if !face::valid(&a.face)
                || (!a.face.is_empty() && a.kind != "block" && a.face_at.is_none())
                || (a.dialogue && a.face.is_empty())
                || a.speech
                    .as_ref()
                    .is_some_and(|s| !a.dialogue || s.speaker.is_some() || !s.valid())
            {
                return Err(
                    "face necesita un bloque (o face_at) con claves crecientes y speech requiere dialogue"
                        .into(),
                );
            }
            if a.bind
                .as_ref()
                .is_some_and(|s| s.trim().is_empty() || s.len() > 100)
                || a.id.trim().is_empty()
                || a.id.len() > 80
                || !names.insert(&a.id)
                || !matches!(a.kind.as_str(), "block" | "bird" | "egg" | "custom")
                || a.parts.len() > MAX_PARTS
                || a.kind == "custom" && a.parts.is_empty()
            {
                return Err("pista, id o piezas inválidas".into());
            }
            for c in [
                Some(&a.color),
                a.skin.as_ref(),
                a.hair.as_ref(),
                a.legs.as_ref(),
                a.hands.as_ref(),
                a.shoes.as_ref(),
                a.sleeves.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                rgb(c)?;
            }
            if let Some([hip, spread, height]) = a.stride
                && (a.kind != "custom"
                    || hip.abs() > 4.
                    || !(0.06..=2.).contains(&spread)
                    || !(0.18..=2.).contains(&height))
            {
                return Err(
                    "stride custom requiere [altura de cadera, semiancho, largo hasta suelo]"
                        .into(),
                );
            }
            let within = |v: &[f32], limit: f32| v.iter().all(|x| x.abs() <= limit);
            if a.arms.is_some_and(|v| !within(&v, 4.) || v[2] < 0.05)
                || a.face_at
                    .is_some_and(|v| !within(&v, 8.) || !(0.2..=4.).contains(&v[3]))
                || a.size.is_some_and(|v| !(0.2..=4.).contains(&v))
                || !(0.0..=4.).contains(&a.lift)
                || !(0.0..=4.).contains(&a.depth)
                || a.pairs.is_some_and(|v| !(1..=2).contains(&v))
            {
                return Err("arms, face_at, size (0.2..4) o lift fuera de rango".into());
            }
            for p in &a.parts {
                rgb(&p.color)?;
                if !matches!(
                    p.anchor.as_deref(),
                    None | Some("head" | "left" | "right" | "ground")
                ) || p.rot.is_some_and(|r| r.abs().max_element() > 1440.)
                    || p.at.abs().max_element() > 8.
                    || p.size.min_element() < 0.005
                    || p.size.max_element() > 8.
                {
                    return Err("parte inválida".into());
                }
            }
            if !(1..=MAX_KEYS).contains(&a.keys.len())
                || a.keys.iter().any(|k| {
                    !(5..=16).contains(&k.len())
                        || !(0.0..=1.).contains(&k[0])
                        || !(0.0..=10.).contains(&k[4])
                        || k[1..4].iter().any(|v| v.abs() > 12.)
                        || k[5..].iter().any(|v| v.abs() > 1440.)
                })
                || a.keys.windows(2).any(|w| w[0][0] >= w[1][0])
            {
                return Err(
                    "keys requiere tiempos crecientes 0..1, XYZ, escala y ángulos opcionales"
                        .into(),
                );
            }
        }
        Ok(())
    }
    pub(super) fn fixed_geometry(&self) -> Option<Vec<Solid>> {
        if self.keys.len() != 1
            || self.gait.is_some()
            || self.stride.is_some()
            || self.face.len() > 1
            || self.speech.is_some()
            || self.parts.iter().any(|p| p.swing.is_some())
        {
            return None;
        }
        let mut solids = Vec::new();
        self.draw(0., &mut solids);
        Some(solids)
    }
    pub fn draw(&self, t: f32, out: &mut Vec<Solid>) {
        let j = self.keys.partition_point(|k| k[0] < t);
        let a = &self.keys[j.saturating_sub(1)];
        let b = &self.keys[j.min(self.keys.len() - 1)];
        let u = ease((t - a[0]) / (b[0] - a[0]).max(1e-6));
        let f = |i: usize| {
            if self.smooth {
                return crate::direction_3d::flow(t.into(), j, self.keys.len(), |q| {
                    let p = &self.keys[q];
                    (p[0].into(), p.get(i).copied().unwrap_or_default().into())
                }) as f32;
            }
            a.get(i).copied().unwrap_or_default() * (1. - u)
                + b.get(i).copied().unwrap_or_default() * u
        };
        let k = f(4) * self.size.unwrap_or(1.);
        if k < 0.002 || self.visible == Some(false) {
            return;
        }
        let v = V::new;
        let root = v(f(1), f(2), f(3));
        let rot = Q::from_rotation_y(f(5).to_radians()) * Q::from_rotation_z(f(6).to_radians());
        let lift = V::Y * self.lift;
        let mut add = |shape, p: V, size: V, q: Q, c: &str| {
            out.push(Solid {
                shape,
                center: root + rot * ((p + lift) * k),
                size: size * k,
                rot: rot * q,
                color: rgb(c).unwrap(),
                style: Default::default(),
            })
        };
        let id = Q::IDENTITY;
        let black = "#211C30";
        let c = &self.color;
        let expression = face::Pose::sample(&self.face, t);
        let mut tilt = Q::from_rotation_z(f(11).to_radians());
        if !self.face.is_empty() && self.face_at.is_none() {
            tilt *= expression.turn();
        }
        // Forward lean bends at the hips and a crouch lowers the body. Feet stay planted.
        let (lean, crouch) = (f(14), f(15));
        let pivot = v(
            0.,
            self.stride
                .map_or(if self.kind == "block" { 0.65 } else { 0. }, |[hip, ..]| {
                    hip
                }),
            0.,
        );
        let bent = lean != 0. || crouch != 0.;
        let bend = if bent {
            Q::from_rotation_x(lean.to_radians())
        } else {
            id
        };
        let upper = |p: V| {
            if bent {
                pivot + bend * (p - pivot) - V::Y * crouch
            } else {
                p
            }
        };
        let walking = self.gait.is_some_and(|[a, b]| t >= a && t <= b);
        let rest_head = v(0., 1.45, 0.);
        let head = upper(rest_head);
        tilt = bend * tilt;
        // Shoulder, rotation and reach of each arm. A negative forward swing folds the elbow.
        let arms = [-1., 1.].map(|x: f32| {
            let i = usize::from(x > 0.);
            let swing = if walking { -f(9 + i) } else { 0. };
            let forward = f(12 + i);
            let (shoulder, rest) = match self.arms {
                Some([y, w, _]) => (v(x * w, y, 0.), limbs::REST),
                None => {
                    // Lying on a side, the arm underneath tucks in instead of
                    // sinking into the floor.
                    let lying = ((f(6).abs() - 45.) / 45.).clamp(0., 1.);
                    let under = if x * f(6) < 0. { lying } else { 0. };
                    (v(x * 0.49 * (1. - 0.44 * under), 1.19, 0.), 0.)
                }
            };
            let q = Q::from_rotation_z(x * (rest + f(7 + i)).to_radians())
                * Q::from_rotation_x((swing - forward).to_radians());
            (
                upper(shoulder),
                bend * q,
                1. - (-forward).clamp(0., 60.) / 60. * 0.3,
            )
        });
        match self.kind.as_str() {
            "block" => {
                let skin = self.skin.as_deref().unwrap_or("#FFD044");
                add(
                    Brick,
                    upper(v(0., 0.975, 0.)),
                    v(0.33, 0.325, 0.17),
                    bend,
                    c,
                );
                let joints = arms.map(|(p, q, folded)| {
                    let wrist = p + q * v(0., -0.53 * folded, 0.);
                    let elbow =
                        support::joint(p, wrist, bend * -V::Z, if walking { 0.61 } else { 0.54 });
                    (p, q, elbow, wrist)
                });
                for (i, x) in [-1., 1.].into_iter().enumerate() {
                    let (p, _, elbow, wrist) = joints[i];
                    let hip = v(x * 0.166, 0.65, 0.);
                    let pants = self.legs.as_deref().unwrap_or("#354376");
                    let (ankle, shoe) = if let Some((foot, frame)) = self.foot(t, x, root, k) {
                        (rot.conjugate() * (foot - root) / k, rot.conjugate() * frame)
                    } else {
                        let angle = f(9 + i).to_radians();
                        let local = hip + Q::from_rotation_x(angle) * v(0., -0.585, 0.);
                        let mut offset = rot * local;
                        offset.y = offset.y.max(0.065);
                        if angle.abs() < 0.22 && f(6).abs() < 22. {
                            offset.y = 0.065;
                        }
                        (
                            rot.conjugate() * offset,
                            Q::from_rotation_z(-f(6).to_radians()),
                        )
                    };
                    let hip = hip - V::Y * crouch;
                    let knee = support::joint(hip, ankle, V::Z, 0.596);
                    for (a, b, r, color) in [
                        (p, elbow, 0.15, skin),
                        (elbow, wrist, 0.144, skin),
                        (hip, knee, 0.157, pants),
                        (knee, ankle, 0.149, pants),
                    ] {
                        let axis = b - a;
                        if axis.length_squared() > 1e-7 {
                            add(
                                Brick,
                                (a + b) * 0.5,
                                v(r, axis.length() * 0.5 + 0.018, r),
                                Q::from_rotation_arc(-V::Y, axis.normalize()),
                                color,
                            );
                        }
                    }
                    add(
                        Brick,
                        ankle + shoe * v(0., 0., 0.034),
                        v(0.157, 0.065, 0.201),
                        shoe,
                        "#202C40",
                    );
                }
                let mut face = |shape, p, size, q, color: &str| {
                    add(shape, head + tilt * p, size, tilt * q, color)
                };
                face(Barrel, V::ZERO, v(0.222, 0.218, 0.222), id, skin);
                if !self.face.is_empty() {
                    expression.draw(&mut face, self.speech.as_ref().map(|s| s.lips(t)));
                } else {
                    for x in [-1., 1.] {
                        face(
                            Ball,
                            v(x * 0.056, 0.046, 0.215),
                            v(0.015, 0.032, 0.012),
                            id,
                            black,
                        );
                    }
                    for i in -6..=6 {
                        let x = i as f32 / 6.;
                        face(
                            Ball,
                            v(x * 0.09, -0.088 + x * x * 0.068, 0.22 - x * x * 0.018),
                            V::splat(0.012),
                            id,
                            black,
                        );
                    }
                }
                if let Some(h) = &self.hair {
                    face(Ball, v(0., 0.194, -0.015), v(0.243, 0.092, 0.234), id, h);
                    for x in -2..=2 {
                        let x = x as f32;
                        face(
                            Ball,
                            v(x * 0.077, 0.19 + 0.016 * x, 0.142),
                            v(0.091, 0.062, 0.074),
                            Q::from_rotation_z(0.47),
                            h,
                        );
                    }
                }
                limbs::shoulders(&mut add, joints, bend, c, skin);
            }
            "egg" => add(Ball, V::ZERO, v(0.15, 0.205, 0.15), id, c),
            "bird" => {
                let red = "#F53736";
                let gold = "#FFAA19";
                add(Ball, V::ZERO, v(0.31, 0.29, 0.29), id, c);
                let neck = v(0., 0.298, 0.115);
                for x in [-1., 1.] {
                    add(
                        Ball,
                        v(x * 0.13, -0.286, 0.066),
                        v(0.081, 0.045, 0.133),
                        id,
                        gold,
                    );
                    let q = Q::from_rotation_z(x * f(if x < 0. { 7 } else { 8 }).to_radians());
                    add(
                        Ball,
                        v(x * 0.264, 0.071, 0.) + q * v(x * 0.084, -0.09, 0.),
                        v(0.095, 0.214, 0.16),
                        q,
                        "#FFE4AB",
                    );
                    add(
                        Ball,
                        neck + tilt * v(x * 0.082, 0.035, 0.157),
                        v(0.023, 0.031, 0.026),
                        id,
                        black,
                    );
                }
                add(Ball, neck, v(0.197, 0.206, 0.188), id, c);
                for i in -1..=1 {
                    add(
                        Ball,
                        neck + tilt * v(i as f32 * 0.066, 0.195, 0.),
                        v(0.047, 0.074, 0.039),
                        tilt,
                        red,
                    );
                }
                add(
                    Ball,
                    neck + tilt * v(0., -0.108, 0.158),
                    v(0.045, 0.072, 0.039),
                    tilt,
                    red,
                );
                add(
                    Brick,
                    neck + tilt * v(0., -0.03, 0.197),
                    v(0.065, 0.037, 0.073),
                    tilt,
                    gold,
                );
            }
            _ => {}
        }
        if let Some([hip_y, width, h]) = self.stride {
            // Tracks with drawn arms are full characters: sturdier legs that follow the body.
            let full = self.arms.is_some();
            let rows: &[f32] = if self.pairs == Some(2) {
                &[0.5, -0.5]
            } else {
                &[0.]
            };
            for (row, (i, side)) in rows
                .iter()
                .enumerate()
                .flat_map(|(row, z)| [(row, *z)].into_iter())
                .flat_map(|(row, z)| [((row, z), (0, -1.0f32)), ((row, z), (1, 1.))])
            {
                let (pair, z) = row;
                let z = z * self.depth;
                // The back pair steps opposite to the front one.
                let step = if pair == 1 { -side } else { side };
                let hip = v(side * width, hip_y, z);
                let (ankle, shoe) =
                    if let Some((foot, frame)) = self.foot_at(t, [side, step, z], root, k) {
                        (rot.conjugate() * (foot - root) / k, rot.conjugate() * frame)
                    } else if full {
                        let q = Q::from_rotation_x(f(9 + i).to_radians());
                        (hip + q * v(0., -h * 0.80, 0.), id)
                    } else {
                        let frame = Q::from_rotation_z(-f(6).to_radians());
                        (frame * (hip - v(0., h * 0.80, 0.)), frame)
                    };
                let hip = hip - V::Y * crouch;
                let knee = support::joint(hip, ankle, V::Z, h * 0.89);
                let color = self.legs.as_deref().unwrap_or("#34304C");
                let thick = if full { 0.18 } else { 0.115 };
                for (a, b) in [(hip, knee), (knee, ankle)] {
                    let dir = b - a;
                    if dir.length_squared() > 1e-8 {
                        add(
                            Brick,
                            (a + b) * 0.5,
                            v(h * thick, dir.length() * 0.5 + h * 0.035, h * thick),
                            Q::from_rotation_arc(V::Y, dir.normalize()),
                            color,
                        );
                    }
                }
                let w = (h * if full { 0.4 } else { 0.31 }).min(width * 0.93);
                let shoes = self.shoes.as_deref().unwrap_or("#EB304B");
                add(
                    Brick,
                    ankle + shoe * v(0., 0., h * 0.13),
                    v(w, h * 0.15, h * 0.43),
                    shoe,
                    shoes,
                );
                add(
                    Brick,
                    ankle + shoe * v(0., -h * 0.15, h * 0.13),
                    v(w, h * 0.05, h * 0.44),
                    shoe,
                    "#FFFAEC",
                );
            }
        }
        for p in &self.parts {
            let q = *p.local_rotation.get_or_init(|| {
                p.rot.map_or(id, |r| {
                    let r = r * (std::f32::consts::PI / 180.);
                    Q::from_euler(glam::EulerRot::YXZ, r.y, r.x, r.z)
                })
            });
            let (at, q) = p.swing.as_ref().map_or((p.at, q), |s| s.at(t, p.at, q));
            match p.anchor.as_deref() {
                // Stays under the feet whatever the body does.
                Some("ground") => add(p.shape, p.at - lift, p.size, q, &p.color),
                Some("head") => add(p.shape, head + tilt * p.at, p.size, tilt * q, &p.color),
                Some(side @ ("left" | "right")) => {
                    let (base, basis, folded) = arms[usize::from(side == "right")];
                    // Held items travel with the wrist of a folded arm.
                    let reach = self.arms.map_or(0.53, |a| a[2]);
                    let at = p.at + V::Y * (reach * (1. - folded));
                    add(p.shape, base + basis * at, p.size, basis * q, &p.color)
                }
                _ if bent => add(p.shape, upper(at), p.size, bend * q, &p.color),
                _ => add(p.shape, at, p.size, q, &p.color),
            }
        }
        if let Some([_, _, length]) = self.arms {
            let color = self.sleeves.as_deref().or(self.legs.as_deref());
            let color = color.unwrap_or("#34304C");
            let hands = self.hands.as_deref().unwrap_or("#FFF8EE");
            for (p, q, folded) in arms {
                limbs::arm(&mut add, p, q, bend, length, folded, color, hands);
            }
        }
        if let Some([x, y, z, scale, curve]) = self.face_at {
            let mut face = |shape, p: V, size: V, q: Q, color: &str| {
                let dip = if curve > 0. {
                    (p.x * p.x + p.y * p.y * 0.5) * scale * scale / (2. * curve)
                } else {
                    0.
                };
                let at = v(x, y, z) + p * scale - V::Z * dip;
                add(shape, upper(at), size * scale, bend * q, color)
            };
            expression.cartoon(&mut face, self.speech.as_ref().map(|s| s.lips(t)));
        }
    }
}
const MAX_PARTS: usize = 600;
const MAX_KEYS: usize = 128;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actors_keep_proportions_and_move_independently() {
        let scene = crate::scene::parse(include_bytes!("../examples/backpack.json")).unwrap();
        let a = scene.pose(0.);
        let b = scene.pose(1.);
        assert!(b.len() > a.len());
        for (x, y) in a.iter().zip(&b) {
            assert!(x.center.is_finite() && y.center.is_finite());
        }
        let mut v: serde_json::Value =
            serde_json::from_slice(include_bytes!("../examples/backpack.json")).unwrap();
        let tracks: Vec<Track> = serde_json::from_value(v["performance"].clone()).unwrap();
        let mut pose = Vec::new();
        tracks[0].draw(0., &mut pose);
        assert_eq!(pose[0].size, V::new(0.33, 0.325, 0.17));
        assert!(matches!(pose[1].shape, Brick));
        assert!(matches!(pose[2].shape, Brick));
        assert!(pose[..11].iter().all(|p| matches!(p.shape, Brick)));
        assert!(matches!(pose[11].shape, Barrel));
        v["performance"][0]["keys"][1][0] = serde_json::json!(0);
        assert!(crate::scene::parse(v.to_string().as_bytes()).is_err());
    }
}
