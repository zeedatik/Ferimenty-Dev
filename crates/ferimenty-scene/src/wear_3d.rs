//! Accessories that follow the head, the torso or a hand.
use serde_json::{Map, Value as V, json};

fn round(v: f64) -> f64 {
    (v * 1000.).round() / 1000.
}

#[derive(Default)]
struct Parts(Vec<V>);
impl Parts {
    fn add(&mut self, shape: &str, at: [f64; 3], size: [f64; 3], color: &str) {
        self.0.push(json!({"shape":shape,"at":at.map(round),"size":size.map(|v| round(v).max(0.005)),"color":color}));
    }
    fn turned(&mut self, shape: &str, at: [f64; 3], size: [f64; 3], color: &str, rot: [f64; 3]) {
        self.add(shape, at, size, color);
        if let Some(p) = self.0.last_mut() {
            p["rot"] = json!(rot.map(round));
        }
    }
    /// A disc facing the camera.
    fn disc(&mut self, at: [f64; 3], r: f64, color: &str) {
        self.turned("cylinder", at, [r, 0.02, r], color, [90., 0., 0.]);
    }
    fn anchor(&mut self, name: &str) {
        if let Some(p) = self.0.last_mut() {
            p["anchor"] = json!(name);
        }
    }
}

/// id, what it is and its default colour.
pub(super) const WEAR: [(&str, &str, &str); 8] = [
    ("karate_headband", "cinta en la frente", "#E03C36"),
    ("karate_belt", "cinturón de karate", "#24202B"),
    ("cap", "gorra", "#2F6FD6"),
    ("chef_hat", "gorro de chef", "#FFFDF6"),
    ("crown", "corona", "#FFC524"),
    ("skateboard", "patineta bajo los pies", "#7C4BC8"),
    ("sword", "espada en la mano", "#DCE5EC"),
    ("spoon", "cuchara en la mano", "#C8D2DC"),
];

fn wear_help() -> String {
    let names: Vec<_> = WEAR.iter().map(|w| w.0).collect();
    format!(
        r##"Escribe "wear":["crown",{{"item":"sword","color":"#RRGGBB","hand":"left"}}]. Accesorios: {}"##,
        names.join(", ")
    )
}

/// Appends the accessories of `track.wear` to its parts.
pub(super) fn wear(track: &mut Map<String, V>, wear: &V) -> Result<(), String> {
    let list = wear.as_array().ok_or_else(wear_help)?;
    let block = track.get("kind").is_some_and(|k| k == "block");
    let sockets: [f64; 7] = if block {
        [1.565, 0.236, 0.236, 1.67, 0.7, 0.335, 0.175]
    } else if let Some(s) = track.get("sockets").and_then(V::as_array) {
        std::array::from_fn(|i| s.get(i).and_then(V::as_f64).unwrap_or(0.3))
    } else {
        let (lo, hi) = crate::direction_3d::local_bounds(&V::Object(track.clone()));
        let (w, d, h) = ((hi[0] - lo[0]) * 0.5, (hi[2] - lo[2]) * 0.5, hi[1] - lo[1]);
        [
            hi[1] - h * 0.15,
            w * 0.8,
            d * 0.9,
            hi[1],
            lo[1] + h * 0.35,
            w * 0.9,
            d,
        ]
    };
    let reach = if block {
        0.57
    } else {
        track
            .get("arms")
            .and_then(|a| a[2].as_f64())
            .unwrap_or(0.57)
    };
    let [band_y, head_w, head_d, top, waist_y, waist_w, waist_d] = sockets;
    let mut p = Parts::default();
    for entry in list {
        let item = entry.as_str().or_else(|| entry["item"].as_str());
        let Some((id, _, default)) = item.and_then(|i| WEAR.into_iter().find(|w| w.0 == i)) else {
            return Err(wear_help());
        };
        let color = entry["color"].as_str().unwrap_or(default);
        let hand = match entry["hand"].as_str() {
            Some("left") => "left",
            None | Some("right") => "right",
            _ => return Err(wear_help()),
        };
        // Head pieces of a block follow the neck; the rest sit on the body itself.
        let start = p.0.len();
        let head = |p: &mut Parts| {
            if block {
                for part in &mut p.0[start..] {
                    part["at"][1] = json!(round(part["at"][1].as_f64().unwrap_or(0.) - 1.45));
                    part["anchor"] = json!("head");
                }
            }
        };
        match id {
            "karate_headband" => {
                p.add(
                    "cylinder",
                    [0., band_y, 0.],
                    [head_w + 0.014, 0.036, head_d + 0.014],
                    color,
                );
                p.add(
                    "ball",
                    [head_w + 0.02, band_y, 0.],
                    [0.055, 0.052, 0.055],
                    color,
                );
                for (dx, dy, angle) in [(0.1, -0.045, 62.), (0.07, -0.12, 34.)] {
                    p.turned(
                        "box",
                        [head_w + dx, band_y + dy, 0.],
                        [0.026, 0.115, 0.014],
                        color,
                        [0., 0., angle],
                    );
                }
                p.disc([0., band_y, head_d + 0.012], 0.024, "#FFF6E8");
                head(&mut p);
            }
            "karate_belt" => {
                let shape = if block { "box" } else { "cylinder" };
                p.add(
                    shape,
                    [0., waist_y, 0.],
                    [waist_w + 0.016, 0.05, waist_d + 0.016],
                    color,
                );
                p.add(
                    "rounded",
                    [0., waist_y, waist_d + 0.028],
                    [0.07, 0.058, 0.028],
                    color,
                );
                for side in [-1., 1.] {
                    p.turned(
                        "box",
                        [side * 0.06, waist_y - 0.14, waist_d + 0.036],
                        [0.032, 0.12, 0.014],
                        color,
                        [0., 0., side * 20.],
                    );
                }
            }
            "cap" => {
                let r = head_w.min(0.3) * 1.04;
                let base = top - if block { 0.05 } else { 0.08 };
                p.add("dome", [0., base, 0.], [r, r * 0.72, r], color);
                p.add(
                    "rounded",
                    [0., base + 0.012, r * 1.18],
                    [r * 0.66, 0.022, r * 0.55],
                    color,
                );
                p.add(
                    "ball",
                    [0., base + r * 0.73, 0.],
                    [0.035, 0.022, 0.035],
                    "#FFF6E8",
                );
                head(&mut p);
            }
            "chef_hat" => {
                let r = head_w.min(0.26) * 0.85;
                p.add("cylinder", [0., top + 0.06, 0.], [r, 0.12, r], color);
                for x in [-0.7, 0., 0.7] {
                    p.add(
                        "ball",
                        [x * r, top + 0.2 + (1. - f64::abs(x)) * 0.05, 0.],
                        [r * 0.75, r * 0.65, r * 0.85],
                        color,
                    );
                }
                head(&mut p);
            }
            "crown" => {
                let r = head_w.clamp(0.14, 0.24);
                p.add("cylinder", [0., top + 0.05, 0.], [r, 0.065, r], color);
                for i in 0..6 {
                    let a = f64::from(i) / 6. * std::f64::consts::TAU;
                    p.add(
                        "cone",
                        [r * 0.82 * a.sin(), top + 0.17, r * 0.82 * a.cos()],
                        [r * 0.24, 0.075, r * 0.24],
                        color,
                    );
                }
                p.add(
                    "ball",
                    [0., top + 0.055, r + 0.005],
                    [0.035, 0.035, 0.02],
                    "#E0405A",
                );
                head(&mut p);
            }
            "skateboard" => {
                let deck = 0.6;
                p.add(
                    "rounded",
                    [0., 0.11, 0.02],
                    [deck * 0.82, 0.026, 0.23],
                    color,
                );
                p.anchor("ground");
                for x in [-1., 1.] {
                    p.turned(
                        "cylinder",
                        [x * deck * 0.8, 0.11, 0.02],
                        [0.23, 0.027, 0.23],
                        color,
                        [0., 0., 0.],
                    );
                    p.anchor("ground");
                    for z in [-0.17, 0.21] {
                        p.disc([x * deck * 0.68, 0.052, z], 0.052, "#FFD43B");
                        p.anchor("ground");
                    }
                }
                track.insert("lift".into(), json!(0.135));
            }
            "sword" => {
                p.add("box", [0., -reach, 0.02], [0.034, 0.034, 0.075], "#7A4A2A");
                p.anchor(hand);
                p.add("box", [0., -reach, 0.1], [0.04, 0.13, 0.028], "#D5A52C");
                p.anchor(hand);
                p.add("box", [0., -reach, 0.45], [0.022, 0.065, 0.33], color);
                p.anchor(hand);
                p.turned(
                    "wedge",
                    [0., -reach, 0.85],
                    [0.065, 0.075, 0.022],
                    color,
                    [-90., 0., -90.],
                );
                p.anchor(hand);
            }
            _ => {
                p.turned(
                    "cylinder",
                    [0., -reach, 0.2],
                    [0.028, 0.23, 0.028],
                    color,
                    [90., 0., 0.],
                );
                p.anchor(hand);
                p.add("ball", [0., -reach, 0.51], [0.11, 0.045, 0.14], color);
                p.anchor(hand);
            }
        }
    }
    let parts = track.entry("parts").or_insert_with(|| json!([]));
    let parts = parts.as_array_mut().ok_or("parts debe ser una lista")?;
    for part in p.0 {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    if parts.len() > 64 {
        return Err("Demasiadas piezas (máximo 64). Quita algún accesorio".into());
    }
    Ok(())
}
