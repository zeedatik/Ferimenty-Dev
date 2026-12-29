//! Reusable streetscape built once per set. Distances in world units.
use super::{Q, Shape::*, Stage, V};
pub(crate) fn street(out: &mut Vec<crate::scene::Solid>, accent: &str, night: bool) {
    let mut s = Stage(Vec::new());
    let trim = "#FFDFB0";
    let metal = "#25364B";
    let v = V::new;
    let q = Q::IDENTITY;
    let walls = [
        "#C57362", "#EAB068", accent, "#D4866F", "#5DA69D", "#DA9164",
    ];
    let lit = if night { "#FFCF78" } else { "#77B1CA" };
    for (i, wall) in walls.into_iter().enumerate() {
        let x = (i as f32 - 2.5) * 1.65;
        let floors = [3, 2, 1, 2, 3, 2][i];
        let h = 0.88 + floors as f32 * 0.66;
        let base = v(x, -1.05, -2.4 - (i % 3) as f32 * 0.15);
        let tile = if i % 2 == 0 { "#953E47" } else { "#31506A" };
        let mut block = |p: V, size: V, c: &str| s.add(Box, base + p, size, q, c);
        block(v(0., h / 2., -0.42), v(0.81, h / 2., 0.42), wall);
        for (y, w, depth) in [
            (0.06, 0.83, 0.065),
            (0.83, 0.86, 0.074),
            (h, 0.87, 0.106),
            (h + 0.08, 0.84, 0.05),
        ] {
            block(v(0., y, 0.), v(w, 0.038, depth), trim);
        }
        for sign in [-1., 1.] {
            block(v(sign * 0.76, h / 2., 0.), v(0.044, h / 2., 0.05), trim);
            block(v(sign * 0.49, 0.37, 0.01), v(0.18, 0.28, 0.034), metal);
            block(v(sign * 0.49, 0.37, 0.05), v(0.151, 0.25, 0.014), lit);
            block(v(sign * 0.49, 0.43, 0.075), v(0.152, 0.014, 0.01), trim);
        }
        block(v(0., 0.37, 0.025), v(0.228, 0.37, 0.055), metal);
        block(v(0., 0.415, 0.086), v(0.172, 0.24, 0.01), lit);
        block(v(0., 0.41, 0.106), v(0.014, 0.25, 0.01), trim);
        for j in 0..floors {
            let y = 1.18 + j as f32 * 0.66;
            for k in -1..=1 {
                let u = k as f32 * 0.47;
                block(v(u, y, 0.02), v(0.174, 0.238, 0.048), trim);
                block(v(u, y, 0.07), v(0.142, 0.209, 0.01), metal);
                block(
                    v(u, y, 0.085),
                    v(0.122, 0.187, 0.009),
                    if (j + k + i as i32) % 3 == 0 {
                        "#FFCB79"
                    } else {
                        lit
                    },
                );
                block(v(u, y, 0.1), v(0.012, 0.19, 0.009), metal);
                block(v(u, y + 0.042, 0.1), v(0.128, 0.012, 0.009), metal);
                block(v(u, y - 0.244, 0.07), v(0.195, 0.028, 0.088), trim);
            }
        }
        block(v(-0.52, h + 0.22, -0.28), v(0.096, 0.22, 0.096), wall);
        block(v(-0.52, h + 0.44, -0.28), v(0.12, 0.033, 0.12), tile);
        if i % 2 == 1 {
            block(v(0., 0.939, 0.152), v(0.757, 0.04, 0.18), trim);
            block(v(0., 1.155, 0.31), v(0.736, 0.023, 0.022), metal);
            for k in -7..=7 {
                block(v(k as f32 * 0.1, 1.05, 0.31), v(0.011, 0.11, 0.011), metal)
            }
        }
        for k in -5..=5 {
            let c = if k % 2 == 0 { tile } else { trim };
            let awning = base + v(k as f32 * 0.13, 0.72, 0.205);
            s.add(
                Box,
                awning,
                v(0.065, 0.03, 0.207),
                Q::from_rotation_x(0.34),
                c,
            );
            s.add(
                Ball,
                awning + v(0., -0.086, 0.185),
                v(0.068, 0.065, 0.04),
                q,
                c,
            );
        }
        for sign in [-1., 1.] {
            s.add(
                Box,
                base + v(sign * 0.41, h + 0.16, -0.37),
                v(0.47, 0.055, 0.55),
                Q::from_rotation_z(-sign * 0.29),
                tile,
            );
        }
        if i % 2 == 0 {
            let p = base + v(0.78, 0., 0.84);
            s.add(Cylinder, p + V::Y * 0.567, v(0.032, 0.567, 0.032), q, metal);
            s.add(Ball, p + V::Y * 1.19, v(0.109, 0.149, 0.109), q, "#FFEDBC");
            s.add(Cylinder, p + V::Y * 1.33, v(0.126, 0.034, 0.126), q, metal);
            s.ball(p + V::Y * 1.4, 0.049, metal);
        }
        for k in 0..4 {
            let p = base + v(-0.65 + 0.072 * k as f32, 0.215, 0.445);
            s.add(
                Ball,
                p,
                v(0.105, 0.168, 0.123),
                Q::from_rotation_z(k as f32 * 0.47),
                "#378464",
            );
            s.ball(p + v(0., 0.115, 0.087), 0.044, "#FF8B65");
        }
        s.add(
            Box,
            base + v(-0.55, 0.075, 0.46),
            v(0.225, 0.08, 0.156),
            q,
            tile,
        );
    }
    for k in -10..=10 {
        s.add(
            Box,
            v(k as f32 * 0.52, -1.003, -1.67),
            v(0.256, 0.05, 0.58),
            q,
            "#A69994",
        );
    }
    out.extend(s.0);
}
