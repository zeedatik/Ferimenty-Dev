use glam::{Quat, Vec3 as V};
use serde::Deserialize;
use std::f32::consts::PI;

#[derive(Deserialize, Copy, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Ball,
    Box,
    Cylinder,
    Torus,
    Capsule,
    Rounded,
    Brick,
    Barrel,
    /// Triangular prism in XY, apex at the bottom (a pizza slice).
    Wedge,
    /// Cone with its apex at +Y.
    Cone,
    /// Upper half of a ball. `at` is the center of its flat base.
    Dome,
    /// Lower half of a disc facing Z (a slice of melon, a taco shell).
    Half,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    shape: Shape,
    color: String,
    at: V,
    to: Option<V>,
    size: V,
    #[serde(default)]
    spin: f32,
    #[serde(default)]
    jump: f32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Gift {
    left: String,
    right: String,
    item: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Legacy {
    v: u8,
    gift: Option<Gift>,
    background: Option<String>,
    #[serde(default)]
    objects: Vec<Object>,
    #[serde(default)]
    pub orbit: f32,
}
#[derive(Clone, Copy, Deserialize, Default, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Studio,
    Ink,
    Metal,
    Matte,
}
#[derive(Clone, Copy)]
pub struct Solid {
    pub style: Style,
    pub center: V,
    pub size: V,
    pub rot: Quat,
    pub color: V,
    pub shape: Shape,
}
pub fn rgb(s: &str) -> Result<V, String> {
    if s.len() != 7 || !s.starts_with('#') || !s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit) {
        return Err(format!("color inválido {s:.30}, usa #RRGGBB"));
    }
    let n = u32::from_str_radix(&s[1..], 16).unwrap();
    Ok(V::new(
        (n >> 16) as f32,
        ((n >> 8) & 255) as f32,
        (n & 255) as f32,
    ))
}
pub fn parse(data: &[u8]) -> Result<Scene, String> {
    let mut doc = serde_json::from_slice::<serde_json::Value>(data).map_err(|e| e.to_string())?;
    if doc["v"] == 3 {
        return crate::script::Script::parse(data).map(Scene::Script);
    }
    let authored = ["direct", "models", "sets"]
        .iter()
        .any(|k| doc.get(k).is_some());
    if doc.get("v").is_none() && authored {
        doc["v"] = 2.into();
    }
    if doc["v"] == 2 {
        if authored
            || doc.get("initial").is_some()
            || doc["performance"]
                .as_array()
                .is_some_and(|ts| ts.iter().any(|t| t.get("model").is_some()))
        {
            crate::models_3d::expand(&mut doc)?;
            crate::direction_3d::compile(&mut doc)?;
            return crate::story::Story::parse(
                &serde_json::to_vec(&doc).map_err(|e| e.to_string())?,
            )
            .map(Scene::Story);
        }
        return crate::story::Story::parse(data).map(Scene::Story);
    }
    let s: Legacy = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    if s.v != 1
        || (s.gift.is_none() && s.objects.is_empty())
        || s.objects.len() > 48
        || !(-360.0..=360.0).contains(&s.orbit)
    {
        return Err("usa v=1, gift o 1..48 objects y orbit entre -360 y 360".into());
    }
    if let Some(c) = &s.background {
        rgb(c)?;
    }
    if let Some(g) = &s.gift {
        rgb(&g.left)?;
        rgb(&g.right)?;
        rgb(&g.item)?;
    }
    for (i, o) in s.objects.iter().enumerate() {
        rgb(&o.color)?;
        if !(o.size.min_element() >= 0.01
            && o.size.max_element() <= 5.
            && o.at.abs().max_element() <= 10.
            && o.to.unwrap_or_default().abs().max_element() <= 10.
            && o.jump.abs() <= 5.
            && o.spin.abs() <= 1440.)
        {
            return Err(format!(
                "objects[{i}] fuera de rango: size 0.01..5, at/to ±10, jump ±5, spin ±1440"
            ));
        }
    }
    Ok(Scene::Legacy(s))
}
pub enum Scene {
    Legacy(Legacy),
    Story(crate::story::Story),
    Script(crate::script::Script),
}
impl Scene {
    pub fn pose(&self, t: f32) -> Vec<Solid> {
        match self {
            Self::Legacy(s) => s.pose(t),
            Self::Story(s) => s.pose(t),
            Self::Script(s) => s.pose(t),
        }
    }
}
pub fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl Legacy {
    pub fn sky(&self) -> V {
        rgb(self.background.as_deref().unwrap_or("#384573")).unwrap()
    }
    pub fn pose(&self, t: f32) -> Vec<Solid> {
        let mut list = Vec::new();
        for o in &self.objects {
            list.push(Solid {
                style: Default::default(),
                center: o.at.lerp(o.to.unwrap_or(o.at), ease(t))
                    + V::Y * (4. * t * (1. - t) * o.jump),
                size: o.size,
                rot: Quat::from_rotation_y((o.spin * t).to_radians()),
                color: rgb(&o.color).unwrap(),
                shape: o.shape,
            });
        }
        if let Some(g) = &self.gift {
            gift(&mut list, g, t)
        }
        list
    }
}
// The same two contact points drive the prop and both articulated arms.
fn gift(list: &mut Vec<Solid>, g: &Gift, t: f32) {
    use Shape::*;
    let v = V::new;
    let mut add = |shape, center, size, rot, c: &str| {
        list.push(Solid {
            style: Default::default(),
            shape,
            center,
            size,
            rot,
            color: rgb(c).unwrap(),
        })
    };
    let id = Quat::IDENTITY;
    let cream = "#fff0cf";
    let ink = "#20213c";
    let p = ease((t - 0.12) / 0.76);
    let item = v(1.2 * p - 0.6, -0.16 + 0.28 * (PI * p).sin(), 0.49);
    for (side, c) in [(-1., g.left.as_str()), (1., g.right.as_str())] {
        let phase = if side < 0. { 1. - t } else { t };
        let base = v(side * 1.21, -0.98, 0.);
        let yaw = Quat::from_rotation_y(-side * 0.48);
        let bob = 0.045 * (2. * PI * phase).sin();
        let head = base + v(-side * 0.06, 1.46 + bob, 0.);
        for a in [-1., 1.] {
            add(
                Ball,
                base + yaw * v(a * 0.23, 0.09, 0.08),
                v(0.21, 0.15, 0.32),
                yaw,
                ink,
            );
            add(
                Ball,
                head + yaw * v(a * 0.41, 0.4, 0.),
                V::splat(0.165),
                yaw,
                c,
            );
            add(
                Ball,
                head + yaw * v(a * 0.41, 0.4, 0.07),
                V::splat(0.115),
                yaw,
                cream,
            );
        }
        add(Ball, base + v(0., 0.56, 0.), v(0.46, 0.55, 0.41), yaw, c);
        add(
            Ball,
            base + yaw * v(0., 0.55, 0.29),
            v(0.32, 0.36, 0.15),
            yaw,
            cream,
        );
        add(Ball, head, v(0.6, 0.54, 0.54), yaw, c);
        add(
            Ball,
            head + yaw * v(0., -0.035, 0.33),
            v(0.5, 0.395, 0.25),
            yaw,
            cream,
        );
        for a in [-1., 1.] {
            let eye = head + yaw * v(a * 0.207 - side * 0.025, -0.045, 0.548);
            add(Ball, eye, v(0.055, 0.085, 0.039), yaw, ink);
            add(
                Ball,
                eye + yaw * v(-0.013, 0.03, 0.034),
                V::splat(0.015),
                yaw,
                "#ffffff",
            );
            add(
                Ball,
                head + yaw * v(a * 0.315, -0.138, 0.51),
                v(0.072, 0.036, 0.026),
                yaw,
                "#ff9981",
            );
        }
        add(
            Ball,
            head + yaw * v(0., -0.135, 0.58),
            v(0.064, 0.041, 0.036),
            yaw,
            ink,
        );
        for a in [-1., 1.] {
            let shoulder = base + v(a * side * 0.34, 0.77, 0.12);
            let rest = base + v(a * side * 0.5, 0.46, 0.35);
            let hand = if a < 0. {
                rest.lerp(
                    item + v(side * 0.32, -0.05, 0.),
                    ease((phase - 0.13) / 0.32),
                )
            } else {
                rest
            };
            let d = hand - shoulder;
            add(
                Ball,
                shoulder + d * 0.5,
                v(0.128, d.length() * 0.5 + 0.08, 0.128),
                Quat::from_rotation_arc(V::Y, d.normalize()),
                c,
            );
            add(Ball, hand, V::splat(0.15), id, cream);
        }
    }
    add(Box, item, V::splat(0.24), id, &g.item);
    add(Box, item + V::Y * 0.18, v(0.26, 0.065, 0.26), id, &g.item);
    add(Box, item, v(0.044, 0.248, 0.263), id, "#cb345a");
    for a in [-1., 1.] {
        add(
            Ball,
            item + v(a * 0.085, 0.292, 0.),
            v(0.118, 0.052, 0.064),
            Quat::from_rotation_z(a * 0.46),
            "#ed4265",
        );
    }
}
