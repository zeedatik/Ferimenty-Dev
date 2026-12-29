//! Translating, two-sided surfaces in world coordinates.
use glam::Vec3 as V;
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[usize; 3]>,
    color: String,
    collider: bool,
    #[serde(default)]
    travel: V,
    #[serde(default)]
    rebound: f32,
}
pub struct Mesh {
    pub travel: V,
    pub rebound: f32,
    path: Vec<V>,
    pub faces: Vec<[V; 3]>,
    pub color: V,
    tree: Option<Tree>,
}
struct Tree {
    lo: V,
    hi: V,
    children: Option<Box<[Tree; 2]>>,
}
impl Tree {
    fn build(f: &mut [[V; 3]]) -> Self {
        let lo = f
            .iter()
            .flatten()
            .copied()
            .fold(V::splat(f32::INFINITY), V::min);
        let hi = f
            .iter()
            .flatten()
            .copied()
            .fold(V::splat(f32::NEG_INFINITY), V::max);
        let children = if f.len() > 6 {
            let d = hi - lo;
            let axis = if d.x == d.max_element() {
                0
            } else if d.y > d.z {
                1
            } else {
                2
            };
            let centroid = |t: &[V; 3]| t[0][axis] + t[1][axis] + t[2][axis];
            let mid = f.len() / 2;
            f.select_nth_unstable_by(mid, |a, b| centroid(a).total_cmp(&centroid(b)));
            let (l, r) = f.split_at_mut(mid);
            Some(Box::new([Tree::build(l), Tree::build(r)]))
        } else {
            None
        };
        Self { lo, hi, children }
    }
    fn nearest(&self, f: &[[V; 3]], p: V, best: &mut (f32, V, V)) {
        if p.distance_squared(p.clamp(self.lo, self.hi)) >= best.0 {
            return;
        }
        if let Some(c) = &self.children {
            let (l, r) = f.split_at(f.len() / 2);
            c[0].nearest(l, p, best);
            c[1].nearest(r, p, best);
            return;
        }
        for &[a, b, c] in f {
            let n = (b - a).cross(c - a).normalize();
            let edges = [(a, b), (b, c), (c, a)];
            let h = n.dot(p - a);
            if h * h >= best.0 {
                continue;
            }
            if edges
                .iter()
                .all(|&(u, v)| (v - u).cross(p - u).dot(n) >= 0.)
            {
                *best = (h * h, n * h, n)
            } else {
                for (u, v) in edges {
                    let d = v - u;
                    let delta = p - u - d * ((p - u).dot(d) / d.length_squared()).clamp(0., 1.);
                    let dist = delta.length_squared();
                    if dist < best.0 {
                        *best = (dist, delta, n)
                    }
                }
            }
        }
    }
}
impl Mesh {
    pub fn collides(&self) -> bool {
        self.tree.is_some()
    }

    pub fn offset(&self, t: f32) -> V {
        let t = t.clamp(0., 1.);
        if self.path.is_empty() {
            return self.travel * t;
        }
        let last = self.path.len() - 1;
        let f = t * last as f32;
        let j = f.floor() as usize;
        self.path[j].lerp(self.path[(j + 1).min(last)], f.fract())
    }

    pub fn contact(&self, p: V, r: f32, v: V) -> Option<(V, f32)> {
        let mut best = (r * r, V::ZERO, V::ZERO);
        self.tree.as_ref()?.nearest(&self.faces, p, &mut best);
        let (d, delta, n) = best;
        if d >= r * r {
            return None;
        }
        let normal = if d > 1e-12 {
            delta / d.sqrt()
        } else if n.dot(v) > 0. {
            -n
        } else {
            n
        };
        Some((normal, r - d.sqrt()))
    }
}
pub fn compile(input: Vec<Input>) -> Result<Vec<Mesh>, String> {
    if input.len() > 8 || input.iter().map(|m| m.triangles.len()).sum::<usize>() > 1024 {
        return Err("máximo 8 mallas y 1024 caras en total".into());
    }
    input
        .into_iter()
        .map(|m| {
            if !(0.0..=1.0).contains(&m.rebound) {
                return Err("rebound entre 0 y 1".into());
            }
            if !m.travel.is_finite() || m.travel.length() > 6. {
                return Err("travel máximo 6 unidades".into());
            }
            let v: Vec<V> = m.vertices.into_iter().map(V::from).collect();
            if !(3..=1024).contains(&v.len())
                || m.triangles.is_empty()
                || v.iter()
                    .any(|p| !p.is_finite() || p.abs().max_element() > 12.)
            {
                return Err("malla requiere caras y 3..1024 vértices en ±12".into());
            }
            let mut faces = Vec::new();
            for t in m.triangles {
                if t.iter().any(|&i| i >= v.len()) {
                    return Err("índice fuera de malla".into());
                }
                let [a, b, c] = t.map(|i| v[i]);
                if (b - a).cross(c - a).length_squared() < 1e-12 {
                    return Err("triángulo degenerado".into());
                }
                faces.push([a, b, c]);
            }
            let tree = m.collider.then(|| Tree::build(&mut faces));
            Ok(Mesh {
                travel: m.travel,
                rebound: m.rebound,
                path: vec![],
                faces,
                color: crate::scene::rgb(&m.color)?,
                tree,
            })
        })
        .collect()
}
// The authored skeleton drives the prop. Sample the actual rig after IK and
// route transforms, before scenery or the held prop enter the draw list.
pub fn bake_actors(meshes: &mut [Mesh], pose: impl Fn(f32) -> Vec<crate::scene::Solid>) {
    use crate::scene::Shape;
    if !meshes.iter().any(|m| m.tree.is_some()) {
        return;
    }
    const STEPS: usize = 480;
    let mut bounds = Vec::new();
    let mut velocities: Vec<_> = meshes.iter().map(|m| m.travel / STEPS as f32).collect();
    for k in 0..=STEPS {
        bounds.clear();
        for part in pose(k as f32 / STEPS as f32) {
            let size = part.size;
            if matches!(part.shape, Shape::Capsule) {
                let r = 0.45 * size.x.min(size.z);
                if r < 0.04 {
                    continue;
                }
                let half = (size.y - r).max(0.);
                let count = ((2. * half / r).ceil() as usize).clamp(1, 16);
                for j in 0..=count {
                    bounds.push((
                        part.center + part.rot * V::Y * half * (2. * j as f32 / count as f32 - 1.),
                        r,
                    ));
                }
            } else if size.min_element() >= 0.06 {
                bounds.push((part.center, size.min_element()));
            }
        }
        for (mesh, velocity) in meshes.iter_mut().zip(&mut velocities) {
            if mesh.tree.is_none() {
                continue;
            }
            let step = *velocity;
            let mut offset = mesh.path.last().map_or(V::ZERO, |p| *p + step);
            for _ in 0..4 {
                let mut changed = false;
                for &(center, radius) in &bounds {
                    if let Some((normal, depth)) = mesh.contact(center - offset, radius, -step) {
                        offset -= normal * depth;
                        if mesh.rebound > 0. && depth > 1e-6 {
                            let incoming = velocity.dot(normal).max(0.);
                            *velocity -= normal * ((1. + mesh.rebound) * incoming);
                        }
                        changed |= depth > 0.00001;
                    }
                }
                if !changed {
                    break;
                }
            }
            mesh.path.push(offset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_and_edges() {
        let mut faces = vec![];
        for i in -10..10 {
            if (-2..2).contains(&i) {
                continue;
            }
            let a = V::X * i as f32;
            faces.extend([
                [a, a + V::X, a + V::Z],
                [a + V::X, a + V::Z, a + V::X + V::Z],
            ]);
        }
        let mut m = Mesh {
            travel: V::ZERO,
            rebound: 0.,
            path: vec![],
            tree: Some(Tree::build(&mut faces)),
            faces,
            color: V::ZERO,
        };
        assert!(m.contact(V::ZERO, 1., V::ZERO).is_none());
        for point in [
            V::new(1.95, 0., 0.5),
            V::new(1.95, 0., -0.05),
            V::new(3., -0.05, 0.5),
        ] {
            assert!(m.contact(point, 0.1, V::Y).is_some())
        }
        for i in 0..10000 {
            let p = V::new(
                (i % 101) as f32 * 0.2 - 10.,
                (i % 23) as f32 * 0.02 - 0.22,
                (i % 79) as f32 * 0.02 - 0.25,
            );
            let d = p.distance(V::new(
                p.x.signum() * p.x.abs().max(2.),
                0.,
                p.z.clamp(0., 1.),
            ));
            let hit = m.contact(p, 0.24, V::Y);
            assert!((hit.map_or(0., |h| h.1) - (0.24 - d).max(0.)).abs() < 1e-5);
        }
        m.tree = None;
        assert!(m.contact(V::X * 3., 1., V::ZERO).is_none());
    }
}

#[test]
fn fast_ball_hits_both_sides() {
    for sign in [-1., 1.] {
        let mut scene = serde_json::json!({
 "v":2,"nodes":[{"id":"b","shape":"ball","at":[sign*0.5,0.,0.],"size":[0.06,0.06,0.06],"color":"#446655"}],
 "physics":{"seconds":0.1,"balls":[{"id":"b","velocity":[sign*(-12.),0.,0.],"bounce":1.}],"walls":[]},
 "meshes":[{"color":"#ff8800","vertices":[[0,-1,-1],[0,1,-1],[0,0,1]],"triangles":[[0,1,2]],"collider":true}],"shots":[{}]});
        let parse = |s: &serde_json::Value| crate::story::Story::parse(s.to_string().as_bytes());
        let story = parse(&scene).unwrap();
        for i in 0..=100 {
            assert!(story.pose(i as f32 / 100.)[0].center.x * sign >= 0.0599)
        }
        scene["meshes"][0]["triangles"][0][2] = serde_json::json!(3);
        assert!(parse(&scene).is_err());
        scene["meshes"][0]["triangles"][0][2] = serde_json::json!(0);
        assert!(parse(&scene).is_err());
    }
}

#[test]
fn sliding_panel_contacts_moving_arm() {
    let data = serde_json::json!([{"color":"#ff8844","vertices":[[1.,-1.,-1.],[1.,1.,-1.],[1.,0.,1.]],"triangles":[[0,1,2]],"collider":true,"travel":[-2.,0.,0.]}]);
    let mut m = compile(serde_json::from_value(data.clone()).unwrap()).unwrap();
    let arm = |t: f32| crate::scene::Solid {
        center: V::X * (t * 0.32),
        size: V::new(0.2, 0.35, 0.2),
        rot: glam::Quat::from_rotation_z(t * 1.1),
        shape: crate::scene::Shape::Capsule,
        color: V::ZERO,
        style: Default::default(),
    };
    bake_actors(&mut m, |t| vec![arm(t)]);
    for k in (0..=4800).rev() {
        let t = k as f32 / 4800.;
        let p = arm(t);
        let limit = p.center.x + 0.09 + (p.rot * V::Y).x.abs() * 0.26;
        assert!((1. + m[0].offset(t).x - limit.max(1. - 2. * t)).abs() < 0.002);
    }
    let mut data = data;
    data[0]["rebound"] = serde_json::json!(0.6);
    let mut bouncing = compile(serde_json::from_value(data).unwrap()).unwrap();
    bake_actors(&mut bouncing, |t| vec![arm(t)]);
    assert!(bouncing[0].offset(1.).x > bouncing[0].offset(0.5).x + 0.3);
}
#[test]
fn moving_surface_transfers_speed() {
    let scene = serde_json::json!({"v":2,"nodes":[{"id":"b","shape":"ball","at":[0.,0.,0.],"size":[0.1,0.1,0.1],"color":"#446655"}],
 "physics":{"seconds":0.25,"balls":[{"id":"b","velocity":[0.,0.,0.],"bounce":0.5}]},
 "meshes":[{"color":"#ff8800","vertices":[[-0.4,-1,-1],[-0.4,1,-1],[-0.4,0,1]],"triangles":[[0,1,2]],"collider":true,"travel":[0.8,0,0]}],"shots":[{}]});
    let story = crate::story::Story::parse(scene.to_string().as_bytes()).unwrap();
    assert!(story.pose(1.)[0].center.x > 0.67);
}
