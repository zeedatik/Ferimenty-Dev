//! World-space key, hemispheric fill and back light. All values are in display RGB.
use glam::{Quat, Vec3 as V};
use serde::Deserialize;
#[derive(Default, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Lighting {
    #[default]
    Auto,
    Studio,
    Sunset,
    Moon,
}
pub struct Lights {
    pub key: V,
    pub half: V,
    pub sun: V,
    pub fill: V,
    pub edge: V,
    pub ground: V,
    pub world: V,
    pub sky: V,
    pub grade: V,
}
impl Lighting {
    pub fn setup(self, view: Quat, sky: V, floor: V) -> Lights {
        let v = V::new;
        let preset = match self {
            Self::Auto if sky.dot(v(0.25, 0.60, 0.15)) < 93. => Self::Moon,
            Self::Auto if sky.x > sky.z * 1.22 => Self::Sunset,
            p => p,
        };
        let (world, sun, fill, edge) = match preset {
            Self::Sunset => (
                v(-0.79, 0.54, 0.31),
                v(0.72, 0.48, 0.31),
                v(0.54, 0.48, 0.54),
                v(99., 54., 23.),
            ),
            Self::Moon => (
                v(0.58, 0.78, 0.44),
                v(0.32, 0.5, 0.72),
                v(0.39, 0.41, 0.55),
                v(38., 81., 131.),
            ),
            _ => (
                v(-0.51, 0.84, 0.57),
                v(0.55, 0.52, 0.47),
                v(0.57, 0.59, 0.63),
                v(61., 78., 93.),
            ),
        };
        let key = view * world.normalize();
        let grade = match preset {
            Self::Moon => v(0.31, 0.43, 0.68),
            Self::Sunset => v(1.09, 0.84, 0.74),
            _ => V::ONE,
        };
        Lights {
            world,
            key,
            half: (key + V::Z).normalize_or_zero(),
            sun,
            fill,
            edge,
            ground: floor * grade,
            sky: sky * grade,
            grade,
        }
    }
}
impl Lights {
    pub fn shade(&self, c: V, n: V, gloss: f32) -> V {
        let top = n.y.max(0.);
        let bottom = (-n.y).max(0.);
        let key = n.dot(self.key).max(0.);
        let rim = (1. - n.z.clamp(0., 1.)).powi(3) * (-n.x * self.key.x + n.y * 0.7 + 0.42).max(0.);
        let hemi = self.fill * (1. - 0.23 * bottom)
            + self.sky * (top * 0.00036)
            + self.ground * (bottom * 0.0005);
        let raw = c * (hemi + self.sun * key) + self.edge * rim + V::splat(gloss * 0.74);
        // Keep saturated model palettes readable in bright highlights.
        let excess = (raw.max_element() - 217.).max(0.);
        let mapped = raw * (1. - excess * 0.75 / raw.max_element().max(1.));
        let sat = (c.max_element() - c.min_element() - 192.).max(0.) / 63.;
        mapped.lerp(V::splat(mapped.dot(V::new(0.24, 0.60, 0.16))), sat * 0.21)
    }
}
