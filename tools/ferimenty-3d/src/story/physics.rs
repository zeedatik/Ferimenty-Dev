//! Bake fixed-rate contacts once, then sample without a mutable playback cursor.
use super::{Node, Shape, V};
use glam::{EulerRot, Quat};
use serde::Deserialize;
#[derive(Clone, Copy)]
struct Obstacle {
    p: V,
    half: V,
    rot: Quat,
    kind: Shape,
}
impl Obstacle {
    fn resolve(self, b: &mut Body) {
        let diff = b.p - self.p;
        if diff.length_squared() > (self.half.length() + b.r).powi(2) {
            return;
        }
        let inv = self.rot.conjugate();
        let mut local = Body {
            p: inv * diff,
            v: inv * b.v,
            r: b.r,
            e: b.e,
        };
        let q = local.p;
        let h = self.half;
        let radial = V::new(q.x, 0., q.z);
        let axis = radial.try_normalize().unwrap_or(V::X);
        let mut round = |center: V, r: f32| {
            let d = q - center;
            let normal = d.try_normalize().unwrap_or(V::X);
            local.push(normal, b.r + r - d.length());
        };
        match self.kind {
            Shape::Box | Shape::Wedge | Shape::Cone | Shape::Dome | Shape::Half => {
                local.wall(V::ZERO, h)
            }
            Shape::Rounded | Shape::Brick => {
                let radius = h.min_element()
                    * if matches!(self.kind, Shape::Brick) {
                        0.066
                    } else {
                        0.28
                    };
                local.r += radius;
                local.wall(V::ZERO, h - V::splat(radius));
            }
            Shape::Ball => round(V::ZERO, h.x),
            Shape::Capsule => round(V::Y * q.y.clamp(-h.y * 0.55, h.y * 0.55), 0.45 * h.x),
            Shape::Torus => round(axis * 0.74 * h.x, 0.26 * h.x),
            Shape::Cylinder | Shape::Barrel => {
                let bevel = if matches!(self.kind, Shape::Barrel) {
                    0.39 * h.x
                } else {
                    0.
                };
                let dx = radial.length() - h.x + bevel;
                let dy = q.y.abs() - h.y + bevel;
                let up = V::Y * q.y.signum();
                let normal = if dx > 0. && dy > 0. {
                    (axis * dx + up * dy).normalize()
                } else if dx > dy {
                    axis
                } else {
                    up
                };
                let distance = dx.max(dy).min(0.) + dx.max(0.).hypot(dy.max(0.)) - bevel;
                local.push(normal, b.r - distance);
            }
        }
        b.p += self.rot * (local.p - q);
        b.v += self.rot * (local.v - inv * b.v);
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    seconds: f32,
    balls: Vec<Launch>,
    #[serde(default)]
    walls: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    id: String,
    velocity: V,
    bounce: f32,
}
struct Body {
    p: V,
    v: V,
    r: f32,
    e: f32,
}
impl Body {
    fn push(&mut self, n: V, depth: f32) {
        if depth <= 0. {
            return;
        }
        self.p += n * depth;
        let speed = self.v.dot(n);
        if speed < 0. {
            let bounce = if speed < -0.32 { self.e } else { 0. };
            self.v = (self.v - n * speed) * 0.992 - n * speed * bounce;
        }
    }
    fn wall(&mut self, center: V, half: V) {
        let q = self.p - center;
        let d = q - q.clamp(-half, half);
        let len = d.length();
        if len > 0. {
            self.push(d / len, self.r - len)
        } else {
            let gap = half - q.abs();
            let axis = if gap.x <= gap.y.min(gap.z) {
                0
            } else if gap.y <= gap.z {
                1
            } else {
                2
            };
            let mut n = V::ZERO;
            n[axis] = q[axis].signum();
            self.push(n, self.r + gap[axis])
        }
    }
    fn collide(&mut self, other: &mut Self) {
        let d = self.p - other.p;
        let dist = d.length();
        let overlap = self.r + other.r - dist;
        if overlap <= 0. {
            return;
        }
        let normal = if dist > 1e-6 { d / dist } else { V::X };
        let share = other.r.powi(3) / (self.r.powi(3) + other.r.powi(3));
        self.p += normal * overlap * share;
        other.p -= normal * overlap * (1. - share);
        let impulse = -(1. + self.e.min(other.e)) * (self.v - other.v).dot(normal).min(0.);
        self.v += normal * impulse * share;
        other.v -= normal * impulse * (1. - share);
    }
}
pub(super) struct Track {
    pub ids: Vec<usize>,
    pub fixed: Vec<usize>,
    samples: Vec<V>,
}
impl Track {
    pub fn sample(&self, t: f32) -> impl Iterator<Item = (usize, V)> + '_ {
        let n = self.ids.len();
        let last = self.samples.len() / n - 1;
        let f = t.clamp(0., 1.) * last as f32;
        let j = f.floor() as usize;
        self.ids.iter().enumerate().map(move |(k, id)| {
            (
                *id,
                self.samples[j * n + k].lerp(self.samples[(j + 1).min(last) * n + k], f.fract()),
            )
        })
    }
}
impl Config {
    pub fn bake(self, nodes: &[Node], meshes: &[crate::mesh::Mesh]) -> Result<Track, String> {
        if !(0.1..=30.).contains(&self.seconds)
            || !(1..=16).contains(&self.balls.len())
            || self.walls.len() > 32
        {
            return Err("physics: 0.1..30 s, 1..16 balls, hasta 32 walls".into());
        }
        let mut fixed = Vec::new();
        let mut ids = Vec::new();
        let mut find = |name: &str| -> Result<_, String> {
            let i = nodes
                .iter()
                .position(|n| n.id == name)
                .ok_or("physics: nodo inexistente")?;
            let n = &nodes[i];
            if n.parent.is_some() || fixed.contains(&i) {
                return Err("physics requiere raíces únicas".into());
            }
            fixed.push(i);
            Ok((
                i,
                n.at.unwrap_or_default(),
                n.size.unwrap_or_default() * n.scale.unwrap_or(1.),
                n.shape,
            ))
        };
        let mut bodies = Vec::new();
        for b in self.balls {
            let (id, p, s, shape) = find(&b.id)?;
            if !matches!(shape, Some(Shape::Ball))
                || s.max_element() != s.min_element()
                || !(0.06..=2.).contains(&s.x)
                || !(0.0..=1.).contains(&b.bounce)
                || b.velocity.length() > 12.
            {
                return Err(
                    "physics: esfera, radio 0.06..2, velocidad hasta 12, bounce 0..1".into(),
                );
            }
            ids.push(id);
            bodies.push(Body {
                p,
                v: b.velocity,
                r: s.x,
                e: b.bounce,
            });
        }
        let mut walls = Vec::new();
        for name in self.walls {
            let (i, p, half, shape) = find(&name)?;
            let kind = shape.ok_or("sin geometría de contacto")?;
            let valid = match kind {
                Shape::Box | Shape::Brick | Shape::Rounded => true,
                Shape::Cylinder => half.x == half.z,
                _ => half.max_element() == half.min_element(),
            };
            if !valid || half.min_element() < 0.005 {
                return Err("walls: cilindro circular o forma curva de escala uniforme".into());
            }
            let r = nodes[i].rot.unwrap_or_default() * (std::f32::consts::PI / 180.);
            walls.push(Obstacle {
                p,
                half,
                kind,
                rot: Quat::from_euler(EulerRot::YXZ, r.y, r.x, r.z),
            });
        }
        if meshes.iter().any(|m| m.travel.length() > self.seconds * 6.) {
            return Err("velocidad de malla máxima 6".into());
        }
        let steps = (self.seconds
            * if meshes.iter().any(|m| m.travel != V::ZERO) {
                480.
            } else {
                240.
            })
        .ceil() as usize;
        let dt = self.seconds / steps as f32;
        let mut samples = Vec::with_capacity((steps + 1) * ids.len());
        for k in 0..=steps {
            if k > 0 {
                for b in &mut bodies {
                    b.v.y -= 9.81 * dt;
                    b.v = b.v.clamp_length_max(12.);
                    b.p += b.v * dt;
                }
            }
            for _ in 0..4 {
                for i in 0..bodies.len() {
                    let (left, right) = bodies.split_at_mut(i);
                    let b = &mut right[0];
                    for a in left {
                        b.collide(a);
                    }
                    for obstacle in &walls {
                        obstacle.resolve(b)
                    }
                    for mesh in meshes {
                        let v = mesh.travel / self.seconds;
                        if let Some((normal, depth)) =
                            mesh.contact(b.p - mesh.offset(k as f32 / steps as f32), b.r, b.v - v)
                        {
                            b.v -= v;
                            b.push(normal, depth);
                            b.v = (b.v + v).clamp_length_max(12.);
                        }
                    }
                    b.push(V::Y, -1.05 + b.r - b.p.y);
                }
            }
            samples.extend(bodies.iter().map(|b| b.p));
        }
        Ok(Track {
            ids,
            fixed,
            samples,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::Story;
    #[test]
    fn sweep_speeds_restitution_and_radii() {
        let mut count = 0;
        for speed in 1..=12 {
            for rad in [0.06, 0.09, 0.14, 0.22, 0.34] {
                for e in 0..=10 {
                    let mut b = Body {
                        p: V::new(-1., 0., 0.),
                        v: V::X * speed as f32,
                        r: rad,
                        e: e as f32 / 10.,
                    };
                    let mut hit = false;
                    for _ in 0..480 {
                        b.p += b.v / 240.;
                        b.wall(V::ZERO, V::new(0.01, 1., 1.));
                        assert!(b.p.x <= -rad - 0.00999);
                        hit |= b.v.x <= 0.;
                    }
                    assert!(hit);
                    assert!((b.v.x + speed as f32 * b.e).abs() < 0.001);
                    let mut a = Body {
                        p: V::ZERO,
                        v: V::X * speed as f32,
                        r: rad,
                        e: b.e,
                    };
                    b.p = V::X * rad * 1.99;
                    b.v = V::ZERO;
                    a.collide(&mut b);
                    assert!((a.v.x + b.v.x - speed as f32).abs() < 1e-5);
                    assert!((a.p.distance(b.p) - 2. * rad).abs() < 1e-5);
                    count += 1;
                }
            }
        }
        println!("wall_and_pair_cases={count}");
    }
    #[test]
    fn seeking_a_split_preserves_dynamics() {
        let mut d: serde_json::Value =
            serde_json::from_str(include_str!("../../examples/impact.json")).unwrap();
        let parse = |d: &serde_json::Value| Story::parse(&serde_json::to_vec(d).unwrap());
        let full = parse(&d).unwrap();
        d["shot"] = serde_json::json!(1);
        let split = parse(&d).unwrap();
        for j in (0..=60).rev() {
            let t = j as f32 / 60.;
            for (a, b) in split.pose(t).iter().zip(full.pose(0.5 + 0.5 * t)) {
                assert!(a.center.distance(b.center) < 0.0001);
            }
        }
        d["physics"]["balls"][0]["velocity"] = serde_json::json!([13, 0, 0]);
        assert!(parse(&d).is_err());
    }
}

#[cfg(test)]
#[test]
fn rotated_curved_obstacles() {
    let mut cases = 0;
    for (kind, surface) in [
        (Shape::Box, 1.),
        (Shape::Brick, 1.),
        (Shape::Rounded, 1.),
        (Shape::Ball, 1.),
        (Shape::Cylinder, 1.),
        (Shape::Barrel, 1.),
        (Shape::Capsule, 0.45),
        (Shape::Torus, 1.),
    ] {
        for angle in 0..72 {
            let rot = Quat::from_euler(EulerRot::YXZ, angle as f32 * 0.087, 0.45, 0.81);
            let obstacle = Obstacle {
                p: V::ZERO,
                half: V::ONE,
                rot,
                kind,
            };
            for speed in 1..=12 {
                let mut b = Body {
                    p: rot * V::X * (surface + 0.06),
                    v: rot * V::NEG_X * speed as f32,
                    r: 0.1,
                    e: 0.75,
                };
                obstacle.resolve(&mut b);
                assert!((b.p.length() - surface - 0.1).abs() < 1e-4);
                assert!((b.v.dot(rot * V::X) - 0.75 * speed as f32).abs() < 1e-4);
                if matches!(kind, Shape::Torus) {
                    b.p = V::ZERO;
                    obstacle.resolve(&mut b);
                    assert_eq!(b.p, V::ZERO);
                }
                cases += 1;
            }
        }
    }
    println!("rotated_contacts={cases}");
}
