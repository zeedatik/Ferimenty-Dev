//! Joints drawn on top of the block rig, and whole arms for drawn characters.
use super::{Q, Shape, Shape::*, V, support};

/// Outward angle of a drawn arm at rest, in degrees.
pub(super) const REST: f32 = 24.;

/// Sleeve, shoulder, elbow and hand so a raised arm never looks like a loose box.
pub(super) fn shoulders(
    add: &mut impl FnMut(Shape, V, V, Q, &str),
    joints: [(V, Q, V, V); 2],
    bend: Q,
    shirt: &str,
    skin: &str,
) {
    let v = V::new;
    for (i, (p, q, elbow, wrist)) in joints.into_iter().enumerate() {
        let side = if i == 0 { -1. } else { 1. };
        // A short sleeve in the shirt colour, reaching into the flat side of the torso.
        let inner = p - bend * v(side * 0.15, 0.0, 0.);
        add(Brick, (inner + p) * 0.5, v(0.09, 0.106, 0.152), bend, shirt);
        let upper = elbow - p;
        if upper.length_squared() > 1e-7 {
            let along = Q::from_rotation_arc(-V::Y, upper.normalize());
            add(
                Brick,
                p + upper * 0.29,
                v(0.155, upper.length() * 0.29 + 0.086, 0.155),
                along,
                shirt,
            );
        }
        add(Ball, elbow, V::splat(0.132), Q::IDENTITY, skin);
        let fore = (wrist - elbow).normalize_or(q * -V::Y);
        add(
            Rounded,
            wrist + fore * 0.04,
            v(0.162, 0.11, 0.162),
            Q::from_rotation_arc(-V::Y, fore),
            skin,
        );
    }
}

/// Upper arm, forearm and a round glove.
#[allow(clippy::too_many_arguments)]
pub(super) fn arm(
    add: &mut impl FnMut(Shape, V, V, Q, &str),
    shoulder: V,
    q: Q,
    bend: Q,
    length: f32,
    folded: f32,
    color: &str,
    hands: &str,
) {
    let wrist = shoulder + q * (-V::Y * length * folded);
    let elbow = support::joint(shoulder, wrist, bend * -V::Z, length * 1.05);
    let r = length * 0.12;
    for (a, b) in [(shoulder, elbow), (elbow, wrist)] {
        let axis = b - a;
        if axis.length_squared() > 1e-7 {
            add(
                Cylinder,
                (a + b) * 0.5,
                V::new(r, axis.length() * 0.5, r),
                Q::from_rotation_arc(V::Y, axis.normalize()),
                color,
            );
        }
    }
    add(Ball, shoulder, V::splat(r * 1.15), Q::IDENTITY, color);
    add(Ball, elbow, V::splat(r), Q::IDENTITY, color);
    add(Ball, wrist, V::splat(length * 0.23), Q::IDENTITY, hands);
}
