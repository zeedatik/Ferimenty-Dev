use super::scene::{Scene, Shape, Solid};
use crate::surface::{self, Finish, Floor};
use glam::{Quat, Vec3 as V};

// Orthographic rays in unit object coordinates. Larger camera-space z is closer.
#[cfg(test)]
fn hit(kind: Shape, o: V, d: V) -> Option<(f32, V)> {
    intersect(kind, o, d, true)
}
fn intersect(kind: Shape, o: V, d: V, normals: bool) -> Option<(f32, V)> {
    match kind {
        Shape::Capsule => march(o, d, normals, 1., |p| distance(Shape::Capsule, p)),
        Shape::Torus => march(o, d, normals, 1., |p| distance(Shape::Torus, p)),
        Shape::Brick => march(o, d, normals, 3., |p| distance(Shape::Brick, p)),
        Shape::Rounded => march(o, d, normals, 3., |p| distance(Shape::Rounded, p)),
        Shape::Barrel => march(o, d, normals, 3., |p| distance(Shape::Barrel, p)),
        Shape::Ball => {
            let b = o.dot(d);
            let a = d.length_squared();
            let disc = b * b - a * (o.length_squared() - 1.);
            if disc < 0. {
                return None;
            }
            let z = (disc.sqrt() - b) / a;
            Some((z, o + d * z))
        }
        Shape::Wedge | Shape::Cone | Shape::Dome | Shape::Half => convex(kind, o, d),
        Shape::Cylinder => {
            // Intersect the radial interval with the Y slab of a capped unit cylinder.
            let a = d.x * d.x + d.z * d.z;
            let b = o.x * d.x + o.z * d.z;
            let c = o.x * o.x + o.z * o.z - 1.;
            let disc = b * b - a * c;
            if disc < 0. || (a == 0. && c > 0.) || (d.y == 0. && o.y.abs() > 1.) {
                return None;
            }
            let (low, high) = if a == 0. {
                (f32::NEG_INFINITY, f32::INFINITY)
            } else {
                ((-b - disc.sqrt()) / a, (-b + disc.sqrt()) / a)
            };
            let (bottom, top) = if d.y == 0. {
                (f32::NEG_INFINITY, f32::INFINITY)
            } else {
                let y = -o.y / d.y;
                let r = 1. / d.y.abs();
                (y - r, y + r)
            };
            let z = high.min(top);
            if z < low.max(bottom) {
                return None;
            }
            let p = o + d * z;
            Some((
                z,
                if top <= high {
                    V::Y * d.y.signum()
                } else {
                    V::new(p.x, 0., p.z)
                },
            ))
        }
        Shape::Box => {
            let inv = V::ONE / d;
            let lo = (-V::ONE - o) * inv;
            let hi = (V::ONE - o) * inv;
            let near = lo.max(hi);
            let z = near.min_element();
            if z < lo.min(hi).max_element() {
                return None;
            }
            let n = if z == near.x {
                V::X
            } else if z == near.y {
                V::Y
            } else {
                V::Z
            };
            Some((z, n * d.signum()))
        }
    }
}
// Each solid is an intersection of half spaces and at most one quadric. Keep the
// visible end of the ray interval and the normal of whatever bounds it.
fn convex(kind: Shape, o: V, d: V) -> Option<(f32, V)> {
    let (mut lo, mut hi, mut normal) = (f32::NEG_INFINITY, f32::INFINITY, V::ZERO);
    let mut plane = |n: V, c: f32| {
        let (k, s) = (n.dot(d), c - n.dot(o));
        if k > 1e-9 {
            if s / k < hi {
                hi = s / k;
                normal = n;
            }
        } else if k < -1e-9 {
            lo = lo.max(s / k);
        } else if s < 0. {
            hi = f32::NEG_INFINITY;
        }
    };
    // a z^2 + 2 b z + c <= 0
    let (a, b, c) = match kind {
        Shape::Wedge => {
            plane(V::Y, 1.);
            plane(V::new(2., -1., 0.), 1.);
            plane(V::new(-2., -1., 0.), 1.);
            plane(V::Z, 1.);
            plane(V::NEG_Z, 1.);
            return (hi >= lo && hi.is_finite()).then_some((hi, normal));
        }
        Shape::Dome => {
            plane(V::NEG_Y, 0.);
            (d.length_squared(), o.dot(d), o.length_squared() - 1.)
        }
        Shape::Half => {
            plane(V::Y, 0.);
            plane(V::Z, 1.);
            plane(V::NEG_Z, 1.);
            let (p, q) = (o.truncate(), d.truncate());
            (q.length_squared(), p.dot(q), p.length_squared() - 1.)
        }
        _ => {
            plane(V::Y, 1.);
            plane(V::NEG_Y, 1.);
            let h = 1. - o.y;
            (
                d.x * d.x + d.z * d.z - d.y * d.y * 0.25,
                o.x * d.x + o.z * d.z + h * d.y * 0.25,
                o.x * o.x + o.z * o.z - h * h * 0.25,
            )
        }
    };
    let side = |z: f32| {
        let p = o + d * z;
        match kind {
            Shape::Dome => p,
            Shape::Half => V::new(p.x, p.y, 0.),
            _ => V::new(p.x, (1. - p.y) * 0.25, p.z),
        }
    };
    if a.abs() < 1e-9 {
        if b > 1e-9 {
            let r = -c / (2. * b);
            if r < hi {
                hi = r;
                normal = side(r);
            }
        } else if b < -1e-9 {
            lo = lo.max(-c / (2. * b));
        } else if c > 0. {
            return None;
        }
    } else {
        let disc = b * b - a * c;
        if disc < 0. {
            // Negative `a` without roots means the whole ray is inside the cone.
            if a > 0. {
                return None;
            }
        } else {
            let root = disc.sqrt();
            let (r0, r1) = ((-b - root) / a, (-b + root) / a);
            if a > 0. {
                lo = lo.max(r0);
                if r1 < hi {
                    hi = r1;
                    normal = side(r1);
                }
            } else {
                // Two rays; `r1 <= r0` here. Only one of them lies inside the slab.
                let (low_end, high_start) = (r0.min(r1), r0.max(r1));
                if high_start <= hi {
                    lo = lo.max(high_start);
                } else if low_end < hi {
                    hi = low_end;
                    normal = side(low_end);
                }
            }
        }
    }
    (hi >= lo && hi.is_finite()).then_some((hi, normal))
}
fn pixel(c: V) -> [u8; 3] {
    [c.x as u8, c.y as u8, c.z as u8]
}
struct Shadow {
    depth: Vec<f32>,
    size: usize,
    scale: f32,
    from_view: Quat,
}
impl Shadow {
    fn visibility(&self, point: V, ndotl: f32) -> f32 {
        let p = self.from_view * point;
        let x = p.x * self.scale + (self.size as f32 - 1.) * 0.5;
        let y = -p.y * self.scale + (self.size as f32 - 1.) * 0.5;
        if x < 0. || y < 0. || x >= self.size as f32 - 1. || y >= self.size as f32 - 1. {
            return 1.;
        }
        let i = x as usize + y as usize * self.size;
        let bias = (0.7 + 1.8 * (1. - ndotl.clamp(0., 1.))) / self.scale;
        let occluded = |i: usize| ((self.depth[i] - p.z - bias) * self.scale).clamp(0., 1.);
        // Average of three bilinear taps a texel apart on each axis.
        let (fx, fy) = (x.fract(), y.fract());
        let (col, line) = (x as usize, y as usize);
        if col < 1 || line < 1 || col + 2 >= self.size || line + 2 >= self.size {
            return 1.;
        }
        let row = |k: usize| {
            occluded(k - 1) * (1. - fx) + occluded(k) + occluded(k + 1) + occluded(k + 2) * fx
        };
        let sum = row(i - self.size) * (1. - fy)
            + row(i)
            + row(i + self.size)
            + row(i + 2 * self.size) * fy;
        1. - 0.82 * sum / 9.
    }
}
struct Canvas {
    shadow: Option<Shadow>,
    /// Behind this view depth (the walls of a set) shadows are only half as dark.
    backdrop: f32,
    lamps: Vec<(V, V)>,
    lights: crate::lighting::Lights,
    w: usize,
    h: usize,
    scale: f32,
    view: Quat,
    depth: Vec<f32>,
    color: Vec<[u8; 3]>,
}
impl Canvas {
    fn meshes(
        &mut self,
        meshes: &[crate::mesh::Mesh],
        time: f32,
        target: V,
        reflected: bool,
        fog: f32,
        fx: &surface::Effects,
    ) {
        let offset = V::new(self.w as f32 * 0.5 - 0.5, self.h as f32 * 0.5 - 0.5, 0.);
        let scale = V::new(self.scale, -self.scale, 1.);
        for mesh in meshes {
            let delta = mesh.offset(time);
            let finish = fx.lookup(mesh.color);
            for face in &mesh.faces {
                let [a, b, c] = face.map(|mut p| {
                    p += delta;
                    if reflected {
                        p.y = -2.1 - p.y
                    }
                    self.view * (p - target)
                });
                let n = (b - a).cross(c - a).normalize_or_zero();
                let n = if n.z < 0. { -n } else { n };
                let [a, b, c] = [a, b, c].map(|p| p * scale + offset);
                let lo = a.min(b).min(c).ceil();
                let hi = a.max(b).max(c).floor();
                let u = (b - a).truncate();
                let v = (c - a).truncate();
                let area = u.perp_dot(v);
                if area.abs() < 1e-6 {
                    continue;
                }
                for y in lo.y as usize..self.h.min((hi.y + 1.) as usize) {
                    for x in lo.x as usize..self.w.min((hi.x + 1.) as usize) {
                        let d = glam::Vec2::new(x as f32, y as f32) - a.truncate();
                        let s = d.perp_dot(v) / area;
                        let t = u.perp_dot(d) / area;
                        if s < -1e-6 || t < -1e-6 || s + t > 1.000001 {
                            continue;
                        }
                        let z = a.z + s * (b.z - a.z) + t * (c.z - a.z);
                        let i = y * self.w + x;
                        if z <= self.depth[i] {
                            continue;
                        }
                        self.depth[i] = z;
                        if self.color.is_empty() {
                            continue;
                        }
                        let p = (V::new(x as f32, y as f32, z) - offset) / scale;
                        let world = self.view.conjugate() * p + target;
                        let (normal, rough) = if finish == Finish::Plain {
                            (n, 0.65)
                        } else {
                            let (m, r) = surface::surface(finish, world, self.view.conjugate() * n);
                            (self.view * m, r)
                        };
                        let gloss =
                            60. * (1. - rough) * normal.dot(self.lights.half).max(0.).powi(24);
                        let mut rgb = self.lights.shade(mesh.color, normal, gloss);
                        if let Some(shadow) = &self.shadow {
                            let cosine = normal.dot(self.lights.key).max(0.);
                            rgb -= (mesh.color * self.lights.sun * cosine + V::splat(gloss * 0.65))
                                * (1. - shadow.visibility(p, cosine));
                        }
                        for &(source, power) in &self.lamps {
                            let l = source - p;
                            rgb += power * mesh.color * normal.dot(l.normalize_or_zero()).max(0.)
                                / (0.09 + l.length_squared());
                        }
                        if finish == Finish::Lamp {
                            rgb = mesh.color * 1.45 + V::splat(52.);
                        }
                        let air = 1. - (-fog * 0.33 * (1.8 - z).max(0.)).exp();
                        self.color[i] = pixel(rgb.lerp(self.lights.sky, air));
                    }
                }
            }
        }
    }

    fn draw(&mut self, s: &Solid, finish: Finish, fog: f32) {
        let center = self.view * s.center;
        let rot = self.view * s.rot;
        let inv = rot.conjugate();
        let x0 = self.w as f32 * 0.5 + center.x * self.scale;
        let y0 = self.h as f32 * 0.5 - center.y * self.scale;
        // Tight projected extents keep long railings and mullions inexpensive.
        let extent = |axis: V| {
            let projection = (inv * axis) * s.size;
            self.scale
                * if matches!(s.shape, Shape::Ball) {
                    projection.length()
                } else {
                    projection.abs().element_sum()
                }
                + 0.5
        };
        let rx = extent(V::X);
        let ry = extent(V::Y);
        if x0 + rx < 0. || x0 - rx >= self.w as f32 || y0 + ry < 0. || y0 - ry >= self.h as f32 {
            return;
        }
        let dx = (inv * V::X) / s.size / self.scale;
        let dy = (inv * V::NEG_Y) / s.size / self.scale;
        let d = (inv * V::Z) / s.size;
        let light = self.lights.key;
        let half = self.lights.half;
        // Depth cue for distant set pieces, constant in world space under camera pushes.
        let haze = ((-s.center.z - 1.1) * 0.087).clamp(0., 0.34);
        // Nothing of this solid can be closer than this.
        let nearest = center.z + extent(V::Z);
        for y in (y0 - ry) as usize..self.h.min((y0 + ry).ceil() as usize) {
            let row = dy * (y as f32 + 0.5 - y0);
            for x in (x0 - rx) as usize..self.w.min((x0 + rx).ceil() as usize) {
                let i = y * self.w + x;
                if self.depth[i] >= nearest {
                    continue;
                }
                let Some((z, n)) = intersect(
                    s.shape,
                    row + dx * (x as f32 + 0.5 - x0),
                    d,
                    !self.color.is_empty(),
                ) else {
                    continue;
                };
                if center.z + z <= self.depth[i] {
                    continue;
                }
                self.depth[i] = center.z + z;
                if self.color.is_empty() {
                    continue;
                }
                let point = V::new(
                    (x as f32 + 0.5 - self.w as f32 * 0.5) / self.scale,
                    (self.h as f32 * 0.5 - y as f32 - 0.5) / self.scale,
                    self.depth[i],
                );
                let local = (n / s.size).normalize();
                let (normal, rough) = if finish == Finish::Plain {
                    (local, 0.5)
                } else {
                    surface::surface(
                        finish,
                        (row + dx * (x as f32 + 0.5 - x0) + d * z) * s.size,
                        local,
                    )
                };
                let n = rot * normal;
                let diffuse = 0.6 + 0.47 * n.dot(light).max(0.);
                let gloss = if finish == Finish::Plain {
                    38. * n.dot(half).max(0.).powi(24)
                } else {
                    170. * (1. - rough).powi(2)
                        * n.dot(half).max(0.).powi(10 + ((1. - rough) * 62.) as i32)
                };
                let rim = 0.32 * (1. - n.z).powi(3);
                use crate::scene::Style;
                let shaded = match s.style {
                    Style::Studio => self.lights.shade(s.color, n, gloss),
                    Style::Matte => self.lights.shade(s.color, n, 0.),
                    Style::Ink if n.z < 0.29 => V::new(32., 27., 48.),
                    Style::Ink => {
                        s.color
                            * if diffuse > 0.92 {
                                1.08
                            } else if diffuse > 0.67 {
                                0.83
                            } else {
                                0.54
                            }
                    }
                    Style::Metal => {
                        let reflect = 2. * n.z * n.y;
                        s.color * (diffuse * 0.67 + 0.18)
                            + V::new(124., 150., 183.) * (reflect.max(0.) * 0.48 + rim)
                            + V::splat(gloss * 3.1 + 45. * (-32. * (reflect + 0.22).powi(2)).exp())
                    }
                };
                let mut shaded = shaded;
                if let Some(shadow) = &self.shadow {
                    let cosine = n.dot(light).max(0.);
                    let mut visibility = shadow.visibility(point, cosine);
                    if center.z < self.backdrop {
                        visibility = 0.55 + 0.45 * visibility;
                    }
                    shaded -= (s.color * self.lights.sun * cosine + V::splat(gloss * 0.65))
                        * (1. - visibility);
                }
                for &(source, power) in &self.lamps {
                    let delta = source - point;
                    let d2 = delta.length_squared();
                    let l = delta.normalize_or_zero();
                    let incidence = n.dot(l).max(0.);
                    let highlight = n.dot((l + V::Z).normalize_or_zero()).max(0.).powi(32);
                    shaded +=
                        power * (s.color * incidence + V::splat(55. * highlight)) / (0.09 + d2);
                }
                let c = match finish {
                    Finish::Leaf => shaded + s.color * 0.56 * (-n.dot(light) + 0.37).max(0.),
                    Finish::Lamp => s.color * 1.45 + V::splat(52.),
                    _ => shaded,
                };
                let air = if fog > 0. {
                    1. - (-fog * 0.33 * (1.8 - center.z - z).max(0.)).exp()
                } else {
                    0.
                };
                // A light source is not washed out by distance, only by real fog.
                let air = if finish == Finish::Lamp {
                    air
                } else {
                    haze.max(air)
                };
                self.color[i] = pixel(c.lerp(self.lights.sky, air));
            }
        }
    }
}
pub fn supersample(scene: &Scene, t: f32, w: usize, h: usize) -> Vec<u8> {
    let hi = render(scene, t, w * 2, h * 2);
    let mut out = Vec::with_capacity(w * h * 3);
    for rows in hi.chunks_exact(12 * w) {
        let (a, b) = rows.split_at(6 * w);
        for (a, b) in a.as_chunks::<6>().0.iter().zip(b.as_chunks::<6>().0) {
            for k in 0..3 {
                out.push(
                    ((a[k] as u16 + a[k + 3] as u16 + b[k] as u16 + b[k + 3] as u16 + 2) / 4) as u8,
                );
            }
        }
    }
    out
}
/// Props standing on the floor where it meets the bottom corners of the screen.
fn foreground(
    out: &mut Vec<Solid>,
    front: &surface::Front,
    view: Quat,
    target: V,
    scale: f32,
    [w, h]: [usize; 2],
) {
    use surface::{Foreground, Front};
    let (w, h) = (w as f32, h as f32);
    let back = view.conjugate();
    let ray = back * V::Z;
    let v = V::new;
    for (i, (sx, sy, big)) in [
        (0.05, 0.975, 1.),
        (0.17, 0.995, 0.62),
        (0.95, 0.968, 0.9),
        (0.82, 0.998, 0.55),
    ]
    .into_iter()
    .enumerate()
    {
        let flat = back * v((sx - 0.5) * w / scale, (0.5 - sy) * h / scale, 0.);
        let depth = (-1.05 - target.y - flat.y) / ray.y;
        let base = flat + ray * depth;
        // Size follows the screen, not the zoom.
        let unit = w.min(h) * 0.075 * big / scale;
        let turn = back * Quat::from_rotation_x(0.21);
        let mut add = |shape, at: V, size: V, roll: f32, color: &str| {
            out.push(Solid {
                shape,
                center: base + turn * (at * unit),
                size: size * unit,
                rot: turn * Quat::from_rotation_z(roll.to_radians()),
                color: crate::scene::rgb(color).unwrap(),
                style: Default::default(),
            })
        };
        let kind = match front {
            Front::Preset(kind) => *kind,
            Front::Own(props) => {
                // Full size in the corners only.
                if big > 0.8 {
                    for p in props {
                        add(p.shape, p.at, p.size, p.rot.z, &p.color);
                    }
                }
                continue;
            }
        };
        match kind {
            Foreground::Pots => {
                add(
                    Shape::Cylinder,
                    v(0., 0.3, 0.),
                    v(0.42, 0.3, 0.42),
                    0.,
                    "#9C644C",
                );
                add(
                    Shape::Cylinder,
                    v(0., 0.62, 0.),
                    v(0.5, 0.07, 0.5),
                    0.,
                    "#85523E",
                );
                for (x, y, roll) in [(-0.34, 0.9, 38.), (0.02, 1.08, 0.), (0.36, 0.88, -40.)] {
                    add(
                        Shape::Ball,
                        v(x, y, 0.),
                        v(0.17, 0.46, 0.1),
                        roll,
                        "#4F7F5A",
                    );
                }
            }
            Foreground::Crates => {
                add(
                    Shape::Box,
                    v(0., 0.42, 0.),
                    v(0.62, 0.42, 0.4),
                    0.,
                    "#94704F",
                );
                for y in [0.22, 0.62] {
                    add(
                        Shape::Box,
                        v(0., y, 0.42),
                        v(0.6, 0.04, 0.02),
                        0.,
                        "#6F5139",
                    );
                }
                let fruit = ["#B8584A", "#C79545", "#728F52", "#B8584A"][i];
                for (x, y) in [(-0.32, 0.92), (0.05, 1.0), (0.36, 0.9)] {
                    add(Shape::Ball, v(x, y, 0.), v(0.22, 0.2, 0.22), 0., fruit);
                }
            }
            Foreground::Grass => {
                for (x, tall, roll) in [
                    (-0.45, 0.55, 28.),
                    (-0.18, 0.8, 10.),
                    (0.1, 0.9, -6.),
                    (0.4, 0.6, -26.),
                ] {
                    add(
                        Shape::Cone,
                        v(x, tall, 0.),
                        v(0.13, tall, 0.13),
                        roll,
                        "#547F48",
                    );
                }
                let flower = ["#C8766C", "#D6BE66", "#DAD5CC", "#9F84AE"][i];
                add(
                    Shape::Ball,
                    v(0.55, 0.45, 0.2),
                    v(0.17, 0.17, 0.12),
                    0.,
                    flower,
                );
            }
        }
    }
}
pub fn render(scene: &Scene, t: f32, w: usize, h: usize) -> Vec<u8> {
    use crate::script::cinema::Transition;
    if let Scene::Script(script) = scene {
        let (i, u) = script.index(t);
        let mut pixels = layer(scene, t, w, h, i, u);
        if i > 0
            && u < 0.22
            && let Some(kind) = script.transition(i)
            && kind != Transition::Cut
        {
            let prev = layer(scene, t, w, h, i - 1, 1.);
            let f = crate::scene::ease(u / 0.22);
            for (j, (v, p)) in pixels.iter_mut().zip(prev).enumerate() {
                let a = if kind == Transition::Wipe {
                    crate::scene::ease((f * 1.06 - (j / 3 % w) as f32 / w as f32) / 0.06)
                } else {
                    f
                };
                *v = (p as f32 + (*v as f32 - p as f32) * a).round() as u8;
            }
        }
        return pixels;
    }
    layer(scene, t, w, h, 0, t)
}
fn layer(scene: &Scene, t: f32, w: usize, h: usize, index: usize, u: f32) -> Vec<u8> {
    let (camera, sky, ground) = match scene {
        Scene::Legacy(s) => (
            crate::story::Camera {
                yaw: (t - 0.5) * s.orbit,
                ..Default::default()
            },
            s.sky(),
            None,
        ),
        Scene::Script(s) => s.view_at(index, u),
        Scene::Story(s) => (s.camera_for(t, w, h), s.sky, Some(s.ground)),
    };
    let (camera, scale) = match scene {
        Scene::Script(s) => crate::script::framing::frame(s, index, u, w, h),
        _ => (camera, (w as f32 / 4.85).min(h as f32 / 3.05) * camera.zoom),
    };
    let view = Quat::from_rotation_x(0.21) * Quat::from_rotation_y(camera.yaw.to_radians());
    let preset = match scene {
        Scene::Script(s) => s.lighting,
        Scene::Story(s) => s.lighting,
        _ => crate::lighting::Lighting::Studio,
    };
    let plain = surface::Effects::default();
    let fx = match scene {
        Scene::Script(s) => &s.effects,
        Scene::Story(s) => &s.effects,
        _ => &plain,
    };
    let fog = fx.fog as f32 / 100.;
    let lights = preset.setup(view, sky, ground.unwrap_or(sky));
    let sky = lights.sky;
    let ground = ground.map(|_| lights.ground);
    let mut canvas = Canvas {
        shadow: None,
        backdrop: f32::NEG_INFINITY,
        lamps: Vec::new(),
        lights,
        w,
        h,
        view,
        scale,
        depth: vec![f32::NEG_INFINITY; w * h],
        color: vec![[0; 3]; w * h],
    };
    let (mut solids, road) = match scene {
        Scene::Script(s) => (s.pose_at(index, u), s.road(index)),
        _ => (scene.pose(t), None),
    };
    for solid in &mut solids {
        solid.center -= camera.target;
    }
    if let (Some(front), Scene::Story(_)) = (&fx.foreground, scene) {
        foreground(&mut solids, front, view, camera.target, scale, [w, h]);
    }
    let finishes: Vec<_> = solids.iter().map(|s| fx.lookup(s.color)).collect();
    let meshes = match scene {
        Scene::Story(s) => s.meshes.as_slice(),
        Scene::Script(s) if s.mesh_shot(index) => s.meshes.as_slice(),
        _ => &[],
    };
    let mesh_time = if matches!(scene, Scene::Script(_)) {
        u
    } else {
        t
    };
    let mirror = if matches!(fx.floor, Floor::Wet | Floor::Water) {
        let level = -1.05 - camera.target.y;
        for (s, &f) in solids.iter().zip(&finishes) {
            if s.center.y < level {
                continue;
            }
            let mut copy = *s;
            copy.center.y = 2. * level - s.center.y;
            copy.rot = Quat::from_xyzw(-s.rot.x, s.rot.y, -s.rot.z, s.rot.w);
            canvas.draw(&copy, f, fog);
        }
        canvas.meshes(meshes, mesh_time, camera.target, true, fog, fx);
        canvas.depth.fill(f32::NEG_INFINITY);
        Some(std::mem::replace(&mut canvas.color, vec![[0; 3]; h * w]))
    } else {
        None
    };
    let horizon = fx
        .outdoors
        .unwrap_or(matches!(scene, Scene::Script(s) if s.forest))
        .then(|| {
            (0..w)
                .map(|x| {
                    let azimuth = (x as f32 - w as f32 * 0.5) / scale
                        - camera.yaw.to_radians() * 5.
                        + (view * camera.target).x * 0.1;
                    surface::Horizon::new(azimuth)
                })
                .collect::<Vec<_>>()
        });
    let accent = fx
        .floor_accent
        .as_deref()
        .and_then(|c| crate::scene::rgb(c).ok())
        .map(|c| c * canvas.lights.grade);
    for y in 0..h {
        let height = (h as f32 * 0.5 - y as f32) / scale;
        let height = height + (view * camera.target).y;
        let floor = height < if ground.is_some() { -0.3 } else { -0.68 };
        // Clip scenery against the horizontal ground plane, including distant hills.
        if ground.is_some() {
            let ray_y = (view.conjugate() * V::Z).y;
            let terrain = (-1.05
                - camera.target.y
                - (view.conjugate() * V::Y).y * (height - (view * camera.target).y))
                / ray_y;
            canvas.depth[y * w..(y + 1) * w].fill(terrain);
        }
        // The gradients darken without bound far from the horizon.
        let shade = if fx.calm {
            height.clamp(-1.8, 1.4)
        } else {
            height
        };
        let c = if floor {
            ground.map_or_else(
                || sky * 1.22 + V::splat(28. - (shade + 0.68).abs() * 12.),
                |g| {
                    let horizon = crate::scene::ease((height + 1.0) / 0.72);
                    (g * (1. + 0.12 * (shade + 0.68))).lerp(sky, 0.39 * horizon)
                },
            )
        } else {
            sky * (1. - 0.18 * shade)
                + V::splat(12.)
                + V::new(23., 14., 6.) * crate::scene::ease((0.7 - height) / 1.0)
        };
        let row = &mut canvas.color[y * w..(y + 1) * w];
        row.fill(pixel(c));
        if !floor && let Some(columns) = &horizon {
            for (column, px) in columns.iter().zip(row.iter_mut()) {
                *px = pixel(column.landscape(
                    height,
                    c,
                    canvas.lights.world,
                    canvas.lights.sun,
                    canvas.lights.grade,
                ));
            }
        }
        if floor && fx.floor.patterned() && ground.is_some() {
            let point = camera.target
                + view.conjugate()
                    * V::new(0., height - (view * camera.target).y, canvas.depth[y * w]);
            let dx = view.conjugate() * V::X / scale;
            for (x, px) in row.iter_mut().enumerate() {
                let pos = point + dx * (x as f32 - w as f32 * 0.5);
                *px = pixel(surface::pattern(fx.floor, pos.x, pos.z, c, accent));
            }
        } else if floor && fx.floor != Floor::Plain && !fx.floor.patterned() {
            let point = camera.target
                + view.conjugate()
                    * V::new(0., height - (view * camera.target).y, canvas.depth[y * w]);
            let dx = view.conjugate() * V::X / scale;
            for (x, px) in row.iter_mut().enumerate() {
                let pos = point + dx * (x as f32 - w as f32 * 0.5);
                let (base, mix) = surface::pavement(fx.floor, pos, u, c);
                let reflected = mirror.as_ref().map_or(sky, |m| {
                    let p = m[y * w + x];
                    if p == [0; 3] {
                        sky
                    } else {
                        V::from_array(p.map(|v| v as f32))
                    }
                });
                *px = pixel(
                    (base * canvas.lights.grade.lerp(V::ONE, 0.5))
                        .lerp(reflected, mix)
                        .lerp(sky, 0.3 * fog * crate::scene::ease(height + 1.)),
                );
            }
        } else if let Some(road) = road {
            let point = camera.target
                + view.conjugate()
                    * V::new(0., height - (view * camera.target).y, canvas.depth[y * w]);
            let dx = view.conjugate() * V::X / scale;
            if point.z.abs() < 1. + dx.z.abs() * w as f32 * 0.5 {
                for (x, px) in row.iter_mut().enumerate() {
                    let pos = point + dx * (x as f32 - w as f32 * 0.5);
                    *px = pixel(if pos.z.abs() <= 0.96 {
                        road.shade(pos.x, pos.z, c) * canvas.lights.grade
                    } else {
                        c
                    });
                }
            }
        }
    }
    if w.min(h) >= 144 {
        // Depth-only orthographic pass along the key, including curved contacts.
        let size = (w.max(h) / 2).clamp(128, 1024);
        let key = canvas.lights.world.normalize();
        let light_view = Quat::from_rotation_arc(key, V::Z);
        let light_scale = size as f32 / 7.5;
        let mut pass = Canvas {
            lights: preset.setup(light_view, sky, ground.unwrap_or(sky)),
            shadow: None,
            backdrop: f32::NEG_INFINITY,
            lamps: Vec::new(),
            w: size,
            h: size,
            scale: light_scale,
            view: light_view,
            depth: vec![f32::NEG_INFINITY; size * size],
            color: Vec::new(),
        };
        for s in &solids {
            pass.draw(s, Finish::Plain, 0.);
        }
        pass.meshes(meshes, mesh_time, camera.target, false, 0., fx);
        let shadow = Shadow {
            depth: pass.depth,
            size,
            scale: light_scale,
            from_view: light_view * view.conjugate(),
        };
        for y in 0..h {
            let vy = (h as f32 * 0.5 - y as f32 - 0.5) / scale;
            if vy + (view * camera.target).y >= -0.3 {
                continue;
            }
            let z = canvas.depth[y * w];
            if !z.is_finite() {
                continue;
            }
            for x in 0..w {
                let point = V::new((x as f32 + 0.5 - w as f32 * 0.5) / scale, vy, z);
                let visibility = shadow.visibility(point, key.y);
                let px = &mut canvas.color[y * w + x];
                *px = px.map(|v| (v as f32 * (0.62 + 0.38 * visibility)) as u8);
            }
        }
        canvas.shadow = Some(shadow);
        if fx.calm {
            canvas.backdrop = (view * (V::Z * (-1.6 - camera.target.z))).z;
        }
    }
    canvas.lamps = solids
        .iter()
        .zip(&finishes)
        .filter(|(_, f)| **f == Finish::Lamp)
        .map(|(s, _)| {
            (
                view * s.center,
                s.color * (s.size.max_element().min(0.6).powi(2) * 2.6 / 255.),
            )
        })
        .collect();
    canvas
        .lamps
        .sort_by(|a, b| b.1.length_squared().total_cmp(&a.1.length_squared()));
    canvas.lamps.truncate(6);
    // Project onto the ground along the key. Use maximum coverage rather
    // than multiplying shadows from every overlapping piece of a rig.
    let mut shade = vec![0u8; w * h];
    let key = canvas.lights.world;
    let origin = V::new(0., -1.05, 0.) - camera.target;

    for s in &solids {
        // Flat patches lying on the floor cast no shadow of their own.
        if s.size.y <= 0.0051 && s.center.y - origin.y < 0.03 {
            continue;
        }
        let height = (s.center.y - origin.y).max(0.);
        let p = view * (s.center - key * (height / key.y));
        if ground.is_some()
            && (s.center.y + camera.target.y < -1.05 || s.center.z + camera.target.z < -1.5)
        {
            continue;
        }
        let radius = s.size.x.max(s.size.z) * 1.65 + height * 0.16;
        let opacity = 0.43 / (1. + height * 0.83);
        let cx = w as f32 * 0.5 + p.x * scale;
        let cy = h as f32 * 0.5 - p.y * scale;
        let r = radius * scale;
        for y in (cy - r * 0.24) as usize..h.min((cy + r * 0.24) as usize) {
            for x in (cx - r) as usize..w.min((cx + r) as usize) {
                let f = ((x as f32 - cx) / r).powi(2) + ((y as f32 - cy) / (r * 0.24)).powi(2);
                let px = &mut shade[y * w + x];
                *px = (*px).max((255. * opacity * (1. - f).max(0.).powi(2)) as u8);
            }
        }
    }
    for (px, a) in canvas.color.iter_mut().zip(shade) {
        if a != 0 {
            *px = px.map(|c| ((c as u16 * (255 - a) as u16) / 255) as u8);
        }
    }
    for (s, &f) in solids.iter().zip(&finishes) {
        canvas.draw(s, f, fog)
    }
    canvas.meshes(meshes, mesh_time, camera.target, false, fog, fx);
    // Short-range depth cavities. Exclude distant silhouettes and the sky.
    let r = (scale * 0.027).round().max(1.) as usize;
    if w > 2 * r && h > 2 * r {
        for y in r..h - r {
            for x in r..w - r {
                let k = y * w + x;
                let z = canvas.depth[k];
                if !z.is_finite() {
                    continue;
                }
                let mut occ = 0.;
                for offset in [r, r * w] {
                    let a = canvas.depth[k - offset] - z;
                    let b = canvas.depth[k + offset] - z;
                    if a.abs().max(b.abs()) < 0.19 {
                        occ += ((a + b - 0.006) * 12.).clamp(0., 1.);
                    }
                }
                if occ > 0. {
                    canvas.color[k] =
                        canvas.color[k].map(|c| (c as f32 * (1. - 0.114 * occ)) as u8);
                }
            }
        }
    }
    // Only visible emitters create a halo. Limit work to a local footprint.
    for (s, &f) in solids.iter().zip(&finishes) {
        if f != Finish::Lamp {
            continue;
        }
        let p = view * s.center;
        let cx = w as f32 * 0.5 + p.x * scale;
        let cy = h as f32 * 0.5 - p.y * scale;
        let radius = (s.size.max_element() * scale * 2.7).min(0.45 * h as f32);
        // A source leaving the frame keeps its halo until the halo itself leaves.
        if cx < -radius || cy < -radius || cx >= w as f32 + radius || cy >= h as f32 + radius {
            continue;
        }
        let seen = [cx.clamp(0., w as f32 - 1.), cy.clamp(0., h as f32 - 1.)].map(|v| v as usize);
        if canvas.depth[seen[1] * w + seen[0]] > p.z + s.size.length() + 0.001 {
            continue;
        }
        for y in (cy - radius) as usize..h.min((cy + radius) as usize) {
            for x in (cx - radius) as usize..w.min((cx + radius) as usize) {
                let r = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)) / radius.powi(2);
                let c = &mut canvas.color[y * w + x];
                *c = pixel(
                    V::from_array(c.map(|v| v as f32)) + s.color * 0.55 * (1. - r).max(0.).powi(4),
                );
            }
        }
    }
    if fx.filmic {
        surface::filmic(&mut canvas.color);
    }
    canvas.color.into_flattened()
}

// Distances in normalized local space. March only inside the bounding sphere.
#[inline(always)]
fn distance(kind: Shape, p: V) -> f32 {
    match kind {
        Shape::Capsule => (p - V::Y * p.y.clamp(-0.55, 0.55)).length() - 0.45,
        Shape::Torus => glam::Vec2::new(p.x.hypot(p.z) - 0.74, p.y).length() - 0.26,
        Shape::Barrel => {
            let q = glam::Vec2::new((p.x * p.x + p.z * p.z).sqrt(), p.y.abs())
                - glam::Vec2::splat(0.61);
            q.max(glam::Vec2::ZERO).length() + q.max_element().min(0.) - 0.39
        }
        Shape::Brick => {
            let q = p.abs() - V::splat(0.934);
            q.max(V::ZERO).length() + q.max_element().min(0.) - 0.066
        }
        Shape::Rounded => {
            let q = p.abs() - V::splat(0.72);
            q.max(V::ZERO).length() + q.max_element().min(0.) - 0.28
        }
        _ => unreachable!(),
    }
}
fn march(o: V, d: V, normals: bool, radius2: f32, sdf: impl Fn(V) -> f32) -> Option<(f32, V)> {
    let speed = d.length();
    let dir = d / speed;
    let mid = -o.dot(dir);
    let disc = radius2 - (o + dir * mid).length_squared();
    if disc < 0. {
        return None;
    }
    let half = disc.sqrt();
    let mut z = mid + half;
    for _ in 0..48 {
        let p = o + dir * z;
        let step = sdf(p);
        if step < 0.0005 {
            // The shadow map stores depth alone. Avoid six SDF samples per hit.
            if !normals {
                return Some((z / speed, V::ZERO));
            }
            let delta = |v: V| sdf(p + v * 0.001) - sdf(p - v * 0.001);
            return Some((z / speed, V::new(delta(V::X), delta(V::Y), delta(V::Z))));
        }
        z -= step;
        if z < mid - half {
            break;
        }
    }
    None
}
#[cfg(test)]
mod geometry_tests {
    use super::*;
    #[test]
    fn shadow_depth_matches_color_pass() {
        for shape in [
            Shape::Brick,
            Shape::Rounded,
            Shape::Barrel,
            Shape::Capsule,
            Shape::Torus,
        ] {
            for x in -12..=12 {
                for y in -12..=12 {
                    let o = V::new(x as f32 * 0.1, y as f32 * 0.1, 0.);
                    let ray = V::new(-0.1, 0.3, 1.);
                    assert_eq!(
                        hit(shape, o, ray).map(|p| p.0),
                        intersect(shape, o, ray, false).map(|p| p.0)
                    );
                }
            }
        }
    }
    #[test]
    fn convex_shapes_hit_their_own_volume() {
        let front = |k, x, y| hit(k, V::new(x, y, 0.), V::Z).map(|p| p.0);
        assert_eq!(front(Shape::Wedge, 0., 0.), Some(1.));
        assert!(front(Shape::Wedge, 0.8, -0.8).is_none());
        assert!(front(Shape::Wedge, 0.8, 0.8).is_some());
        assert!(front(Shape::Dome, 0., -0.2).is_none());
        assert!(front(Shape::Dome, 0., 0.5).is_some());
        assert!(front(Shape::Half, 0., 0.2).is_none());
        assert_eq!(front(Shape::Half, 0., -0.5), Some(1.));
        assert!((front(Shape::Cone, 0., 0.).unwrap() - 0.5).abs() < 1e-5);
        assert!(front(Shape::Cone, 0.4, 0.6).is_none());
        // Looking straight down the axis of the cone and from a steep angle.
        assert!((hit(Shape::Cone, V::ZERO, V::Y).unwrap().0 - 1.).abs() < 1e-5);
        let steep = hit(Shape::Cone, V::new(0.1, 0., 0.), V::new(0., -0.9, 0.2));
        assert!(steep.is_some_and(|(z, n)| z.is_finite() && n.is_finite()));
    }
    #[test]
    fn avatar_profiles() {
        assert!(hit(Shape::Brick, V::new(0.95, 0.95, 0.), V::Z).is_some());
        assert!(hit(Shape::Barrel, V::new(0.95, 0.95, 0.), V::Z).is_none());
        for k in [Shape::Brick, Shape::Barrel] {
            assert!((hit(k, V::ZERO, V::Z).unwrap().0 - 1.).abs() < 0.001);
        }
    }
    #[test]
    fn concave_and_rounded_hits() {
        assert!(hit(Shape::Torus, V::ZERO, V::Y).is_none());
        assert!(hit(Shape::Torus, V::X * 0.74, V::Y).is_some());
        assert!(hit(Shape::Rounded, V::new(0.99, 0.99, 0.), V::Z).is_none());
        assert!((hit(Shape::Capsule, V::ZERO, V::Y).unwrap().0 - 1.).abs() < 0.001);
    }
}
