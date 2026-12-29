//! Distance-based foot plants, evaluated without previous-frame state.
use super::{Q, Track, V};
pub(super) fn joint(a: V, b: V, pole: V, reach: f32) -> V {
    let axis = (b - a).normalize_or_zero();
    let bend = (pole - axis * axis.dot(pole)).normalize_or_zero();
    (a + b) * 0.5 + bend * (reach * reach - a.distance_squared(b)).max(0.).sqrt() * 0.5
}
impl Track {
    pub(super) fn foot(&self, t: f32, side: f32, root: V, scale: f32) -> Option<(V, Q)> {
        self.foot_at(t, [side, side, 0.], root, scale)
    }
    /// Foot on `side`, stepping in the turn of `step`, `z` ahead of the body.
    pub(super) fn foot_at(
        &self,
        t: f32,
        [side, step_side, z]: [f32; 3],
        root: V,
        scale: f32,
    ) -> Option<(V, Q)> {
        let [start, end] = self.gait?;
        if t < start || t > end || scale < 0.01 {
            return None;
        }
        let first = self.keys.partition_point(|p| p[0] < start - 0.00001);
        let last = self
            .keys
            .partition_point(|p| p[0] <= end + 0.00001)
            .checked_sub(1)?;
        let intervals = last.checked_sub(first)?;
        let steps = intervals / 4;
        if steps == 0 {
            return None;
        }
        let a = &self.keys[last - steps * 4];
        let b = &self.keys[last];
        let origin = V::new(a[1], a[2], a[3]);
        let delta = V::new(b[1], b[2], b[3]) - origin;
        let path = V::new(delta.x, 0., delta.z);
        if path.length_squared() < 0.0001 {
            return None;
        }
        let count = steps as f32;
        let phase = ((root - origin).dot(path) / path.length_squared()).clamp(0., 1.) * count;
        let parity = if step_side < 0. { 0. } else { 1. };
        let planted = ((phase - parity + 0.5) * 0.5).floor() * 2. + parity;
        let swing = (phase - planted - 0.5).clamp(0., 1.);
        let step = planted.clamp(0., count);
        let next = (planted + 2.).clamp(0., count);
        let dist = step + (next - step) * swing * swing * (3. - 2. * swing);
        let facing = Q::from_rotation_y(a.get(5).copied().unwrap_or_default().to_radians());
        let (width, base, lift) = match self.stride {
            Some([hip, w, h]) => (w, hip - 0.80 * h, h * 0.33),
            None => (0.166, 0.065, 0.145),
        };
        let height = (std::f32::consts::PI * swing).sin().powi(2) * lift;
        let ankle = origin
            + delta * (dist / count)
            + facing * V::new(side * width, base + height + self.lift, z) * scale;
        Some((ankle, facing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creature_soles_alternate_without_slipping() {
        let mut doc = serde_json::json!({"v":2,"nodes":[],"performance":[{"id":"a","kind":"custom","color":"#ABCDEF","parts":[{"shape":"brick","color":"#112233","at":[0,0,0],"size":[0.2,0.2,0.2]}],"stride":[-0.38,0.195,0.5],"keys":[[0,-1.45,-0.17,0,1,51]]}],"direct":{"actions":[{"id":"a","op":"walk","from":0,"until":1,"to":[1.45,-0.17,0],"lead":false,"yaw":51}]}});
        crate::direction_3d::compile(&mut doc).unwrap();
        let a: Track = serde_json::from_value(doc["performance"][0].clone()).unwrap();
        let mut last: [Option<f32>; 2] = [None, None];
        let mut lifted = [false, false];
        let mut solids = vec![];
        for i in 0..=200 {
            solids.clear();
            a.draw(i as f32 / 200., &mut solids);
            for (side, idx) in [3, 7].into_iter().enumerate() {
                let foot = &solids[idx];
                let y = foot.center.y - foot.size.y;
                assert!(y >= -1.05001);
                if y < -1.04999 {
                    if let Some(x) = last[side] {
                        assert!((foot.center.x - x).abs() < 0.0001);
                    }
                    last[side] = Some(foot.center.x);
                } else {
                    last[side] = None;
                    lifted[side] |= y > -0.96;
                }
            }
            assert!(last.iter().any(Option::is_some));
        }
        assert_eq!(lifted, [true, true]);
    }
    #[test]
    fn feet_lock_and_clear_the_floor() {
        for yaw in [0., 45., 90., -90.] {
            let keys: Vec<_> = (0..=16)
                .map(|i| [i as f32 / 16., i as f32 / 8., -1., 0., 1., yaw])
                .collect();
            let actor:Track=serde_json::from_value(serde_json::json!({"id":"a","kind":"block","color":"#ABCDEF","keys":keys,"gait":[0,1]})).unwrap();
            for i in 0..=1000 {
                let u = i as f32 / 1000.;
                let root = V::new(u * 2., -1. + 0.08 * (u * 12.).sin(), 0.);
                let mut grounded = false;
                for side in [-1., 1.] {
                    let (ankle, face) = actor.foot(u, side, root, 1.).unwrap();
                    let p = ankle - face * V::new(side * 0.166, 0.065, 0.);
                    assert!(p.y >= -1.00001);
                    if p.y < -0.999999 {
                        grounded = true;
                        assert!((p.x * 2. - (p.x * 2.).round()).abs() < 0.0001);
                    }
                }
                assert!(grounded);
            }
        }
    }
}
