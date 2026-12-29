//! Sparse, normalized expression cues. Evaluation is independent of frame order.
use super::*;
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mood {
    Calm,
    Happy,
    Surprised,
    Worried,
    Angry,
    Skeptical,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cue {
    at: f32,
    mood: Mood,
    #[serde(default)]
    look: f32,
    #[serde(default)]
    nod: f32,
    #[serde(default)]
    blink: f32,
}
pub(super) fn valid(keys: &[Cue]) -> bool {
    keys.len() <= 32
        && keys.windows(2).all(|w| w[0].at < w[1].at)
        && keys.iter().all(|k| {
            (0.0..=1.).contains(&k.at)
                && (-1.0..=1.).contains(&k.look)
                && (-1.0..=1.).contains(&k.nod)
                && (0.0..=1.).contains(&k.blink)
        })
}
#[derive(Default)]
pub(super) struct Pose {
    look: f32,
    nod: f32,
    blink: f32,
    // Eye height, brow lift, slant, smile, jaw, asymmetry.
    traits: [f32; 6],
}
impl Cue {
    fn traits(&self) -> [f32; 6] {
        match self.mood {
            Mood::Calm => [1., 0., 0., 0.18, 0., 0.],
            Mood::Happy => [0.83, 0.006, -8., 1., 0., 0.],
            Mood::Surprised => [1.21, 0.024, -6., 0., 1., 0.],
            Mood::Worried => [1.05, 0.007, -24., -0.72, 0., 0.],
            Mood::Angry => [0.76, -0.012, 26., -0.58, 0., 0.],
            Mood::Skeptical => [0.82, 0., 8., -0.12, 0., 1.],
        }
    }
}
impl Pose {
    pub(super) fn sample(keys: &[Cue], t: f32) -> Self {
        if keys.is_empty() {
            return Self::default();
        }
        let j = keys.partition_point(|k| k.at < t);
        let a = &keys[j.saturating_sub(1)];
        let b = &keys[j.min(keys.len() - 1)];
        let u = ease((t - a.at) / (b.at - a.at).max(1e-6));
        let mix = |x: f32, y: f32| x + (y - x) * u;
        let (l, r) = (a.traits(), b.traits());
        Self {
            look: mix(a.look, b.look),
            nod: mix(a.nod, b.nod),
            blink: mix(a.blink, b.blink),
            traits: std::array::from_fn(|i| mix(l[i], r[i])),
        }
    }
    pub(super) fn turn(&self) -> Q {
        Q::from_rotation_y(self.look * 0.35) * Q::from_rotation_x(self.nod * 0.21)
    }
    /// Big white eyes and a bold mouth, readable on a small food character.
    /// Coordinates are relative to the middle of the face, facing +Z.
    pub(super) fn cartoon(&self, add: &mut impl FnMut(Shape, V, V, Q, &str), speech: Option<V>) {
        let v = V::new;
        let [eye, lift, angle, smile, jaw, asym] = self.traits;
        let ink = "#24182A";
        for x in [-1., 1.] {
            let c = v(x * 0.105, 0.045, 0.);
            let h = (0.088 * (eye + x * asym * 0.14) * (1. - 0.91 * self.blink)).max(0.01);
            add(Ball, c, v(0.078, h + 0.008, 0.02), Q::IDENTITY, ink);
            add(
                Ball,
                c + v(0., 0., 0.008),
                v(0.068, h, 0.022),
                Q::IDENTITY,
                "#FFFFFF",
            );
            if h > 0.03 {
                let pupil = c + v(self.look * 0.022 - x * 0.012, -self.nod * 0.02, 0.028);
                add(Ball, pupil, v(0.038, h * 0.58, 0.012), Q::IDENTITY, ink);
                add(
                    Ball,
                    pupil + v(-0.012, h * 0.24, 0.012),
                    v(0.012, 0.013, 0.006),
                    Q::IDENTITY,
                    "#FFFFFF",
                );
            }
            add(
                Ball,
                v(
                    x * 0.108,
                    0.165 + lift * 1.6 + asym * x * 0.03 - self.blink * 0.02,
                    0.028,
                ),
                v(0.078, 0.019, 0.016),
                Q::from_rotation_z((x * (angle + 9. * smile.max(0.)) - asym * 11.).to_radians()),
                ink,
            );
            add(
                Ball,
                v(x * 0.185, -0.068, 0.),
                v(0.046, 0.026, 0.012),
                Q::IDENTITY,
                "#FF7F77",
            );
        }
        let lips = speech.unwrap_or(v(jaw, 0.9 * jaw, 0.));
        let open = lips.x;
        let y = -0.098;
        if speech.is_none() && smile > 0.6 {
            // A wide open grin: flat on top, round below, with teeth and tongue.
            let h = 0.085 * smile;
            add(
                Shape::Half,
                v(0., y + 0.022, 0.006),
                v(0.11, h, 0.014),
                Q::IDENTITY,
                "#4A1630",
            );
            add(
                Shape::Half,
                v(0., y + 0.022, 0.018),
                v(0.082, h * 0.26, 0.008),
                Q::IDENTITY,
                "#FFF8ED",
            );
            add(
                Ball,
                v(0., y + 0.022 - h * 0.72, 0.016),
                v(0.055, h * 0.22, 0.01),
                Q::IDENTITY,
                "#FF6F86",
            );
        } else if open > 0.09 {
            let w = 0.092 - 0.03 * lips.y;
            let h = 0.014 + 0.062 * open.min(1.);
            add(
                Ball,
                v(0., y - 0.008, 0.008),
                v(w, h, 0.016),
                Q::IDENTITY,
                "#4A1630",
            );
            add(
                Ball,
                v(0., y - 0.008 - h * 0.45, 0.02),
                v(w * 0.6, h * 0.36, 0.008),
                Q::IDENTITY,
                "#FF6F86",
            );
            if lips.z > 0.12 {
                add(
                    Ball,
                    v(0., y - 0.008 + h * 0.62, 0.02),
                    v(w * 0.66, h * 0.22, 0.008),
                    Q::IDENTITY,
                    "#FFF8ED",
                );
            }
        } else {
            for i in -3..=3 {
                let u = i as f32 / 3.;
                add(
                    Ball,
                    v(u * 0.078, y + smile * (u * u - 0.5) * 0.045, 0.014),
                    V::splat(0.017),
                    Q::IDENTITY,
                    ink,
                );
            }
        }
    }
    pub(super) fn draw(&self, mut add: impl FnMut(Shape, V, V, Q, &str), speech: Option<V>) {
        let v = V::new;
        let [eye, lift, angle, smile, jaw, asym] = self.traits;
        let ink = "#291A29";
        for x in [-1., 1.] {
            let a = x * 0.30 + self.look * 0.062;
            let q = Q::from_rotation_y(a);
            let center = q * v(0., 0.031, 0.222);
            let h = 0.037 * (eye + x * asym * 0.14) * (1. - 0.91 * self.blink);
            add(Ball, center, v(0.024, h, 0.012), q, ink);
            if h > 0.01 {
                add(
                    Ball,
                    center + q * v(-0.006, h * 0.39, 0.011),
                    v(0.008, h * 0.23, 0.004),
                    q,
                    "#FFFEF0",
                );
            }
            let brow = Q::from_rotation_y(x * 0.31);
            add(
                Ball,
                brow * v(
                    0.,
                    0.088 + lift + asym * x * 0.019 - self.blink * 0.012,
                    0.224,
                ),
                v(0.047, 0.009, 0.009),
                brow * Q::from_rotation_z((x * angle - asym * 11.).to_radians()),
                ink,
            );
            let cheek = Q::from_rotation_y(x * 0.59);
            add(
                Ball,
                cheek * v(0., -0.035, 0.221),
                v(0.032, 0.012, 0.006),
                cheek,
                "#E78069",
            );
        }
        let lips = speech.unwrap_or(v(jaw, 0.9 * jaw, 0.));
        let open = lips.x;
        let w = 0.066 - 0.027 * lips.y;
        let y = -0.068 - 0.01 * smile;
        let h = 0.008 + 0.044 * open;
        if open > 0.055 {
            add(
                Ball,
                v(0., y, 0.222),
                v(w, h, 0.012),
                Q::IDENTITY,
                "#451B33",
            );
            if open > 0.28 {
                add(
                    Ball,
                    v(0., y - h * 0.49, 0.232),
                    v(w * 0.61, h * 0.30, 0.004),
                    Q::IDENTITY,
                    "#FF7891",
                );
            }
            if lips.z > 0.12 {
                add(
                    Ball,
                    v(0., y + h * 0.43, 0.232),
                    v(w * 0.75, h * 0.3 * lips.z, 0.004),
                    Q::IDENTITY,
                    "#FFF8ED",
                );
            }
        } else {
            for x in [-1., 1.] {
                add(
                    Ball,
                    v(x * 0.031, y + 0.012 * smile, 0.221),
                    v(0.039, 0.008, 0.008),
                    Q::from_rotation_y(x * 0.15) * Q::from_rotation_z(x * smile * 0.41),
                    ink,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn acting_is_seekable_and_keeps_body_geometry() {
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../../examples/expressive.json")).unwrap();
        let t = &mut doc["performance"][0];
        t["keys"] = json!([[0, 0, -1, 0, 1]]);
        crate::models_3d::expand(&mut doc).unwrap();
        let track: Track = serde_json::from_value(doc["performance"][0].clone()).unwrap();
        let draw = |u| {
            let mut out = Vec::new();
            track.draw(u, &mut out);
            out
        };
        let open = draw(0.53);
        let closed = draw(0.45);
        assert_eq!(open[0].center, closed[0].center);
        let head = open
            .iter()
            .position(|p| matches!(p.shape, crate::scene::Shape::Barrel))
            .unwrap();
        assert_eq!(open[head].size, closed[head].size);
        assert!(open[head + 1].size.y > closed[head + 1].size.y * 5.);
        for i in 0..2048 {
            let u = (i * 509 % 2048) as f32 / 2047.;
            let pose = draw(u);
            assert!(pose.iter().all(|s| s.center.is_finite()
                && s.size.min_element() > 0.
                && s.rot.is_normalized()));
        }
        for (a, b) in open.iter().zip(draw(0.53)) {
            assert_eq!((a.center, a.size, a.rot), (b.center, b.size, b.rot));
        }
    }

    #[test]
    fn bad_face_keys_and_multiple_speakers_are_rejected() {
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../../examples/expressive.json")).unwrap();
        for cue in [
            json!({"at":0,"mood":"happy"}),
            json!({"at":0.3,"mood":"calm","look":2}),
            json!({"at":0.3,"mood":"calm","blink":-1}),
        ] {
            doc["performance"][0]["face"][1] = cue;
            assert!(crate::scene::parse(doc.to_string().as_bytes()).is_err());
        }
        doc["performance"] = json!([{"id":"A","model":"actor","dialogue":true,"keys":[[0,0,0,0,1]]},{"id":"B","model":"actor","dialogue":true,"keys":[[0,1,0,0,1]]}]);
        assert!(crate::scene::parse(doc.to_string().as_bytes()).is_err());
    }
}
