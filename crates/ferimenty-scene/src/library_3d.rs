//! Author defined models and sets: groups, symmetry, tubes, automatic limb
//! joints and geometric checks. See docs/biblioteca-3d.md for the format.
use serde_json::{Map, Value as V, json};

/// Flattened pieces allowed in one model or set.
const MAX_PIECES: usize = 500;
const SHAPES: [&str; 12] = [
    "ball", "box", "cylinder", "torus", "rounded", "capsule", "brick", "barrel", "wedge", "cone",
    "dome", "half",
];

/// Models and sets that a document may cite by name.
#[derive(Clone, Debug, Default)]
pub struct Library {
    /// name -> model definition.
    pub models: Map<String, V>,
    /// name -> set definition.
    pub sets: Map<String, V>,
}
impl Library {
    /// Reads `{"models":{name:def},"sets":{name:def}}`. Both are optional.
    pub fn from_value(value: &V) -> Result<Self, String> {
        let take = |key: &str| match value.get(key) {
            None => Ok(Map::new()),
            Some(V::Object(map)) => Ok(map.clone()),
            Some(_) => Err(format!("{key} debe ser un objeto nombre: definición")),
        };
        Ok(Self {
            models: take("models")?,
            sets: take("sets")?,
        })
    }
}

type P = [f64; 3];
pub(super) type M = [[f64; 3]; 3];
const ID: M = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

pub(super) fn mul(a: M, b: M) -> M {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}
pub(super) fn apply(m: M, p: P) -> P {
    std::array::from_fn(|i| (0..3).map(|k| m[i][k] * p[k]).sum())
}
fn back(m: M, p: P) -> P {
    std::array::from_fn(|i| (0..3).map(|k| m[k][i] * p[k]).sum())
}
pub(super) fn add(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn times(a: P, k: f64) -> P {
    a.map(|v| v * k)
}
fn len(a: P) -> f64 {
    a.iter().map(|v| v * v).sum::<f64>().sqrt()
}
pub(super) fn axis(i: usize, degrees: f64) -> M {
    let (s, c) = degrees.to_radians().sin_cos();
    let (a, b) = ((i + 1) % 3, (i + 2) % 3);
    let mut m = ID;
    m[a][a] = c;
    m[b][b] = c;
    m[a][b] = -s;
    m[b][a] = s;
    m
}
/// The engine's rotation order: yaw, then pitch, then roll.
fn euler(r: P) -> M {
    mul(mul(axis(1, r[1]), axis(0, r[0])), axis(2, r[2]))
}
fn angles(m: M) -> P {
    let x = (-m[1][2]).clamp(-1., 1.).asin();
    let (y, z) = if m[1][2].abs() < 0.99999 {
        (m[0][2].atan2(m[2][2]), m[1][0].atan2(m[1][1]))
    } else {
        ((-m[2][0]).atan2(m[0][0]), 0.)
    };
    [x, y, z].map(f64::to_degrees)
}
fn round(v: f64) -> f64 {
    (v * 1000.).round() / 1000.
}

fn number(v: &V, what: &str) -> Result<f64, String> {
    v.as_f64()
        .filter(|v| v.is_finite() && v.abs() <= 1000.)
        .ok_or_else(|| format!("{what}: falta un número"))
}
fn point(v: &V, what: &str) -> Result<P, String> {
    let list = v
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| format!("{what}: escribe [x,y,z]"))?;
    Ok([
        number(&list[0], what)?,
        number(&list[1], what)?,
        number(&list[2], what)?,
    ])
}
fn optional(v: &V, what: &str, default: P) -> Result<P, String> {
    if v.is_null() {
        Ok(default)
    } else {
        point(v, what)
    }
}
fn scalar(v: &V, what: &str, default: f64) -> Result<f64, String> {
    if v.is_null() {
        Ok(default)
    } else {
        number(v, what)
    }
}
fn known<'a>(v: &'a V, what: &str, keys: &[&str]) -> Result<&'a Map<String, V>, String> {
    let map = v
        .as_object()
        .ok_or_else(|| format!("{what}: debe ser un objeto"))?;
    match map.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => Err(format!(
            "{what}: «{k}» no existe. Campos: {}",
            keys.join(", ")
        )),
        None => Ok(map),
    }
}

/// One solid after groups, repetition and symmetry.
#[derive(Clone)]
pub(super) struct Piece {
    shape: &'static str,
    pub(super) at: P,
    rot: M,
    size: P,
    pub(super) color: String,
    anchor: Option<String>,
    /// Pivot, rotation vector in degrees, cycles per scene and phase.
    swing: Option<(P, P, f64, f64)>,
    /// Where the author wrote it, for messages.
    pub(super) source: String,
}
impl Piece {
    fn value(&self) -> V {
        // The engine draws a unit capsule 0.45 wide; the author writes real half sizes.
        let wide = if self.shape == "capsule" {
            1. / 0.45
        } else {
            1.
        };
        let size = [self.size[0] * wide, self.size[1], self.size[2] * wide];
        let mut out = json!({"shape":self.shape,"at":self.at.map(round),
            "size":size.map(|v| round(v).clamp(0.005, 8.)),"color":self.color});
        let rot = angles(self.rot).map(round);
        if rot.iter().any(|v| v.abs() > 0.001) {
            out["rot"] = json!(rot);
        }
        if let Some(anchor) = &self.anchor {
            out["anchor"] = json!(anchor);
        }
        if let Some((pivot, turn, speed, phase)) = self.swing {
            out["swing"] = json!({"pivot":pivot.map(round),"turn":turn.map(round),
                "speed":speed,"phase":round(phase)});
        }
        out
    }
    /// True when `p` lies inside the piece grown by `margin`.
    pub(super) fn holds(&self, p: P, margin: f64) -> bool {
        let local = back(self.rot, sub(p, self.at));
        let d: P = std::array::from_fn(|i| local[i] / (self.size[i] + margin));
        let inside = |v: f64| v.abs() <= 1.;
        match self.shape {
            "box" | "brick" | "rounded" => d.iter().all(|&v| inside(v)),
            "cylinder" | "barrel" => inside(d[1]) && d[0] * d[0] + d[2] * d[2] <= 1.,
            "cone" => inside(d[1]) && d[0].hypot(d[2]) <= (1. - d[1]) * 0.5 + 0.08,
            "wedge" => inside(d[1]) && inside(d[2]) && d[0].abs() <= (d[1] + 1.) * 0.5 + 0.08,
            "dome" => d[1] >= -0.05 && len(d) <= 1.,
            "half" => d[1] <= 0.05 && inside(d[2]) && d[0].hypot(d[1]) <= 1.,
            "torus" => {
                (d[0].hypot(d[1].max(-1.)) <= 1.1 || d[0].hypot(d[2]) <= 1.1) && len(d) < 1.6
            }
            "capsule" => {
                let end = ((d[1].abs() - 0.55) / 0.45).max(0.);
                d[0].hypot(d[2]).hypot(end) <= 1.
            }
            _ => len(d) <= 1.,
        }
    }
    /// How round the front is at world height `y`, for a face lying on it.
    fn front_curve(&self, y: f64) -> Option<f64> {
        let up = ((y - self.at[1]) / self.size[1]).abs();
        let k = match self.shape {
            "ball" | "dome" => (1. - up * up).max(0.05).sqrt(),
            "capsule" => (1. - ((up - 0.55) / 0.45).max(0.).powi(2)).max(0.05).sqrt(),
            "cylinder" | "barrel" => 1.,
            _ => return None,
        };
        Some((self.size[0] * self.size[0] * k / self.size[2]).clamp(0.05, 8.))
    }
    /// Points spread over the piece, to test contact.
    fn samples(&self) -> impl Iterator<Item = P> + '_ {
        (0..27).map(move |i| {
            let mut k = [i % 3, i / 3 % 3, i / 9].map(|v| (v as f64 - 1.) * 0.92);
            if matches!(self.shape, "ball" | "capsule" | "torus" | "dome" | "half") {
                let n = len(k).max(1.);
                k = k.map(|v| v / n);
            }
            add(
                self.at,
                apply(self.rot, std::array::from_fn(|a| k[a] * self.size[a])),
            )
        })
    }
    fn touches(&self, other: &Piece) -> bool {
        self.samples().any(|p| other.holds(p, 0.025))
            || other.samples().any(|p| self.holds(p, 0.025))
    }
}

/// Deterministic 0..1 sequence.
struct Random(u64);
impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f64 / (1u64 << 24) as f64
    }
}

struct Flat<'a> {
    colors: &'a Map<String, V>,
    /// Colour of the enclosing group, used by pieces that do not set one.
    group: Option<String>,
    anchors: &'a Map<String, V>,
    random: Random,
    out: Vec<Piece>,
    /// Every problem found, so that the author fixes them all at once.
    errors: Vec<String>,
}
impl Flat<'_> {
    fn color(&self, v: &V, what: &str) -> Result<String, String> {
        if let (true, Some(color)) = (v.is_null(), &self.group) {
            return Ok(color.clone());
        }
        let fallback = json!("$color");
        let v = if v.is_null() { &fallback } else { v };
        let text = v
            .as_str()
            .ok_or_else(|| format!("{what}: falta color \"#RRGGBB\" o \"$nombre\""))?;
        let color = match text.strip_prefix('$') {
            Some(name) => self
                .colors
                .get(name)
                .and_then(V::as_str)
                .ok_or_else(|| format!("{what}: colors no define «{name}»"))?,
            None => text,
        };
        if color.len() == 7
            && color.starts_with('#')
            && color[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            Ok(color.to_string())
        } else {
            Err(format!("{what}: color «{color}» no es #RRGGBB"))
        }
    }
    fn list(&mut self, parts: &V, path: &str, depth: usize) -> Result<(), String> {
        let list = parts
            .as_array()
            .ok_or_else(|| format!("{path}: debe ser una lista de piezas"))?;
        for (i, part) in list.iter().enumerate() {
            let start = self.out.len();
            if let Err(e) = self.part(part, &format!("{path}[{i}]"), depth) {
                self.out.truncate(start);
                self.errors.push(e);
            }
            if self.out.len() > MAX_PIECES {
                return Err(format!("{path}: más de {MAX_PIECES} piezas"));
            }
        }
        Ok(())
    }
    fn part(&mut self, part: &V, what: &str, depth: usize) -> Result<(), String> {
        known(
            part,
            what,
            &[
                "shape", "at", "size", "color", "rot", "scale", "anchor", "mirror", "repeat",
                "radial", "swing", "parts", "points", "radius", "jitter", "layer", "id",
            ],
        )?;
        let start = self.out.len();
        let group = part.get("parts").is_some();
        if group {
            if depth > 4 {
                return Err(format!("{what}: máximo 4 niveles de grupos"));
            }
            let outer = self.group.clone();
            if !part["color"].is_null() {
                self.group = Some(self.color(&part["color"], what)?);
            }
            let done = self.list(&part["parts"], &format!("{what}.parts"), depth + 1);
            self.group = outer;
            done?;
        } else if part["shape"] == "tube" {
            self.tube(part, what)?;
        } else {
            let shape = SHAPES
                .into_iter()
                .find(|s| part["shape"] == *s)
                .ok_or_else(|| {
                    format!(
                        "{what}: shape debe ser tube o uno de: {}",
                        SHAPES.join(", ")
                    )
                })?;
            let size = match part["size"].as_f64() {
                Some(r) => [r; 3],
                None => point(
                    &part["size"],
                    &format!("{what}.size (semiejes [x,y,z] o un radio)"),
                )?,
            };
            if size.iter().any(|v| !(0.004..=8.).contains(v)) {
                return Err(format!("{what}: size son semiejes entre 0.005 y 8"));
            }
            let color = self.color(&part["color"], what)?;
            self.out.push(Piece {
                shape,
                at: [0.; 3],
                rot: ID,
                size,
                color,
                anchor: None,
                swing: None,
                source: what.to_string(),
            });
        }
        // Place the piece or the group.
        let mut at = optional(&part["at"], &format!("{what}.at"), [0.; 3])?;
        let mut anchor = None;
        if let Some(name) = part.get("anchor").and_then(V::as_str) {
            match self.anchors.get(name) {
                Some(p) => at = add(at, point(p, what)?),
                None if matches!(name, "left" | "right" | "ground") => anchor = Some(name),
                None => {
                    return Err(format!(
                        "{what}: anchor «{name}» no está en anchors (o usa left, right, ground)"
                    ));
                }
            }
        }
        let rot = euler(optional(&part["rot"], what, [0.; 3])?);
        let scale = scalar(&part["scale"], what, 1.)?;
        let mut swing = None;
        if let Some(s) = part.get("swing") {
            let what = format!("{what}.swing");
            known(s, &what, &["pivot", "turn", "speed", "phase", "phase_step"])?;
            swing = Some((
                optional(&s["pivot"], &what, at)?,
                point(&s["turn"], &format!("{what}.turn (grados)"))?,
                scalar(&s["speed"], &what, 2.)?,
                scalar(&s["phase"], &what, 0.)?,
                scalar(&s["phase_step"], &what, 0.)?,
            ));
        }
        let mut base: Vec<Piece> = self.out.split_off(start);
        for p in &mut base {
            p.at = add(at, apply(rot, times(p.at, scale)));
            p.rot = mul(rot, p.rot);
            p.size = times(p.size, scale);
            if anchor.is_some() {
                p.anchor = anchor.map(str::to_string);
            }
            if let Some((pivot, turn, speed, phase)) = p.swing {
                p.swing = Some((
                    add(at, apply(rot, times(pivot, scale))),
                    apply(rot, turn),
                    speed,
                    phase,
                ));
            }
            if let Some((pivot, turn, speed, phase, _)) = swing {
                p.swing = Some((pivot, turn, speed, phase));
            }
        }
        let step = swing.map_or(0., |s| s.4);
        let shifted = |p: &Piece, i: usize| {
            p.swing
                .map(|(pivot, turn, speed, phase)| (pivot, turn, speed, phase + step * i as f64))
        };
        if let Some(r) = part.get("repeat") {
            let what = format!("{what}.repeat");
            known(r, &what, &["count", "move", "turn", "scale"])?;
            let count = count(&r["count"], &what)?;
            let shift = optional(&r["move"], &what, [0.; 3])?;
            let turn = optional(&r["turn"], &what, [0.; 3])?;
            let grow = scalar(&r["scale"], &what, 1.)?;
            let mut copies = vec![];
            for i in 0..count {
                for p in &base {
                    let mut c = p.clone();
                    let k = grow.powi(i as i32);
                    let spin = euler(times(turn, i as f64));
                    c.at = add(at, add(times(shift, i as f64), apply(spin, sub(p.at, at))));
                    c.rot = mul(spin, p.rot);
                    c.size = times(p.size, k);
                    c.swing = shifted(p, i)
                        .map(|(pivot, t, s, f)| (add(pivot, times(shift, i as f64)), t, s, f));
                    copies.push(c);
                }
            }
            base = copies;
        }
        if let Some(r) = part.get("radial") {
            let what = format!("{what}.radial");
            known(r, &what, &["count", "axis", "start", "arc", "center"])?;
            let count = count(&r["count"], &what)?;
            let around = match r["axis"].as_str() {
                Some("x") => 0,
                None | Some("y") => 1,
                Some("z") => 2,
                _ => return Err(format!("{what}: axis x, y o z")),
            };
            let first = scalar(&r["start"], &what, 0.)?;
            let arc = scalar(&r["arc"], &what, 360.)?;
            let gap = if arc.abs() >= 360. {
                arc / count as f64
            } else {
                arc / (count.max(2) - 1) as f64
            };
            let center = optional(&r["center"], &what, [0.; 3])?;
            let mut copies = vec![];
            for i in 0..count {
                let spin = axis(around, first + gap * i as f64);
                for p in &base {
                    let mut c = p.clone();
                    c.at = add(center, apply(spin, sub(p.at, center)));
                    c.rot = mul(spin, p.rot);
                    c.swing = shifted(p, i).map(|(pivot, t, s, f)| {
                        (
                            add(center, apply(spin, sub(pivot, center))),
                            apply(spin, t),
                            s,
                            f,
                        )
                    });
                    copies.push(c);
                }
            }
            base = copies;
        }
        if let Some(plane) = part.get("mirror") {
            if plane != "x" {
                return Err(format!("{what}: mirror solo admite \"x\""));
            }
            let flip: M = [[-1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
            let copies: Vec<_> = base
                .iter()
                .map(|p| {
                    let mut c = p.clone();
                    c.at = apply(flip, p.at);
                    c.rot = mul(mul(flip, p.rot), flip);
                    c.anchor = p.anchor.as_deref().map(|a| match a {
                        "left" => "right".to_string(),
                        "right" => "left".to_string(),
                        other => other.to_string(),
                    });
                    c.swing = p
                        .swing
                        .map(|(pivot, t, s, f)| (apply(flip, pivot), [t[0], -t[1], -t[2]], s, f));
                    c
                })
                .collect();
            base.extend(copies);
        }
        if let Some(j) = part.get("jitter") {
            let what = format!("{what}.jitter");
            known(j, &what, &["at", "scale", "colors"])?;
            let range = optional(&j["at"], &what, [0.; 3])?;
            let size = scalar(&j["scale"], &what, 0.)?.clamp(0., 0.9);
            let palette = j["colors"]
                .as_array()
                .map(|list| {
                    list.iter()
                        .map(|c| self.color(c, &what))
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?
                .unwrap_or_default();
            for p in &mut base {
                let shift: P = std::array::from_fn(|i| (self.random.next() * 2. - 1.) * range[i]);
                p.at = add(p.at, shift);
                p.size = times(p.size, 1. + (self.random.next() * 2. - 1.) * size);
                if !palette.is_empty() {
                    let pick = (self.random.next() * palette.len() as f64) as usize;
                    p.color = palette[pick % palette.len()].clone();
                }
            }
        }
        self.out.extend(base);
        Ok(())
    }
    /// A smooth tube through `points`, thick `radius` or `[from, to]`.
    fn tube(&mut self, part: &V, what: &str) -> Result<(), String> {
        let points = part["points"]
            .as_array()
            .filter(|a| (2..=12).contains(&a.len()))
            .ok_or_else(|| format!("{what}: tube necesita points con 2 a 12 [x,y,z]"))?
            .iter()
            .map(|p| point(p, what))
            .collect::<Result<Vec<_>, _>>()?;
        let (r0, r1) = match part["radius"].as_array() {
            Some(a) if a.len() == 2 => (number(&a[0], what)?, number(&a[1], what)?),
            _ => {
                let r = number(&part["radius"], &format!("{what}.radius"))?;
                (r, r)
            }
        };
        if ![r0, r1].iter().all(|r| (0.005..=4.).contains(r)) {
            return Err(format!("{what}: radius entre 0.005 y 4"));
        }
        let color = self.color(&part["color"], what)?;
        let n = points.len() - 1;
        // Catmull-Rom through the control points.
        let curve = |u: f64| {
            let i = (u.floor() as usize).min(n - 1);
            let t = u - i as f64;
            let [a, b, c, d] = [
                points[i.saturating_sub(1)],
                points[i],
                points[i + 1],
                points[(i + 2).min(n)],
            ];
            std::array::from_fn::<f64, 3, _>(|k| {
                0.5 * (2. * b[k]
                    + (c[k] - a[k]) * t
                    + (2. * a[k] - 5. * b[k] + 4. * c[k] - d[k]) * t * t
                    + (3. * b[k] - a[k] - 3. * c[k] + d[k]) * t * t * t)
            })
        };
        let steps = n * 4;
        let piece = |shape, at, rot, size| Piece {
            shape,
            at,
            rot,
            size,
            color: color.clone(),
            anchor: None,
            swing: None,
            source: what.to_string(),
        };
        for s in 0..=steps {
            let u = s as f64 / steps as f64;
            let p = curve(u * n as f64);
            let r = r0 + (r1 - r0) * u;
            self.out.push(piece("ball", p, ID, [r; 3]));
            if s == steps {
                break;
            }
            let q = curve((s + 1) as f64 / steps as f64 * n as f64);
            let d = sub(q, p);
            let length = len(d);
            if length < 0.005 {
                continue;
            }
            let pitch = (d[1] / length).clamp(-1., 1.).acos().to_degrees();
            let yaw = d[0].atan2(d[2]).to_degrees();
            let mid = times(add(p, q), 0.5);
            let thick = (r + r0 + (r1 - r0) * (s + 1) as f64 / steps as f64) * 0.5;
            self.out.push(piece(
                "cylinder",
                mid,
                mul(axis(1, yaw), axis(0, pitch)),
                [thick * 0.99, length * 0.5, thick * 0.99],
            ));
        }
        Ok(())
    }
}
fn count(v: &V, what: &str) -> Result<usize, String> {
    v.as_u64()
        .filter(|n| (1..=64).contains(n))
        .map(|n| n as usize)
        .ok_or_else(|| format!("{what}: count de 1 a 64"))
}

fn flatten(
    parts: &V,
    what: &str,
    colors: &Map<String, V>,
    anchors: &Map<String, V>,
    seed: u64,
) -> Result<Vec<Piece>, String> {
    let mut flat = Flat {
        colors,
        group: None,
        anchors,
        random: Random(seed.wrapping_mul(2654435761) + 17),
        out: vec![],
        errors: vec![],
    };
    flat.list(parts, what, 0)?;
    if flat.errors.is_empty() {
        Ok(flat.out)
    } else {
        Err(flat.errors.join("\n"))
    }
}

struct Built {
    pieces: Vec<Piece>,
    track: Map<String, V>,
    /// Notes about joints the author left in the air.
    notes: Vec<String>,
}

/// A link from a joint to the body when the joint is outside every piece.
fn join(pieces: &[Piece], joint: P, towards: P, radius: f64, color: &str) -> Option<Piece> {
    let inside = |p: P| {
        pieces
            .iter()
            .any(|q| q.anchor.is_none() && q.holds(p, 0.01))
    };
    if inside(joint) {
        return None;
    }
    // March from the joint to the target until a piece is found.
    let end = (1..=60)
        .map(|i| add(joint, times(sub(towards, joint), f64::from(i) / 60.)))
        .find(|&p| inside(p))?;
    let d = sub(end, joint);
    let length = len(d);
    if length < 0.03 {
        return None;
    }
    let pitch = (d[1] / length).clamp(-1., 1.).acos().to_degrees();
    let yaw = d[0].atan2(d[2]).to_degrees();
    Some(Piece {
        shape: "cylinder",
        at: add(joint, times(d, 0.5 + 0.02 / length)),
        rot: mul(axis(1, yaw), axis(0, pitch)),
        size: [radius, length * 0.5 + 0.03, radius],
        color: color.to_string(),
        anchor: None,
        swing: None,
        source: "enlace".to_string(),
    })
}

fn build(name: &str, def: &V, track: &Map<String, V>) -> Result<Built, String> {
    let what = format!("models.{name}");
    known(
        def,
        &what,
        &[
            "colors", "parts", "face", "arms", "legs", "anchors", "size", "glow", "about",
        ],
    )?;
    let mut colors = def["colors"].as_object().cloned().unwrap_or_default();
    if let Some(over) = track.get("colors").and_then(V::as_object) {
        colors.extend(over.clone());
    }
    if let Some(color) = track.get("color").filter(|c| c.is_string()) {
        colors.insert("color".into(), color.clone());
    }
    let color_of = |v: &V, default: &str| -> Result<String, String> {
        let flat = Flat {
            colors: &colors,
            group: None,
            anchors: &Map::new(),
            random: Random(0),
            out: vec![],
            errors: vec![],
        };
        if v.is_null() {
            Ok(default.to_string())
        } else {
            flat.color(v, &what)
        }
    };
    let mut anchors = def["anchors"].as_object().cloned().unwrap_or_default();
    for (key, value) in &anchors {
        point(value, &format!("{what}.anchors.{key}"))?;
    }
    let mut pieces = flatten(
        &def["parts"],
        &format!("{what}.parts"),
        &colors,
        &anchors,
        1,
    )?;
    if pieces.is_empty() {
        return Err(format!("{what}: parts está vacío"));
    }
    let mut notes = vec![];
    let mut out = Map::new();
    let main = colors
        .get("color")
        .and_then(V::as_str)
        .map_or_else(|| pieces[0].color.clone(), str::to_string);
    out.insert("kind".into(), json!("custom"));
    out.insert("color".into(), json!(main));
    if let Some(list) = def.get("glow") {
        let list = list
            .as_array()
            .ok_or_else(|| format!("{what}.glow: lista de colores, por ejemplo [\"$luz\"]"))?
            .iter()
            .map(|c| color_of(c, &main))
            .collect::<Result<Vec<_>, _>>()?;
        out.insert("glow".into(), json!(list));
    }
    if let Some(legs) = def.get("legs") {
        let what = format!("{what}.legs");
        known(
            legs,
            &what,
            &["hip", "spread", "pairs", "depth", "color", "shoes"],
        )?;
        let hip = scalar(&legs["hip"], &format!("{what}.hip (altura de cadera)"), 0.4)?;
        let spread = scalar(&legs["spread"], &format!("{what}.spread (semiancho)"), 0.17)?;
        if !(0.18..=2.).contains(&hip) || !(0.06..=2.).contains(&spread) {
            return Err(format!("{what}: hip 0.18..2 y spread 0.06..2"));
        }
        let pairs = legs["pairs"].as_u64().unwrap_or(1);
        if !(1..=2).contains(&pairs) {
            return Err(format!("{what}: pairs 1 o 2"));
        }
        let depth = scalar(&legs["depth"], &what, 0.6)?.clamp(0., 4.);
        let color = color_of(&legs["color"], "#4A3A4E")?;
        out.insert("stride".into(), json!([hip, spread, hip]));
        out.insert("legs".into(), json!(color));
        out.insert("shoes".into(), json!(color_of(&legs["shoes"], "#E5384F")?));
        let rows: &[f64] = if pairs == 2 {
            out.insert("pairs".into(), json!(2));
            out.insert("depth".into(), json!(depth));
            &[0.5, -0.5]
        } else {
            &[0.]
        };
        let top = pieces.iter().map(|p| p.at[1]).fold(hip, f64::max);
        for &row in rows {
            for side in [-1., 1.] {
                let joint = [side * spread, hip, row * depth];
                let link = [top, hip + 0.4, hip + 0.2].iter().find_map(|&y| {
                    join(
                        &pieces,
                        joint,
                        [0., y, row * depth * 0.5],
                        hip * 0.14,
                        &color,
                    )
                });
                if let Some(link) = link {
                    notes.push(format!(
                        "legs: la cadera [{:.2},{hip:.2},{:.2}] quedaba fuera del cuerpo; \
                         se añadió un enlace. Sube legs.hip o baja el cuerpo",
                        joint[0], joint[2]
                    ));
                    pieces.push(link);
                }
            }
        }
    }
    if let Some(arms) = def.get("arms") {
        let what = format!("{what}.arms");
        known(arms, &what, &["at", "length", "color", "hands"])?;
        let at = arms["at"]
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or_else(|| format!("{what}.at: [semiancho, altura] del hombro"))?;
        let (w, y) = (number(&at[0], &what)?, number(&at[1], &what)?);
        let length = scalar(&arms["length"], &what, 0.45)?;
        if !(0.05..=4.).contains(&length) || w.abs() > 4. || y.abs() > 4. {
            return Err(format!("{what}: at hasta 4 y length 0.05..4"));
        }
        let color = color_of(&arms["color"], "#4A3A4E")?;
        out.insert("arms".into(), json!([y, w, length]));
        out.insert("sleeves".into(), json!(color));
        out.insert("hands".into(), json!(color_of(&arms["hands"], "#FFF8EE")?));
        for side in [-1., 1.] {
            if let Some(link) = join(
                &pieces,
                [side * w, y, 0.],
                [0., y, 0.],
                length * 0.12,
                &color,
            ) {
                notes.push(format!(
                    "arms: el hombro [{:.2},{y:.2}] quedaba fuera del cuerpo; se añadió un enlace. \
                     Reduce arms.at[0]",
                    side * w
                ));
                pieces.push(link);
            }
        }
        for (key, side) in [("hand_left", -1.), ("hand_right", 1.)] {
            anchors
                .entry(key)
                .or_insert_with(|| json!([side * (w + length * 0.4), y - length * 0.9, 0.]));
        }
    }
    if let Some(face) = def.get("face") {
        let what = format!("{what}.face");
        known(face, &what, &["at", "size", "curve", "mood"])?;
        let at = point(&face["at"], &format!("{what}.at"))?;
        let size = scalar(&face["size"], &what, 1.)?;
        if !(0.2..=4.).contains(&size) {
            return Err(format!("{what}: size 0.2..4"));
        }
        // Without `curve` the face follows the round piece it lies on.
        let under = |z: f64| add(at, [0., 0., -z * size]);
        let natural = (0..5)
            .find_map(|i| {
                let p = under(0.03 + 0.05 * f64::from(i));
                pieces
                    .iter()
                    .find(|q| q.anchor.is_none() && q.holds(p, 0.01))
            })
            .and_then(|q| q.front_curve(at[1]))
            .unwrap_or(0.);
        let curve = scalar(&face["curve"], &what, natural)?;
        out.insert("face_at".into(), json!([at[0], at[1], at[2], size, curve]));
        let mood = face["mood"].as_str().unwrap_or("happy");
        out.insert("face".into(), json!([{"at":0,"mood":mood}]));
    }
    if let Some(size) = def.get("size") {
        out.insert("size".into(), size.clone());
    }
    out.insert(
        "parts".into(),
        V::Array(pieces.iter().map(Piece::value).collect()),
    );
    out.insert("anchors".into(), V::Object(anchors));
    Ok(Built {
        pieces,
        track: out,
        notes,
    })
}

/// Track fields of a model, to be merged under those the scene already wrote.
pub(super) fn model(name: &str, def: &V, track: &Map<String, V>) -> Result<Map<String, V>, String> {
    build(name, def, track).map(|b| b.track)
}

/// Disconnected pieces, separated limbs and covered faces.
pub(super) fn lint(name: &str, def: &V) -> Result<Vec<String>, String> {
    let built = build(name, def, &Map::new())?;
    let mut out = built.notes;
    // Group touching pieces; everything should hang from the largest group.
    let body: Vec<&Piece> = built
        .pieces
        .iter()
        .filter(|p| p.anchor.is_none() && p.swing.is_none())
        .collect();
    let mut group: Vec<usize> = (0..body.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for (i, piece) in body.iter().enumerate() {
        for (j, other) in body.iter().enumerate().take(i) {
            let (a, b) = (root(&mut group, i), root(&mut group, j));
            if a != b && piece.touches(other) {
                group[a] = b;
            }
        }
    }
    let mut weight = std::collections::HashMap::<usize, f64>::new();
    for (i, piece) in body.iter().enumerate() {
        let s = piece.size;
        *weight.entry(root(&mut group, i)).or_default() += s[0] * s[1] * s[2];
    }
    let main = weight
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|w| *w.0);
    let mut told = std::collections::HashSet::new();
    for (i, p) in body.iter().enumerate() {
        let r = root(&mut group, i);
        if Some(r) != main && told.insert(r) && told.len() <= 6 {
            out.push(format!(
                "pieza flotante: {} en [{:.2},{:.2},{:.2}] no toca el cuerpo",
                p.source, p.at[0], p.at[1], p.at[2]
            ));
        }
    }
    if let Some(face) = built.track.get("face_at") {
        let at = point(&json!([face[0], face[1], face[2]]), name)?;
        let k = face[3].as_f64().unwrap_or(1.);
        let spots = [[-0.085, 0.045], [0.085, 0.045], [0., -0.08]];
        let mut covering = std::collections::BTreeSet::new();
        let mut supported = false;
        for [x, y] in spots {
            let p = add(at, [x * k, y * k, 0.]);
            for piece in &body {
                if piece.holds(add(p, [0., 0., 0.05 * k]), 0.) {
                    covering.insert(piece.source.clone());
                }
                supported |=
                    (0..6).any(|i| piece.holds(add(p, [0., 0., -0.03 * f64::from(i)]), 0.02));
            }
        }
        if !covering.is_empty() {
            out.push(format!(
                "cara tapada por {}. Sube face.at z o quita esas piezas de delante",
                covering.into_iter().collect::<Vec<_>>().join(", ")
            ));
        } else if !supported {
            out.push("cara en el aire: acerca face.at z a la superficie del cuerpo".into());
        }
    }
    let low = body
        .iter()
        .map(|p| p.at[1] - p.size[1])
        .fold(f64::MAX, f64::min);
    if def.get("legs").is_none() && low > 0.6 {
        out.push(format!(
            "sin legs el modelo flota a {low:.2} del suelo (origen en y=0). Baja las piezas o ignora si vuela"
        ));
    } else if low < -0.05 {
        out.push(format!(
            "hay piezas bajo el suelo (y={low:.2}); el origen son los pies"
        ));
    }
    Ok(out)
}

/// Pieces of these colours give light instead of receiving it.
pub(super) fn shine(doc: &mut V, colors: &[V]) {
    if doc["effects"].is_null() {
        doc["effects"] = json!({});
    }
    if doc["effects"]["materials"].is_null() {
        doc["effects"]["materials"] = json!({});
    }
    let Some(materials) = doc["effects"]["materials"].as_object_mut() else {
        return;
    };
    for color in colors.iter().filter_map(V::as_str) {
        if !materials.keys().any(|k| k.eq_ignore_ascii_case(color)) {
            materials.insert(color.to_string(), json!("lamp"));
        }
    }
}

/// Nodes and scene fields of `direct.set`.
pub(super) fn set(doc: &mut V, name: &str, def: &V, origin: P, seed: u64) -> Result<(), String> {
    let what = format!("sets.{name}");
    known(
        def,
        &what,
        &[
            "sky",
            "ground",
            "floor",
            "lighting",
            "nodes",
            "foreground",
            "colors",
            "glow",
            "about",
        ],
    )?;
    let colors = def["colors"].as_object().cloned().unwrap_or_default();
    let list = def["nodes"]
        .as_array()
        .ok_or_else(|| format!("{what}.nodes: falta la lista de piezas"))?;
    let none = Map::new();
    let mut flat = Flat {
        colors: &colors,
        group: None,
        anchors: &none,
        random: Random(seed.wrapping_mul(2654435761) + 17),
        out: vec![],
        errors: vec![],
    };
    let mut nodes = vec![];
    for (i, part) in list.iter().enumerate() {
        let start = flat.out.len();
        if let Err(e) = flat.part(part, &format!("{what}.nodes[{i}]"), 0) {
            flat.out.truncate(start);
            flat.errors.push(e);
            continue;
        }
        if flat.out.len() > MAX_PIECES * 2 {
            return Err(format!("{what}: más de {} piezas", MAX_PIECES * 2));
        }
        // "mid" stands in front of the back wall layer.
        let depth = match part["layer"].as_str() {
            None | Some("back") => 0.,
            Some("mid") => 1.2,
            _ => return Err(format!("{what}.nodes[{i}]: layer back o mid")),
        };
        let id = part["id"].as_str();
        for (j, p) in flat.out[start..].iter().enumerate() {
            let mut moved = p.clone();
            moved.at = add(add(origin, p.at), [0., 0., depth]);
            moved.swing = None;
            let mut node = moved.value();
            node.as_object_mut().map(|o| o.remove("anchor"));
            node["id"] = match id {
                Some(id) if j == 0 => json!(id),
                Some(id) => json!(format!("{id}_{j}")),
                None => json!(format!("{name}_{}", start + j)),
            };
            nodes.push(node);
        }
    }
    if !flat.errors.is_empty() {
        return Err(flat.errors.join("\n"));
    }
    for (field, key) in [
        ("background", "sky"),
        ("ground", "ground"),
        ("lighting", "lighting"),
    ] {
        if doc.get(field).is_none() {
            if let Some(v) = def.get(key) {
                doc[field] = v.clone();
            } else if field == "lighting" {
                doc[field] = json!("studio");
            }
        }
    }
    if doc["effects"].is_null() {
        doc["effects"] = json!({});
    }
    if let Some(list) = def.get("glow") {
        let list = list
            .as_array()
            .ok_or_else(|| format!("{what}.glow: lista de colores, por ejemplo [\"$sol\"]"))?
            .iter()
            .map(|c| flat.color(c, &format!("{what}.glow")).map(|c| json!(c)))
            .collect::<Result<Vec<_>, _>>()?;
        shine(doc, &list);
    }
    if doc["effects"]["calm"].is_null() {
        doc["effects"]["calm"] = json!(true);
    }
    if let Some(floor) = def.get("floor") {
        known(floor, &format!("{what}.floor"), &["pattern", "accent"])?;
        if doc["effects"]["floor"].is_null() {
            doc["effects"]["floor"] = floor["pattern"].clone();
        }
        if let Some(accent) = floor.get("accent") {
            doc["effects"]["floor_accent"] = accent.clone();
        }
    }
    if let Some(front) = def.get("foreground") {
        doc["effects"]["foreground"] = if front.is_array() {
            let props = flatten(front, &format!("{what}.foreground"), &colors, &none, seed)?;
            V::Array(
                props
                    .iter()
                    .map(|p| {
                        let mut v = p.value();
                        v.as_object_mut().map(|o| {
                            o.remove("swing");
                            o.remove("anchor")
                        });
                        v
                    })
                    .collect(),
            )
        } else {
            front.clone()
        };
    }
    if doc["nodes"].is_null() {
        doc["nodes"] = json!([]);
    }
    let all = doc["nodes"]
        .as_array_mut()
        .ok_or("nodes debe ser una lista")?;
    if nodes
        .first()
        .is_some_and(|n| all.iter().any(|m| m["id"] == n["id"]))
    {
        return Err(format!(
            "El escenario {name} ya está en nodes (reuse lo conserva). Quita direct.set"
        ));
    }
    all.extend(nodes);
    Ok(())
}
