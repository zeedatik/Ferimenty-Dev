//! Build immutable local meshes with the v2 compiler. The v3 rig moves the anchors.
use crate::{
    scene::{Shape, Solid, rgb},
    story::Story,
};
use glam::{Quat, Vec3};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    cinema: Option<crate::script::cinema::Input>,
    left: ActorInput,
    right: ActorInput,
    sets: Vec<SetInput>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActorInput {
    anatomy: Option<crate::script::rig::Anatomy>,
    identity: String,
    skin: String,
    suit: String,
    head: Shape,
    body: Shape,
    parts: Vec<Piece>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInput {
    landmark: String,
    atmosphere: String,
    accent: String,
    from: usize,
    sky: String,
    ground: String,
    parts: Vec<Piece>,
}
#[derive(Deserialize, Copy, Clone)]
#[serde(rename_all = "lowercase")]
enum Anchor {
    Head,
    Body,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Piece {
    art: String,
    anchor: Option<Anchor>,
    shape: String,
    color: String,
    at: [i32; 3],
    size: [i32; 3],
    roll: i32,
    mirror: bool,
}
pub struct Design {
    pub route: Option<crate::script::cinema::Route>,
    pub actors: [Actor; 2],
    sets: Vec<Set>,
}
pub struct Actor {
    pub anatomy: Option<crate::script::rig::Anatomy>,
    pub skin: String,
    pub suit: String,
    pub hair: Option<String>,
    pub wing_color: Option<String>,
    pub head: Shape,
    pub body: Shape,
    hat: Vec<Solid>,
    clothes: Vec<Solid>,
}
pub struct Set {
    pub(crate) from: usize,
    pub sky: Vec3,
    pub ground: Vec3,
    pub scenery: Vec<Solid>,
}

fn compile(nodes: Vec<Value>) -> Result<Vec<Solid>, String> {
    // Every generated piece is a root with its own transform. Mirroring and
    // cloud expansion can exceed the per-story node budget, so batch roots.
    let mut solids = Vec::with_capacity(nodes.len());
    for batch in nodes.chunks(192) {
        let doc = json!({"v":2,"nodes":batch,"shots":[{}]});
        solids
            .extend(Story::parse(&serde_json::to_vec(&doc).map_err(|e| e.to_string())?)?.pose(0.));
    }
    Ok(solids)
}
impl Piece {
    fn append(&self, nodes: &mut Vec<Value>, actor: bool) -> Result<(), String> {
        let (limit, radius) = if actor { (75, 45) } else { (500, 250) };
        if !(1..=48).contains(&self.art.chars().count())
            || self.anchor.is_some() != actor
            || self.at.iter().any(|v| !(-limit..=limit).contains(v))
            || self.size.iter().any(|v| !(1..=radius).contains(v))
            || !(-180..=180).contains(&self.roll)
        {
            return Err("pieza 3D fuera de límites o anclaje inválido".into());
        }
        let label = self.art.to_lowercase();
        let paired = matches!(self.anchor, Some(Anchor::Head))
            && ["cuerno", "corno", "horn", "oreja", "ear"]
                .iter()
                .any(|word| label.starts_with(word));
        let mut at = self.at.map(|x| x as f32 / 100.);
        let mut size = self.size.map(|x| x as f32 / 100.);
        if let Some(Anchor::Head) = self.anchor {
            // Preserve framing across jumps and close shots.
            at[1] = at[1].min(0.58);
            size[1] = size[1].min(0.70 - at[1]);
        }
        if !actor {
            // Keep the foreground clear even when a model places the scenery too close.
            at[2] = at[2].min(-0.65 - Vec3::from(size).length());
            // Ground named solid objects without moving intentionally airborne pieces.
            if [
                "roca",
                "rock",
                "piedra",
                "stone",
                "cascada",
                "waterfall",
                "barco",
                "boat",
                "casa",
                "house",
                "banco",
                "bench",
                "cactus",
                "palmera",
                "árbol",
                "tree",
                "pine",
                "pino",
                "faro",
                "lighthouse",
            ]
            .iter()
            .any(|word| label.starts_with(word))
            {
                let (sn, cs) = (self.roll as f32).to_radians().sin_cos();
                at[1] = -1.05 + size[0] * sn.abs() + size[1] * cs.abs();
            }
        } else if matches!(self.anchor, Some(Anchor::Head))
            && at[0].abs() < 0.31 + size[0]
            && at[1].abs() < 0.2 + size[1]
        {
            at[2] = at[2].min(0.28 - size[2]);
        }
        for direction in [1, -1] {
            if direction < 0 && (!(self.mirror || paired) || at[0] == 0.) {
                break;
            }
            let x = at[0] * direction as f32;
            nodes.push(json!({"id":nodes.len().to_string(),"at":[x,at[1],at[2]],"rot":[0,0,self.roll*direction],"size":size,"shape":self.shape,"color":self.color}));
        }
        Ok(())
    }
}
impl ActorInput {
    fn build(self) -> Result<Actor, String> {
        rgb(&self.skin)?;
        rgb(&self.suit)?;
        if !(1..=64).contains(&self.identity.chars().count())
            || !(1..=24).contains(&self.parts.len())
            || !matches!(
                self.head,
                Shape::Ball | Shape::Box | Shape::Rounded | Shape::Cylinder
            )
            || !matches!(self.body, Shape::Ball | Shape::Rounded | Shape::Cylinder)
        {
            return Err("formas o cantidad de piezas de actor inválidas".into());
        }
        let (mut hat, mut clothes) = (vec![], vec![]);
        let mut hair = None;
        let mut wing_color = None;
        for mut p in self.parts {
            let art = p.art.to_lowercase();
            let word = art
                .split(|c: char| !c.is_alphabetic())
                .next()
                .unwrap_or_default();
            if self.anatomy.is_some() && matches!(word, "wing" | "wings" | "ala" | "alas") {
                wing_color = Some(p.color.clone());
            }
            // A large breast plumage patch follows the torso instead of enclosing it.
            if self.anatomy.is_some()
                && matches!(p.anchor, Some(Anchor::Body))
                && matches!(word, "feathers" | "plumaje" | "plumas")
                && p.size[0] > 28
            {
                let mut original = vec![];
                p.append(&mut original, true)?;
                compile(original)?;
                p.shape = "ball".into();
                p.size = [22, 25, 9];
                p.at = [0, 0, 20];
            }
            let nodes = if matches!(p.anchor, Some(Anchor::Head)) {
                &mut hat
            } else {
                &mut clothes
            };
            let before = nodes.len();
            p.append(nodes, true)?;
            // Validate redundant static anatomy too, then keep just the animated geometry.
            if matches!(word, "hair" | "pelo" | "cabello") {
                hair = Some(p.color.clone());
            }
            if self.anatomy.is_some()
                && matches!(
                    word,
                    "ala"
                        | "alas"
                        | "wing"
                        | "wings"
                        | "cola"
                        | "tail"
                        | "pico"
                        | "beak"
                        | "hocico"
                        | "snout"
                )
            {
                compile(nodes.split_off(before))?;
            }
        }
        Ok(Actor {
            anatomy: self.anatomy.map(|a| a.validate()).transpose()?,
            skin: self.skin,
            suit: self.suit,
            hair,
            wing_color,
            head: self.head,
            body: self.body,
            hat: compile(hat)?,
            clothes: compile(clothes)?,
        })
    }
}
impl Actor {
    pub fn attach(&self, out: &mut Vec<Solid>, head: Vec3, face: Quat, body: Vec3) {
        self.attach_scaled(out, head, face, body, (1., 1.));
    }
    pub fn attach_scaled(
        &self,
        out: &mut Vec<Solid>,
        head: Vec3,
        face: Quat,
        body: Vec3,
        scales: (f32, f32),
    ) {
        for (pieces, origin, basis, scale) in [
            (&self.hat, head, face, scales.0),
            (&self.clothes, body, Quat::IDENTITY, scales.1),
        ] {
            for p in pieces {
                out.push(Solid {
                    center: origin + basis * (p.center * scale),
                    size: p.size * scale,
                    rot: basis * p.rot,
                    ..*p
                })
            }
        }
    }
}
impl Input {
    pub fn build(self, count: usize, prop: Option<Shape>) -> Result<Design, String> {
        if !(1..=6).contains(&self.sets.len())
            || self.sets[0].from != 0
            || self.sets.windows(2).any(|w| w[0].from >= w[1].from)
        {
            return Err("sets debe iniciar en 0 y avanzar sin repetir".into());
        }
        let adaptive = self.left.anatomy.is_some() || self.right.anatomy.is_some();
        let mut sets = vec![];
        for set in self.sets {
            if set.from >= count || !(1..=64).contains(&set.parts.len()) {
                return Err("decorado fuera de guion o cantidad de piezas inválida".into());
            }
            let mut nodes = set.backdrop()?;
            for mut p in set.parts {
                // Keep the generated landmark legible when the model also adds its own silhouette.
                if set.landmark == "dome" && p.at[0].abs_diff(0) < 70 && p.size[0] > 55 {
                    p.at[2] = p.at[2].min(-420);
                }
                let art = p.art.to_lowercase();
                let name = art
                    .split(|c: char| !c.is_alphabetic())
                    .next()
                    .unwrap_or_default();
                // Small models sometimes illustrate the action as a second, immobile prop.
                let duplicate = match prop {
                    Some(Shape::Ball) => matches!(name, "ball" | "pelota" | "balón"),
                    Some(Shape::Torus) => matches!(name, "ring" | "aro" | "anillo"),
                    Some(Shape::Rounded) => matches!(name, "gift" | "regalo"),
                    _ => false,
                };
                if adaptive && matches!(name, "cloud" | "nube") {
                    let mut original = vec![];
                    p.append(&mut original, false)?;
                    compile(original)?;
                    let width = p.size[0];
                    p.shape = "ball".into();
                    p.size[0] = (width / 2).max(1);
                    let center = p.at;
                    for offset in [-1, 0, 1] {
                        p.at[0] = (center[0] + offset * (width / 2)).clamp(-500, 500);
                        p.at[1] = (center[1] + if offset == 0 { p.size[1] / 2 } else { 0 })
                            .clamp(-500, 500);
                        p.append(&mut nodes, false)?;
                    }
                    continue;
                }
                let repeated_landmark = (set.landmark == "pines"
                    && matches!(name, "pine" | "pino" | "pinos"))
                    || (set.landmark == "mountains" && matches!(name, "mountain" | "montaña"));
                let before = nodes.len();
                p.append(&mut nodes, false)?;
                if adaptive && (duplicate || repeated_landmark || art.ends_with("_motion")) {
                    compile(nodes.split_off(before))?;
                }
            }
            let mut scenery = compile(nodes)?;
            if set.landmark == "towers" {
                crate::script::avenue::street(
                    &mut scenery,
                    &set.accent,
                    matches!(set.atmosphere.as_str(), "moon" | "stars"),
                );
            }
            sets.push(Set {
                from: set.from,
                sky: rgb(&set.sky)?,
                ground: rgb(&set.ground)?,
                scenery,
            })
        }
        let actors = [self.left.build()?, self.right.build()?];
        if self.cinema.is_some() && actors.iter().any(|a| a.anatomy.is_none()) {
            return Err("cinema requiere anatomy en ambos personajes".into());
        }
        let route = self
            .cinema
            .map(|c| c.compile(&mut sets, count))
            .transpose()?;
        Ok(Design {
            route,
            actors,
            sets,
        })
    }
}
impl Design {
    pub fn set(&self, index: usize) -> &Set {
        if let Some(r) = &self.route {
            return &self.sets[r.legs[index].place()];
        }
        &self.sets[self.sets.partition_point(|s| s.from <= index) - 1]
    }
    pub fn starts(&self) -> Vec<usize> {
        self.sets.iter().map(|s| s.from).collect()
    }
}

impl SetInput {
    // Compose larger silhouettes from the same primitives as custom model pieces.
    fn backdrop(&self) -> Result<Vec<Value>, String> {
        rgb(&self.accent)?;
        let mut nodes = Vec::new();
        let mut add = |shape: &str, at: [f32; 3], size: [f32; 3], color: &str, angle: f32| {
            nodes.push(json!({"id":nodes.len().to_string(),"at":at,"rot":[0,0,angle],"size":size,"shape":shape,"color":color}));
        };
        let accent = &self.accent;
        let light = "#ffecac";
        match self.atmosphere.as_str() {
            "sun" | "moon" => add(
                "ball",
                [0.12, 0.55, -3.8],
                [0.19; 3],
                if self.atmosphere == "sun" {
                    "#ffdc68"
                } else {
                    "#fff5da"
                },
                0.,
            ),
            "stars" => {
                for i in 0..32 {
                    add(
                        "ball",
                        [
                            (i * 43 % 97) as f32 / 18. - 2.6,
                            (i * 37 % 53) as f32 / 34. - 0.81,
                            -4.,
                        ],
                        [0.009 + 0.006 * (i % 3) as f32; 3],
                        light,
                        0.,
                    )
                }
            }
            "clouds" => {
                for x in [-1.28, 0.75] {
                    for i in -1..=1 {
                        add(
                            "ball",
                            [x + i as f32 * 0.27, 0.49, -3.4],
                            [0.35, if i == 0 { 0.21 } else { 0.12 }, 0.2],
                            "#fffaf3",
                            0.,
                        )
                    }
                }
            }
            "indoor" => (),
            _ => return Err("atmósfera desconocida".into()),
        }
        match self.landmark.as_str() {
            "palms" => {
                add("box", [0., -0.92, -3.2], [4., 0.18, 0.73], "#36b6cc", 0.);
                for sign in [-1., 1.] {
                    let x = sign * 2.02;
                    add(
                        "cylinder",
                        [x, -0.32, -2.1],
                        [0.073, 0.78, 0.073],
                        "#98543b",
                        sign * 7.,
                    );
                    for i in -2..=2 {
                        let a = i as f32 * 0.75;
                        add(
                            "ball",
                            [
                                x - sign * 0.09 + a.sin() * 0.29,
                                0.26 + a.cos() * 0.28,
                                -2.1,
                            ],
                            [0.138, 0.435, 0.135],
                            if i % 2 == 0 { accent } else { "#267655" },
                            -a.to_degrees(),
                        );
                    }
                    for j in [-1., 1.] {
                        add(
                            "ball",
                            [x - sign * 0.09 + j * 0.085, 0.31, -1.93],
                            [0.093; 3],
                            "#784536",
                            0.,
                        )
                    }
                }
            }
            "dome" => {
                add(
                    "cylinder",
                    [0., -0.54, -3.2],
                    [0.68, 0.59, 0.68],
                    "#9aabd3",
                    0.,
                );
                add("ball", [0., 0.04, -3.2], [0.68, 0.64, 0.68], accent, 0.);
                add(
                    "cylinder",
                    [0., 0.04, -3.2],
                    [0.73, 0.046, 0.73],
                    "#273960",
                    0.,
                );
                add(
                    "cylinder",
                    [0.32, 0.5, -3.06],
                    [0.095, 0.36, 0.095],
                    "#445883",
                    -47.,
                );
                add(
                    "cylinder",
                    [0.57, 0.73, -3.06],
                    [0.135, 0.04, 0.135],
                    light,
                    -47.,
                );
                for i in -2..=2 {
                    add(
                        "rounded",
                        [i as f32 * 0.218, -0.26, -2.57],
                        [0.055, 0.102, 0.051],
                        light,
                        0.,
                    )
                }
            }
            "pines" => {
                for x in [-2.3, -1.65, 1.65, 2.3] {
                    add(
                        "cylinder",
                        [x, -0.62, -2.6],
                        [0.082, 0.5, 0.082],
                        "#714136",
                        0.,
                    );
                    for i in 0..3 {
                        let r = 0.45 - i as f32 * 0.09;
                        add(
                            "ball",
                            [x, -0.37 + i as f32 * 0.32, -2.6],
                            [r, 0.43, r],
                            accent,
                            0.,
                        )
                    }
                }
            }
            "towers" => {
                for i in -5..=5 {
                    let x = i as f32 * 0.54;
                    let h = 0.35 + ((i + 6) * 17 % 11) as f32 * 0.05;
                    add("box", [x, h - 0.65, -5.], [0.24, h, 0.3], accent, 0.);
                    for j in 0..3 {
                        add(
                            "box",
                            [x, 2. * h - 0.81 - j as f32 * 0.18, -4.695],
                            [0.13, 0.034, 0.01],
                            light,
                            0.,
                        )
                    }
                }
            }
            "mountains" | "dunes" => {
                for i in -3..=3 {
                    let h = if self.landmark == "dunes" { 0.55 } else { 1.08 };
                    add(
                        "ball",
                        [i as f32 * 0.96, -1.08, -3.5],
                        [0.91, h + 0.25 * (i % 2) as f32, 0.47],
                        accent,
                        0.,
                    )
                }
            }
            "custom" => (),
            _ => return Err("lugar desconocido".into()),
        }
        Ok(nodes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene;
    const SAMPLE: &[u8] = include_bytes!("../examples/studio.json");
    #[test]
    fn changing_sets_preserves_attached_parts() {
        let s = scene::parse(SAMPLE).unwrap();
        let a = s.pose(0.);
        let b = s.pose(0.5);
        assert_ne!(a[0].color, b[0].color);
        for (color, count) in [("#FEB531", 2), ("#3388FF", 1)] {
            let positions = |pose: &[Solid]| {
                pose.iter()
                    .filter(|p| p.color == rgb(color).unwrap())
                    .map(|p| p.center)
                    .collect::<Vec<_>>()
            };
            assert_eq!(positions(&a).len(), count);
            assert_eq!(positions(&a), positions(&b));
        }
    }
    #[test]
    fn detail_limits_after_mirroring() {
        let mut d: Value =
            serde_json::from_slice(include_bytes!("../examples/avenue.json")).unwrap();
        d.as_object_mut().unwrap().remove("meshes");
        let mut piece = d["design"]["sets"][0]["parts"][0].clone();
        piece["mirror"] = json!(true);
        piece["art"] = json!("nube");
        d["design"]["sets"][0]["parts"] = json!(vec![piece.clone(); 64]);
        let hat = d["design"]["left"]["parts"][0].clone();
        d["design"]["left"]["parts"] = json!(vec![hat.clone(); 24]);
        let parse = |v: &Value| scene::parse(v.to_string().as_bytes());
        assert!(parse(&d).unwrap().pose(0.).len() > 1000);
        d["design"]["left"]["parts"]
            .as_array_mut()
            .unwrap()
            .push(hat);
        assert!(parse(&d).is_err());
        d["design"]["left"]["parts"].as_array_mut().unwrap().pop();
        d["design"]["sets"][0]["parts"]
            .as_array_mut()
            .unwrap()
            .push(piece);
        assert!(parse(&d).is_err());
    }
    #[test]
    fn reject_untrusted_designs() {
        let mut v: Value = serde_json::from_slice(SAMPLE).unwrap();
        v["design"]["left"]["parts"][0]["at"] = json!([300, 0, 0]);
        assert!(scene::parse(v.to_string().as_bytes()).is_err());
        v["design"]["left"]["parts"][0]["at"] = json!([20, 40, 0]);
        v["design"]["sets"][0]["from"] = json!(1);
        assert!(scene::parse(v.to_string().as_bytes()).is_err());
    }
}
