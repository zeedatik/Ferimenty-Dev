use crate::scene::rgb;
use glam::Vec3 as V;
use serde::Deserialize;
#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    #[default]
    Plain,
    Stone,
    Paint,
    Rubber,
    Leaf,
    Lamp,
}
#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Floor {
    #[default]
    Plain,
    Asphalt,
    Wet,
    Water,
    Tiles,
    Cobble,
    Planks,
    Grass,
}
/// A preset or the author's own pieces, repeated at the bottom corners.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Front {
    Preset(Foreground),
    Own(Vec<Prop>),
}
/// One piece of an own foreground, in units of 7.5 % of the frame.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    pub shape: crate::scene::Shape,
    pub at: V,
    pub size: V,
    pub color: String,
    #[serde(default)]
    pub rot: V,
}
/// Low props framing the bottom corners, under the subtitle band.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Foreground {
    Pots,
    Crates,
    Grass,
}
impl Floor {
    /// Endless drawn pattern, tinted from the floor colour of that pixel.
    pub fn patterned(self) -> bool {
        matches!(
            self,
            Self::Tiles | Self::Cobble | Self::Planks | Self::Grass
        )
    }
}
pub fn pattern(mode: Floor, x: f32, z: f32, base: V, accent: Option<V>) -> V {
    let cell = |v: f32| v.floor() as i32;
    match mode {
        Floor::Tiles => {
            let odd = (cell(x / 0.9 + 0.5) + cell(z / 1.1)) & 1 == 1;
            match accent {
                Some(a) if odd => a,
                _ => base * if odd { 1.09 } else { 0.91 },
            }
        }
        Floor::Cobble => {
            let row = cell(z / 0.9);
            let u = x / 0.72 + if row & 1 == 0 { 0. } else { 0.5 };
            let joint = u - u.floor() < 0.09 || z / 0.9 - row as f32 > 0.86;
            if let (true, Some(a)) = (joint, accent) {
                return a;
            }
            base * if joint {
                0.87
            } else {
                0.98 + 0.11 * hash(cell(u), row)
            }
        }
        Floor::Planks => {
            let column = cell(x / 0.42);
            let along = z / 3.2 + hash(column, 7);
            let seam = x / 0.42 - (column as f32) < 0.06 || along - along.floor() < 0.03;
            if let (true, Some(a)) = (seam, accent) {
                return a;
            }
            base * if seam {
                0.8
            } else {
                0.93 + 0.13 * hash(column, cell(along))
            }
        }
        _ => {
            // Meadow with a dirt path coming towards the camera.
            let patch = noise(x * 0.9, z * 0.5);
            let blade = noise(x * 9., z * 1.7);
            let green = base * (0.94 + 0.12 * patch) * if blade > 0.7 { 0.86 } else { 1. };
            let centre = 0.25 * ((z + 1.7) * 2.).sin();
            let half = (0.5 + 0.06 * z.max(0.)).min(1.1) + 0.12 * (noise(x * 3., z * 1.3) - 0.5);
            if (x - centre).abs() < half && z > -1.6 {
                green.lerp(accent.unwrap_or(V::new(204., 176., 134.)), 0.7) * (0.95 + 0.1 * blade)
            } else {
                green
            }
        }
    }
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Effects {
    pub outdoors: Option<bool>,
    pub floor: Floor,
    pub fog: u8,
    pub filmic: bool,
    /// Keep sky and floor gradients readable in tall or wide shots.
    pub calm: bool,
    pub foreground: Option<Front>,
    /// Second colour of a floor pattern.
    pub floor_accent: Option<String>,
    pub materials: std::collections::BTreeMap<String, Finish>,
}
impl Effects {
    pub fn validate(self) -> Result<Self, String> {
        if self.fog > 100 || self.materials.len() > 32 {
            return Err("effects: fog 0..100 y máximo 32 materiales".into());
        }
        if let Some(c) = &self.floor_accent {
            rgb(c)?;
        }
        if let Some(Front::Own(props)) = &self.foreground {
            if props.len() > 80 {
                return Err("foreground: máximo 80 piezas".into());
            }
            for p in props {
                rgb(&p.color)?;
            }
        }
        let mut seen = std::collections::HashSet::new();
        for c in self.materials.keys() {
            rgb(c)?;
            if !seen.insert(c.to_ascii_lowercase()) {
                return Err("color repetido".into());
            }
        }
        Ok(self)
    }
    pub fn lookup(&self, c: V) -> Finish {
        self.materials
            .iter()
            .find_map(|(k, v)| (rgb(k).ok() == Some(c)).then_some(*v))
            .unwrap_or_default()
    }
}
fn hash(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(1597334677) ^ (y as u32).wrapping_mul(3812015801);
    let h = (h ^ (h >> 16)).wrapping_mul(2246822519);
    (h ^ (h >> 13)) as f32 / u32::MAX as f32
}
pub fn noise(x: f32, y: f32) -> f32 {
    let a = x.floor() as i32;
    let b = y.floor() as i32;
    let u = crate::scene::ease(x - x.floor());
    let v = crate::scene::ease(y - y.floor());
    let row = |j| hash(a, j) * (1. - u) + hash(a + 1, j) * u;
    row(b) * (1. - v) + row(b + 1) * v
}
pub fn surface(f: Finish, p: V, n: V) -> (V, f32) {
    let x = p.x + p.z * 0.63;
    let y = p.y - p.z * 0.46;
    let grain = noise(34. * x, 34. * y);
    let rough = match f {
        Finish::Stone => 0.75,
        Finish::Rubber => 0.91,
        Finish::Paint => 0.18,
        _ => 0.46,
    } + 0.13 * (grain - 0.5);
    let bump = match f {
        Finish::Stone => 0.32,
        Finish::Rubber => 0.13,
        _ => 0.022,
    };
    let g = V::new(
        grain - noise(34. * x + 0.55, 34. * y),
        grain - noise(34. * x, 34. * y + 0.55),
        0.,
    );
    ((n + (g - n * g.dot(n)) * bump).normalize_or_zero(), rough)
}
pub fn pavement(mode: Floor, p: V, t: f32, base: V) -> (V, f32) {
    let (x, z) = (p.x, p.z);
    if mode == Floor::Water {
        let a = (x * 9. + (z * 6. + t * 5.).sin() * 2. + t * 3.).sin();
        let b = (z * 11. + (x * 5. - t * 4.).sin() * 2.).sin();
        let line = (1. - (a - b).abs()).max(0.).powi(6);
        return (
            base * 0.33 + V::new(9., 71., 93.) + V::new(57., 96., 91.) * line,
            0.38,
        );
    }
    let patch = noise(x * 2., z * 2.);
    let grain = noise(x * 81., z * 81.);
    let crack =
        ((x * 3. + z + patch * 1.4 + noise(x * 16., z * 16.) * 0.24).rem_euclid(2.) - 1.).abs();
    let dark = if crack < 0.022 && patch < 0.54 {
        0.55
    } else {
        1.
    };
    let wet = if mode == Floor::Wet {
        crate::scene::ease((patch - 0.36) * 4.)
    } else {
        0.
    };
    let c = V::new(67., 72., 81.) * (0.58 + 0.48 * patch + 0.39 * grain) * dark;
    (c * (1. - 0.48 * wet), wet * 0.63)
}
pub fn aces(c: V) -> V {
    let a = (c / 255.).max(V::ZERO);
    let x = a * a * 0.79;
    ((x * (x * 2.51 + V::splat(0.03))) / (x * (x * 2.43 + V::splat(0.59)) + V::splat(0.14)))
        .clamp(V::ZERO, V::ONE)
        .map(f32::sqrt)
        * 255.
}

// Each input channel is already an integer byte. ACES is channel-independent.
pub fn filmic(pixels: &mut [[u8; 3]]) {
    static TABLE: std::sync::LazyLock<[u8; 256]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|i| aces(V::splat(i as f32)).x as u8));
    let table = &*TABLE;
    for channel in pixels.as_flattened_mut() {
        *channel = table[*channel as usize];
    }
}

// All rows of the same column share azimuth and the three mountain silhouettes.
pub struct Horizon {
    x: f32,
    heights: [f32; 3],
}
impl Horizon {
    pub fn new(x: f32) -> Self {
        let heights = std::array::from_fn(|k| {
            let seed = [2.3, 8.4, 15.2][k];
            0.12 - k as f32 * 0.19
                + 0.58 * noise(x * 0.63, seed)
                + 0.09 * noise(x * 3., seed)
                + 0.044 * noise(x * 22., seed)
        });
        Self { x, heights }
    }
    pub fn landscape(&self, y: f32, base: V, key: V, sun: V, grade: V) -> V {
        let x = self.x;
        let glow = 1. / (1. + 2. * ((x - key.x * 2.).powi(2) + (y - key.y * 1.4).powi(2)));
        // Nearest opaque layer replaces everything behind it, including clouds.
        for (k, &h) in self.heights.iter().enumerate().rev() {
            if y < h {
                let haze = 0.68 - 0.18 * k as f32;
                return (grade * V::new(39., 92., 90.) * (1. - (h - y) * 0.35)).lerp(base, haze)
                    + sun * glow * 31.;
            }
        }
        let cloud = noise(0.83 * x, 3.4 * y)
            + 0.4 * noise(2.3 * x, 7.5 * y)
            + 0.16 * noise(7. * x, 17. * y);
        base.lerp(grade * 235., 0.64 * crate::scene::ease((cloud - 0.8) * 2.4)) + sun * glow * 90.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filmic_matches_float_for_every_channel() {
        let mut colors: Vec<_> = (0..=255u8)
            .map(|x| [x, 255 - x, x.wrapping_add(91)])
            .collect();
        let expected: Vec<_> = colors
            .iter()
            .map(|p| {
                aces(V::from_array(p.map(f32::from)))
                    .to_array()
                    .map(|v| v as u8)
            })
            .collect();
        filmic(&mut colors);
        assert_eq!(colors, expected);
    }
}
