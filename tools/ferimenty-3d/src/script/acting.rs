//! Per-shot expression, deterministic under scrubbing. No audio files in the renderer.
use super::{Action, PI, Q, Script, Shape::Ball, Stage, TAU, V, side};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Speech {
    pub speaker: Option<usize>,
    pub curve: Vec<[u8; 2]>,
    #[serde(default)]
    duration_ms: Option<u32>,
    #[serde(default)]
    phones: Vec<(u32, u32, String)>,
}
use crate::phones_3d::viseme;
impl Speech {
    pub(crate) fn timed(&self) -> bool {
        !self.phones.is_empty()
    }
    fn duration(&self) -> u32 {
        self.duration_ms.unwrap_or(self.curve.len() as u32 * 25)
    }
    pub fn valid(&self) -> bool {
        self.duration().div_ceil(25) as usize == self.curve.len()
            && crate::phones_3d::valid(&self.phones, self.duration())
            && self.speaker.is_none_or(|i| i < 2)
            && (1..=2400).contains(&self.curve.len())
            && self.curve.iter().all(|[v, s]| *v <= 100 && *s <= 7)
    }
    pub(crate) fn lips(&self, u: f32) -> V {
        let last = self.curve.len() - 1;
        let ms = (u.clamp(0., 1.) * self.duration() as f32).round();
        let timed = !self.phones.is_empty();
        let f = if timed {
            (ms / 25. - 0.5).clamp(0., last as f32)
        } else {
            u.clamp(0., 1.) * last as f32
        };
        let i = f.floor() as usize;
        let shape = |vol: u8, form: u8| {
            let energy = vol as f32 / 100.;
            // aperture, rounding, upper teeth
            match form {
                0 => V::ZERO,
                2 => V::new(energy * 0.8, energy, 0.),
                3 => V::new(energy, 0., energy * 0.38),
                4 => V::new(energy * 0.25, 0., energy),
                5 => V::new(energy * 0.46, 0., energy * 1.3),
                6 => V::new(energy * 0.52, energy * 1.22, 0.),
                7 => V::new(energy * 0.33, energy * 0.19, energy * 0.85),
                _ => V::new(energy * 0.56, 0., energy),
            }
        };
        if timed {
            let index = self.phones.partition_point(|(_, end, _)| *end as f32 <= ms);
            let Some((start, end, p)) = self.phones.get(index) else {
                return V::ZERO;
            };
            if ms < *start as f32 {
                return V::ZERO;
            }
            let form = viseme(p).unwrap_or_default();
            let a = self.curve[i][0] as f32;
            let b = self.curve[(i + 1).min(last)][0] as f32;
            let vol = (a + (b - a) * f.fract()).round() as u8;
            let mut lips = shape(vol, form);
            if form != 0
                && let Some((next, _, p)) = self.phones.get(index + 1)
                && next == end
            {
                let anticipation = 0.38 * crate::scene::ease(1. - (*end as f32 - ms) / 38.);
                lips = lips.lerp(shape(vol, viseme(p).unwrap_or_default()), anticipation)
            }
            return lips;
        }
        let sample = |j: usize| {
            let [vol, form] = self.curve[j.min(last)];
            shape(vol, form)
        };
        let soft = |j: usize| {
            let m = sample(j);
            if m.x == 0. {
                m
            } else {
                m * 0.6 + (sample(j.saturating_sub(1)) + sample(j + 1)) * 0.2
            }
        };
        let mut pose = soft(i).lerp(soft((i + 1).min(last)), f.fract());
        // Anticipate rounded vowels without opening silent or bilabial frames.
        if pose.x > 0. && sample(i + 1).x > 0. {
            let ahead = sample(i + 1).y.max(0.5 * sample(i + 2).y);
            pose.y += 0.32 * (ahead - pose.y).max(0.);
        }
        pose
    }
}
#[derive(Clone, Copy)]
pub(super) struct Expression {
    pub lips: V,
    pub lift: f32,
    pub gaze: f32,
    pub tilt: f32,
}
impl Script {
    pub(super) fn expression(&self, k: usize, i: usize, u: f32) -> Expression {
        let b = self.beats[k];
        let speak = self
            .speech
            .as_ref()
            .filter(|s| self.shot.unwrap_or(0) == k && s.speaker.unwrap_or(b.actor) == i);
        let lips = speak.map_or(V::ZERO, |s| s.lips(u));
        let pulse = (PI * u).sin().powi(2);
        let emph = match b.action {
            Action::Jump | Action::HighFive | Action::Wave => 1.,
            Action::Give => 0.65,
            _ => 0.32,
        };
        let beat = (TAU * u * 2. + i as f32 * 1.37).sin();
        Expression {
            lips,
            lift: 0.036 * lips.x + 0.027 * pulse * emph,
            gaze: -side(i) * pulse * (0.008 + 0.005 * beat),
            tilt: 0.048 * beat * pulse + 0.062 * lips.x,
        }
    }
}
impl Expression {
    pub fn mouth(self, s: &mut Stage, center: V, q: Q, scale: f32) {
        let open = self.lips.x;
        let w = 0.081 - 0.037 * self.lips.y + 0.015 * self.lips.z;
        let h = 0.009 + 0.055 * open;
        let pos = center - q * V::Y * scale * open * 0.017;
        let mut part = |p: V, size: V, roll: f32, c: &str| {
            s.add(
                Ball,
                pos + q * p * scale,
                size * scale,
                q * Q::from_rotation_z(roll),
                c,
            )
        };
        part(V::ZERO, V::new(w, h, 0.016), 0., "#44202f");
        for j in [-1., 1.] {
            part(
                V::new(w * j * 0.74, 0.009 * (1. - open), -0.003),
                V::new(w * 0.41, 0.008, 0.011),
                j * 0.36 * (1. - open),
                "#44202f",
            );
        }
        if open > 0.21 {
            part(
                V::new(0., -0.49 * h, 0.014),
                V::new(w * 0.61, h * 0.32, 0.006),
                0.,
                "#ee7382",
            );
            if self.lips.z > 0.16 {
                part(
                    V::new(0., h * 0.52, 0.015),
                    V::new(w * 0.75, h * 0.24, 0.005),
                    0.,
                    "#fff6e9",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anticipation_respects_lip_closure() {
        let s = Speech {
            duration_ms: None,
            phones: vec![],
            speaker: Some(0),
            curve: vec![[90, 1], [90, 1], [100, 2], [100, 0], [0, 0], [100, 6]],
        };
        assert!(s.lips(0.).y > 0.);
        for k in 60..=80 {
            assert_eq!(s.lips(k as f32 / 100.), V::ZERO)
        }
    }
}
