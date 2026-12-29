// Framing for square and tall canvases, fitted to what the cast and the shared object really occupy
// during the whole shot. Landscape canvases keep the directed camera untouched.
use super::Script;
use crate::{
    scene::{Shape, Solid},
    story::Camera,
};
use glam::{Quat, Vec3 as V};

/// Poses measured per shot.
const SAMPLES: usize = 48;
/// Free space at each side, as a fraction of the width.
const SIDE: f32 = 0.03;
/// Top of the usable area: room for captions placed above.
const TOP: f32 = 0.20;

/// Bottom of the usable area: captions below start around 0.68 on 9:16 and 0.76 on 1:1.
pub(crate) fn safe_box(w: usize, h: usize) -> (f32, f32) {
    let tall = ((h as f32 / w as f32 - 1.25) / (16. / 9. - 1.25)).clamp(0., 1.);
    (TOP, 0.75 - 0.09 * tall)
}

pub(crate) fn view(camera: Camera) -> Quat {
    Quat::from_rotation_x(0.21) * Quat::from_rotation_y(camera.yaw.to_radians())
}

/// Screen-aligned half extents of a solid, in scene units.
pub(crate) fn extent(view: Quat, s: &Solid) -> V {
    let m = glam::Mat3::from_quat(view * s.rot).transpose();
    let along = |row: V| {
        let size = match s.shape {
            Shape::Torus => s.size * V::new(1., 0.26, 1.),
            _ => s.size,
        };
        let v = row * size;
        match s.shape {
            Shape::Ball => v.length(),
            Shape::Capsule => v.y.abs() * 0.55 + v.length() * 0.45,
            _ => v.abs().element_sum(),
        }
    };
    V::new(along(m.x_axis), along(m.y_axis), along(m.z_axis))
}

/// Camera and pixels per unit for frame `u` of shot `i`.
pub(crate) fn frame(script: &Script, i: usize, u: f32, w: usize, h: usize) -> (Camera, f32) {
    let (mut camera, _, _) = script.view_at(i, u);
    let base = (w as f32 / 4.85).min(h as f32 / 3.05);
    if w > h {
        return (camera, base * camera.zoom);
    }
    // The framing is constant relative to the route, so it never jumps inside a shot.
    let anchor = |u: f32| V::X * script.route().map_or(0., |r| r.legs[i].travel(u).x);
    let (mut low, mut high) = (V::MAX, V::MIN);
    let meshes = if script.mesh_shot(i) {
        script.meshes.as_slice()
    } else {
        &[]
    };
    let mut visitors = Vec::new();
    for k in 0..=SAMPLES {
        let t = k as f32 / SAMPLES as f32;
        let rotation = view(script.view_at(i, t).0);
        for s in script.pose_parts(i, t, false, true) {
            let center = rotation * (s.center - anchor(t));
            let half = extent(rotation, &s);
            low = low.min(center - half);
            high = high.max(center + half);
        }
        for mesh in meshes.iter().filter(|m| m.collides()) {
            let moved = mesh.offset(t) - anchor(t);
            let points = mesh.faces.iter().flatten().map(|p| rotation * (*p + moved));
            visitors.push(points.fold((V::MAX, V::MIN), |(a, b), p| (a.min(p), b.max(p))));
        }
    }
    // A moving object counts while it reaches the cast; it may still enter from outside.
    // The margin covers a brief touch falling between two measured poses.
    let cast = (low - V::splat(0.15), high + V::splat(0.15));
    for (a, b) in visitors {
        if a.x <= cast.1.x && b.x >= cast.0.x && a.y <= cast.1.y && b.y >= cast.0.y {
            (low, high) = (low.min(a), high.max(b));
        }
    }
    let size = (high - low).max(V::splat(0.1));
    let (top, bottom) = safe_box(w, h);
    let usable = w as f32 * (1. - 2. * SIDE);
    let fit = (usable / size.x).min(h as f32 * (bottom - top) / size.y);
    // Wide shots stay wider and push-ins keep moving; nothing is ever cropped.
    let scale = fit * camera.zoom.clamp(0.9, 1.);
    // A directed focus leans towards that actor, only within the free width.
    let lean = (camera.target.x - anchor(u).x).clamp(-1., 1.);
    let slack = (usable / scale - size.x).max(0.);
    let middle = (low + high) * 0.5;
    let target = V::new(
        middle.x + lean * slack * 0.5,
        middle.y - (0.5 - (top + bottom) * 0.5) * h as f32 / scale,
        0.,
    );
    camera.target = anchor(u) + view(camera).conjugate() * target;
    (camera, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLES: [(&str, &[u8]); 20] = [
        ("acting", include_bytes!("../../examples/acting.json")),
        ("avenue", include_bytes!("../../examples/avenue.json")),
        ("high-five", include_bytes!("../../examples/high-five.json")),
        (
            "island-designed",
            include_bytes!("../../examples/island-designed.json"),
        ),
        ("island", include_bytes!("../../examples/island.json")),
        (
            "journey-base",
            include_bytes!("../../examples/journey-base.json"),
        ),
        (
            "journey-designed",
            include_bytes!("../../examples/journey-designed.json"),
        ),
        (
            "journey-llm-designed",
            include_bytes!("../../examples/journey-llm-designed.json"),
        ),
        (
            "journey-llm",
            include_bytes!("../../examples/journey-llm.json"),
        ),
        ("journey", include_bytes!("../../examples/journey.json")),
        ("phones", include_bytes!("../../examples/phones.json")),
        ("script", include_bytes!("../../examples/script.json")),
        (
            "sky-designed",
            include_bytes!("../../examples/sky-designed.json"),
        ),
        ("sky", include_bytes!("../../examples/sky.json")),
        ("studio", include_bytes!("../../examples/studio.json")),
        (
            "trail-designed",
            include_bytes!("../../examples/trail-designed.json"),
        ),
        ("trail", include_bytes!("../../examples/trail.json")),
        (
            "worlds-base",
            include_bytes!("../../examples/worlds-base.json"),
        ),
        (
            "worlds-designed",
            include_bytes!("../../examples/worlds-designed.json"),
        ),
        ("worlds", include_bytes!("../../examples/worlds.json")),
    ];

    fn scripts() -> impl Iterator<Item = (&'static str, Script)> {
        EXAMPLES
            .into_iter()
            .map(|(name, data)| (name, Script::parse(data).unwrap()))
    }

    #[test]
    fn cast_and_object_stay_inside_the_safe_area() {
        let mut checked = 0;
        for (name, script) in scripts() {
            for (w, h) in [(1080, 1920), (1080, 1080), (1080, 1350)] {
                let (top, bottom) = safe_box(w, h);
                for i in 0..script.beats.len() {
                    for k in 0..=120 {
                        let u = k as f32 / 120.;
                        let (camera, scale) = frame(&script, i, u, w, h);
                        let rotation = view(camera);
                        for s in script.pose_parts(i, u, false, true) {
                            let p = rotation * (s.center - camera.target) * scale;
                            let e = extent(rotation, &s) * scale;
                            let (x, y) = (w as f32 * 0.5 + p.x, h as f32 * 0.5 - p.y);
                            // Two pixels for motion between the measured poses.
                            assert!(
                                x - e.x > -2. && x + e.x < w as f32 + 2.,
                                "{name} {w}x{h} shot {i} u {u}: x {x} +- {}",
                                e.x
                            );
                            assert!(
                                y - e.y > top * h as f32 - 6. && y + e.y < bottom * h as f32 + 6.,
                                "{name} {w}x{h} shot {i} u {u}: y {y} +- {}",
                                e.y
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked > 10_000);
    }

    #[test]
    fn framing_grows_on_tall_canvases_and_keeps_landscape() {
        let (mut gain, mut shots) = (0., 0);
        for (name, script) in scripts() {
            for i in 0..script.beats.len() {
                let (camera, scale) = frame(&script, i, 0.5, 1920, 1080);
                let (directed, _, _) = script.view_at(i, 0.5);
                assert_eq!(camera.target, directed.target, "{name} shot {i}");
                assert_eq!(scale, (1920_f32 / 4.85).min(1080. / 3.05) * directed.zoom);
                let (_, tall) = frame(&script, i, 0.5, 1080, 1920);
                gain += tall / (1080. / 4.85 * directed.zoom);
                shots += 1;
            }
        }
        // Cast on both sides limits the width; on average the picture still grows.
        let gain = gain / shots as f32;
        println!("mean 9:16 gain over {shots} shots: {gain:.2}");
        assert!(gain > 1.2);
    }

    #[test]
    fn an_object_bouncing_on_the_cast_is_not_cut() {
        let (_, script) = scripts().find(|(name, _)| *name == "avenue").unwrap();
        for k in 0..=60 {
            let u = k as f32 / 60.;
            let (camera, scale) = frame(&script, 0, u, 1080, 1920);
            // Skip the entrance, while it is still coming from outside.
            if u < 0.3 {
                continue;
            }
            for mesh in &script.meshes {
                for p in mesh.faces.iter().flatten() {
                    let x = (view(camera) * (*p + mesh.offset(u) - camera.target)).x * scale;
                    assert!(x.abs() <= 540., "u {u}: x {x}");
                }
            }
        }
    }

    #[test]
    fn the_camera_does_not_jump_inside_a_shot() {
        for (name, script) in scripts() {
            for i in 0..script.beats.len() {
                let (mut prev, mut scale) = frame(&script, i, 0., 1080, 1920);
                for k in 1..=200 {
                    let (next, s) = frame(&script, i, k as f32 / 200., 1080, 1920);
                    assert!(prev.target.distance(next.target) < 0.12, "{name} shot {i}");
                    assert!((s / scale - 1.).abs() < 0.02, "{name} shot {i}");
                    (prev, scale) = (next, s);
                }
            }
        }
    }
}
