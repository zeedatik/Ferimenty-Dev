//! Compile sparse local transforms into seekable shots. No previous frame is required.
use crate::scene::{Shape, Solid, ease, rgb};
use glam::{EulerRot, Quat, Vec3 as V};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(default)]
    performance: Vec<crate::performance::Track>,
    #[serde(default)]
    meshes: Vec<crate::mesh::Input>,
    physics: Option<physics::Config>,
    #[serde(default)]
    lighting: crate::lighting::Lighting,
    #[serde(default)]
    effects: crate::surface::Effects,
    v: u8,
    #[serde(default)]
    nodes: Vec<Node>,
    shots: Vec<Shot>,
    shot: Option<usize>,
    background: Option<String>,
    ground: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: String,
    parent: Option<String>,
    shape: Option<Shape>,
    size: Option<V>,
    color: Option<String>,
    at: Option<V>,
    rot: Option<V>,
    scale: Option<f32>,
    visible: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    #[serde(rename = "focus")]
    _focus: Option<String>,
    #[serde(rename = "purpose")]
    _purpose: Option<String>,
    weight: Option<f32>,
    camera: Option<Camera>,
    camera_from: Option<Camera>,
    #[serde(default)]
    linear: bool,
    #[serde(default)]
    changes: Vec<Change>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    id: String,
    at: Option<V>,
    rot: Option<V>,
    scale: Option<f32>,
    jump: Option<f32>,
    swing: Option<V>,
    cycles: Option<u8>,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    #[serde(default)]
    pub target: V,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default = "one")]
    pub zoom: f32,
    /// Box to keep on screen: [half width, half height, center xyz]. Resolved per canvas.
    pub fit: Option<[f32; 5]>,
}
fn one() -> f32 {
    1.
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            target: V::ZERO,
            yaw: 0.,
            zoom: 1.,
            fit: None,
        }
    }
}
#[derive(Clone, Copy)]
struct Pose {
    at: V,
    rot: V,
    scale: f32,
}
impl Pose {
    fn validate(self, id: &str) -> Result<Self, String> {
        if !(self.at.abs().max_element() <= 12.
            && self.rot.abs().max_element() <= 1440.
            && (0.01..=5.).contains(&self.scale))
        {
            return Err(format!("{id}: at ±12, rot ±1440, scale 0.01..5"));
        }
        Ok(self)
    }
}
struct Part {
    hidden: bool,
    parent: Option<usize>,
    mesh: Option<(Shape, V, V)>,
}
type World = (V, Quat, f32);
impl Part {
    fn resolve(&self, p: Pose, world: &[World]) -> World {
        let (origin, basis, k) = self
            .parent
            .map_or((V::ZERO, Quat::IDENTITY, 1.), |i| world[i]);
        let r = p.rot * (std::f32::consts::PI / 180.);
        (
            origin + basis * (p.at * k),
            basis * Quat::from_euler(EulerRot::YXZ, r.y, r.x, r.z),
            (k * p.scale).clamp(0.001, 10.),
        )
    }
    fn solid(&self, (at, rot, scale): World) -> Option<Solid> {
        let (shape, size, color) = self.mesh?;
        if self.hidden {
            return None;
        }
        Some(Solid {
            style: Default::default(),
            shape,
            center: at,
            size: size * scale,
            rot,
            color,
        })
    }
}

/// Immutable data shared by all frame workers. Preserve draw order, including
/// overlapping surfaces. A moving parent makes every descendant dynamic.
struct Geometry {
    world: Vec<World>,
    solids: Vec<Solid>,
    moving: Vec<(usize, Option<usize>)>,
    tracks: Vec<Option<Vec<Solid>>>,
}
impl Geometry {
    fn compile(
        parts: &[Part],
        segments: &[Segment],
        physics: Option<&physics::Track>,
        tracks: &[crate::performance::Track],
    ) -> Self {
        let mut active = vec![false; parts.len()];
        for shot in segments {
            for (i, _) in &shot.actions {
                active[*i] = true;
            }
        }
        if let Some(sim) = physics {
            for &i in &sim.fixed {
                active[i] = true;
            }
        }
        let mut world = Vec::with_capacity(parts.len());
        let mut solids = Vec::with_capacity(parts.len());
        let mut moving = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let pose = part.resolve(segments[0].start[i], &world);
            world.push(pose);
            let slot = part.solid(pose).map(|solid| {
                solids.push(solid);
                solids.len() - 1
            });
            if active[i] || part.parent.is_some_and(|p| active[p]) {
                active[i] = true;
                moving.push((i, slot));
            }
        }
        Self {
            world,
            solids,
            moving,
            tracks: tracks.iter().map(|t| t.fixed_geometry()).collect(),
        }
    }
}
struct Segment {
    scene_start: f32,
    scene_span: f32,
    start: Vec<Pose>,
    end: Vec<Pose>,
    actions: Vec<(usize, Change)>,
    camera: Camera,
    camera_from: Camera,
    linear: bool,
    weight: f32,
}
mod physics;
const NODES: usize = 1024;
pub struct Story {
    geometry: Geometry,
    performance: Vec<crate::performance::Track>,
    pub meshes: Vec<crate::mesh::Mesh>,
    physics: Option<physics::Track>,
    pub(crate) lighting: crate::lighting::Lighting,
    pub(crate) effects: crate::surface::Effects,
    parts: Vec<Part>,
    segments: Vec<Segment>,
    weight: f32,
    pub sky: V,
    pub ground: V,
}
impl Story {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let input: Input = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        if input.v != 2
            || input.nodes.len() > NODES
            || !(1..=64).contains(&input.shots.len())
            || input.shot.is_some_and(|i| i >= input.shots.len())
        {
            return Err(
                "v=2 requiere hasta 1024 nodes, 1..64 shots e índice shot válido desde 0".into(),
            );
        }
        crate::performance::Track::validate_all(&input.performance)?;
        let meshes = crate::mesh::compile(input.meshes)?;
        if meshes.iter().any(|m| m.rebound != 0.) {
            return Err("rebound requiere v3".into());
        }
        let physics = input
            .physics
            .map(|cfg| cfg.bake(&input.nodes, &meshes))
            .transpose()?;
        let mut parts: Vec<Part> = Vec::new();
        let mut ids = HashMap::new();
        let mut state = Vec::new();
        let mut depths = Vec::<usize>::new();
        for n in input.nodes {
            let id = &n.id;
            if !(1..=48).contains(&id.len()) || ids.contains_key(id) {
                return Err(format!("id vacío, largo o repetido: {id}"));
            }
            let parent = n
                .parent
                .map(|p| {
                    ids.get(&p)
                        .copied()
                        .ok_or_else(|| format!("{id}: declara antes el padre {p}"))
                })
                .transpose()?;
            let depth = parent.map_or(1, |p| depths[p] + 1);
            if depth > 12 {
                return Err(format!("{id}: máximo 12 niveles"));
            }
            depths.push(depth);
            let mesh = match (n.shape, n.size, n.color) {
                (None, None, None) => None,
                (Some(shape), Some(size), Some(color))
                    if size.min_element() >= 0.005 && size.max_element() <= 8. =>
                {
                    Some((shape, size, rgb(&color)?))
                }
                _ => {
                    return Err(format!(
                        "{id}: requiere shape, size (0.005..8) y color, o ninguno para un grupo"
                    ));
                }
            };
            state.push(
                Pose {
                    at: n.at.unwrap_or_default(),
                    rot: n.rot.unwrap_or_default(),
                    scale: n.scale.unwrap_or(1.),
                }
                .validate(id)?,
            );
            ids.insert(n.id, parts.len());
            let hidden = n.visible == Some(false) || parent.is_some_and(|p| parts[p].hidden);
            parts.push(Part {
                hidden,
                parent,
                mesh,
            });
        }
        if parts.iter().all(|p| p.mesh.is_none()) && input.performance.is_empty() {
            return Err("se necesita geometría".into());
        }
        let mut segments = Vec::new();
        let mut camera = Camera::default();
        let mut weight = 0.;
        let total: f32 = input.shots.iter().map(|s| s.weight.unwrap_or(1.)).sum();
        let mut elapsed = 0.;
        for (index, shot) in input.shots.into_iter().enumerate() {
            let start = state.clone();
            let mut actions = Vec::new();
            let mut seen = HashSet::new();
            let span = shot.weight.unwrap_or(1.);
            camera = shot.camera.unwrap_or(camera);
            let camera_from = shot.camera_from.unwrap_or(camera);
            if !((0.01..=100.).contains(&span)
                && [camera, camera_from].iter().all(|camera| {
                    (0.2..=5.).contains(&camera.zoom)
                        && camera.target.abs().max_element() <= 12.
                        && camera.fit.is_none_or(|[a, b, x, y, z]| {
                            (0.01..=40.).contains(&a)
                                && (0.01..=40.).contains(&b)
                                && V::new(x, y, z).abs().max_element() <= 12.
                        })
                        && camera.yaw.abs() <= 360.
                }))
            {
                return Err(format!("shots[{index}]: cámara o peso fuera de rango"));
            }
            for a in shot.changes {
                let i = *ids
                    .get(&a.id)
                    .ok_or_else(|| format!("shots[{index}]: id desconocido {}", a.id))?;
                if physics.as_ref().is_some_and(|p| p.fixed.contains(&i)) {
                    return Err("physics: no animar un cuerpo simulado".into());
                }
                if !seen.insert(i)
                    || a.jump.unwrap_or_default().abs() > 5.
                    || a.swing.unwrap_or_default().abs().max_element() > 360.
                    || !(1..=16).contains(&a.cycles.unwrap_or(1))
                {
                    return Err(format!(
                        "shots[{index}]: acción repetida o fuera de rango para {}",
                        a.id
                    ));
                }
                state[i] = Pose {
                    at: a.at.unwrap_or(state[i].at),
                    rot: a.rot.unwrap_or(state[i].rot),
                    scale: a.scale.unwrap_or(state[i].scale),
                }
                .validate(&a.id)?;
                actions.push((i, a));
            }
            if input.shot.is_none_or(|k| k == index) {
                weight += span;
                segments.push(Segment {
                    scene_start: elapsed / total,
                    scene_span: span / total,
                    start,
                    end: state.clone(),
                    actions,
                    camera,
                    camera_from,
                    linear: shot.linear,
                    weight: span,
                });
            }
            elapsed += span;
        }
        Ok(Self {
            geometry: Geometry::compile(&parts, &segments, physics.as_ref(), &input.performance),
            performance: input.performance,
            meshes,
            physics,
            lighting: input.lighting,
            effects: input.effects.validate()?,
            parts,
            segments,
            weight,
            sky: rgb(input.background.as_deref().unwrap_or("#668abd"))?,
            ground: rgb(input.ground.as_deref().unwrap_or("#52876c"))?,
        })
    }
    pub(crate) fn timed_voice(&self) -> bool {
        self.performance.iter().any(|t| t.timed_voice())
    }
    fn sample(&self, t: f32) -> (&Segment, f32) {
        let mut pos = t * self.weight;
        for s in &self.segments {
            if pos < s.weight {
                return (s, pos / s.weight);
            }
            pos -= s.weight
        }
        (self.segments.last().unwrap(), 1.)
    }
    /// Camera of frame `t` on a `w`x`h` canvas, with automatic framing resolved.
    pub fn camera_for(&self, t: f32, w: usize, h: usize) -> Camera {
        let (s, u) = self.sample(t);
        let resolve = |mut c: Camera| {
            if let Some([hw, hh, x, y, z]) = c.fit {
                let (target, zoom) = crate::direction_3d::frame_box(
                    [x.into(), y.into(), z.into()],
                    [hw.into(), hh.into()],
                    c.yaw.into(),
                    [w as f64, h as f64],
                );
                c.target = V::from_array(target.map(|v| v as f32));
                c.zoom = zoom as f32;
            }
            c
        };
        let (a, b) = (resolve(s.camera_from), resolve(s.camera));
        Camera {
            target: a.target.lerp(b.target, u),
            yaw: a.yaw + (b.yaw - a.yaw) * u,
            zoom: a.zoom + (b.zoom - a.zoom) * u,
            fit: None,
        }
    }
    pub fn pose(&self, t: f32) -> Vec<Solid> {
        let (s, u) = self.sample(t);
        let mut solids = self.geometry.solids.clone();
        if !self.geometry.moving.is_empty() {
            let mut local = s.start.clone();
            for (i, a) in &s.actions {
                let p = &mut local[*i];
                let end = s.end[*i];
                let f = if s.linear { u } else { ease(u) };
                p.at =
                    p.at.lerp(end.at, f) + V::Y * (4. * u * (1. - u) * a.jump.unwrap_or_default());
                p.rot = p.rot.lerp(end.rot, f)
                    + a.swing.unwrap_or_default()
                        * (std::f32::consts::TAU * u * a.cycles.unwrap_or(1) as f32).sin();
                p.scale += (end.scale - p.scale) * f;
            }
            if let Some(track) = &self.physics {
                for (i, p) in track.sample(s.scene_start + s.scene_span * u) {
                    local[i].at = p;
                }
            }
            let mut world = self.geometry.world.clone();
            for &(i, slot) in &self.geometry.moving {
                let part = &self.parts[i];
                world[i] = part.resolve(local[i], &world);
                if let Some(slot) = slot {
                    solids[slot] = part.solid(world[i]).expect("compiled visible mesh");
                }
            }
        }
        for (track, cached) in self.performance.iter().zip(&self.geometry.tracks) {
            if let Some(items) = cached {
                solids.extend_from_slice(items);
            } else {
                track.draw(t, &mut solids);
            }
        }
        solids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_move_and_linear_keyframes_are_local_to_a_shot() {
        let story = Story::parse(br##"{"v":2,"nodes":[{"id":"a","shape":"ball","size":[1,1,1],"color":"#ffffff"}],"shots":[
          {"camera_from":{"zoom":1},"camera":{"zoom":3,"target":[4,0,0],"yaw":20},
            "linear":true,"changes":[{"id":"a","at":[4,0,0]}]},
          {"camera":{"zoom":2},"changes":[{"id":"a","at":[8,0,0]}]}]}"##).unwrap();
        let c = story.camera_for(0.125, 1280, 720);
        assert_eq!((c.zoom, c.target.x, c.yaw), (1.5, 1., 5.));
        assert_eq!(story.pose(0.125)[0].center.x, 1.);
        assert_eq!(story.camera_for(0.5, 1280, 720).zoom, 2.);
        assert_eq!(story.pose(0.625)[0].center.x, 4.625);
    }

    #[test]
    fn camera_start_uses_the_same_limits_as_the_end() {
        let err =
            Story::parse(br##"{"v":2,"nodes":[{"id":"a","shape":"ball","size":[1,1,1],"color":"#ffffff"}],"shots":[{"camera_from":{"zoom":6}}]}"##);
        assert!(matches!(err,Err(msg) if msg.contains("cámara")));
    }
}

#[test]
fn geometry_keeps_moving_children_and_facial_cues_live() {
    let scene = Story::parse(br##"{"v":2,"nodes":[{"id":"base"},{"id":"joint","parent":"base"},
      {"id":"panel","parent":"joint","shape":"box","color":"#ffffff","size":[0.2,0.2,0.2]},
      {"id":"wall","shape":"box","color":"#ffffff","size":[1,1,1]}],
      "shots":[{},{"changes":[{"id":"joint","at":[2,0,0]}]}],
      "performance":[{"kind":"block","color":"#aaaaff","id":"a","keys":[[0,0,0,0,1]]},
      {"kind":"block","color":"#aaaaff","id":"b","keys":[[0,0,0,0,1]],"face":[{"at":0,"mood":"calm"},{"at":1,"mood":"angry"}]}]}"##).unwrap();
    assert_eq!(scene.geometry.moving.len(), 2);
    assert!(scene.geometry.tracks[0].is_some() && scene.geometry.tracks[1].is_none());
    assert_eq!(scene.pose(1.)[0].center.x, 2.);
    assert_eq!(scene.pose(0.)[0].center.x, 0.);
}
