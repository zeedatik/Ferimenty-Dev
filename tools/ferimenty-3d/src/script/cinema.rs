//! A route refers to an immutable location, not to the previous rendered frame.
use super::{Stage, side};
use crate::{
    scene::{Shape::*, ease, rgb},
    story::Camera,
};
use glam::{Quat as Q, Vec3 as V};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    #[serde(default)]
    styles: [crate::scene::Style; 2],
    looks: [Look; 2],
    sites: Vec<Site>,
    shots: Vec<Shot>,
}
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Look {
    Explorer,
    Knight,
    Fur,
    Scales,
    Feathers,
    Plain,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    road: Road,
    buildings: Vec<Building>,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Road {
    Stone,
    Timber,
    Trail,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Building {
    kind: Kind,
    x: i32,
    color: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Arch,
    Cottage,
    Mill,
    Oak,
    Lantern,
}
#[derive(Deserialize, Serialize, Copy, Clone)]
#[serde(deny_unknown_fields)]
struct Shot {
    #[serde(skip_serializing_if = "Option::is_none")]
    blocking: Option<Blocking>,
    place: usize,
    advance: i32,
    camera: Lens,
    transition: Transition,
}
#[derive(Deserialize, Serialize, Copy, Clone)]
#[serde(rename_all = "lowercase")]
enum Lens {
    Track,
    Wide,
    Push,
}
#[derive(Deserialize, Serialize, Copy, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Transition {
    Cut,
    Dissolve,
    Wipe,
}

pub(crate) struct Route {
    pub(super) styles: [crate::scene::Style; 2],
    pub(super) looks: [Look; 2],
    roads: Vec<Road>,
    pub(crate) legs: Vec<Leg>,
}
#[derive(Clone, Copy, Serialize)]
pub(crate) struct Leg {
    #[serde(flatten)]
    shot: Shot,
    pub(super) start: i32,
    pub(super) end: i32,
}
impl Input {
    pub(crate) fn compile(
        self,
        sets: &mut [crate::design::Set],
        count: usize,
    ) -> Result<Route, String> {
        if self.sites.len() != sets.len() || self.shots.len() != count {
            return Err("cinema necesita un sitio por lugar y una toma por frase".into());
        }

        let mut legs = Vec::new();
        for (i, shot) in self.shots.into_iter().enumerate() {
            if shot
                .blocking
                .is_some_and(|b| !(75..=165).contains(&b.zoom) || !(-25..=25).contains(&b.yaw))
                || !(-220..=220).contains(&shot.advance)
                || !sets.get(shot.place).is_some_and(|s| s.from <= i)
                || sets
                    .iter()
                    .enumerate()
                    .any(|(k, s)| s.from == i && shot.place != k)
            {
                return Err(format!("cinema: lugar o avance inválido en {i}"));
            }
            legs.push(Leg {
                shot,
                start: 0,
                end: 0,
            });
        }
        let mut roads = Vec::new();
        for (site, set) in self.sites.into_iter().zip(sets) {
            if !(1..=8).contains(&site.buildings.len()) {
                return Err("cinema: usa 1..8 construcciones por lugar".into());
            }
            roads.push(site.road);
            let mut stage = Stage(vec![]);
            for b in site.buildings {
                b.draw(&mut stage)?;
            }
            // Stable roadside planting on both sides of the walking surface.
            for k in -10..=18 {
                let x = k as f32 * 0.55;
                let sign = if k % 3 == 0 { 1. } else { -1. };
                let base = V::new(x, -1.04, sign * (1.22 + 0.13 * (x * 8.).sin()));
                for j in -1..=1 {
                    let tilt = j as f32 * 0.55;
                    stage.add(
                        Ball,
                        base + V::new(tilt * 0.1, 0.056, 0.),
                        V::new(0.034, 0.106, 0.03),
                        Q::from_rotation_z(-tilt),
                        "#507a46",
                    );
                }
                if k % 2 == 0 {
                    stage.ball(
                        base + V::Y * 0.175,
                        0.05,
                        if k % 4 == 0 { "#ffd355" } else { "#fa8e71" },
                    );
                }
            }
            set.scenery.extend(stage.0);
        }
        Ok(Route {
            styles: self.styles,
            looks: self.looks,
            roads,
            legs,
        })
    }
}
impl Route {
    pub(super) fn block_contacts(&mut self, beats: &[super::Beat]) {
        let mut positions = [0; 6];
        for (leg, beat) in self.legs.iter_mut().zip(beats) {
            if matches!(
                beat.action,
                super::Action::Give
                    | super::Action::HighFive
                    | super::Action::Jump
                    | super::Action::Fly
            ) {
                leg.shot.advance = 0;
            }
            let x = &mut positions[leg.place()];
            leg.start = *x;
            *x += leg.shot.advance;
            leg.end = *x;
        }
    }
    pub(super) fn road(&self, i: usize) -> Road {
        self.roads[self.legs[i].place()]
    }
}
impl Leg {
    pub(crate) fn place(self) -> usize {
        self.shot.place
    }
    pub(super) fn transition(self) -> Transition {
        self.shot.transition
    }
    pub(super) fn travel(self, u: f32) -> Travel {
        let delta = (self.end - self.start) as f32 * 0.01;
        let phase = ease((u - 0.15) / 0.70);
        Travel {
            x: self.start as f32 * 0.01 + delta * phase,
            delta,
            phase,
            turn: ease(u.min(1. - u) / 0.15),
        }
    }
    pub(super) fn camera(self, u: f32) -> Camera {
        let p = self.travel(u);
        let (zoom, yaw) = match self.shot.camera {
            Lens::Wide => (0.76, -7.),
            Lens::Track => (0.91, 5. * (2. * ease(u) - 1.)),
            Lens::Push => (0.85 + 0.22 * ease(u), -4. + 4. * ease(u)),
        };
        if let Some(b) = self.shot.blocking {
            let f = ease(u);
            let target = match b.focus {
                Focus::Left => -1.,
                Focus::Right => 1.,
                Focus::Both => 0.,
            };
            let end = b.zoom as f32 / 100.;
            return Camera {
                fit: None,
                target: V::new(p.x + target * f, 0.1 + 0.09 * target.abs() * f, 0.),
                yaw: yaw * (1. - f) + b.yaw as f32 * f,
                zoom: zoom * (1. - f) + end * f,
            };
        }
        Camera {
            fit: None,
            target: V::new(p.x, 0.10, 0.),
            zoom,
            yaw,
        }
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Travel {
    pub x: f32,
    pub delta: f32,
    pub phase: f32,
    pub turn: f32,
}
impl Travel {
    pub(super) fn turn(self, i: usize, four: bool) -> Q {
        if self.delta == 0. {
            return Q::IDENTITY;
        }
        let sign = self.delta.signum();
        let angle = if four {
            if side(i) == sign { 2.14 } else { -0.12 }
        } else {
            1.04 + side(i) * sign * 0.36
        };
        Q::from_rotation_y(angle * sign * self.turn)
    }
    pub(super) fn steps(self) -> f32 {
        2. * (self.delta.abs() / 0.56).ceil().max(1.)
    }
    pub(super) fn foot(self, parity: usize) -> V {
        // Alternate stance and swing. Stance is constant in world coordinates.
        let n = self.steps();
        let time = self.phase * n;
        let step = ((time - parity as f32) / 2.).floor() * 2. + parity as f32;
        let f = (time - step).clamp(0., 1.);
        let a = if step < 2. { 0. } else { step - 0.5 };
        let b = if step >= n - 2. { n } else { step + 1.5 };
        let progress = if step >= n {
            1.
        } else if step < 0. {
            0.
        } else {
            (a + (b - a) * ease(f)) / n
        };
        V::new(
            (progress - self.phase) * self.delta,
            0.115 * (f * PI).sin().max(0.),
            0.,
        )
    }
}
// Road surface sampled in world space, so the stones do not move with the camera.
impl Road {
    pub(crate) fn shade(self, x: f32, z: f32, ground: V) -> V {
        let edge = z.abs();
        if edge > 0.96 {
            return ground;
        }
        let row = ((z + 1.) * 4.).floor();
        let (a, b, base) = match self {
            Self::Stone => (x * 2. + row * 0.5, z * 4., V::new(193., 167., 145.)),
            Self::Timber => (x * 3., z * 0.55 + 0.5, V::new(175., 111., 65.)),
            Self::Trail => (x * 4., z * 7., V::new(223., 178., 119.)),
        };
        let grain = (a.floor() * 17. + b.floor() * 11.).rem_euclid(7.) * 0.011;
        let seam = a.rem_euclid(1.).min(b.rem_euclid(1.));
        if edge > 0.86 {
            return base * 0.68;
        }
        if matches!(self, Self::Trail) {
            return base * (0.98 + grain * 0.46);
        }
        base * (if seam < 0.045 { 0.69 } else { 0.96 + grain })
    }
}
impl Building {
    fn draw(self, s: &mut Stage) -> Result<(), String> {
        rgb(&self.color)?;
        if !(-900..=900).contains(&self.x) {
            return Err("x de construcción fuera de ±900 cm".into());
        }
        let c = self.color.as_str();
        let x = self.x as f32 * 0.01;
        let id = Q::IDENTITY;
        let v = V::new;
        let wood = "#603934";
        let trim = "#ffe4ad";
        let p = v(x, -1.05, -2.);
        match self.kind {
            Kind::Cottage | Kind::Mill => {
                let mill = matches!(self.kind, Kind::Mill);
                let h = if mill { 0.78 } else { 0.52 };
                s.add(Box, p + V::Y * h, v(0.69, h, 0.49), id, "#f6cc91");
                for j in [-1., 1.] {
                    s.add(
                        Box,
                        p + v(j * 0.38, 2. * h + 0.19, 0.),
                        v(0.51, 0.065, 0.61),
                        Q::from_rotation_z(-j * 0.56),
                        c,
                    );
                    s.add(Box, p + v(j * 0.64, h, 0.50), v(0.045, h, 0.033), id, wood);
                    let w = p + v(j * 0.41, 0.63, 0.52);
                    s.add(Box, w, v(0.151, 0.202, 0.033), id, wood);
                    s.add(Box, w + V::Z * 0.04, v(0.124, 0.169, 0.017), id, "#ffbf62");
                    for r in [0., PI / 2.] {
                        s.add(
                            Box,
                            w + V::Z * 0.064,
                            v(0.014, 0.154, 0.013),
                            Q::from_rotation_z(r),
                            wood,
                        );
                    }
                }
                s.add(
                    Box,
                    p + v(0., h * 2., 0.),
                    v(0.38, 0.38, 0.48),
                    Q::from_rotation_z(PI * 0.25),
                    "#f6cc91",
                );
                s.add(Box, p + v(0., 0.34, 0.52), v(0.17, 0.34, 0.048), id, c);
                s.ball(p + v(0.107, 0.32, 0.58), 0.03, trim);
                if mill {
                    let hub = p + v(0., 1.44, 0.68);
                    for n in 0..4 {
                        let q = Q::from_rotation_z(0.46 + n as f32 * PI / 2.);
                        s.add(Box, hub + q * V::Y * 0.49, v(0.032, 0.51, 0.035), q, wood);
                        s.add(
                            Box,
                            hub + q * v(0.108, 0.64, 0.),
                            v(0.093, 0.32, 0.027),
                            q,
                            trim,
                        );
                        for k in 1..4 {
                            s.add(
                                Box,
                                hub + q * v(0.105, 0.34 + k as f32 * 0.16, 0.03),
                                v(0.11, 0.014, 0.012),
                                q,
                                wood,
                            );
                        }
                    }
                    s.ball(hub, 0.135, c);
                } else {
                    s.add(
                        Box,
                        p + v(0.45, 1.35, -0.23),
                        v(0.105, 0.33, 0.123),
                        id,
                        wood,
                    );
                }
            }
            Kind::Oak => {
                s.add(Cylinder, p + V::Y * 0.67, v(0.11, 0.67, 0.11), id, wood);
                for k in 0..7 {
                    let a = k as f32 * 2.4;
                    let tip = p + v(
                        a.sin() * 0.49,
                        1.38 + 0.27 * (a * 0.6).cos(),
                        a.cos() * 0.35,
                    );
                    s.limb(p + V::Y * 0.65, tip, 0.048, wood);
                    s.add(Ball, tip, v(0.44, 0.37, 0.38), id, c);
                    s.ball(tip + v(0.08, -0.17, 0.33), 0.064, "#f68849");
                }
            }
            Kind::Lantern => {
                let b = p + v(0., 0., 0.86);
                s.add(Cylinder, b + V::Y * 0.75, v(0.046, 0.75, 0.046), id, wood);
                s.add(Box, b + V::Y * 1.56, v(0.12, 0.177, 0.12), id, "#ffd16c");
                for y in [1.36, 1.76] {
                    s.add(Cylinder, b + V::Y * y, v(0.176, 0.042, 0.176), id, c);
                }
                s.ball(b + V::Y * 1.87, 0.081, trim);
            }
            Kind::Arch => {
                // The arch spans the road along Z. Keep the near post slender.
                for sign in [-1., 1.] {
                    for k in 0..6 {
                        s.add(
                            Box,
                            v(x - 0.88 * sign, -0.89 + k as f32 * 0.325, sign * 1.10),
                            v(0.13, 0.158, 0.136),
                            id,
                            if k % 3 == 0 { trim } else { c },
                        );
                    }
                }
                for k in 0..13 {
                    let a = PI * (k as f32 + 0.5) / 13.;
                    s.add(
                        Box,
                        v(x - 0.88 * a.cos(), 0.9 + 0.59 * a.sin(), 1.10 * a.cos()),
                        v(0.144, 0.138, 0.175),
                        Q::from_rotation_y(-0.675) * Q::from_rotation_x(PI * 0.5 - a),
                        if k == 6 { trim } else { c },
                    );
                }
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Blocking {
    gestures: [Gesture; 2],
    focus: Focus,
    zoom: u8,
    yaw: i8,
}
#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Gesture {
    Auto,
    Listen,
    Nod,
    Wave,
}
#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Focus {
    Both,
    Left,
    Right,
}
impl Leg {
    pub(super) fn acting(self, mut b: super::Beat, i: usize) -> super::Beat {
        use super::Action;
        if let Some(block) = self.shot.blocking
            && matches!(b.action, Action::Wave | Action::Listen | Action::Nod)
        {
            b.action = match block.gestures[i] {
                Gesture::Auto => return b,
                Gesture::Listen => Action::Listen,
                Gesture::Wave => Action::Wave,
                Gesture::Nod => Action::Nod,
            };
            b.actor = i;
        }
        b
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render, scene};
    const EXAMPLE: &[u8] = include_bytes!("../../examples/journey-designed.json");
    #[test]
    fn steps_plant_in_both_directions() {
        for delta in [-2.2, 0.1, 1.5] {
            let at = |phase| Travel {
                phase,
                delta,
                ..Default::default()
            };
            let n = at(0.).steps();
            for j in 0..2 {
                assert!(at(1.).foot(j).length() < 1e-5);
                assert_eq!(at(0.).foot(j), V::ZERO);
                for k in 0..n as usize {
                    if k % 2 != j {
                        let world = |f| {
                            let t = (k as f32 + f) / n;
                            at(t).foot(j) + V::X * t * delta
                        };
                        assert!(world(0.1).distance(world(0.9)) < 1e-5);
                    }
                }
            }
        }
    }
    #[test]
    fn return_to_previous_set_and_render_transitions_out_of_order() {
        let scene = scene::parse(EXAMPLE).unwrap();
        let scene::Scene::Script(s) = &scene else {
            panic!()
        };
        let r = s.route().unwrap();
        assert_eq!(r.legs[5].start, r.legs[1].end);
        assert_eq!(r.legs[2].start, 0);
        let mut doc: serde_json::Value = serde_json::from_slice(EXAMPLE).unwrap();
        for i in [5, 2] {
            doc["shot"] = i.into();
            let isolated = scene::parse(doc.to_string().as_bytes()).unwrap();
            for f in [0., 0.125, 0.5] {
                assert_eq!(
                    render::render(&isolated, f, 160, 90),
                    render::render(&scene, (i as f32 + f) / 6., 160, 90)
                );
            }
            doc["shot"] = (i - 1).into();
            let prev = scene::parse(doc.to_string().as_bytes()).unwrap();
            assert_eq!(
                render::render(&isolated, 0., 160, 90),
                render::render(&prev, 1., 160, 90)
            );
        }
    }
    #[test]
    fn reject_inconsistent_and_oversized_routes() {
        for (key, value) in [("place", 1), ("advance", 221)] {
            let mut doc: serde_json::Value = serde_json::from_slice(EXAMPLE).unwrap();
            doc["design"]["cinema"]["shots"][0][key] = value.into();
            assert!(scene::parse(doc.to_string().as_bytes()).is_err());
        }
    }
}

#[cfg(test)]
mod profiles {
    use crate::{
        scene::{self, Style},
        script::Action,
    };
    #[test]
    fn compact_returns_and_restores_the_correct_buildings() {
        let mut d: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../examples/journey-base.json")).unwrap();
        d["design"]["cinema"] = crate::compact_3d::plan(&d, &d["design"]);
        let c = &d["design"]["cinema"];
        assert_eq!(c["sites"][0]["buildings"][1]["kind"], "arch");
        assert_eq!(c["sites"][1]["buildings"][1]["kind"], "mill");
        let scene::Scene::Script(s) = scene::parse(d.to_string().as_bytes()).unwrap() else {
            panic!()
        };
        let legs = &s.route().unwrap().legs;
        assert_eq!(legs[5].place(), 0);
        assert_eq!(legs[5].start, legs[1].end);
        assert!(legs[5].end < legs[5].start);
    }
    #[test]
    fn actors_have_independent_finishes_and_performances() {
        let scene::Scene::Script(s) =
            scene::parse(include_bytes!("../../examples/worlds-designed.json")).unwrap()
        else {
            panic!()
        };
        let r = s.route().unwrap();
        let at = |i: usize, j: usize| r.legs[i].acting(s.beats[i], j).action;
        assert_eq!(at(1, 0), Action::Wave);
        assert_eq!(at(1, 1), Action::Nod);
        assert_eq!(at(3, 1), Action::Give);
        assert!(r.legs[1].camera(1.).target.x < r.legs[1].travel(1.).x);
        for i in 0..6 {
            let frame = s.pose_at(i, 0.5);
            for style in [Style::Metal, Style::Ink] {
                assert!(frame.iter().any(|p| p.style == style));
            }
        }
    }
}
